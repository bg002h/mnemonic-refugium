# SPEC: `mr-sitting` (W1) and the files it shares with mr-gui (I1, I2, I3, I8, I9)

Status: spec draft 2, 2026-11-15 (draft 1 7909689c9; draft 2 adds phase 0, §14, per B46). Author:
Claude Opus 5.5 (claude-opus-5-5). Branch `design/refugium-os` (base 4b20ad5b); mr master 4e927cc7. Normative for the W1 build. Sonnet-proof:
every text a holder sees is in §15 by id, every refusal has its exit code, every TRACE row (§18) has
its expected output. Machine gate: `scripts/spec-gate-mr-sitting.sh` (what it checks and does not
check: its header and §23).

Sources and how they are cited. Durable cites are `FILE@COMMIT:Lnnnn[-mmmm]`; a cite prefixed `rw:`
is in the refugium-wallet repository. "Note" = `design/DESIGN_refugium_os.md@4b20ad5b` (frozen;
its §2 decisions bind). "Spec" = `design/SPEC_refugium_mr1.md@4e927cc7`. "AW n" = item n of
`design/agent-reports/architect-refugium-os-freeze-walk.md@4b20ad5b:L26-121`. "PS" =
`design/agent-reports/plate-scheme-synthesis.md@4b20ad5b`. Rulings "B<n>", "M<n>" and walk rows
"W-walk-<n>" are coordinator `status/brainstorm-seed-utility.md` (B1-B48, M1-M17, W-walk-1..22).
Quoted shipped texts are rows Q1… of §16; code symbols are rows K1… of §17; printed texts are ids
ST-… of §15; TRACE rows are `ms_…` names of §18.

Where this spec and the note differ, this spec carries a later ruling or walk row, named at the
place. Points this spec could not decide are STOP-2 … STOP-4 and STOP-8 … STOP-10 (§22; STOP-1 was ruled by
B46: phase 0, §14; STOP-5 by B48: §14.9; STOP-6 and STOP-7 by B49: §14.9, §14.10); the spec is written to the standing ruling there (B45).

---

## 1. Scope

W1 builds, in phases (§21, build order):

0. **phase 0**, `mr create --root-record` (B30, B46; §14), with the I2 reader it needs, landable
   before any other phase;
1. the package and binary `mr-sitting` (`crates/mr-sitting`), Linux only (M13), with four
   subcommands: `sit`, `verify`, `root`, `child` (§3);
2. the readers and writers of I1 (plan), I2 (hand-back), I3 (plate payload), I8 (closing input)
   and I9 (closing result) in one mr_codec module, `mr_codec::sitting` (§2.2), so mr-gui parses
   exactly what `mr-sitting` writes;
3. the parity suite against `mr root` and `mr child` (§13) and the two shared-text changes B29
   forces on `mr child` and `create --root` (ST-C-01, ST-C-02; errata E79).

Not in W1 (each a numbered Build impact or FOLLOWUPS line, §21):

- Removing `mr root` and `mr child` and rewriting their callers (B15, B16, M15): a later step,
  "W1-R", after a release archive ships `mr-sitting` (§13.4).
- Everything mr-gui does with I1/I2/I9 and the verify code (W2), the stick image (W3), the
  SeedHammer job from I3 (W6).

## 2. Package and code layout

### 2.1 Crates

- New workspace member `crates/mr-sitting`: package `mr-sitting`, binary `mr-sitting`
  (`src/main.rs`), `version.workspace`, `edition.workspace`, `[lints] workspace = true`,
  `autotests = false` with one test binary `sitting_tests` (`tests/all.rs`, the mr-cli pattern).
- Linux only (M13): on any other target the crate compiles to a `main` that prints ST-START-10 on stderr and exits 2, reading no argument and no file; every other item of `src/` and `tests/all.rs` is `#[cfg(target_os = "linux")]` (CI's `test-windows` and `test-macos` build the workspace).
- Dependencies: `mr-codec` (path), `mr-cli` (path, library target only, below), `clap`,
  `zeroize`, `sha2`, `libc` (all already in `Cargo.lock` and `vendor/`; no new crate enters the
  tree). The TUI is written on `libc` termios and ANSI sequences (§3.7); no TUI crate.
- `crates/mr-cli` gains a library target `mr_cli` (`[lib] path = "src/lib.rs"`): `lib.rs` holds the
  `mod` lines `main.rs` has today (K20), each made `pub`, and `parse_cli` and `card_out_of_variadics`
  moved from `main.rs` as `pub fn`; `main.rs` keeps `main` and uses `mr_cli::…`. No printed byte of `mr` changes (the whole `cli_tests` suite is the check). `run_main`'s worker body after the subcommand returns (the `Report`, `drop_usage_quiet` for exit 2, `Report::write`, the `mr: <message>` line, the `WRITE_ERROR` rule) moves to `pub fn mr_cli::finish(result: Result<u8, Failure>, report: Report) -> u8`, and the `out::panic` hook install to `pub fn mr_cli::install_panic_hook()`; both mains call them, so `mr-sitting root` and `child` print a refusal as `mr: <message>` with `mr`'s exit code, byte for byte (§13.3); a failed write to stdout, in every `mr-sitting` verb, is `mr-sitting: cannot write the output: <error>` with 32 added (SPEC_constellation_cli_uniformity §6j J7; `mr_cli::out::set_program`).
  `mr-sitting root` and `child` call `mr_cli::root::run` and `mr_cli::child::run` (K21, K22), so the
  two binaries share one body; `mr-sitting`'s closing check parses I8's words with `mr_cli::parse_cli`
  (§7.1).
- Every mr_codec call: explicit network; on a thread with at least `par::STACK_BYTES` of stack
  (K1), except `mr-sitting`, whose worker's stack is its own 1 MiB constant (measured use 104 kB; `mr`'s deepest verb 164 kB), not
  `par::STACK_BYTES`. `mr-sitting`'s `main` spawns one worker thread of that size and runs everything on it;
  `main` spawns the worker first, and §3.3's step 4 (hardening) runs on the worker, after the spawn.

### 2.2 `mr_codec::sitting`

One module directory `crates/mr-codec/src/sitting/` with `mod.rs` and five files `plan.rs` (I1),
`handback.rs` (I2), `payload.rs` (I3), `closing.rs` (I8, I9), `text.rs` (the line rules of §4.1,
shared). Each format has `parse(bytes: &[u8]) -> Result<T, FileError>` and
`write(&T) -> Vec<u8>`; I3's `payload::write` alone is `write(&Payload) -> Result<Vec<u8>, FileError>` (§6, E-SIT-3); `write(parse(b)) == b` for every valid file (round-trip rows). `FileError`
carries the 1-based line number and the reason text of §15 (the ST-FILE and ST-PLAN rows); its
`Display` is the reason only, and `mr-sitting` adds the "plan <path> line <n>: " prefix. The
verify-code function `sitting::verify_code(plan_sha256: &str, block_id: &str, fp_field: &str) ->
String` (§12.4) lives in `mod.rs`, so mr-gui computes the same code. No secret type crosses this
module except `payload.rs`'s ms1 strings, held in `Zeroizing<String>`.

## 3. Subcommands, exit codes and what every run does first

### 3.1 Synopsis

- `mr-sitting sit --plan <I1> --hand-back <I2> [--closing-in <I8> --closing-out <I9>]` — the
  plan-driven session (W2 spawns it, I6). `--closing-in` and `--closing-out` are required exactly
  when the plan has a `hot` block (ST-START-08, exit 2, before any secret); given without one,
  they are a usage error (clap-style, exit 2, ST-START-09). Either of the two without the other is clap's `requires` error (exit 2), before any file is read.
- `mr-sitting verify --plan <I1> --hand-back <I2> [--key <L> | --root <n> | --hot] [--passphrase-exact]` — §12 (B38,
  B40). At most one selector (clap's conflict error, exit 2). `--passphrase-exact`: §10 (E196).
- `mr-sitting root --network <net> --letters <L,…|none> --from coins|dice|pills|dice-hand` —
  `mr root`'s job (§13.1).
- `mr-sitting child [--check] --network <net> [--letters <L,…>] [MR1_CARD]... [--card <mr1> …]` —
  `mr child`'s job (§13.2).
- `mr-sitting --version` prints `mr-sitting <version> (<commit8>)`, built as `mr --version` is
  (K23). Its parenthesis holds K23's stamp as `mr --version` prints it (`<commit8>`, `<commit8>-dirty` or `unknown`); what I2 records is §5's. `--help` per subcommand is clap's. A usage error prints clap's own rendered error on stderr, exit 2: `error: <clap's message>`, an empty line, clap's `Usage: mr-sitting <subcommand> …` line, an empty line, `For more information, try '--help'.`; its message may quote the value typed (E-SIT-11).
- `mr-sitting --sitting-format`, with no other argument, prints `refugium-offline-sitting-3` (the newest approval format `sit` reads) and a line end on stdout, exit 0. It is answered before the argument parse (§3.3 step 1), so it reads no file and prints no hardening text, and `--help` does not list it. With any other argument it is a usage error (exit 64, errata E105), unless a `-h` or `--help` comes before it, or a `-V` or `--version` right after `mr-sitting`, which print that text, exit 0. Refugium Wallet's launcher asks it before it passes an approval to `sit` (FIX_daybreak_rw01_sitting_format).

Network names are mr's: `main`, `signet`, `testnet`, `regtest`. Plan and hand-back paths are
public (I6); secrets come only from the TUI or stdin (note S6).
The questions reserve stdin. A bare `-` as input for `--plan` (sit or verify),
`--closing-in` (sit) or `--hand-back` (verify) is a usage error before
any file read (exit 64, §6j J2). Name a literal dash file as `./-`.

### 3.2 Exit codes (one closed scheme for all four subcommands)

| Code | Meaning |
|---|---|
| 0 | `sit`: the session ended at ST-END-02. `verify`: exactly one block matched in full. `root`, `child`: as `mr root`, `mr child`. |
| 1 | A refusal of holder material or a check, or the holder stopped: `sit` stopped (ST-END-03, ST-END-04), a mainnet refusal not overridden (ST-NET-06), a brought-seed refusal that ends the session (ST-BR-07, ST-BR-09); `verify` mismatch (ST-V-04, ST-V-05, ST-V-06), a hand-back that does not cover its plan (ST-V-10), a hand-back whose phone wallet block disagrees with a matching plate or the plan (ST-V-11), or stopped (ST-V-09). |
| 2 | End of input at a memory-risk prompt (including ST-HARD-13 mid-session), the same words at two brought-seed prompts (ST-BR-13), a malformed argument value; a refused I1, I2 or argument (ST-PLAN-…, ST-FILE-…, ST-HB-02, ST-START-02, ST-START-03, ST-START-04, ST-START-07, ST-START-08, ST-START-09, ST-START-11, ST-V-07, ST-V-08). Input file checks precede secret entry. |
| 8 | Refused, as `mr`'s 8. Among others, `verify`, `kit-seed` or `restore-sheet` reading a passphrase that holds only spaces, tabs or a byte-order mark (§10, E196). |
| 32 | Memory that cannot be locked: input not from a terminal without --best-effort-memory (ST-HARD-09), the mr-sitting-stick's lock (ST-HARD-08), or a run that needs more locked memory than the limit (ST-HARD-07 in `sit` and `practice`, ST-HARD-11 in `verify`, `root`, `child` and `restore-sheet`) (E-SIT-71), its locked reserve included, or memory that runs out past the reserve or after the unlock in a best-effort session (the emergency stop, E-OS-1.3). |
| 64 | Command syntax error. |
| 130 | Typed stop at a memory-lock or mainnet consent prompt (ST-HARD-05/09/13/14/15; E-SIT-63, E-SIT-69, E-OS-1.2). |

### 3.3 Start of every subcommand, in this order

1. **Parse arguments** (clap; exit 2). `--help`, `--version` and a usage error end here, with no hardening text (E-SIT-48). A usage error is `mr`'s allowlisted text (errata E47), naming a typed value by its position, never quoting it.
2. `sit` only: **session lock and stale wipe** (§3.5).
3. **Read the input files** (`sit`, `verify`: I1, then I2 for `verify`; refusals exit 2). A file
   that cannot be read is ST-FILE-11 (E-SIT-15). `sit` then refuses, in this order, closing flags
   that do not fit the plan (ST-START-08, ST-START-09; E-SIT-16),
   then an existing `--hand-back` path (ST-START-03), a hand-back folder that does not
   exist (ST-START-04), an existing `--closing-out` path (ST-START-07). On the approval route it then tries the
   approval with stand-in seeds (E-SIT-91; a refusal exits 8), before the power-loss note and step 4.
4. **Hardening**, on the worker, after the spawn (note §2.7; §2.1), after every refusal of steps 1-3 and before
   anything that reads a secret (E-SIT-48): every subcommand that gets here reads one (`sit` and `verify` a typed seed or
   plate, `root` its draws, `child` its words); in the code, the first call of `start::host_checks`. `setrlimit(RLIMIT_CORE, 0)`, `prctl(PR_SET_DUMPABLE, 0)`,
   lock every private writable mapping (`mlock2(MLOCK_ONFAULT)` of each `rw` + `p` line of `/proc/self/maps`), then
   `mlockall(MCL_FUTURE | MCL_ONFAULT)`; one malloc arena (`mallopt(M_ARENA_MAX, 1)` first in `main`). Each failure prints ST-HARD-01 once (its `<what>` is
   "turn core dumps off", "mark this process undumpable" or "lock its memory in RAM"). On a test network (`signet`, `testnet`,
   `regtest`) the run goes on (RS Q5), except after a failed memory lock in default mode (no `--best-effort-memory`; E-SIT-71): with stdin a terminal, ST-HARD-05 asks `continue` or `quit` on stderr before any TUI opens (`continue` makes the run best-effort and ST-HARD-01 follows; `quit` prints ST-HARD-09 and exits 130; the end of input prints ST-HARD-09 and exits 2; a signal prints ST-HARD-09 and ends the run by the signal); with stdin not a terminal, ST-HARD-09 and exit 32, on every network, nothing read. **On `main` (Brian 2026-12-03, E-SIT-63) it goes on only with the holder's consent:** when any
   step failed, ST-HARD-12 is printed after the ST-HARD-01 lines and the holder types its phrase (`ACCEPT MEMORY RISK`, compared as
   ST-NET-03's sentence is: case and runs of spaces folded) before the next step; anything else, or the end of input, prints ST-HARD-14
   and stops with no secret read (exit 130, a stop the holder typed, as ST-NET-06; at the end of input the end-of-input code, 2). Nothing is asked when
   every step worked. For a failed memory lock in default mode ST-HARD-12 is the memory-lock question in place of ST-HARD-05, and its phrase makes the run best-effort; ST-HARD-09 comes first when stdin is not a terminal and --best-effort-memory is absent (E-SIT-71). The consent covers `sit`, `verify`, `root`, `child` and `restore-sheet` alike (all five get here). A global allocator wraps the system one. In best-effort mode an allocation that fails while
   locked calls `munlockall()` once and tries again; before the next text, ST-HARD-06 (a test network) or ST-HARD-01 "lock its memory in RAM" (`main`) prints once with
   that allocation's OS error (in the TUI a line of the current screen, §3.7). In default mode nothing is unlocked: right after the lock succeeds mr-sitting allocates and touches a locked reserve; the first allocation that fails while locked frees it, marks the run stopping and retries, and the run stops at its next text or read with the lock held (E-SIT-71, E-OS-1.3): `sit` and `practice` print ST-HARD-07, wipe as §3.5 says, print the post-cleanup report and exit 32; `verify`, `root`, `child` and `restore-sheet` print no result, drop their secrets, print ST-HARD-11 and exit 32. A reserve that cannot be made is a failed memory lock (as above; `<os error>` ENOMEM's; the lock is kept, and `continue` or the phrase makes the run best-effort with it). An allocation the reserve cannot serve, or one that fails after the unlock in best-effort mode, takes the emergency stop (E-OS-1.3). Before a `photo` or `camera` read of the seed series the sitting asks the kernel, without allocating, whether the decode's working set fits the lock limit; in best-effort mode a refusal counts as the valve firing for ST-HARD-06 (a test network) or ST-HARD-01 and ST-HARD-13 (`main`), but `munlockall()` runs only once the read may go on (after the phrase on `main`, at once on a test network), so a holder who refuses keeps every lock until the stop; in default mode a refusal refuses that read alone: ST-HARD-16 is its feedback (ST-HARD-17 in the creator read-back and the scan batch), the file is not read, nothing is unlocked, and the session goes on at the same prompt (`restore-sheet --photo`: ST-HARD-11, exit 32; E-SIT-71). **On `main`, once the valve has fired (best-effort mode only; E-SIT-63, E-SIT-69, E-SIT-71), the next secret read in `sit`, `verify`, `root` and `child`
   (a typed seed, word, passphrase or plate, and the live dice screen; in `root` and `child`, every read of `mr`'s ask helpers: the draws, `dice-hand`'s rolls, a root's words or ms1, every passphrase and its repeat) is preceded by ST-HARD-13: the holder types the same phrase, once for
   the run; anything else, or the end of input, stops the run at that read, nothing read (`sit`: the wipe of §3.5, exit 130 for a typed stop, 2 at end of input; `verify`: ST-V-09's
   exit, 130 for a typed refusal, 2 at the end of input; `root` and `child`: ST-HARD-15 as `mr`'s error line, exit 130 for a typed refusal, 2 at the end of input, nothing more read (stdout holds only what `child` printed before that read: at a letter's own passphrase, its plate-letters line)). The valve asks even if ST-HARD-12 was consented to: it is a new loss of protection. A test network is never asked.** `mr-sitting` sets this gate as `mr`'s pre-read hook (`mr_cli::common::set_pre_secret_read`) before `root`'s or `child`'s body runs; `mr` sets none, so `mr root` and `mr child` ask nothing.
   The same allocator writes zeros over every block before it frees it, and resizes a block by allocating the new one,
   copying the kept bytes, then zeroing and freeing the old one (never in place), so a block this allocator frees holds no
   byte of what it held, whatever the kernel's `init_on_free`; a resize that cannot be met leaves the old block as it was.
5. **Stick detection and the network test** (§3.4), with the network the plan or `--network`
   names.
6. **Logging-terminal check** (§3.6).
7. `sit` and `verify` only: **Mode** (§3.7): TUI, or line mode; line mode with a terminal on stdin prints the history-off
   line (Q5, ST-START-05) first.
8. `sit` only: **RAM folder** (§3.5) and the start screen ST-START-06.

### 3.4 Stick detection and the network test (B34, B36, M3, M4, M5)

**Stick** = both of: (a) the markers: `/etc/os-release` has a line `ID=mr-sitting-stick` (the value
may be wrapped in double quotes) AND `/proc/sys/kernel/osrelease` ends with `-mr-sitting` (B36);
(b) the property: `/sys/class/net` lists exactly `lo`, AND no network driver module is loaded:
for each module name in `/proc/modules`, its path in `/lib/modules/<osrelease>/modules.dep` does
not start with `kernel/drivers/net/`, `kernel/net/wireless/`, `kernel/net/mac80211/`,
`kernel/drivers/bluetooth/` or `kernel/net/bluetooth/`. A `modules.dep` path names its module by its last component up to `.ko` (`.ko`, `.ko.gz`, `.ko.xz`, `.ko.zst` stripped); `-` and `_` compare equal. `/proc/modules` absent counts as no module
loaded; any other read failure (`/proc/modules` or `modules.dep` unreadable, a loaded module
missing from `modules.dep`) fails (b). A mistake guard, not an attacker guard (B34).

On the stick no network test runs and nothing is printed; the hand-back says `networked no`.

**Off the stick, the network test**: list `/sys/class/net`; every entry other than `lo` is a
network (up or down, physical or virtual); an unreadable `/sys/class/net` is a network named
`unreadable` (fail closed). `<names>` in the texts = the entries found, sorted, comma-separated.

- No network: no text.
- Network, `signet`/`testnet`/`regtest`: ST-NET-01, then ST-UI-01 (TUI: a key; line mode: one
  line), then go on (M3).
- Network, `main`: ST-NET-02, ST-NET-03 (B2's sentence, verbatim), ST-NET-04; the typed line must
  equal ST-NET-03 under the match rule (trim; runs of spaces and tabs as one space; ASCII case
  folded) (M5); then ST-NET-05, whose answer must be `yes` (same match rule). Any other answer to
  either: ST-NET-06, exit 1 (B2, M5).

**When**: at start (§3.3 step 5), and in `sit` again before each secret screen (§8.6), off the
stick only (M4). A re-test that finds a name not in the set accepted at the last test fires the
same rule for the new set: ST-NET-01 again on a test network; on `main`, ST-NET-02 … ST-NET-05
again, and a refusal then stops the session (ST-NET-06, the wipe of §3.5, exit 1). Every re-test comes before §8.1 step 7, so that stop ends with ST-END-03.

`networked yes` in I2 iff any test in the session found a network.

### 3.5 RAM folder, lock, wipe (B21, M13)

- **RAM folder** = `$XDG_RUNTIME_DIR/refugium-sitting/`. Usable iff `XDG_RUNTIME_DIR` is set, is an
  absolute path to an existing directory, and `statfs` on it gives `f_type` TMPFS_MAGIC
  (0x01021994) or RAMFS_MAGIC (0x858458f6), and no folder of another user (its owner is not the
  effective uid) is at `refugium-sitting` in it (E-SIT-45: such a folder is neither wiped nor used, and
  ST-RAM-01's `<why>` is `holds refugium-sitting, a folder of another user`). Otherwise ST-RAM-01 at start and no I3 is ever
  written: plates come from the screen only (M13).
- **Lock**: `sit` takes an exclusive `flock` on `$XDG_RUNTIME_DIR/refugium-sitting.lock` (created
  0600) before the stale check; held by another process: ST-START-02, exit 2. Any other failure to open or lock it: ST-START-11, exit 2 (E-SIT-15). Without a usable
  RAM folder no lock is taken. A link at the lock file's path is unlinked first, never followed (E-SIT-45:
  ST-LINK-01), and the lock file is opened with `O_NOFOLLOW`.
- **Stale wipe**: with the lock held, an existing `refugium-sitting/` folder is wiped (below) and, when that wipe removed it,
  ST-START-01 printed (a failed wipe prints its ST-HARD-02 texts only); any other entry there (a link, a file; E-SIT-45) is unlinked, never followed or
  opened, and ST-LINK-01 is printed in place of ST-START-01. All before any input file is read. When step 2
  printed any ST-LINK-01: then ST-UI-01 and one answer line, in either mode; the end of input there is the
  stop (§3.7).
- **Create**: the folder is created mode 0700 when the session starts making keys; I3 is
  `plates` in it, mode 0600, written atomically (`plates.tmp` 0600, write, `fsync`, rename).
- **Atomic write** (I3, I2, I9; E-SIT-46): before `<path>.tmp` is created, a link there is unlinked,
  never followed (ST-LINK-01); any other entry there but a folder (an earlier write's leftover) is
  unlinked, never opened, with no text; a folder there fails the write, its `<os error>` `<path>.tmp is
  a folder`. `<path>.tmp` is then created with `O_CREAT | O_EXCL`, so no existing file is written
  through. The one-file wipe of a failed I3 write (E-SIT-21) unlinks a link at `plates`, never
  following it (ST-LINK-01). After the write's success text (ST-HB-W1, ST-CL-06; for I3, before the
  plate's screen), each ST-LINK-01 printed, then ST-UI-01 and one answer line, in either mode; the end of
  input there is the stop of §3.5.
- **Wipe** (session end, any stop, a catchable termination signal (SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2,
  SIGALRM, SIGVTALRM, SIGPROF, SIGXCPU, SIGXFSZ, SIGIO, SIGPWR, SIGSTKFLT and every real-time signal; E-SIT-70), TUI Ctrl-C, end of
  input in line mode,
  a panic): every regular file in the folder is overwritten in place with zero bytes of its
  length, `fsync`ed, unlinked; then the folder is removed. An entry that is not a regular file is left as it is (never zeroed, followed or removed); when one stays, the folder's ST-HARD-02 is printed even after a file's. The lock file is never unlinked: ending the session
  releases the `flock` only (a later start takes the same file; secmn R12, architect 2026-11-24: an unlink let
  two starters hold "the" lock on different inodes). A
  wipe failure prints ST-HARD-02 and the exit code stays the stop's.
- Every secret buffer (draws, words, entropy, passphrases, ms1 strings, typed plates) is a
  `Zeroizing` value and is dropped before the post-cleanup report prints, which first waits for live closing-check runs, and for a photo still being read, until 5 seconds after the stop (E-SIT-70, E-SIT-94).

### 3.6 Logging terminals (M14)

Detected, in order: `TMUX` set and non-empty -> `tmux`; `STY` set and non-empty -> `screen`;
`ZELLIJ` -> `zellij`; `ASCIINEMA_SESSION` or `ASCIINEMA_REC` -> `asciinema`; a process named `script`, `zellij` or
`asciinema` among the ancestors, by that name (E-SIT-96; walk `/proc/<pid>/stat` field 4 from the parent up to
pid 1; `comm` from `/proc/<pid>/comm`). The first found prints ST-LOG-01 once, then ST-UI-01; the
run goes on. Not detected: no text.

### 3.7 TUI and line mode (B35, note §2.2)

**TUI** when stdin and stderr are both terminals; otherwise **line mode**. No flag chooses.

TUI: on start, termios raw mode (no echo, no canonical input, `ISIG` off), then on stderr
`ESC[?1049h` (alternate screen), `ESC[?1000h` and `ESC[?1006h` (mouse reporting, so a plain drag
selects nothing), `ESC[2J`. Every exit path (normal end, stop, signal, panic hook) writes
`ESC[2J ESC[3J ESC[?1000l ESC[?1006l ESC[?1049l`, restores termios, then prints the final status
line (ST-END-…) on stderr. Mouse reports read from stdin are discarded. No clipboard call.
TUI input (E-SIT-29): every answer is read as line mode reads it, from the input line: typed characters echo (a
passphrase's do not), Backspace removes the last, Enter ends the line, and an empty line ends a multi-line input; only
§9.2's live dice screen and ST-PL-17's `b` on a dice-hand words screen read single keys.
In the TUI a screen that shows a text after its last answer (K11 and the K12 line, ST-PP-06, ST-BR-06, ST-BR-10; a
refusal is not one, its prompt follows) ends with ST-UI-01 before the next screen; line mode has no such wait (E-SIT-33).
The texts so followed are, in full (E-SIT-36): those, ST-HOT-03, ST-HOT-04 (on `hot <L>`'s screen too, which takes no answer
before it), ST-PL-04, ST-PL-05 and ST-PL-06, and the note on removed spaces (§10, E196) after `verify`'s last passphrase answer,
before the result clears the screen. From ST-HB-W1 (or the first ST-HB-W2) to ST-END-01 is one screen, unnamed: ST-HB-W2's
retries, E-SIT-46's ST-LINK-01 with its ST-UI-01, the closing check (ST-CL-01, ST-CI-…, the parentage form's lines, ST-CL-02 … ST-CL-07) and ST-END-01 follow on it,
with no clear and no other ST-UI-01.
TUI screens (E-SIT-39): a screen starts with `ESC[2J ESC[H`; line 1 is its ST-NAME when it has one (§15's last paragraph
names the screens; an unnamed screen starts with its first text); then every text line mode prints for that screen, in the
same order, without the `<ST-NAME>: ` prefix; a one-line answer stays where it was typed (a passphrase's as an empty row),
and the lines of a multi-line answer stay until its input ends, then leave the screen; then the input line; then ST-UI-03. Backspace removes the last
character of the input line only, never a line already ended. A screen taller than the terminal scrolls; there is no paging.
Texts printed before §3.3 step 7 (ST-START-01, step 3's ST-LINK-01, ST-NET-…, ST-LOG-01 and their answers) print as line mode prints them, before
the TUI starts. ST-RAM-01 is the start screen's first text, before ST-START-06's. A network re-test's texts (§8.6) are a screen
of their own, unnamed. An E text printed while the TUI is up (ST-HARD-01, E-SIT-21's ST-HARD-02) is a line of the current
screen. A text that ends the run (ST-END-02, ST-END-03, ST-END-04, ST-BR-07, ST-BR-09, ST-BR-13, ST-NET-06, the panic hook's
internal-error line) and the ST-HARD-02 of the run's last wipe print after the restore, as the final status line does.
`verify`'s TUI (E-SIT-38): its screens end at the input line, with no ST-UI-03 (that text names a session and a plates file
`verify` has not); Ctrl-C there is the stop of ST-V-09; ST-V-02 … ST-V-09 and ST-V-11 print after the restore.

A **screen** shows: line 1, the name of the key it concerns (ST-NAME-…); then the body texts in
the order this spec lists them; the input line; the last line ST-UI-03. Passphrase input shows
nothing as typed (not even `*`); all other input echoes as typed. Ctrl-C in the TUI is the stop of
§3.5 (ST-END-03 or ST-END-04).

**Line mode**: each prompt is one line on stderr; each answer is the next line of stdin
(Enter-only prompts accept any line). Multi-line inputs (draws, words, typed plates) read lines
until the first empty line. Secrets shown (words, ms1 strings) go to stderr. `sit` prints nothing
on stdout. A y/n answer is `y`, `yes`, `n` or `no` (ASCII case folded); other: ST-UI-02 and the
question again. End of input at any prompt is the stop of §3.5. In `sit` that includes the start's ST-UI-01 after ST-LINK-01, ST-NET-01 or ST-LOG-01 (ST-END-03, exit 1, no start screen); at ST-NET-04 and ST-NET-05 end of input is an answer other than the one asked (ST-NET-06, exit 1; at a re-test with the wipe and ST-END-03, §3.4). `verify`, `root` and `child` are no session: there end of input at ST-UI-01 goes on (the next read meets the same end) and at ST-NET-04 or ST-NET-05 is ST-NET-06, exit 1 (E-SIT-12). The parity and TRACE suites run
line mode.

---

## 4. I1: the plan file (written by mr-gui, read by `sit` and `verify`)

ST-END-19 is the last line of every run of `sit` and `practice` that began the
session, whatever ended it: after a post-cleanup report, after the last screen
of a sitting that delivered its wallet, and after a refusal that ended the
session with its own text (E-SIT-90). A refusal before the session, at the
start checks, has no ST-END-19, but for those that say it with ST-END-03. In
either case close the terminal window after handling secrets.

### 4.1 Text rules (I1, I2, I3, I8, I9 alike)

UTF-8; LF line ends; the file ends with one LF; no BOM, tab, CR, trailing space, or empty line at
the end; blocks separated by exactly one empty line; each line is `<key> <value>` (one space; the
value is the rest of the line and may hold spaces) or a bare `<key>` where the grammar says so.
Line 1 is `<magic> <major>`; a major above the reader's is ST-FILE-03, any other first line
ST-FILE-02. Violations: ST-FILE-01 with the matching `<what>`. Inside a block, lines come in the
order of the grammar; an unknown key ST-FILE-04, a repeated one ST-FILE-05 (only the lines the
grammar marks "one or more" or "one per" repeat: `seat`, `hot-path`, `child`, `record`, `hot-key`,
`arg`; and `key ?` blocks, one per brought key), a missing required one
ST-FILE-06 (line = the block's first line), an unknown block word ST-FILE-07, blocks out of order
ST-FILE-08, a bad value ST-FILE-09 with the value's rule, a line the grammar puts before a line already given in its block ST-FILE-10 (line = that line; `<key'>` the key of the first such given line; a key already given that does not repeat is ST-FILE-05, not ST-FILE-10). Strict, because a silently ignored line
could drop a seat (note §2.11). A bare `<key>` whose grammar line takes a value (I1, I3, I8) is ST-FILE-09, so its reason reads `<key>: <rule>` (e.g. `arg: arg is one word`) (E-SIT-8). No reason of ST-FILE-01 … ST-FILE-10 repeats a value or an unknown word of the file, but for the version number of ST-FILE-03 (a whole number and nothing else): a secret in the wrong place would then stand on the screen and in every record of it (E-SIT-95).

### 4.2 Grammar

```
refugium-plan 1
network <main|signet|testnet|regtest>
plan-id <8 lowercase hex digits>

root <n>                          (zero or more root blocks, n = 1, 2, … in order)
letters <L,…|none>                (letters B-P, comma-separated, strictly ascending, no repeats)
person <name>
role <creator|cosigner|heir|executor>

key <L|?>                         (one or more key blocks)
person <name>
role <creator|cosigner|heir|executor>
make <draws|existing|grown root <n>>
seat @<j> <path>                  (one or more)

hot <L> <12|24> | hot ?          (optional; the last block)
hot-holder <name>
hot-parent <name> <creator|cosigner|executor>   (exactly when `hot ?`; `heir` is ST-PLAN-28)
hot-seat @<j> <path>              (optional, AW 14)
hot-floor <none|0..14>            (exactly when `hot <L>`)
hot-taken <L,…|none>             (letters A-P, comma-separated, strictly ascending, no repeats; E-SIT-7)
hot-plate <yes|no>
hot-path <path>                   (4 lines, or 5 with hot-seat)
```

Values:

- `plan-id`: `[0-9a-f]{8}`. `<n>`: decimal, no leading zero. `@<j>`: `@` and a decimal 0-255, no
  leading zero. `<name>`: non-empty, no space, `,`, `:`, `#`, `=` (create's role-name grammar,
  Q14), at most 64 bytes.
- `<path>` in `seat` and `hot-seat`: `m/270028h/<c>h/<k>h`, `<k>` decimal 0 … 2^31-1, no leading
  zero; `<c>` = 0 on `main`, 1 otherwise (ST-PLAN-10). `hot-path`: the four lines are, in order,
  `m/86h/<c>h/0h`, `m/84h/<c>h/0h`, `m/49h/<c>h/0h`, `m/44h/<c>h/0h` (ST-PLAN-23); the fifth,
  present iff `hot-seat` is, equals `hot-seat`'s path (AW 8, ST-PLAN-24).
- `<L>` in `key`: A-P; `?` iff `make existing` (ST-PLAN-17). `make grown seed <L>` is ST-PLAN-18
  (stage 5a, note §2.15).
- `hot-parent`'s role: `heir` after a good `<name>` is ST-PLAN-28 (Brian 2026-11-19, E-SIT-60: `mr create` refuses
  an heir role that lists the phone wallet's parent, so such a plan could never get a card). Any other bad
  `hot-parent` value (a bad `<name>`, a role not in the grammar, a missing or extra word) is ST-FILE-09 with the
  rule `hot-parent is a person's name and a role (creator, cosigner or executor)`.
- A `hot` block line its form does not take (`hot-parent` under `hot <L>`, `hot-floor` under `hot ?`) is ST-FILE-04; one its form requires and lacks is ST-FILE-06.

### 4.3 Plan checks (after the grammar; each ST-PLAN-…, exit 2, `line` = the line named)

1. Root numbers run 1, 2, … (ST-PLAN-26). Every `grown root <n>` names a root block (ST-PLAN-14).
2. T11m's rule (note §2.11): for a root with letters, every `grown root <n>` key's letter is in its
   letters (ST-PLAN-12) and every letter is some such key's (ST-PLAN-11); a `letters none` root is
   used by at least one key (ST-PLAN-13, AW 5); a `grown root <n>` key's letter is B-P (ST-PLAN-27,
   exit 2).
3. Key letters distinct (ST-PLAN-15); seat bindings distinct across `seat` and `hot-seat`
   (ST-PLAN-16); several `key` blocks may name the same person and role. A `record-seed` block
   may not share its person and role with any key or other record-seed block (ST-PLAN-19, §T19.7).
4. A key with letter A prints ST-PLAN-W1 and goes on (spec G10a/G10b warn; note §2.11).
5. `hot <L>`: key L exists (ST-PLAN-21) and its role is not `heir` (ST-PLAN-29); `hot ?`: `hot-parent`
   must name exactly one `key ?` by person and role. No match gives ST-PLAN-22 and several give
   ST-PLAN-30. Drawn and grown keys do not count here. The role is never `heir`, which §4.2 has
   already refused (ST-PLAN-28). The parent key's person equals `hot-holder` (ST-PLAN-20; W-walk-4: a phone
   wallet grows only from its holder's own seed; mr-sitting re-checks what mr-gui offers).
6. `hot-floor 15` is ST-FILE-09 (B44: floor 15 is refused at export, so a plan never carries it).

Order (E-SIT-2). §4.2's ST-PLAN-10, -17, -18, -23, -24 and -28 are value rules: each is raised where that line's ST-FILE-09 would be (block by block in file order; in a block, after its ST-FILE-04, -05, -06 and -10, then line by line), and a hot block's missing `hot-path` line after its other lines. The checks of this section run once the whole file has passed §4.1 and §4.2: items 1, 2, 3 and 5 in that order, within an item the ids in the order it names them (item 2: ST-PLAN-12, -11, -13, -27; item 5: ST-PLAN-21, -29, -22, -30, -20), each id's first line in file order. The first refusal found is the one reported. A seat or hot-seat path of the form `m/270028h/<c>h/<k>h` whose `<c>` is not the network's is ST-PLAN-10, any other bad path ST-FILE-09; a `hot-path` line is ST-PLAN-23 or ST-PLAN-24 whatever is wrong with it, its coin included (`<c>` in ST-PLAN-23's text is the network's). A `hot-parent <name> heir` line is ST-PLAN-28 even when no `key ?` block has that person and role: being a value rule, it comes before §4.3's ST-PLAN-22.

Lines (E-SIT-1): the `line` each ST-PLAN text names.
- ST-PLAN-10: the `seat` or `hot-seat` line. ST-PLAN-17, ST-PLAN-18: the key's `make` line.
- ST-PLAN-23: the first `hot-path` line that is not, in its place, the line §4.2 gives (the first to fourth; a fifth without `hot-seat`; a sixth); with one to three `hot-path` lines, the `hot` block's first line.
- ST-PLAN-24: the fifth `hot-path` line, when it is not `hot-seat`'s path; with `hot-seat` and four `hot-path` lines, the `hot` block's first line.
- ST-PLAN-26: the first `root <n>` line whose `<n>` is not its block's place. ST-PLAN-11: the root's `letters` line. ST-PLAN-13: the root's `root <n>` line.
- ST-PLAN-12, ST-PLAN-14, ST-PLAN-27: the key's `make grown root <n>` line.
- ST-PLAN-15: the later key block's first line. ST-PLAN-19: the conflicting `record-seed` block's first line. ST-PLAN-16: the later `seat` or `hot-seat` line.
- ST-PLAN-21, ST-PLAN-29: the `hot <L>` line. ST-PLAN-22, ST-PLAN-28, ST-PLAN-30: the `hot-parent` line. ST-PLAN-20: the `hot-holder` line.

### 4.4 Example (signet; the fixture `plan-full.txt` of §18 is this file)

```
refugium-plan 1
network signet
plan-id 3f9a0c1e

root 1
letters B,D
person alice
role creator

key B
person alice
role creator
make grown root 1
seat @0 m/270028h/1h/0h
seat @3 m/270028h/1h/3h

key D
person carol
role heir
make grown root 1
seat @2 m/270028h/1h/2h

key C
person bob
role cosigner
make draws
seat @1 m/270028h/1h/1h

key ?
person dave
role heir
make existing
seat @4 m/270028h/1h/4h

hot B 12
hot-holder alice
hot-floor none
hot-taken B,C,D
hot-plate yes
hot-path m/86h/1h/0h
hot-path m/84h/1h/0h
hot-path m/49h/1h/0h
hot-path m/44h/1h/0h
```

What changed from the note's example (note L436-477): the root block names its holder (`person`,
`role`; W-walk-8 names every key's holder on screen); `hot` gains `hot-holder` (W-walk-4) and
`hot-plate` (whether the phone wallet seed gets a plate: a kit lists `hot`, spec L27966-27967, which
only mr-gui knows); `hot-seat` carries its path and is optional (AW 8, AW 14); `hot-floor` stops at
14 (B44); `hot ?` with `hot-parent` (AW 8; a brought parent's phone wallet seed is brought, §8.5).

## 5. I2: the hand-back (written by `sit`, read by mr-gui and `verify`)

Text rules §4.1. Written once, atomically (`<path>.tmp` 0600 in the same folder, write, `fsync`,
rename), mode 0600 where the filesystem keeps modes (a vfat USB drive does not: privacy only, N2,
never a refusal). Never in the RAM folder.

```
refugium-handback 1
network <net>
plan-id <copied>
plan-sha256 <64 lowercase hex: SHA-256 of the plan file's bytes as read>
made-by mr-sitting <version> (<commit8>)
networked <yes|no>

root <n>                          (one per plan root, plan order)
letters <as the plan>
child <L> <index> <fp>            (one per grown key of this root, plan key order)
verified <yes|no>

key <L>                           (one per plan key, plan order; an existing key's read letter)
person <name>
role <role>
fingerprint <fp>
record @<j>=[<fp>/<path without m/>]<xpub>     (one per plan seat line, same order)
verified <yes|no>

hot <L> <12|24> <i> <word 1>      (when the session made a phone wallet seed)
hot-parent-passphrase <yes|no>
hot-seat @<j>                     (iff the plan has hot-seat)
hot-key [<fp>/<path without m/>]<xpub>   (one per plan hot-path, same order)
verified <yes|no>                 (iff the plan says hot-plate yes)
```

- `<fp>`: 8 lowercase hex. A key's `fingerprint` is its master fingerprint with its own passphrase
  (B20). A root's `child <L> <index> <fp>`: the walk 2b index (K5) and the grown key's fingerprint
  with that key's own passphrase, the same value as key L's `fingerprint` (AW 12). No root
  fingerprint is ever written (Q8; note §2.6).
- `<index>` (`child`) and `<i>` (`hot`): decimal 0 … 2^31-1, no leading zero. `made-by`: `mr-sitting`, a `<version>` (non-empty, no space) and `(<commit8>)` (8 lowercase hex). `sit` writes K23's stamp as `<commit8>` when it is 8 lowercase hex, else `00000000` (a build outside a clean checkout: `unknown`, `<commit8>-dirty`). `<word 1>`: a word of the BIP-39 English list. Every bad value is ST-FILE-09, its `<rule>` written by the build in §15's form.
- `record`: a valid `--keys-file` line (Q13), `h` for hardened steps; `<xpub>` is tpub on test
  networks, xpub on main (the header's `network`; `hot-key`'s `<xpub>` likewise; another kind is
  ST-FILE-09, so a hand-back with only its `network` changed is ST-RR-02, not ST-RR-03), at the seat's path, with the key's passphrase.
- `hot`: `<L>` the parent's letter (an existing parent's read letter), the length used (the plan's,
  or the other after ST-HOT-02's yes), the index chosen or, for `hot ?`, found, the child's word 1. `hot-key` fingerprint
  = the child's master fingerprint (the child has no passphrase, §8.5). `hot-parent-passphrase` = yes iff
  the parent key's passphrase is non-empty (B37). No `hot` block when the session made no phone
  wallet seed (ST-HOT-03).
- `verified`: `no` iff a plate that covers the block was skipped (§11.2 step 5), else `yes`. A
  root's plate covers the root and every key grown from it (note §2.8: a plate covers the keys it
  regrows); a key's own plate covers that key; the phone wallet seed's plate covers `hot`.
- mr-gui refuses a hand-back whose `plan-id`, `plan-sha256` or `network` is not its plan's (W2);
  `verify` does (ST-HB-02).

## 6. I3: the plate payload (written by `sit`, read by W6)

> **Erratum E-KD-2** (S3, `design/SPEC_sitting_kit_day.md` §K15): applied: the first paragraph below is S3's text; K-numbered sections are S3's.

The plates file is the region image of one MNEMBLOB v2
payload holding every steel-set plate (K4); `payload::write`/`parse` keep the plate's text form and title rule in
the library only.

```
refugium-plates 1
network <net>

plate <root <n>|key <L>|hot>
title <TITLE>
ms1 <ms1 string>
```

- `title` (B43 P1-P3, P7; PS (B)): root `KEEP; DO NOT LOAD`; a key `SEED <L>`; the phone wallet seed
  `HOT SEED <L>` with its own letter. At most 18 characters, upper case; W6 refuses a longer one,
  never cuts (B43 P1). `payload::parse` and `payload::write` refuse any other title (more than 18 `char`s, or one `char::is_lowercase`) with ST-FILE-09 at the `title` line, `<rule>` `title is at most 18 characters, with no lower-case letter`; `write`'s `Err` names the line of the file it would have written (line 5). `sit` makes every title by this rule and calls `write(…).expect(…)`: a refusal there is a bug and panics (§3.5's panic wipe) (E-SIT-3). Replaces the note's `label` line (note §2.13): the default root sentence
  (Q3) stays in the kit notes only (B43 P4).
- `ms1`: codex32 secret, threshold 0, share index `s`, id `entr` (Q2; K6 `entropy_plate_string`),
  of the seed's entropy (32 bytes; 16 for a 12-word brought seed or a 12-word phone wallet seed, read
  by ms-codec as a 16-byte payload, AW 13). Words are not stored: W6 derives them for the SeedQR. A reader refuses a value that does not start `ms1` or holds anything but ASCII lower-case letters and digits with ST-FILE-09: like every value it is not repeated (reason `ms1: ms1 is a codex32 string starting ms1, in lower case with no space`; E-SIT-9).

## 7. I8 and I9: the closing check files (B44, AW 16)

### 7.1 I8, closing input (written by mr-gui after `create` accepts, read by `sit`)

```
refugium-closing-in 1
network <net>
plan-id <the plan's>
plan-sha256 <the hand-back's>
arg <word>                        (one or more)
```

The `arg` lines are, one word per line and in order, the words of the parentage-form command that
`create`'s closing checklist prints (K14), after `mr verify`, with mr-gui's values in place of
`MR1_CARD`, each `KEY_n` and `SIBLING_CARDS`, quotes removed, and the `-` after `--seeds`
kept as it is (mr E92). `sit` parses `["mr", "verify", <arg>…]` with `mr_cli::parse_cli` (the full `Cli`, argv
pre-processing and `record_order` included; a `--network` other than the plan's is ST-CI-02
(`network`); a verb other than `verify` cannot occur), puts into the seeds value seed L's words and then those of every other plan key whose person is
`hot-holder` and whose passphrase is empty, comma-separated, in plan order (K14's gloss), and
answers the form's passphrase prompt for seed L, both times, from RAM. Refusals (each then
ST-CL-01 again): unreadable or malformed I8 (ST-CI-01), not this plan's (ST-CI-02), an `arg`
`--passphrase` (ST-CI-03), no `--seeds -` pair (ST-CI-04), a parse error of the words
(ST-CI-05 with clap's first line).

### 7.2 I9, closing result (written by `sit`)

```
refugium-closing-out 1
network <net>
plan-id <the plan's>
plan-sha256 <the hand-back's>
result <pass|fail>
```

Atomic, mode 0600. `pass` iff the parentage form's exit code is 0.

I8 and I9 each hold one block: a reader refuses a second with ST-FILE-07 (`unknown block`, line = its first line), as I3's does (E-SIT-10).

---

## 8. `sit`: the session

### 8.1 Order (note L370 as changed by W-walk-13 and W-walk-14)

> **Erratum E-KD-4** (S3, `design/SPEC_sitting_kit_day.md` §K15): this list is replaced by S3 §K3's list. Where the text below disagrees, S3 governs.

1. Start (§3.3), ST-START-06.
2. **Brought seeds first** (W-walk-13): every `existing` key in plan order (§8.2), each with its passphrase (§10)
   right after its letter, while its holder is there (E-SIT-50). A clash or a 12-word "no" ends the session before any
   draw and before that seed's passphrase.
3. **Roots** (screen ST-NAME-01), plan order: method (§8.3), draws (§9), the root's passphrase (§10).
4. **Keys**, plan order: grown (derive, §8.4; passphrase, or ST-GR-01), drawn (method, draws, passphrase);
   existing keys print nothing here (their passphrase came at step 2, E-SIT-50).
5. **Phone wallet seed** (§8.5), when the plan has `hot`.
6. **Plates**, one at a time (§11): roots, then keys in plan order, then the phone wallet seed:
   show, payload, "engraved correctly?", check from the steel.
7. **Write I2** (§5): ST-HB-W1; on failure ST-HB-W2 until it succeeds or the holder stops.
8. **Closing check** (§8.7) when I2 has a `hot` block.
9. **End**: ST-END-01, wipe, ST-END-02, exit 0.

Nothing is written outside the RAM folder before step 7.

### 8.2 Brought seeds

When several keys have the same person token and role, number them from 1 in file order.
Count every key in that group, including drawn and grown keys. Use the parsed plan before
substituting display names. A sole key has no number, even when another token such as the
creator's emergency key has the same display name. The reading order stays as in §8.1.
Until the letter is known, show the number in the brought seed's name, prompt, step and
plate row and in the phone wallet's reference to it. Show the letter as soon as it is read
and include it in the hand-back.

The sitting cannot tell if the holder enters seed 2 when asked for seed 1 and vice versa.
The same person still holds both keys, but the seeds trade places. If another path also uses
the first key, that path now uses the other seed. Check the letters against the intended seats. The question "Is this the right seed?" names the number and says so.

Screen ST-NAME-03, then ST-BR-12 (E-SIT-49: the letter is read, the plan asks none, and which letters end the session),
then the prompt ST-BR-01; input: words (12 or 24, separated by any whitespace,
ASCII case folded, NFKD), one ms1 string, or one CompactSeedQR (32 or 64 hex digits from a scanner in hex mode; in the full-screen view, `raw12` or `raw24` then a binary scan), read as the seed's entropy. A binary scan is taken when it is exactly as long as the seed and ends in CR, LF or CR LF; one whose last seed byte is itself CR or LF is taken only before CR LF, since a scan that lost a byte looks the same otherwise. Any other scan is asked for again, with the hex scan, the ms1 code and the words named as the other ways. Refusals, each followed by the prompt again: a word
not in the English list, by position only (ST-BR-02; non-English seeds are refused this way, M8,
UI L3435); a word count other than 12 or 24 (ST-BR-03); BIP-39 checksum (ST-BR-04); an ms1 string
that does not read as a 16- or 32-byte `entr` secret (ST-BR-05). Nothing typed is echoed in a
refusal. The input is an ms1 string iff, without whitespace and `-`, it starts `ms1` (ASCII case folded;
`mr_codec::seeds::is_ms1`), and is then refused by ST-BR-05 only. A typed word is read by its letters (E-SIT-51), here and
at every word prompt of `sit` and `verify` (ST-BR-01, ST-HOT-06, ST-PL-03, ST-PL-14, ST-V-01): 4 letters or more, the list
word whose first 4 letters are the word's first 4 (letters after the 4th are not read; BIP-39's list makes the first 4
letters unique); exactly 3 letters, the list word of those 3 letters, else the one list word that begins with them; none:
not in the list (ST-BR-02); more than one: ST-BR-11; fewer than 3 letters: not in the list. Words are refused in this
order (E-SIT-23): ST-BR-02 or ST-BR-11 for the first word, counted from 1, that reads as no list word; then ST-BR-03
(`<n>` the words typed); then ST-BR-04.

Then: the letter = top 4 bits of the entropy (Q1), shown with ST-BR-06. If the words are the same
as those of another brought seed, name both prompts and end the sitting with ST-BR-13 (exit 2)
before the letter check. Otherwise a letter equal to a plan
key's letter or an earlier brought seed's: ST-BR-07, the wipe, exit 1 (M8, W-walk-13). Letter A:
ST-BR-10, go on. A 12-word seed: ST-BR-08 (Q4's text, AW 13, B44); `n`: ST-BR-09, the wipe, exit 1.
From here the key's name is ST-NAME-02 with its letter. Then its passphrase screen (§10: ST-NAME-02, ST-PP-02, ST-PP-03,
ST-PP-07 or ST-PP-08, ST-PP-06 for a non-empty one, ST-UI-01 where the TUI waits), before the next brought seed or the first root (E-SIT-50).
On the approval route ask SI-FP after the passphrase. A reply of `n` asks for this seed's words and passphrase again.

### 8.3 Method (W-walk-9)

For each root and each `draws` key, before its first draw: ST-M-01; the answer `1` or empty is dice,
hand-checkable (B19's default, pre-selected); `2` hashed dice; `3` coins; `4` pills; anything else
ST-M-02 and the question again. The draws screen then names its method (ST-D-01, ST-D-09, ST-D-11,
ST-D-13a).

For a root the draws screens are `mr root`'s prompts (`crates/mr-cli/src/root.rs@4e927cc7` L68-76,
quote rows Q35-Q37): coins `type your 237 coin flips (H or T), …`, hashed dice `type your dice rolls
(1 to 6; at least 92, 99 recommended), …`, pills TOSS_RULE then `type the 22 words that landed face up,
…` (no flips); dice hand-checkable ST-D-01 with N = 237. ST-D-09, ST-D-11, ST-D-12, ST-D-13a-c and
ST-D-14 are a drawn seed's only.
A root's screens (E-SIT-31): method and draws, one screen (ST-NAME-01, ST-M-01, then the method's prompt in full, unnamed:
`3` Q35's whole line `type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:`, `2`
Q36's, `4` TOSS_RULE then Q37's, `1` ST-D-01 with `237` and `142`); `mr root`'s HISTORY_OFF_LINE and `--letters none`
warning are not printed. The draws end at the first empty line (§3.7); a refusal prints its text (§9.1-§9.5; K3's error text with no `mr: `)
and the prompt again, unnamed. Then the passphrase screen: ST-NAME-01, ST-PP-01, ST-PP-03, ST-PP-07 or ST-PP-08, K11 (a non-empty passphrase), ST-PP-09 (always; E-SIT-52).
A grown key that §10 asks no passphrase has one screen before its plate (E-SIT-53): ST-NAME-04, ST-GR-01, then ST-UI-01 where the TUI waits (line mode has no wait, E-SIT-33).

### 8.4 Grown keys

Screen ST-NAME-04. `bip85::grown(root master with the root's passphrase, coin, letter)` (K5) gives the child (walk 2b,
Q6). A grown key whose role is `creator` and whose person is its root's `person`: ST-PP-05, then its
passphrase (§10); its fingerprint and xpubs use it. The root holder's grown emergency key, a grown key whose role is `creator` and whose person is its root's `person` followed by `-emergency` (`alice-emergency` for root holder `alice`), is asked the same (E-W2-9). Any other grown key is asked no passphrase and has
none (B29 as narrowed by B51).

### 8.5 Phone wallet seed (B42, B44, W-walk-1, W-walk-4)

- Screen ST-NAME-05. Parent = key L (`hot <L>`) or the `hot-parent` key (`hot ?`), with its passphrase from RAM.
- `hot ?` path: ST-NAME-05, then ST-HOT-09 (`y`: ST-HOT-03, no `hot` block, no words asked; `n`: on; any other answer: ST-HOT-09 again), then ST-HOT-06 (words only, §8.2's rules; ms1: ST-BR-02); search `bip85_child(len, i)` of the parent with its passphrase from RAM, for i = 0 to 15 at the typed length, comparing entropy; no match: ST-HOT-07, then ST-HOT-06 again; a match whose letter is the parent's or taken: ST-HOT-08, then ST-HOT-06 again; found: ST-HOT-04, with I2 as today; an empty line at ST-HOT-06: ST-HOT-03, no `hot` block; no passphrase (B51).
- `hot <L>`: floor = `hot-floor`. Taken = `hot-taken` ∪ every plan key's letter ∪ every read letter (note §2.11).
- On the `hot ?` path, "taken" (ST-HOT-08) is the same set: `hot-taken` ∪ every plan key's letter ∪ every read letter.
  It is `hot::taken(plan: &Plan, read: &[char]) -> BTreeSet<u8>` in `crates/mr-sitting/src/hot.rs` (E-SIT-43): nibbles (`A` = 0
  … `P` = 15, `search_above`'s type), the plan's `hot-taken`, the letter of every `key <L>` block, and `read`, the letters
  read for its `key ?` blocks; the session calls it.
- Search: `history::search_above(parent, length, taken, floor)` (K8), the search of
  `hot::hot_child_search` (K7) given the floor.
- Found: ST-HOT-04. The phone wallet seed is asked no passphrase and has none (B51).
- ST-HOT-04 (E-SIT-56) has form (a) on the `hot <L>` path (the search made it) and form (b) on the `hot ?` path (the holder typed it).
- `HotChildNoFreeLetter` or `HotChildExhaustedFloor` (K9): ST-HOT-02 (the error's own text, then the
  question, once). `y`: search at the other length; found: as above, I2 records that length;
  refused again, or `n`: ST-HOT-03, no `hot` block, the cold keys finish (B44).
- ST-HOT-02 (E-SIT-35) is one line: K9's error text as its `Display` gives it (no `mr: `), then ` Try <the other length>
  words? (y/n)`; another answer: ST-UI-02, then the whole line again. It is asked once in a session: after `y`, a refusal at
  the other length prints ST-HOT-03 alone (no second K9 text, no question); a find prints ST-HOT-04 with the other length.
- At ST-HOT-06 (E-SIT-35) only ST-BR-02, ST-BR-03 and ST-BR-04 apply, in E-SIT-23's order, each followed by ST-HOT-06
  again; an ms1 string is refused by ST-BR-02 as any other word not in the list (its first group is word 1; no ST-BR-05);
  no ST-BR-06 … ST-BR-10 is printed (ST-HOT-08 checks the letter; a 12-word child is asked no ST-BR-08).

### 8.6 Secret screens and the network re-test (M4)

A **secret screen** is one that shows words or an ms1 string: §11's plate screens, ST-PL-13 and the
phone wallet seed's ST-HOT-05. Off the stick the network test runs before each (§3.4).

### 8.7 Closing check (B44, AW 16)

After ST-HB-W1, when I2 has `hot`: ST-CL-01; answer `ready`: read I8 (§7.1), run the parentage form
through `mr_codec::api::verify` (K15) with seed L from RAM, show its lines, write I9 (ST-CL-06; a write that fails: ST-CL-07, and Enter tries again, as ST-HB-W2, E-SIT-26),
then ST-CL-03 (exit code 0) or ST-CL-04; answer `later`: ST-CL-02. Any other answer: ST-CL-01 again.
Then step 9. With no `hot` block nothing waits.

ST-CL-01's answer (E-SIT-37) is read ASCII case folded, spaces and tabs at its ends cut; any other answer prints ST-CL-01
again, with no ST-UI-02. Each `ready` reads I8 again and refuses in this order: the file cannot be read, or breaks §4.1's or
§7.1's grammar (ST-CI-01); its `plan-id`, `plan-sha256` or `network` line is not the plan's (ST-CI-02, naming the first that
differs, in that order); an `arg` that is `--passphrase` or starts `--passphrase=` (ST-CI-03); no `arg` `--seeds` directly
followed by the `arg` `-` (or `SEEDS_YOU_HOLD`, E-SIT-61; ST-CI-04); `mr_cli::parse_cli` refuses the words (ST-CI-05); their `--network` is not
the plan's (ST-CI-02, `network`). The parentage form's lines are those `mr verify` would print, in its order, all on the
screen (stderr; `sit` writes nothing on stdout): each `Io` stderr line as it comes, then the report's lines in `printed()`
order whatever their stream, then for a failure `mr: <message>`. Its questions print nothing: each passphrase question
(`ask_secret`) is answered with seed L's passphrase from RAM, any other question with the end of input. ST-CL-03 iff the exit
code is 0, else ST-CL-04 (a failure included).

## 9. Entropy sources (B18, B19, M17; note §2.5)

N = 237 for a root (the tail after letter A and the mask, Q6), 252 for a drawn seed (after its
letter's 4 bits). Entropy = `0000 ‖ mask ‖ 237 bits` (root, K3 `root_from_draws` for coins, dice,
pills) or `<letter> ‖ 252 bits` (drawn), then BIP-39's checksum; 24 words. `mr-sitting` creates only
24-word seeds (M8).

### 9.1 Coins

Exactly N characters `H`/`T`/`1`/`0` (ASCII case folded), whitespace ignored, `H`=`1`. Count other
than N: ST-D-12 (drawn; root: Q7's coins text); another character: ST-D-16 by position. A root's coins are upper-cased before `root_from_draws` (K3); `mr-sitting root` passes them as typed, as `mr root` does (§13.3).

### 9.2 Dice, hand-checkable (default)

Digits `1`-`6`, whitespace ignored; each roll maps 1->`00`, 2->`01`, 3->`10`, 4->`11`, 5->`0`, 6->`1`
(B18; this order is the spec's, note §2.5); rolls are read until N bits; when the last roll
gives one bit more than needed its second bit is dropped. Line mode: fewer bits than N: ST-D-07;
rolls after the roll that reached N: ST-D-08; another character: ST-D-16. TUI (W-walk-10, 11): a key
other than `1`-`6`, space, Backspace, Enter, Ctrl-C is not counted and shows ST-D-03; the screen
shows ST-D-02 live; Backspace removes the last roll (before and after stop); at N, ST-D-04, and a
digit after it shows ST-D-05 and is not counted; Enter before N shows ST-D-06. No key-repeat
detection (W-walk-11). Shown on the words screen of §11 for a dice-hand seed: ST-PL-17 (each
word's 11 bits and the roll numbers that made them; TUI key `b` toggles it; not in line mode).
The live screen (E-SIT-40): the ST-NAME, ST-D-01 (without line mode's ` Then an empty line:`), ST-D-02 rewritten in place at
each counted or removed roll (with no roll yet: `bits: 0 of <N>; last rolls:`), one status line, then ST-UI-03. The status
line shows ST-D-04 while the bits reach N, ST-D-05 after a digit typed then, ST-D-03 after a key that is not counted, ST-D-06
after Enter before N, and is empty again at the next counted or removed roll. Space and mouse reports change nothing. Enter
at N ends the draws; a refusal of them (§9.5: all one digit, ST-D-17) clears every roll, and its text is the status line
until the next roll.
ST-PL-17 (E-SIT-41) is shown for a root or a key drawn by dice, hand-checkable: one line per word, after the ms1 line and
before ST-PL-01, each time the words screen opens; on that screen `b` hides or shows the lines, Enter goes on, and any other
key does nothing. Its `<11 bits>` is the word's bits as `0` and `1`; rolls are numbered from 1 in the order counted. A word's
sources follow `from`, joined by ` and `: `letter <L>` (a drawn seed's 4 letter bits, in word 1), `letter A` and `the mask`
(a root's first 4 and next 15 bits, in words 1 and 2), `rolls <first>-<last>` (`rolls <k> (2nd bit)-<last>` when the word
starts with roll k's second bit), and `the checksum` (word 24's last 8 bits): `word 1: <11 bits> from letter <L> and rolls
1-<last>`, `word 1: <11 bits> from letter A and the mask`, `word 2: <11 bits> from the mask and rolls 1-<last>`, `word 24:
<11 bits> from rolls <first>-<last> and the checksum`.

### 9.3 Dice, hashed

Root: exactly `mr root`'s (Q7; K3). Drawn: at least 98 rolls (ST-D-10), bits = the first 252 bits of
SHA-256 of the rolls as ASCII digits; prompt ST-D-09. Whitespace, line ends included, is removed before hashing, as K3 does for a root.

### 9.4 Pills

Root: `mr root`'s (Q7; TOSS_RULE K4 first). Drawn (M17): ST-D-13a, 7 flips (ST-D-14 on count);
TOSS_RULE then ST-D-13b, 22 English words (Q7's word and count texts, position only); ST-D-13c, 3
flips. Bits = 7 flips ‖ 22 × 11 bits ‖ 3 flips, so words 2-23 are the pill words. In `sit` a refused part
shows its own prompt again (TOSS_RULE is not printed again before ST-D-13b); a refusal of the whole 252 bits (Q9,
ST-D-17) starts the draw again at ST-D-13a, all three parts, with TOSS_RULE again before ST-D-13b (E-SIT-22).

### 9.5 Refusals on every source (note §2.5, AW 6)

Empty input (the prompt again); N bits all equal, dice all one digit (raw), 22 equal pill draws: Q9's
text. Published: root, `root_from_draws`'s check (K3, RootPublished's text); drawn, the input or
entropy bits 19-255 in `PUBLISHED_TEST_TAILS` (K10): ST-D-17. In `sit` every refusal shows the prompt again (the session continues); in `mr-sitting root`
it ends the run with exit 1, as `mr root`.

### 9.6 Vectors (output of `python3 -I design/refugium-os-tools/sitting_vectors.py`, committed)

```
letter C, 252 holder bits
coins: TTHHTHTTHTTTTTTHTTHTTHTTHHHHHHHTHTHTHTHTTHHHTTHTTHHHTTTTHTTHTTHTHTTHHHHTHHHTHHTHHHHHHTTTTHTHTHHHHHTHHTHTTTHHTHTHHHHTTHHHTTHTHTTHHTHHHHHHTTTHHTHHHHTHTTHHTHHHHTTHTTTTTHHHHTTTHTTHTTHTTHHHTHHTHHHHTTHTTHTTHTHHHTTHTTHTHHHTHTTTTHHTTHHHTHHHTTTTHHHHTHHTHTHHTHHT
dice-hand rolls (126): 142131121321444333332413241132133243434244312224423314224324133234441234421424321124313213242344132134321343312324241144233423
pills flips7: TTHHTHT
pills words: dog negative stem include loyal police swim lyrics unfair stuff topple sample teach tattoo audit mystery resource napkin chair major reveal suspect
pills flips3: HHT
entropy hex: 2348124feaa7270929eedf857da35e729bf1bd3790789276f24b92e86770f6b6
words: cash dog negative stem include loyal police swim lyrics unfair stuff topple sample teach tattoo audit mystery resource napkin chair major reveal suspect swear
check: words 2-23 equal the pill words: ok
dice_hand('123456', 10) = 0001101101
dice_hand('11', 3) = 000
dice_hand('1', 3) refused: 1 rolls make 2 of 3 bits
dice_hand('111', 3) refused: roll 2 reached 3 bits; 3 given
root 1 coins (237): HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTTHHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTTHTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHTTTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHTHTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT
root 1 words: anxiety above pledge enforce play vendor pact engage ball curve blue need weapon monster flee thumb reward defy mystery exchange farm grab sponsor drastic
brought 24 (letter K): point day chuckle bottom maze lady security inside proud arm immense original twist fiber bundle sting balance nation mix pluck able goose siren scrap
brought 12 (letter M): soup spatial fix turkey legend carbon vessel giraffe donor math enhance undo
brought 24 (letter B, clash): behind salute dice decorate hard keen clown slam anxiety crouch clarify library vacuum few announce text digital churn strike engage knife enroll orchard spend
```

These strings are the test fixtures (§18); none is in `PUBLISHED_TEST_TAILS` (row
`ms_fixtures_not_published` checks).

## 10. Passphrases (B20, B29, W-walk-12, AW 12)

- Asked for every seed made or read in the session, but the seeds the second bullet exempts, twice (ST-PP-01 or, for a brought seed,
  ST-PP-02; then ST-PP-03), never shown; empty = none; two that differ: ST-PP-04 and both again.
- A first entry that begins or ends with a space, a tab or a byte-order mark, or holds nothing else (`mr1` spec errata E120): ST-PP-10
  and another read (the prompt sentence is repeated except for a brought seed), unless `sit --passphrase-exact` was given. `root` and `child` refuse it as `mr` does (exit 8), with the same flag;
  `child --check` removes such characters, with a note, unless the flag is given (E196).
- `verify` (§12), `kit-seed` and `restore-sheet` read passphrases that were made elsewhere (E196). An answer that begins or ends with a space,
  a tab or a byte-order mark loses them, with a note, once for each question: ``mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.``
  An answer of nothing else ends the run, exit 8: ``mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.``
  (`kit-seed` then prints the endings it prints after any stop). An empty answer means what it meant. `--passphrase-exact` takes every answer as typed.
- A grown seed whose role is `creator` and whose person is its root's `person`: ST-PP-05 first (B29). The root holder's grown emergency key (§8.4): the same (E-W2-9).
  Every other grown seed and the phone wallet seed: no passphrase is asked (none) (B51).
- After the two that match (E-SIT-52): ST-PP-07 for an empty one, ST-PP-08 for a non-empty one, on every seed's passphrase
  screen; then, for a non-empty root passphrase, T22's root form (K11); for a non-empty other one, ST-PP-06. The screen
  then waits on ST-UI-01 (the TUI; line mode has no wait), so the line is read before the next screen.
- Show the root fingerprint after the password choice. The creator may record it for comparison on restore.
  With a nonempty password, explain that someone with the words and fingerprint can test password guesses.
  The sitting keeps the fingerprint out of its public handback.
- I2 carries no "has a passphrase" fact except `hot-parent-passphrase` (B37).

## 11. Plates: show, payload, "engraved correctly?", check (W-walk-14, W-walk-15, B22, M6)

### 11.1 Which plates, in order

Each root (title `KEEP; DO NOT LOAD`); each key in plan order: drawn and non-creator grown keys
(`SEED <L>`); a brought key (ST-PL-12: `y` makes a `SEED <L>` plate, `n` checks its own backup
with ST-PL-14 and no payload; when the TUI's seed series opens before the key's plate row, the series asks ST-PL-12
first and the row takes that answer without asking it again, W1T §T19.11); a grown key whose role is `creator`: no plate (ST-PL-13, its words
shown, then ST-UI-01; covered by its root's plate, spec Q12); the phone wallet seed: ST-HOT-05 with
its words, then a plate `HOT SEED <C>` (the child's own letter, §6, as ST-HOT-04's `<C>`; E-SIT-35) iff `hot-plate yes`. Screens (E-SIT-25): ST-PL-13's is ST-NAME-04, the
words laid out as §11.2 step 1, no ms1 string, ST-PL-13, ST-UI-01 (a secret screen, §8.6; no I3). The phone wallet
seed's is ST-NAME-05, the words so laid out, ST-HOT-05, ST-UI-01; with `hot-plate yes` it is that plate's step 1:
ST-NAME-05, the words, the ms1 string, ST-HOT-05, then ST-PL-01 or ST-PL-01b.

### 11.2 One plate

> **Erratum E-KD-3** (S3, `design/SPEC_sitting_kit_day.md` §K15): step 1 writes no I3 (S3 §K3). Where the text below disagrees, S3 governs.

1. Network re-test (§8.6). Secret screen: ST-NAME, the words numbered 1-24 (or 1-12) in four
   columns, the ms1 string in groups of 4 characters, ST-PL-18 and ST-PL-19 (E-SIT-54), ST-PL-17 for a dice-hand seed, and ST-PL-01
   (with a RAM folder: I3 now holds this plate) or ST-PL-01b (without). Layout (E-SIT-17): the words row by row,
   four to a line (words 1-4 first), each its number right-aligned in 2 characters, a space and the word
   left-aligned in 8, the four joined by two spaces, trailing spaces cut; then the ms1 string in groups of 4
   characters joined by one space (the last may be shorter), at most 10 groups to a line (E-SIT-59). An I3 write that fails (E-SIT-21): the `plates` left by an
   earlier plate is wiped (§3.5's wipe of that file; a failure, ST-HARD-02), ST-HARD-03 (E-SIT-54), and the screen ends with ST-PL-01b; the next plate writes I3 again.
2. ST-PL-02. `n`: back to 1, the same payload re-written (W-walk-14). `y`: the screen is cleared.
3. ST-PL-03, then its passphrase(s): a key that §10 asks a passphrase (a drawn key, a brought key, a creator's own grown key): ST-PL-15 for that key; a grown key §10 gives none and the phone wallet seed: no passphrase prompt; a root: ST-PL-15 for the root,
   then ST-PL-16 for each of its grown keys that §10 asks a passphrase, plan order (AW 12). Each asked once.
   The typed plate is read as §8.2's input; one that §8.2 refuses (ST-BR-02 … ST-BR-05, ST-BR-11) prints no ST-BR text and
   asks no passphrase: it is ST-PL-20 with that refusal's reason at once (E-SIT-55), then step 5. A plate of 12 words for a
   24-word seed, or the reverse, is ST-PL-20's count reason.
4. Compare (the plate's identity first, then keys), in this order:
   - the typed entropy equals the expected plate's: go on; equals another plate of this session (a §11.1 plate
     with a payload; a creator's grown key and a brought key checked from its own backup are none, E-SIT-24; a brought
     key whose ST-PL-12 is not yet answered is one, not engraved yet, E-SIT-32):
     ST-PL-05 (that plate checked already) or ST-PL-06 (not yet), nothing recorded, back to 3
     (W-walk-15, B40); equals none: ST-PL-07, naming the first word that differs from the expected plate's (typed
     words) or the ms1 string (E-SIT-55).
   - fingerprint and every seat xpub (root: for every grown key, the regrown child's index,
     fingerprint and seat xpubs) with the passphrases typed equal those made in step 3-5 of §8.1:
     ST-PL-04, next plate. A difference: ST-PL-08 naming the first key whose keys differ. For a root plate the root
     comes first (its master fingerprint with ST-PL-15's passphrase; a difference names ST-NAME-01), then its grown keys
     in plan order (E-SIT-34).
5. After ST-PL-07 or ST-PL-08: ST-PL-09: `a` back to 3; `e` back to 1; `s` ST-PL-10, the typed line
   must equal its sentence (§3.4's match rule): the plate is skipped (`verified no` for every block
   it covers, M6); otherwise ST-PL-11 and ST-PL-09 again. Any other answer to ST-PL-09 (ASCII case folded, spaces and
   tabs at its ends cut): ST-PL-09 again, with no ST-UI-02 (E-SIT-18).

### 11.3 Brought keys checked from their own backup

Step 3-5 with ST-PL-14 for ST-PL-03; no step 1-2. Its `<TITLE>` (ST-PL-04, ST-PL-07, ST-PL-09's ST-PL-10) is `SEED <L>`,
the read letter's. The typed backup is compared with this key's entropy only: any other is ST-PL-07 (no ST-PL-05 or
ST-PL-06). At ST-PL-09, `e` makes the plate: §11.2 from step 1, as ST-PL-12's `y` (a `SEED <L>` plate and its I3)
(E-SIT-24).

## 12. `verify` (B38, B40, B41, B43 P9, W-walk-21)

### 12.1 Inputs

I1 and I2 parsed; I2's `plan-id`, `plan-sha256` (of the I1 bytes), `network` equal I1's, else
ST-HB-02 (exit 2). With more than one differing, ST-HB-02 names the first of `plan-id`, `plan-sha256`, `network`. A selector naming a block the hand-back lacks: ST-V-08 (exit 2). **After the selector check (ST-V-08 first), the hand-back must cover its plan (ST-V-10, exit 1; E-SIT-64):** `HandBack::check_plan_coverage`: the same number of roots and keys as the plan; key letters unique; each planned key's block equal in letter, person, role, records and paths; each root with exactly its planned grown children, each backed by a key block of the same fingerprint; no phone wallet block the plan does not hold. (An empty set of planned children cannot occur in a parsed plan: ST-PLAN-11 makes every root letter some grown key's and ST-PLAN-13 makes a `letters none` root some key's, so the check has no such clause.) It runs before the network test, so a short hand-back is refused with no prompt and nothing typed. A hand-back with `practice yes` goes on: ST-V-12 stands right before ST-V-01, in the full-screen view on the plate form (E-SIT-96). Network test
and logger check as §3.3. Prompt ST-V-01 (words 12/24 or ms1; refusals ST-BR-02 … ST-BR-05, then
the prompt again). End of input at ST-V-01 or at a passphrase prompt: ST-V-09, exit 1 (E-SIT-28). Writes nothing (B38).

### 12.2 Identify by content (B40)

Letter = top 4 bits. Candidates: letter A: every `root n` whose `letters` equal the plate's mask
(entropy bits 4-18; `none` = 0), then `key A`, then `hot` when the hot child's letter is A; another letter: `key <L>`, or `hot` when the hot
child's letter (from its word 1) is L. No candidate: ST-V-06 (exit 1). More than one and no
selector: ST-V-07 (exit 2). A selector that is not the candidate: ST-V-05 (exit 1).
Order (E-SIT-38): the candidates first, so a plate with none is ST-V-06 even with a selector; then a selector that is not a
candidate (ST-V-05); then more than one and no selector (ST-V-07). The passphrases are asked after this, for the one block
compared only: a root, ST-PL-15 with ST-NAME-01, then ST-PL-16 with ST-NAME-04 for each grown key §10 asks one; a key,
ST-PL-15 with ST-NAME-02 (ST-NAME-04 for a grown key §10 asks one; one it does not, none); the phone wallet seed, none.
ST-V-05, ST-V-06 and ST-V-07 ask none.

### 12.3 Compare

Passphrases as §11.2 step 3 (ST-PL-15/16 with the block's names), each read as §10 says (E196). Key: fingerprint equals I2's and
each `record`'s xpub equals the derived one at its path. Root: per `child` line, walk 2b at the
letter gives that index, and the child with its own passphrase gives that fingerprint and its key
block's records. Hot: the child gives `hot-key`'s fingerprint and each xpub; on that match, I2's `hot` block must also
agree with the plate and the plan (E-SIT-68): its length is the plate's (12 words for 16 bytes of entropy, 24 for 32), whatever
the plan's `hot <L> <12|24>` says (ST-HOT-02's `y` records the other length, §8.5), and its parent letter is the plan's
parent: on `hot <L>`, L; on `hot ?`, the letter of the I2 key that covers the first planned seat of a `key ?` block with the
`hot-parent`'s person and role (keys paired by seat, as `check_plan_coverage` pairs them, not by position). Else ST-V-11, exit 1,
with the length's reason before the parent's; no ST-V-02 or ST-V-03 is printed, and in the TUI no result banner is shown (the
text prints after the TUI is left, E-SIT-38). A plate the keys do not match is ST-V-04 as below, whatever the `hot` block says.
Match: ST-V-02 and ST-V-03 on stdout, exit 0. Mismatch: ST-V-04 with the block's form (a grown key:
W-walk-21's regrow step; a root, a drawn or brought key, the phone wallet seed: their forms), exit 1.
ST-V-04, ST-V-05 and ST-V-06 print exactly as §15 shows them, with no `mr-sitting: ` (a check's results; E-SIT-27).
`<block>` in ST-V-05 and ST-V-07 is ST-V-02's form; in ST-V-08 it is `root <n>`, `key <L>` or `phone wallet seed`.
ST-V-04's root form reads `names letters <L>, <L'> …` (the root's `letters`, joined by `, `), or `names no letter` for
`letters none`. A creator's grown key (no plate, §11.1) is no candidate in §12.2.

### 12.4 The verify code (B43 P9)

`code = upper(hex(SHA-256(b"refugium-verify 1\n" ‖ plan-sha256 ‖ "\n" ‖ block-id ‖ "\n" ‖ fp-field ‖
"\n"))[0..8])`, printed `XXXX-XXXX`. `block-id`: `root <n>`, `key <L>`, `hot`. `fp-field`: a key's
`fingerprint`; a root's `child` fingerprints joined by `,` in I2 order; `hot`: the `hot-key`
fingerprint. Not a proof (I2 is public); it shows mr-gui the holder ran the check (AW 1). A failed
check prints no code (W-walk-21).

## 13. `root` and `child`, and the parity suite (B15, B16, M1)

### 13.1 `mr-sitting root`

Calls `mr_cli::root::run` (K21) with the same arguments, so every text, channel and exit code is
`mr root`'s; `--network` is the subcommand's own flag (`mr` takes it before the verb). `--from
dice-hand` adds: prompt ST-R-01, rules §9.2 (N = 237), refusals ST-D-07/ST-D-08/ST-D-16 with N =
237, exit 1. Network test and logger check first (§3.3). The rolls are checked in this order: ST-D-16 (`<n>` the 1-based place among the non-whitespace characters typed, as `mr root`'s character refusals count; E-SIT-13), then ST-D-07 or ST-D-08, then `mr root`'s all-one-digit refusal (Q9's text); no rolls at all is ST-D-07 with `<n>` and `<b>` 0 (E-SIT-14).

`mr-sitting root` has its own `From` enum (`coins|dice|pills|dice-hand`); for the first three it
builds `mr_cli::root::RootArgs` and calls `run`. `run` is split, with no output change, into `mr_cli::root::preamble` (shipped `root.rs` L54-64 at
4e927cc7: the `--letters none` mixing refusal, the `none` warning, HISTORY_OFF_LINE, in that order), the
shipped prompt and read, and `mr_cli::root::run_with_input` (everything after the read). For `dice-hand` it
calls `preamble`, prints ST-R-01, reads the rolls (§9.2), converts the 237 bits to a coins string (`1` ->
`H`, `0` -> `T`) and calls `run_with_input` with `Coins` and that string, so every line before ST-R-01 and
every line after the rolls is `mr root --from coins`'s (B52).

`root` and `child` never use the TUI and print no ST-START-05: their stdin, stdout and stderr are
`mr_cli`'s run's (`mr root` prints K17 itself; `mr child` prints none).

### 13.2 `mr-sitting child`

Calls `mr_cli::child::run` (K22): `mr child`'s texts, prompts and exit codes, phase 0's included:
its words print ends with ST-C-01 (E79) and, with a card, it asks a failing letter's own passphrase
(ST-C-03, §14.9, B48), as `mr child`'s now does, so no line differs between the two binaries (note
§2.14's substitution is not needed). A grown seed with its own passphrase (B29) therefore matches
its seat in both, once that passphrase is typed at ST-C-03.

On `main`, once the allocator valve has fired (§3.3 step 4, E-SIT-69), `root` and `child` ask ST-HARD-13, once per run, before the next
secret read of `mr`'s body; a refusal or the end of input stops the run with ST-HARD-15 (exit 130, or 2 at the end of
input), nothing read. `mr-sitting` sets the gate as `mr`'s pre-read hook first in `root` and in `child` (which then calls
`mr_cli::child::run`); `mr` sets none. The parity suite (§13.3) does not fire the valve, so its cases are unchanged.

`root` and `child` never use the TUI and print no ST-START-05: their stdin, stdout and stderr are
`mr_cli`'s run's (`mr root` prints K17 itself; `mr child` prints none).

### 13.3 Parity suite (`crates/mr-sitting/tests/parity.rs`)

Both binaries built from the workspace, each run inside `unshare -rnm sh -c 'mount -t sysfs sysfs
/sys && exec <binary> <args>'` (only `lo`), identical stdin; required: equal exit codes; byte-equal
stdout and stderr, except clap's own errors (exit 2), compared by exit code only (they name the
program); before comparing, the suite removes ST-HARD-01 lines from `mr-sitting`'s stderr
(secret-handling warnings, RS Q5; `mr` has none). Matrix: every source (coins, dice, pills) × masks {B; B,D,K; B…P; none} × networks
{signet, regtest, main}; every refusal row of TRACE rows `fi3_*` and `w14s3_*` about `mr root` or
`mr child` (listed by the build from TRACE, one parity case each); `child` with and without a card,
with `--check`, with `--card` chains. The refusal rows are the TRACE rows whose test is in `crates/mr-cli/tests/fi3_root_child.rs` (rows `fi_mr_*`; no row is named `fi3_*`) or `crates/mr-cli/tests/w14s3_cli.rs`, runs `mr root` or `mr child`, and asserts a non-zero exit code; each case runs that row's refused runs. The job's first step runs `unshare -rnm true` and fails if it
fails (AW 9). Rows outside the suite run with real netdevs (§18 `ms_net_*`).

### 13.4 W1-R (later, not in the W1 build)

After a release archive ships `mr-sitting`: rewrite every caller (note §2.14's list, counts at
4e927cc7) to `mr-sitting root`/`child`, including the plain label text (Q11: "by `mr child` on the
offline computer" -> "by `mr-sitting child` on the offline computer", W-walk-17) and kit lines
(`kits/refuges.rs`); then remove the verbs (M15). FOLLOWUPS `w1r-mr-verbs-removal`.

## 14. Phase 0: `mr create --root-record` and `mr child`'s seed passphrase (B30, B46, B48)

Phase 0 is the first phase of W1 (B46: "Let's make it phase 0 of w1 spec"). It changes `mr create`
and `mr child` only; it is built, reviewed and merged before any `mr-sitting` phase and needs none
of them (§21, build order). Its parts: the I2 reader (§2.2's `text.rs` and `handback.rs`, nothing
else of `mr_codec::sitting`), the flag, the run of §14.3-§14.5, the texts ST-RR-01 … ST-RR-19
(§15), the rows `ms_rr_*` (§18.2), the tests of §19 marked "phase 0", erratum E84 and the manual
row (§21 item 16); and `mr child`'s seed-passphrase prompt (§14.9, B48: texts ST-C-03, ST-C-04 and
E79's ST-C-01, rows `ms_child_pass_*` and `ms_child_words_end_text`, erratum E85, §21 item 19); and the texts outside a `--root-record` run that say a root child carries no passphrase (§14.10, B49: texts ST-C-05 … ST-C-19, rows `ms_stop7_*`, erratum E86, §21 item 20). The secret-free twin of `--root -`: `create` reads each root's public block from the
hand-back, never a root or seed, so mr-gui (which holds no root words, B5) can mint a root-made set,
and a grown seed with its own passphrase (B29) is minted as its root's child (§14.4).

### 14.1 The flag (B30; name final)

- `--root-record <file>`: one value, one file, given at most once (clap's own "cannot be used
  multiple times", exit 2). `<file>` is an I2 file (§5) that `mr-sitting sit` wrote.
- With `--root -`: refused by clap's conflict text (exit 2), whichever comes first: a hand-back
  carries every root of its sitting, so a run has one source of roots. `--root -` stays as it is
  (B30); nothing about a run without `--root-record` changes, but the two clap requirement texts of
  §19 (phase 0) and the texts of §14.10 (B49), which change in every run.
- With `--addendum-to` or `--supersedes`: refused by clap's conflict text (exit 2). A hand-back
  makes a seed set's first card only; a later card takes no root, or a new root on a successor by
  `--root -` (spec §5e, unchanged).
- `--root-first-card` is required as with `--root -`: without it, AT23 (K49) verbatim, exit 2, its
  root count the hand-back's number of `root` blocks. `--root-first-card` and
  `--accept-grown-cosigner` now require either `--root` or `--root-record` (one clap group,
  `root_source`, of the two flags; without either, clap's missing-requirement text names the group,
  `<--root <->|--root-record <file>>`, exit 2). `--root-label-set-id` is accepted with
  `--root-record` (E81); without either source it keeps its refusal text unchanged (K29's
  "`--root-label-set-id` labels a root plate: give it with `--root -`", exit 2).
- `--seat-map` is required (T16's text unchanged, exit 2), `--no-fingerprints` refused (T2's text
  unchanged, exit 1), and a `--passphrase` value that starts with `root` refused (its text
  unchanged), as in a `--root -` run: every check of K29 (`step1`) runs with "a `--root` run" read
  as "a run with `--root -` or `--root-record`".
- Help text (clap, and the manual's flag-table row, §21 item 16): ST-RR-14.
- A run with `--root-record` is a **root-mode run**: every rule of the shipped spec for "a `--root`
  run" applies to it, except where §14.3-§14.5 say otherwise. In code: `root_mode` (K50) is true
  when `--root` or `--root-record` is given.

### 14.2 What it reads from the hand-back (fields of §5, exactly)

The file is read once, at the start of K29's step 1, before AT23, with
`mr_codec::sitting::handback::parse` (§2.2; every rule of §4.1 and §5). Of the parsed I2, `create`
reads exactly these fields, each as §5 defines it:

- header: `network`;
- every `root <n>` block: `root`, `letters`, every `child <L> <index> <fp>`, `verified`;
- every `key <L>` block: `key`, `fingerprint`, every `record @<j>=[<fp>/<path without m/>]<xpub>`.

Parsed and not read by `create`: `plan-id`, `plan-sha256`, `made-by`, `networked` (mr-gui's, W2),
`person` and `role` (the roles are `create`'s `--role` flags), a key block's `verified` (mr-gui's
warning, ST-PL-10), and the `hot` block (mr-gui gives it to `create` by the shipped hot record
route: `--hot-record`, `--hot-key`, `--hot-parent-passphrase`, `--hot-parent-fp`, K58; W2).

Refusals, in this order, each exit 1 (a file `create` cannot use, as `--keys-file`'s, K48):
the file cannot be read (ST-RR-01); it does not parse (ST-RR-02, the parser's line and reason);
its `network` is not the run's (ST-RR-03); it has no `root` block (ST-RR-04); it does not hold
together (ST-RR-05, the first of these in file order of the line named; on a tie, the lowest-numbered item below):

1. a root with letters lists a letter that has no `child` line in that root (form a, line = the
   `letters` line);
2. a `child <L>` line whose letter that root's `letters` do not list, `letters none` excepted
   (form b, the `child` line);
3. a `letters none` root with no `child` line (form c, the `root` line);
4. a `child <L>` line whose letter has no `key <L>` block (form d, the `child` line);
5. a `key <L>` block whose `fingerprint` is not the fingerprint of the `child <L>` line naming it
   (form e, the `fingerprint` line; §5: "the same value as key L's `fingerprint`");
6. two `child` lines of one letter (form f, the second `child` line).

`create` cannot check a `child` line's index or fingerprint against the root (it never sees the
root); the session checked each root plate against them (§11.2) and records the result in
`verified`.

### 14.3 The record roots

Each `root <n>` block gives one root of the run, numbered `<n>` (the hand-back's order is 1, 2, …,
§4.3 item 1, as `--root -`'s command-line positions are). Its **mask** is its `letters` (`none` =
the empty mask, as `mr root --letters none` makes); its **children** are its `child` lines, each a
letter, a walk 2b index and a fingerprint (the child's master fingerprint with the child's own
passphrase, §5); it has no entropy, no passphrase and no root fingerprint (Q8). Where the shipped
run uses a child's seed, a record root uses the child's fingerprint, and only for the letters it has
`child` lines for (a record root of letters none has children at its `child` letters only).

### 14.4 The run, step by step (the shipped "Root mode: order of the run", Q27; code K-cited)

| Step of the `--root -` run | In a `--root-record` run |
|---|---|
| step 1 (K29): usage checks, then the first report line K40 | the same checks (§14.1, K28's flag beside); the first line is ST-RR-12 in K40's place |
| read each root (K30): prompts, root-form, T4, T4m, published tail, G10a, passphrase twice (T7), the root-fingerprint line K51 | none of it: no root and no root passphrase is read from stdin, and nothing of K30 prints. T24's warning (K52) prints per root, in root order, where K30 prints it, when `--root-label-set-id` is given |
| T5 (K31) | not run: the hand-back holds no root fingerprint (Q8, §5), and `mr-sitting` drew every root itself |
| mask checks (K32): the warnings for two roots sharing a letter, T11m, a letter on a co-signer's or executor's seat, a letter no role lists; then walk 2b; then a `--seeds` seed at a listed letter that is not that child | the four warnings as shipped, on the record roots' masks; no walk 2b (the children are the `child` lines); the `--seeds` warning compares the seed's master fingerprint (with its `--passphrase`, if any) with the `child` line's |
| the seat to root map (K33): a non-hot keyed seat whose key is root n's child at the seat's letter | the same, where "is root n's child" is: the key's fingerprint equals root n's `child <L>` fingerprint, `<L>` the seat's letter; when a `--seeds` seed has letter `<L>`, also that seed's master fingerprint (with its `--passphrase`, if any) equals the `child <L>` line's, as the `--seeds` warning of the mask-check row compares them (no xpub derivation: §14.5 checks the xpub) |
| AT80's deferred form (successor only) | not reached (§14.1: no `--supersedes`) |
| T10 (K34): a child's fingerprint on a card or key given | the same, with the `child` lines' fingerprints |
| the "has no key" refusal, root tail K47 | the same refusal (K47's caller); its root tail is ST-RR-11 in K47's place |
| T20r / T20c (K35, the day-0 signer check) | not run (no child seed). In its place the **record check**, ST-RR-06 (§14.5) |
| G5, G6, G11 (`grown_guards`, after K35), then the no-seat refusal | the same, on the seat to root map above |
| the children join the seed set (K36) | not done: `create` holds no child seed. Every rule that asks whether a letter is root-made reads the seat to root map (K33's `made`), as the shipped run's `root_made` does |
| the rest of the run (§5c questions, template, shapes, hot search or hot record route, card, report) | the same, except the next row; stdin carries no root lines |
| hot search (`--hot-child <L>:<len>` without `--hot-record`) where `<L>` has a `child <L>` line in the hand-back | refused after the record check, exit 1, ST-RR-19, no card |

**A grown seed with its own passphrase (B29).** Its `child` fingerprint, its key block's
`fingerprint` and its records are all with its own passphrase (§5), so the seat to root map gives
its seat to its root, the record check passes, and the card declares that fingerprint for the seat:
it is minted as the root's child (seats lines, kits, the index line) exactly as a child without
one. The shipped `--root -` run refuses the same set: K35 derives each child with no passphrase, so
the seat fails T20c, or T20r when it is the root's only keyed child seat (row
`ms_rr_root_dash_refuses_grown_passphrase`). `create` never learns whether a grown seed has a
passphrase; no text it prints says so (B44). The sitting gives a passphrase only to a creator's own
grown key or grown emergency key (B51, E-W2-9, §10), so a hand-back it writes never holds an heir's, co-signer's or executor's grown
seed with one, nor a phone wallet seed with one; J1p's heir D is a test of `create`'s mechanism, which
cannot tell a role from a passphrase.

### 14.5 The record check (in place of T20r / T20c)

Run where K35 runs, on every non-hot seat with a key whose letter `<L>` has a `child <L>` line in
some root `<r>` of the hand-back, except a seat that K33's exclusions leave out (a co-signer's or
executor's letter, a letter no role lists, a `--seeds` seed's letter: K59, the shipped
expected-seat rule) and that the seat to root map (§14.4) does not give to a root, in ascending
seat order (typed numbering `@<j>`, as `--keys` and the hand-back give it). A seat of a `--seeds`
seed's letter is left out even when the map gives it to a root: the shipped `--seeds` checks hold
that seat's key to the seed given. The seat passes iff key `<L>`'s block holds a `record @<j>=…` line and the key given for
seat `@<j>` equals it: the same fingerprint, the same path and the same xpub public key and chain code
(the record check does not compare the serialized xpub metadata). The first seat that
fails is refused with ST-RR-06, exit 1, its `<why>`: (a) the fingerprints differ (a key given with
`00000000` included); (b) the fingerprint matches and the path or xpub differs; (c) key `<L>`'s
block has no `record @<j>` line. Nothing in this check reads a signer: the keys of a hand-back
were derived by `mr-sitting` from the seeds and passphrases typed in the session; that a signer
holds the same seed is checked at signer registration, before the first address (M9, E80).

### 14.6 What a `--root-record` run prints differently

Every line `create` prints in a `--root-record` run is the line the shipped `--root -` run of the
same set prints (same flags but the root source; children with no passphrase of their own; every
root `verified yes`), except these, each a whole line:

| Shipped line (code) | In a `--root-record` run |
|---|---|
| prompts "root <n>: type its 24 words …", "root <n>'s passphrase …" (stderr, K30) | not printed |
| the root-fingerprint line (stderr, K51) | not printed |
| G10a's warning (stderr, K30) | not printed |
| each "kit <name>, ms1 plate of <L>: engrave this ms1 string: …" of a root-made seed (stderr, seed-print channel, K37) | not printed: the session showed and engraved every plate (B31, §11) |
| each root's "root <n>'s plate: engrave this ms1 string: …" (stderr, seed-print channel, K39) | not printed (B31) |
| the report's first line K40 | ST-RR-12 |
| T8 (K41), in the closing checklist (K38) and in the kit notes (K53) | a root whose block says `verified yes`: not printed (the session checked the plate from the steel, §11.2); `verified no`: ST-RR-07, in each of the two places |
| T20's `verify` line (K42, from `guard.rs`, K54) | ST-RR-08 |
| the heir-plate re-run branch (K43, from K38) | not printed (no plate's string is printed by `create`) |
| "export each root child's key with no passphrase" (K44, kit notes) | ST-RR-09 |
| "for <name>'s kit: letter <L>, no passphrase" (K46) | ST-RR-10, on the same channel |
| the destroy line (K45; closing checklist K55, kit notes K61) | ST-RR-13, in both places |
| the "has no key" refusal's root tail (K47) | ST-RR-11 |
| the root rehearsal line of each root (K63, kit notes, K71) | ST-RR-15 |
| the J11 line (K66, kit notes, K72), either form | ST-RR-16 |
| the re-mint sheet's mismatch line (K68, kit notes, K73) | ST-RR-17 |
| each "child of root <n>: …" seat source of the re-mint sheet (K67, kit notes, K74) | ST-RR-18 |

Every other line is unchanged, among them: the seats lines, the one-root line, "root <n> has now
made letters …", "root <n> is on no signer …", the passphrase line (ST-C-02 once E79 is built, K16
before), the index line, the root-plate note, the no-`mr` sheet, the later-card line, the offline-guessing note, the words
prefix and the heir plate check (B41: kit holders check their plates with these lines), the
signer-screen lines, the mask warnings and T24's warning. Stdout of a `--root-record` run therefore
equals the `--root -` run's with the rows above applied (row `ms_rr_matches_root_run`).

ST-RR-15 … ST-RR-18 tell the holder that `mr child` may ask a grown seed's own passphrase (§14.9)
and that a re-mint gives it to `create`: a `--root-record` card may seat such a seed (§14.4), a
`--root -` card never does (T20c/T20r refuse it), so those four lines are unchanged in a `--root -`
run. T8 (K41) needs no such change: a `--root -` run prints it for children with no passphrase of
their own, and a `--root-record` run prints it nowhere (`verified yes`) or prints ST-RR-07 in its
place (`verified no`), which checks the plate with `mr-sitting verify`, not `mr child`.

### 14.7 Exit codes (`create`'s scheme, unchanged)

0 the card is made; 1 a refusal (ST-RR-01 … ST-RR-06, ST-RR-19, the "has no key" refusal, every shipped
root-mode refusal that §14.4 keeps); 2 usage (clap's conflict and requirement texts of §14.1, AT23,
T16, the `--root-label-set-id` and root-passphrase usage texts).

### 14.8 Coverage (spec sentence -> row)

- §14.1 one value, conflicts, group, AT23, `--root-label-set-id`: `ms_rr_flag_conflicts`,
  `ms_rr_needs_first_card`, `ms_rr_group_requirement`, `ms_rr_label_set_id`.
- §14.2 refusals 1-4 and forms a-f: `ms_rr_file_refusals`, `ms_rr_record_holds_together`; fields
  read and not read: `ms_rr_reads_only_its_fields`.
- §14.3, §14.4 the run, the grown passphrase: `ms_rr_matches_root_run`,
  `ms_rr_matches_root_run_seven`, `ms_rr_grown_passphrase_minted`,
  `ms_rr_root_dash_refuses_grown_passphrase`, `ms_rr_has_no_key_tail`, `ms_rr_hot_record_route`;
  hot search with a root-made parent, refused (ST-RR-19): `ms_rr_hot_search_refused`.
- §14.5 the record check: `ms_rr_record_check`; a root-made seat of an excluded letter: `ms_rr_record_check_root_made_excluded`.
- §14.6 the line table: `ms_rr_matches_root_run`, `ms_rr_matches_root_run_seven`,
  `ms_rr_root_not_verified`.
- §14.6's rows ST-RR-15 … ST-RR-18: `ms_rr_matches_root_run`, `ms_rr_grown_passphrase_minted`; the
  re-mint they advise (ST-RR-17, ST-RR-18, ST-C-15): `ms_rr_remint_grown_passphrase`.
- §14.7: the exit code of every row above.
- §14.9 (`mr child`, B48): the bare walk and which letters are asked, items 1-2:
  `ms_child_pass_check_matches`, `ms_child_pass_default_walk`, `ms_child_pass_no_card`,
  `ms_child_pass_unchanged`; the prompt and its input, item 3: `ms_child_pass_check_matches`,
  `ms_child_pass_empty`, `ms_child_pass_default_walk`; the re-check's three outcomes, item 4:
  `ms_child_pass_check_matches`, `ms_child_pass_words`, `ms_child_pass_wrong`,
  `ms_child_pass_empty`; exit codes, item 5: the exit code of each of those rows; ST-C-01:
  `ms_child_words_end_text`, `ms_child_pass_words`.
- §14.10 (B49, STOP-7): AT29 (ST-C-05): `ms_stop7_at29_text`; AT28 (ST-C-06): `ms_stop7_at28_text`;
  the successor line (ST-C-07): `ms_stop7_successor_line_text`; the regrow warning (ST-C-08):
  `ms_stop7_refuge_regrow_text`; the procedures (ST-C-09 … ST-C-19): `ms_stop7_procedures_text`; the
  runs and pages that stay as shipped: `ms_stop7_first_card_unchanged`.

### 14.9 `mr child` with a card: a grown seed's own passphrase (B48)

B48: `mr child` with a card, "on a letter whose bare child fails the seat fingerprint, asks ONCE for
that seed's own passphrase (B29) and re-checks; runs that pass today are unchanged". `mr child` is
K22; `mr-sitting child` calls it (§13.2). A run without a card, and a run with a card in which no
letter is asked (item 2), reads the same stdin and prints the same bytes on stdout and stderr, with
the same exit code, as on mr master 4e927cc7, but for E79's words end (ST-C-01 in K13's place,
built in this phase too).

1. **The bare walk, as shipped.** The root is read, its passphrase asked twice and the root
   fingerprint line printed, then every walked letter's child is derived by walk 2b with no
   passphrase of its own (K64) and each seat of a walked letter gets its shipped result: matches,
   fails or unchecked (Q28, K22).
2. **Which letters are asked.** A walked letter `<L>` is asked when both hold: (a) at least one seat
   of `<L>` fails and none matches (its other seats, if any, unchecked); (b) `--letters` names
   `<L>`, or no seat of the card matched in the bare walk and the plate's mask names `<L>` (STOP-6, changed by
   secmn w1-spec-r1p-m8, Brian 2026-12-06: then every letter that meets (a) and that the plate's mask names is asked; a
   letter the plate's mask does not name (an independent seed, or a letter the card grew beyond the plate: `--letters` asks it) is not asked, so its holder is never asked to type that
   seed's real passphrase into `mr child`). A letter with a matching seat is never asked (a seed has one passphrase: with it, it
   cannot match one seat while it matches another without it). A run without a card asks nothing.
   So a default-walk run (no `--letters`) in which some seat matched asks nothing: a letter of
   such a run that fails prints K70's line, as shipped, and leaves the exit code unchanged.
3. **The prompt.** After the bare walk, before the first stdout line (stdout prints at the run's
   end, CLAUDE.md "Output contract"), each asked letter in ascending order B … P: ST-C-03 on
   stderr, read as the root's passphrase is read (K69 `ask_secret`: echo off on a terminal, its
   warning first when the echo cannot be turned off; one line of stdin; the end of input reads as
   empty). Asked once: no repeat, no second chance, and no warning (T22's forms, ST-PP-06) after
   it. (E196: an answer that begins or ends with a space, a tab or a byte-order mark loses them,
   with a note, and one of nothing else is refused, exit 8, unless `--passphrase-exact` is given.)
   A piped run gives `ROOT`, an empty line, `PASS`, `PASS`, then one line per asked letter in
   that order (Q33's "nothing else is read" holds for a run that asks nothing); `--check` reads the
   same. The typed passphrase is printed and written nowhere, and
   is zeroised after its check.
4. **The re-check.** A non-empty answer is checked: the master fingerprint of `<L>`'s child words
   (the 24 English words walk 2b gave `<L>`) with that passphrase, as K65 makes a seed's (BIP-39's
   seed of the NFKD sentence with the NFKD passphrase, then the BIP-32 master; the fingerprint
   `create --passphrase` and the hand-back's `child <L>` line give), against every checked seat of
   `<L>`. Three outcomes:
   - **Match** (every checked seat of `<L>` equals it): each of those seats now matches, and `<L>`
     is a matched letter from here on, exactly as one whose bare child matched: its per-seat lines
     are the shipped `seat @<i> letter <L>: child of this root at index <n>: matches` (`<n>` the
     walk 2b index); then, as shipped, `letter <L>: matched` with `--check`, or, without it, when
     `--letters` names `<L>` or the walk is the default, its words on the seed-print channel ending
     with ST-C-01; the hint lines and the exit code count it as matched. No line says a passphrase
     was typed or used.
   - **Still no match** (a checked seat of `<L>` differs): every line of `<L>` as shipped (its
     per-seat lines with their fact, then its letter line), then ST-C-04 on stdout directly after
     `<L>`'s letter line, `<i>` the first checked seat of `<L>`, in card order, whose key's fingerprint is not the re-check's (it may differ from the letter line's seat, the first that failed the bare walk); `<L>` stays failed.
   - **Empty answer** (or end of input): nothing is re-checked; every line of `<L>` as shipped,
     no ST-C-04.
5. **Exit codes** (the shipped scheme, unchanged; computed after every re-check): 0 when the
   shipped rule (Q34's matched letter) finds every letter checked matched, a letter matched at item 4 counting as matched;
   1 otherwise, with the shipped refusal lines (T23's "this root made no seat of this card" only
   when no seat matches after the re-checks); 2 usage, every usage refusal coming before any
   prompt, as shipped.

The kit lines that send a holder to `mr child` with a card in a `--root-record` run name the
prompt: ST-RR-15 (the root rehearsal line), ST-RR-16 (J11), and the re-mint sheet says where a
grown seed's own passphrase goes: ST-RR-17, ST-RR-18 (§14.6).

### 14.10 Texts a run cannot tell (B49, STOP-7)

B29 lets a seed that `mr-sitting` grows have its own passphrase, and a `--root-record` set may seat
it (§14.4). B49 (STOP-7, option (a)) changes every shipped text outside the first card's lines
(§14.6) that tells a holder a root child carries no passphrase, or sends a holder to `mr child`
without naming its prompt, to the ST-C-01 form: "with the passphrase that seed was given when it
was made, or with none if it was given none". These texts print in runs that cannot tell whether
the set holds such a seed (a later card's `create` run reads the previous card and `--root-letters`;
no card or note records whether a seed has a passphrase, B44), and in the root procedures, which
every holder reads whatever the set holds. So each changes in **every** run, not only in a
`--root-record` run. What stays as shipped is a text a run can tell: every line of a `create --root -`
first card (a `--root -` run refuses a grown seed with its own passphrase, T20c/T20r, so K44, K46,
K47, K63, K66, K67 and K68 are as shipped there, §14.6) and the procedure pages and lines that only
a `create --root -` sitting reads (listed after the table). A `create --root -` first card's kit
notes change in one span all the same: their no-`mr` sheet is section 9, "Recovery without mr", word
for word (§5c), so it prints ST-C-16 as `mr --help` does (true there too: "or with none if it was
given none").

The new texts are ST-C-05 … ST-C-19 (§15). Each is the shipped text of its K row (§17) with the
spans shown changed; its Channel is `same` (the shipped text's own). "If `mr child` asks, each grown
seed's own passphrase (empty for none)" is the clause of ST-RR-16 and ST-RR-15, said the same way.

| Shipped text (K) | Printed in | New text |
|---|---|---|
| AT29 (K75) | a later card's `create` run, a root-made seat on no signer of the creator's | ST-C-05 |
| AT28 (K76) | a later card's move check | ST-C-06 |
| the successor's root rehearsal line (K77) | a successor card's kit notes | ST-C-07 |
| the regrow warning (K78) | a later card's kit notes, a refuge with no seat of the creator's | ST-C-08 |
| "Choosing a root passphrase", item 4 (K79) | `mr procedure`, `mr --help` | ST-C-09 |
| "Choosing a root passphrase", item 5 (K80) | `mr procedure`, `mr --help` | ST-C-10 |
| "When a day-0 check fails", (a) (K81) and (c) (K82) | `mr procedure`, `mr --help` | ST-C-11, ST-C-12 |
| "Restoring from the root plate", steps 2 and 3 (K83, K84) | `mr procedure`, `mr --help` | ST-C-13, ST-C-14 |
| "Re-minting a lost card", steps 1-2 (K85) | `mr procedure`, `mr --help` | ST-C-15 |
| "Recovery without mr", step 5 (K86) | `mr procedure`, `mr --help`, a root run's creator kit notes (the no-`mr` sheet) | ST-C-16 |
| "Rehearsing the root", step 1 (K87) | `mr procedure`, `mr --help` | ST-C-17 |
| "Rehearsing a seed's passphrase", opening (K88) | `mr procedure`, `mr --help` | ST-C-18 |
| "An heir spending", step 3 (K89) | `mr procedure`, `mr --help` | ST-C-19 |

Examined and **not changed** (each stays true or prints only where a run can tell): K13 (already
ST-C-01, E79); K16 (already ST-C-02, E79); K44, K46, K47, K63, K66, K67, K68 in a `--root -` run
(§14.6); the procedure lines `root_procedures.in` L146, L249, L291 ("The first sitting" and "When
create refuses a root": a `create --root -` sitting, where a child has no passphrase), L474-475
(quotes K46 as a `--root -` run prints it), L799 and L830 ("An heir spending": a plate carries no
passphrase, and the accepted cost is stated for a seed with none); the sentence of item 5 that an
heir who wants a passphrase brings an independent seed (true of `--root -`; STOP-9); the help text
`SEAT_KEY_PROCEDURE` (names "the passphrase the wallet uses"); the manual's `create` narrative
(toolkit 9069ad83 `45-mr.md` L3831, "with no passphrase", a `--root -` run).

Line breaks: a changed procedure sentence is re-wrapped greedily at 76 columns, its list item's
indent kept, from the first line the span touches to the end of its sentence; no other line moves.

Toolkit manual lockstep (owed to the build, §21 item 20; `45-mr.md` at toolkit 9069ad83, the same
words as the shipped text, so the new text of each row replaces the old at): ST-C-09 L622; ST-C-10
L628; ST-C-11 L889; ST-C-12 L903; ST-C-13 L1131; ST-C-14 L1160; ST-C-15 L1211-1212; ST-C-16 L1311;
ST-C-17 L1337; ST-C-18 L1358; ST-C-19 L1444; ST-C-08 L3599; ST-C-06 L7108; ST-C-05 L7121; ST-C-07
L7130.

---

## 15. Printed texts

Channel: **T** = the TUI screen (line mode: stderr); **E** = stderr in every mode; **O** = stdout.
`<…>` are fills; `mr-sitting: ` starts every refusal that ends a run (ST-V-04 … ST-V-06 are a check's results and
print as shown, E-SIT-27). Each id occurs once here.

| Id | Ch | Text |
|---|---|---|
| ST-NAME-01 | T | `Root <n> (<person>, <role>)` |
| ST-NAME-02 | T | `Seed <L> (<person>, <role>)` |
| ST-NAME-03 | T | `Brought seed (<person>, <role>)` or `Brought seed <n> (<person>, <role>)` as in §8.2 |
| ST-NAME-04 | T | `Seed <L> (<person>, <role>), grown from root <n>` |
| ST-NAME-05 | T | `Phone wallet seed (<person>), from seed <L>` |
| ST-START-01 | E | `a session that did not finish left its plates file: it is now wiped (overwritten, then deleted). That session cannot be resumed: run a sitting's plan again with new draws, or start a kit sitting (kit-seed) again` (a folder only, and only when the stale wipe removed the folder; E-SIT-45) |
| ST-LINK-01 | T | `warning: <path> was <what>, and mr-sitting never makes one there: another program or person made it, as an attacker does to make mr-sitting overwrite or delete other files; mr-sitting deleted it without following or opening it, so no other file was changed` (`<what>`: `a link to <target>`, `<target>` the link's contents; `a file` for any other entry but a folder at the RAM folder's path; E-SIT-45, E-SIT-46), then ST-UI-01 |
| ST-START-02 | E | `mr-sitting: another mr-sitting session is running on this computer: finish or stop it first` |
| ST-START-03 | E | `mr-sitting: the hand-back <path> already exists: mr-sitting never overwrites one; give a new path` |
| ST-START-04 | E | `mr-sitting: the hand-back's folder <dir> does not exist` |
| ST-START-05 | E | the history-off line, Q5 (K17), verbatim |
| ST-START-06 | T | `plan <plan-id> on <network>: this sitting makes or reads, in this order:` then one ST-NAME line per root, key and phone wallet seed in §8.1 order (a brought key as ST-NAME-03; for a `hot ?` plan, whose parent's letter is read later, the phone wallet seed as `Phone wallet seed (<person>), from brought seed (<person'>, <role'>)` with the `hot-parent` line's name and role and, if numbered, `from brought seed <n>` in place of `from brought seed`, E-SIT-6), then ST-UI-01 |
| ST-START-07 | E | `mr-sitting: <path> already exists: give a new --closing-out path` |
| ST-START-08 | E | `mr-sitting: this plan has a phone wallet: give --closing-in <path> and --closing-out <path> as well. Neither file exists yet: mr-gui writes the closing-in file after it makes the card, and this sitting writes the closing-out file. The command mr-gui shows for this plan gives both` (E-SIT-47) |
| ST-START-09 | E | `mr-sitting: --closing-in and --closing-out are for a plan with a phone wallet; this plan has none` |
| ST-START-11 | E | `mr-sitting: the session lock <path> cannot be taken: <os error>` (`<path>` `$XDG_RUNTIME_DIR/refugium-sitting.lock`; exit 2; E-SIT-15) |
| ST-START-10 | E | `mr-sitting: this program runs on Linux only (it is made for the mr-sitting-stick)` |
| ST-HARD-01 | E | `warning: could not <what> (<os error>): <risk>. For real funds, use the mr-sitting-stick on an offline computer.` (E-SIT-63: the run goes on only on a test network; `<risk>` by `<what>`: `turn core dumps off`: `if mr-sitting crashes, this computer can write its memory, seeds included, to a file on its disk`; `mark this process undumpable`: `other programs of this user can read the seeds in mr-sitting's memory`; `lock its memory in RAM`: `this computer can write the seeds in mr-sitting's memory to its disk (swap)`; E-SIT-47) |
| ST-HARD-02 | E | `warning: the plates file could not be wiped (<os error>): delete <path> now`; for the seed series' printable sheet `seed-backups.html` and a seed's backup page `seed-backup.html` (walk-qr3 W5), each with its `.tmp`, the file is named as `the seed sheet` (`warning: the seed sheet could not be wiped (<os error>): delete <path> now`; mr#272 S-2). A `print` that finds an earlier seed sheet wipes it first; when that wipe fails, the new sheet is written over it and ST-HARD-02 is not shown: the print's text is followed by `warning: the earlier seed sheet could not be zeroed (<os error>); it was replaced, and this computer's disk can still hold its seeds.` When the new sheet then cannot be written, the earlier sheet is still at its path, and `Could not write the private print sheet.` is followed by this ST-HARD-02 (mr#273 review r2 I1, M1) |
| ST-HARD-03 | T | `warning: the plates file could not be written (<os error>): this plate is on the screen only` (E-SIT-21's failed I3 write, E-SIT-54) |
| ST-HARD-05 | E | `mr-sitting could not lock its memory in RAM (<os error>): this computer can write the seeds in mr-sitting's memory to its disk (swap). Type continue to go on best-effort anyway, or quit to stop (for real funds, stop and run mr-sitting from the mr-sitting-stick on an offline computer):` (ordinary host, default mode, the initial lock or its locked reserve failed (E-OS-1.3), stdin a terminal, on a test network (on `main` ST-HARD-12 asks in its place and its phrase makes the run best-effort; architect 2026-12-07 A2-1): at §3.3 step 4 in TUI and line mode alike, on stderr before any TUI opens, E-OS-1.2; one line read: `continue` or `quit`, ASCII case folded, trimmed; anything else: ST-HARD-05 again; `continue`: best-effort, the run goes on as with the flag; `quit`: ST-HARD-09, exit 130; end of input: ST-HARD-09, exit 2, or 128+N when signal N ended the read) |
| ST-HARD-06 | T | `warning: mr-sitting's memory is no longer locked in RAM (<os error>): from now on this computer can write the seeds in mr-sitting's memory to its disk (swap). You chose best-effort, so mr-sitting goes on` (best-effort mode on a test network, once, when the valve unlocks; in place of W1b's mid-session ST-HARD-01; TUI a line of the current screen; on `main`: ST-HARD-01 then ST-HARD-13, E-SIT-63) |
| ST-HARD-07 | E | `mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (<os error>), and mr-sitting does not go on unlocked. It now wipes your secrets with its memory still locked; the lines below say what was wiped.<next>` (`sit` and `practice`, E-OS-1.3; `<next>` by whether the hand-back is written when the stop is taken, the condition that picks ST-END-03 or ST-END-04: off the stick, not yet written, ` To go on, run the plan again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.`; off the stick, written, empty, because ST-END-04 says what to do with the kept hand-back and the plan run again would make new seeds; on the stick, either way, ` Report this: the mr-sitting-stick's limit is too small for this plan.`; also the emergency stop's first line in default mode, `<os error>` ENOMEM's (E-OS-1.3)); then the post-cleanup report; exit 32 |
| ST-HARD-08 | E | `mr-sitting: stopped before any secret was read: the mr-sitting-stick could not lock mr-sitting's memory in RAM (<os error>). Restart the computer from the mr-sitting-stick and run it again; if this happens again, report it.` (strict mode, step 4; exit 32) |
| ST-HARD-09 | E | `mr-sitting: stopped before any secret was read: its memory could not be locked in RAM (<os error>). To go on without the lock, run it again with --best-effort-memory; for real funds, run mr-sitting from the mr-sitting-stick on an offline computer.` (ordinary host: the holder typed `quit` at ST-HARD-05, exit 130; the end of input there, exit 2, or 128+N when signal N ended the read; stdin not a terminal, exit 32; on every network, before ST-HARD-12) |
| ST-HARD-10 | E | `warning: --best-effort-memory has no effect on the mr-sitting-stick: mr-sitting's memory stays locked in RAM here` (strict mode with the flag; once, at step 4, where ST-HARD-01 goes, E-OS-1.2; the run goes on in strict mode) |
| ST-HARD-11 | E | `mr-sitting: stopped: this run needs more memory than can be locked in RAM (<os error>), and mr-sitting does not go on unlocked.<next>` (`verify`, `root`, `child` and `restore-sheet`, E-OS-1.3; `<next>`: off the stick ` To go on, run it again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.`; on the stick ` Report this: the mr-sitting-stick's limit is too small for this run.`; after the TUI is left; nothing follows; exit 32; also the emergency stop's first line in default mode, `<os error>` ENOMEM's (E-OS-1.3)) |
| ST-HARD-12 | T | `this is a mainnet sitting and this computer could not apply all the memory protections warned of above, so a seed typed here may reach its disk or another program. For real funds, use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: "ACCEPT MEMORY RISK". Anything else stops before any secret is read:` (E-SIT-63; Brian 2026-12-03; §3.3 step 4; asked once, on `main` only, after a failed ST-HARD-01 step; for a failed memory lock in default mode it is the memory-lock question in place of ST-HARD-05, and its phrase makes the run best-effort; ST-HARD-09 comes first when stdin is not a terminal and --best-effort-memory is absent; in strict mode a failed lock is ST-HARD-08) |
| ST-HARD-13 | T | `this is a mainnet sitting and this computer can no longer keep mr-sitting's memory locked in RAM (warned of above), so the seeds in it may now reach its disk (swap). For real funds, stop and use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: "ACCEPT MEMORY RISK". Anything else stops the sitting here:` (E-SIT-63, E-SIT-69; §3.3 step 4; asked once, on `main` only, before the next secret read after the allocator valve fired) |
| ST-HARD-14 | E | `mr-sitting: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given` (E-SIT-63; a refusal or the end of input at ST-HARD-12; exit 130, or 2 at the end of input) |
| ST-HARD-15 | E | `mr: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given` (E-SIT-69; a refusal or the end of input at ST-HARD-13 in `root` or `child`; exit 130, or 2 at the end of input; `mr`'s error line: `root`'s last stderr line, `child`'s first trailer line) |
| ST-HARD-16 | T | `This sheet picture cannot be read here: decoding it needs more memory than mr-sitting can keep locked in RAM (<os error>), and mr-sitting does not go on unlocked. Enter each seed another way instead.` (default and strict modes: a `photo` or `camera` read of the seed series whose probe (§3.3 step 4) is refused; the failed import's feedback, then the same prompt; the session goes on; `<os error>` as ST-HARD-01's; the creator read-back and the scan batch have ST-HARD-17; architect 2026-12-07 A2-2, Brian 2026-12-08) |
| ST-HARD-17 | T | `This sheet picture cannot be read here: decoding it needs more memory than mr-sitting can keep locked in RAM (<os error>), and mr-sitting does not go on unlocked. Use the scanner or type the records instead.` (default and strict modes: a `photo` or `camera` read of the creator read-back (the creator recovery sheet's, and a holder kit's) or Ctrl-O in the scan batch (`restore-sheet --scan`, the creator scan) whose probe (§3.3 step 4) is refused; that read is refused alone, nothing is unlocked or decoded, the same prompt again; `<os error>` as ST-HARD-01's; E-SIT-71; Brian 2026-12-08) |
| ST-HARD-18 | T | `The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM (<os error>). Every backup is already read back.` (After a D28 skip that sentence is "Every backup is already read back, except the printed public items whose read-back you skipped.") (SI-PHOTO on the approval -2 route without --best-effort-memory when the photo check's probe is refused before the question; no question, no page; the TUI waits for Enter) |
| ST-NET-01 | T | `warning: this computer has a network (<names>): it is not offline. On <network> this is a test run, so mr-sitting goes on; for real funds use the mr-sitting-stick, or an offline computer with its network hardware removed` |
| ST-NET-02 | T | `this computer has a network (<names>): making mainnet keys here is refused. To go on anyway, type this sentence:` |
| ST-NET-03 | T | `I understand creating private key material on a networked computer is unwise and has an unnecessarily high probability of causing loss of funds` |
| ST-NET-04 | T | `type the sentence above exactly to go on, or anything else to stop:` |
| ST-NET-05 | T | `are you sure? The better way: run mr-sitting on the mr-sitting-stick, or on an offline computer with its network hardware removed. Type yes to go on here anyway, or anything else to stop:` |
| ST-NET-06 | E | `mr-sitting: stopped: no mainnet key is made on a networked computer` |
| ST-LOG-01 | T | `warning: mr-sitting is running inside <tmux, screen, zellij, script or asciinema>, which can record everything shown here, seeds included: end it and start mr-sitting in a terminal of its own; mr-sitting goes on` |
| ST-RAM-01 | T | `warning: no RAM-only folder was found (XDG_RUNTIME_DIR <is not set, or is not on tmpfs or ramfs, or holds refugium-sitting, a folder of another user>): no plates file is written; engrave or write each plate from the screen` (E-SIT-45) |
| ST-FILE-01 | E | `mr-sitting: <file> <path> line <n>: not this file's text: <what>` (`<what>`: `not UTF-8`, `a byte-order mark`, `a tab`, `a carriage return`, `a space at the end of the line`, `no line end at the end of the file`, `two empty lines in a row`, `an empty line at the end`; `<file>`: `plan`, `hand-back`, `closing file`) |
| ST-FILE-02 | E | `mr-sitting: <file> <path> line 1: it must start with <magic> 1` |
| ST-FILE-03 | E | `mr-sitting: <file> <path> line 1: version <v> is newer than this release reads (1): use a newer release of mr and mr-sitting` (the reason is shared with `create`'s ST-RR-02, so it names no one program) |
| ST-FILE-04 | E | `mr-sitting: <file> <path> line <n>: unknown line` |
| ST-FILE-05 | E | `mr-sitting: <file> <path> line <n>: <key> is given twice in this block` |
| ST-FILE-06 | E | `mr-sitting: <file> <path> line <n>: this block has no <key> line` |
| ST-FILE-07 | E | `mr-sitting: <file> <path> line <n>: unknown block` |
| ST-FILE-08 | E | `mr-sitting: <file> <path> line <n>: blocks are out of order: the header, then roots, then keys, then the phone wallet` |
| ST-FILE-09 | E | `mr-sitting: <file> <path> line <n>: <key>: <rule>` (the value is not repeated, E-SIT-95; `<rule>` the value's rule of §4.2 or §5 in words, e.g. `plan-id is 8 lowercase hex digits`, `hot-floor is none or 0 to 14`) |
| ST-FILE-11 | E | `mr-sitting: <file> <path>: cannot read the file: <os error>` (`<file>`: `plan`, `hand-back`; exit 2; E-SIT-15) |
| ST-FILE-10 | E | `mr-sitting: <file> <path> line <n>: <key> must come before <key'> in this block` (§4.1: a line the grammar puts before a line already given in its block) |
| ST-PLAN-10 | E | `mr-sitting: plan <path> line <n>: path <path> has coin <c>h, but network <network> uses <c'>h` |
| ST-PLAN-11 | E | `mr-sitting: plan <path> line <n>: root <r> lists letter <L>, but no key grows from root <r> at <L>` |
| ST-PLAN-12 | E | `mr-sitting: plan <path> line <n>: key <L> grows from root <r>, whose letters do not list <L>` |
| ST-PLAN-13 | E | `mr-sitting: plan <path> line <n>: root <r> (letters none) grows no key` |
| ST-PLAN-14 | E | `mr-sitting: plan <path> line <n>: key <L> grows from root <r>, which this plan does not have` |
| ST-PLAN-15 | E | `mr-sitting: plan <path> line <n>: letter <L> is given to two keys` |
| ST-PLAN-16 | E | `mr-sitting: plan <path> line <n>: seat @<j> is given twice` |
| ST-PLAN-17 | E | `mr-sitting: plan <path> line <n>: make existing needs key ?, and key ? needs make existing` |
| ST-PLAN-18 | E | `mr-sitting: plan <path> line <n>: make grown seed is not built yet (W-14 stage 5a)` |
| ST-PLAN-19 | E | `mr-sitting: plan <path> line <n>: <person> has two keys for role <role>: one key per person and role` |
| ST-PLAN-20 | E | `mr-sitting: plan <path> line <n>: the phone wallet's parent is <person>'s seed, not <hot-holder>'s: a phone wallet grows only from its holder's own seed` |
| ST-PLAN-21 | E | `mr-sitting: plan <path> line <n>: the phone wallet's parent, seed <L>, is not a key of this plan` |
| ST-PLAN-22 | E | `mr-sitting: plan <path> line <n>: hot-parent <person> <role> names no brought key of this plan` |
| ST-PLAN-23 | E | `mr-sitting: plan <path> line <n>: the hot-path lines are m/86h, m/84h, m/49h, m/44h (each /<c>h/0h), in that order, then the hot seat's path if hot-seat is given` |
| ST-PLAN-24 | E | `mr-sitting: plan <path> line <n>: the last hot-path must be hot-seat's path <path>` |
| ST-PLAN-26 | E | `mr-sitting: plan <path> line <n>: root numbers run 1, 2, 3 and so on, in order` |
| ST-PLAN-27 | E | `mr-sitting: plan <path> line <n>: key A cannot grow from a root: a root's children are B to P` |
| ST-PLAN-28 | E | `mr-sitting: plan <path> line <n>: hot-parent <person> heir: the phone wallet's parent cannot be an heir, because mr create refuses such a card; give the parent the role cosigner or executor, on this line and on its key ? block's role line` |
| ST-PLAN-29 | E | `mr-sitting: plan <path> line <n>: hot <L>: key <L> has the role heir, and the phone wallet's parent cannot be an heir, because mr create refuses such a card; give key <L> the role cosigner or executor` |
| ST-PLAN-30 | E | `mr-sitting: plan <path> line <n>: hot-parent <person> <role> fits more than one brought key of this plan, so the phone wallet's parent is not certain` |
| ST-PLAN-W1 | E | `warning: plan <path> line <n>: key A: letter A is a root's by convention; this seed's plate is titled SEED A, a root's KEEP; DO NOT LOAD` |
| ST-HB-02 | E | `mr-sitting: the hand-back <path> is not this plan's: its <plan-id, plan-sha256 or network> differs` |
| ST-BR-01 | T | `type this seed's 12 or 24 words, or its ms1 string, on one line or several, then an empty line:` |
| ST-BR-02 | T | `word <n> is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again` |
| ST-BR-03 | T | `a seed has 12 or 24 words; this has <n>: type the seed again` |
| ST-BR-04 | T | `the words' checksum fails: a word is mistyped or out of order: type the seed again` |
| ST-BR-05 | T | `this ms1 string does not read as a 12- or 24-word seed: type it again`. For a K-of-N share use the seed reader’s share instructions, distinguishing the secret index from a distributed share. |
| ST-BR-06 | T | `its letter is <L> (read from its words): it is seed <L> from now on` |
| ST-BR-07 | E | `mr-sitting: letter <L> is already <ST-NAME-02 or ST-NAME-03 of the other key>'s: two seeds of one card cannot share a letter. The session ends here, before any draw: re-plan in mr-gui (this brought seed's letter is <L>) and start a new session` |
| ST-BR-13 | E | `mr-sitting: these are the words already typed for <first ST-NAME-03>: <current ST-NAME-03> must be a different seed. The session ends here. Keep both seeds as they are, start a new sitting, and type each seed's own words at its prompt` |
| SI-FP | T | `Seed <L> with the passphrase just typed has fingerprint <fp>. If <person>'s existing wallet or signer shows a fingerprint for this seed and passphrase, it must be this one. <place>Is this the right seed? (y = yes, n = type the seed and its passphrase again)` Where §8.2 numbers the seed, `<place>` is `It is used as <ST-NAME-03>: mr-sitting cannot tell if it was exchanged with another seed of this person. ` Otherwise it is empty. |
| ST-BR-08 | T | `this seed has 12 words. ` + Q4 + ` Was word 1 of this seed random? (y/n)` |
| ST-BR-09 | E | `mr-sitting: <person>'s 12-word seed is not used. The session ends here, before any draw: bring a 24-word seed, or re-plan in mr-gui, and start a new session` |
| ST-BR-10 | T | `warning: seed A: letter A is also a root's letter; this seed's plate is titled SEED A, a root's KEEP; DO NOT LOAD` |
| ST-BR-11 | T | `word <n> is the start of more than one word of the BIP-39 English list: give at least its first 4 letters: type the seed again` (E-SIT-51) |
| ST-BR-12 | T | (a) `the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P), and any letter is fine but <letters>, which this card's other seeds have: one of those ends the session, before any draw`; (b), when no letter is taken: `the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P)` (`<letters>`: every plan `key <L>` letter and every letter read before this seed, in A-P order, joined by `, ` and the last by ` or `; E-SIT-49) |
| ST-M-01 | T | `how are this seed's random bits drawn? 1 dice, hand-checkable (selected): more rolls, and each word can be checked by hand from its rolls; 2 dice, hashed: fewer rolls, mixed by SHA-256, so no word can be checked by hand; 3 coin flips; 4 Entropia pills. Press Enter for 1, or type 2, 3 or 4:` (E-SIT-57) |
| ST-M-02 | T | `type 1, 2, 3 or 4, or press Enter for 1` |
| ST-D-01 | T | `dice, hand-checkable: roll one die at a time and type each roll (1 to 6) as it lands, until it says stop. 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; <N> bits are needed, about <142 or 151> rolls. A die that favours a number passes that bias straight into the bits.` (line mode adds ` Then an empty line:`) |
| ST-D-02 | T | `bits: <b> of <N>; last rolls: <the up to 10 most recent rolls, oldest first, space-separated>` (no roll yet: `bits: 0 of <N>; last rolls:`, E-SIT-40) |
| ST-D-03 | T | `only the digits 1 to 6 count: that key was not counted` |
| ST-D-04 | T | `stop: <N> bits reached. Press Enter to go on, or Backspace to take back the last roll` |
| ST-D-05 | T | `no more rolls count: <N> bits are reached` |
| ST-D-06 | T | `<b> of <N> bits so far: keep rolling` |
| ST-D-07 | T | `dice: <n> rolls make <b> of the <N> bits needed: type them again with more rolls` |
| ST-D-08 | T | `dice: roll <k> reached the <N> bits needed, but <n> rolls were given: rolls after roll <k> do not count; type them again` |
| ST-D-09 | T | `dice, hashed: type your dice rolls (1 to 6; at least 98, 99 recommended), on as many lines as you like, then an empty line to end:` |
| ST-D-10 | T | `dice: at least 98 rolls, you gave <n>` |
| ST-D-11 | T | `coin flips: type your 252 coin flips (H or T), on as many lines as you like, then an empty line to end:` |
| ST-D-12 | T | `coins: give exactly 252 flips (H/T), you gave <n>` |
| ST-D-13a | T | `Entropia pills: first, 7 coin flips (H or T), then an empty line:` |
| ST-D-13b | T | `then the 22 words that landed face up, one draw at a time, on as many lines as you like, then an empty line:` |
| ST-D-13c | T | `last, 3 coin flips (H or T), then an empty line:` |
| ST-D-14 | T | `coins: give exactly <7 or 3> flips (H/T), you gave <n>` |
| ST-D-16 | T | `<coins or dice>: character <n> is not <H or T, or a digit 1 to 6>: type them again` (`<n>`: the 1-based place among the non-whitespace characters typed, E-SIT-13) |
| ST-D-17 | T | `these draws are a published test vector's: the seed's words are guessable from the spec; draw again` |
| ST-D-18 | T, E | `use new rolls, flips or pills for every root, seed and password: never any that you used before` (the library's `NEW_DRAWS`; before each prompt for a root's or a seed's draws or the plates password's, and in `mr-sitting root`, on stderr; on the live dice screen `Make new rolls: never use rolls you used before, for any seed.` stands in its place; E-SIT-88) |
| ST-D-19 | T | `<n> of these <flips, rolls or pills> in a row were already used for <owner>: whoever finds one of the two could work out the other. Make new <flips, rolls or pills>` (`<owner>`: `root <n>`, `seed <L>` or `the plates password`; E-SIT-88) |
| ST-D-20 | T | `these are draws that a practice fills in: they are published, so anyone can make what is made from them. Make new draws, for this sitting only` (not in a practice; E-SIT-93) |
| ST-PP-01 | T | `passphrase. Only <person> types it; <person> will need it to sign and to check this seed's plate. Empty means none. It is not shown:` |
| ST-PP-02 | T | `passphrase. Only <person> types it: exactly the passphrase this seed already uses, or nothing if it has none. A new passphrase here makes another wallet, not this seed's. It is not shown:` (E-SIT-49) |
| ST-PP-03 | T | `the same passphrase again:` |
| ST-PP-04 | T | `the two passphrases differ: type it again, twice` |
| ST-PP-05 | T | `warning: a passphrase on a grown seed at least partly defeats growing: seed <L> can then no longer be regrown from root <n>'s plate and passphrase alone. <person> must keep it, and no plate or kit note says whether it exists` |
| ST-PP-06 | T | K18's text with `seed <n>` read as `seed <L>` (T22's seed form) |
| ST-PP-07 | T | `no passphrase: <who> has none` (`<who>`: `root <n>` or `seed <L>`; E-SIT-52) |
| ST-PP-08 | T | `passphrase set for <who>` (`<who>` as ST-PP-07's; E-SIT-52) |
| ST-PP-09 | T | `Root <n> fingerprint: <fp>. You can record this fingerprint to compare when you restore the root. A mismatch means you restored a different root.` With a nonempty password also show `Someone with the seed words and this fingerprint can check password guesses. You may store the fingerprint separately.` |
| ST-PP-10 | T | ``the passphrase begins or ends with spaces, tabs or a byte-order mark, so it was not used. If they are only a slip, type it again without them. If they are part of the passphrase, this sitting cannot take it: stop the sitting (Ctrl-C) and run the same command again with --passphrase-exact added after `mr-sitting sit`. Stopping loses the rolls and wipes the seeds made so far. The flag takes every passphrase in the new sitting exactly as typed.`` In practice, after "it was not used." say only "For practice, choose a passphrase without them." For one that holds nothing else, `begins or ends with` is `held only`, and `If they are only a slip, type it again without them.` is `Type your passphrase here.`, or, where the question allows an empty answer, `Type your passphrase here, or press Enter alone for none.` |
| ST-PP-11 | T | `the passphrase <fault>, so it was not used. Type <the limit>. A seed that already has another passphrase cannot be used in this sitting.` (a passphrase outside 1 to 100 printable ASCII characters; `<fault>` and `<the limit>` are `mr-codec`'s; before ST-PP-10, and no flag lifts it; E-SIT-96) |
| ST-GR-01 | T | `seed <L> is grown from root <n>: made now, with no passphrase (only the root holder's own grown seeds are asked one). Its words and its plate, SEED <L>, come later in this sitting` (E-SIT-53) |
| ST-HOT-02 | T | the error's text (K9), then ` Try <12 or 24> words? (y/n)` (one line; K9's `Display`, no `mr: `; `<12 or 24>` the other length; E-SIT-35) |
| ST-HOT-03 | T | `no phone wallet in this sitting: the cold keys finish`; on route 2, `no phone wallet in this sitting: wallet finalization cannot finish` |
| ST-HOT-04 | T | (a) `phone wallet seed: made from seed <L> by BIP-85: its child <i> at <12 or 24> words, the first child<after> whose letter, <C>, no other seed of this card has (a card holds one seed per letter). Its words are shown with the plates, for <person>'s phone wallet` (`<after>`: ` after child <f>` with a `hot-floor` `<f>`, else empty); (b) `phone wallet seed: these words are seed <L>'s BIP-85 child <i> at <12 or 24> words, letter <C>` (E-SIT-56) |
| ST-HOT-05 | T | `these words go into mr-gui's hot wallet (to spend from that computer) or into <person>'s phone wallet app (mr-gui then only watches): mr-gui asks which, after the card is made` |
| ST-HOT-06 | T | `type <person>'s phone wallet seed: the 12 or 24 words of a BIP-85 child of seed <L> (index 0 to 15), on one line or several, then an empty line; an empty line alone makes no phone wallet. The card records it with no passphrase of its own:` |
| ST-HOT-07 | T | `these words are not a BIP-85 child of seed <L> at index 0 to 15, with seed <L>'s passphrase as typed in this sitting: type them again, or an empty line for no phone wallet` |
| ST-HOT-08 | T | `this is child <i> of seed <L> at <12 or 24> words, letter <C>, which seed <L> or another seed of this card has: it cannot be this card's phone wallet. Type another child, or an empty line for no phone wallet` |
| ST-HOT-09 | T | `has seed <L> made a phone wallet for another card before? (y/n) n: this card records, as <person>'s word, that it never has; y: no phone wallet in this sitting` |
| ST-PL-01 | T | `make plate "<TITLE>" now: write these words and the ms1 string on paper, or engrave them on steel, under the title "<TITLE>". An engraving machine can read this plate from the plates file, <path> (in this computer's RAM; wiped when the session ends); using it is optional. Press Enter when the plate is done` (`<path>`: I3's path; E-SIT-54) |
| ST-PL-01b | T | `make plate "<TITLE>" now: write these words and the ms1 string on paper, or engrave them on steel, from this screen, under the title "<TITLE>" (no plates file: <why>). Press Enter when the plate is done` (`<why>`: `this computer has no RAM-only folder for one`, or after ST-HARD-03 `it could not be written, as the warning above says`; E-SIT-54) |
| ST-PL-02 | T | `is <PLATE> written or engraved correctly? y = yes, check it now; n = no, show it again` (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-03 | T | `check <PLATE>: type it from the steel or the paper, not from memory: either its <24 or 12> words or its ms1 string (one of the two, not both), then an empty line. <next>` (`<next>`: `Then mr-sitting asks the passphrase of <who>, then of <who>…` naming in §11.2 step 3's order each key asked (`root <n>`, `seed <L>`), or `No passphrase is asked for this plate`; E-SIT-54) (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-04 | T | `<PLATE> is checked: it matches` (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-05 | T | `this is <OTHER>, already checked; type <PLATE>, just engraved` (`<OTHER>` in `<PLATE>`'s form) (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-06 | T | `this is <OTHER>, not engraved yet; type <PLATE>, just engraved` (`<OTHER>` in `<PLATE>`'s form) (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-07 | T | `this is not the seed of <PLATE>: <where>. Type it again from the steel or the paper; if it fails again, engrave it again` (`<where>`: `word <n> is not this seed's word <n> (the first that differs): it is mistyped or mis-engraved` for typed words; E-SIT-55). For an ms1 string or a CompactSeedQR (read whole, so a valid seed of another plate), the whole text is `this is not the seed of <PLATE>: the ms1 or CompactSeedQR read is a whole, valid seed, but another one. Check that this backup is <PLATE> and not another seed's paper or steel, then type or scan it again; if <PLATE> gives this again, engrave it again` (walk 12-05 F1) (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-08 | T | `the words of <PLATE> match, but with the passphrase typed for <ST-NAME of the key> the keys differ: type that passphrase again` (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-09 | T | `type it again (a), engrave it again (e), or skip this check (s)?` |
| ST-PL-10 | T | `skipping leaves <PLATE> unchecked: the hand-back marks <the keys it covers> verified no, and mr-gui warns until it is checked. To skip, type exactly: plate <TITLE> is not checked` (`<the keys it covers>`, E-SIT-19: a key's plate, its ST-NAME-02;
the phone wallet seed's, ST-NAME-05; a root's, `<ST-NAME-01> and every seed grown from it (<L>, <L'> …)`, the letters of
its grown keys in plan order joined by `, `; `<PLATE>` as ST-PL-02's, E-SIT-54; the sentence typed keeps `plate <TITLE>`) |
| ST-PL-11 | T | `the sentence does not match: the check is not skipped` |
| ST-PL-12 | T | `this seed was brought with its own backup. Engrave a new plate for it? (y/n)` (on the key's plate row; or at the seed series' opening after W1T ST-SS-04, W1T §T19.11) |
| ST-PL-13 | T | `no plate of its own: root <n>'s plate (KEEP; DO NOT LOAD) stands in for it. Its words are shown to load on <person>'s signer; later, regrow them from root <n>'s plate with mr-sitting child` |
| ST-PL-14 | T | `check this seed's own backup: type it as you keep it, its words or its ms1 string, then an empty line:` |
| ST-PL-15 | T | `<ST-NAME>: its passphrase, as <person> types it to sign (empty for none; not shown):` |
| ST-PL-16 | T | `<ST-NAME-04>: its own passphrase, if it was given one (empty for none; not shown):` |
| ST-PL-18 | T | (root) `the 24 words above are root <n>'s seed; the ms1 string under them is the same seed, written another way (codex32): either one alone restores root <n>. Root <n> is never loaded on a signer: its plate is kept to make again the seeds grown from it (<letters>), with mr-sitting child`; (key) `the <12 or 24> words above are seed <L>'s seed, for <person>'s signer; the ms1 string under them is the same seed, written another way (codex32): either one alone restores seed <L>`; (phone wallet) `the <12 or 24> words above are the phone wallet seed; the ms1 string under them is the same seed, written another way (codex32): either one alone restores it` (`<letters>`: the root's grown keys' letters in plan order, joined by `, ` and the last by ` and `; E-SIT-54) |
| ST-PL-19 | T | (root) `these are secrets: anyone who reads the words or the ms1 string can make root <n> and the seeds grown from it again (with root <n>'s passphrase, if it has one) and sign with them. Show them to no one, and photograph neither`; (key) `these are secrets: anyone who reads the words or the ms1 string can sign as seed <L> (with its passphrase, if it has one). Show them to no one, and photograph neither`; (phone wallet) `these are secrets: anyone who reads the words or the ms1 string can spend from the phone wallet. Show them to no one, and photograph neither` (E-SIT-54) |
| ST-PL-19b | none | not printed: the one exception to ST-PL-19's "photograph neither" (E-SIT-66). In the TUI's seed series (`SPEC_w1t_mr_sitting_tui.md` §T19.10), `camera` captures the private print sheet into memory and `photo` reads a photo of it from a file, on every network. A photo file is a copy of every seed on the sheet: before the series asks its path, the screen says so and where its copies are; after every import whose path was given, it tells the holder to delete every copy (W1T §T19.10's texts). `camera` leaves no file and shows neither text. Every other screen, file and output keeps ST-PL-19 as written. |
| ST-PL-20 | T | `<PLATE> was not read: <reason>` (`<reason>`: `word <n> is not a word of the BIP-39 English list`; `word <n> is the start of more than one BIP-39 English word: give at least its first 4 letters`; `it has <n> words; this plate has <12 or 24>`; `the words' checksum fails: a word is mistyped, or two are swapped`; `the ms1 string does not read as a seed: a character is mistyped`; then ST-PL-09; E-SIT-55) (`<PLATE>`: `root <n>'s plate "KEEP; DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"` or `the phone wallet seed's plate "HOT SEED <C>"`; E-SIT-54) |
| ST-PL-17 | T | per word: `word <w>: <11 bits> from rolls <first>-<last>` (a word's bits from one roll's second half: `from rolls <k> (2nd bit)-<last>`; the letter, mask and checksum bits and the toggle: §9.2, E-SIT-41) |
| ST-HB-W1 | T | `hand-back written: <path>` |
| ST-HB-W2 | T | `the hand-back could not be written to <path> (<os error>): fix the drive and press Enter to try again` (`<os error>` `<path>.tmp is a folder` for a folder there, E-SIT-46) |
| ST-CI-01 | T | `the closing file <path> cannot be used: <ST-FILE reason>` (an I8 that cannot be read: `cannot read the file: <os error>`, ST-FILE-11's reason; E-SIT-15; any other: the ST-FILE text after its `<path> `, `line <n>: ` included, E-SIT-37) |
| ST-CI-02 | T | `the closing file <path> is not this plan's: its <plan-id, plan-sha256 or network> differs` |
| ST-CI-03 | T | `the closing file gives --passphrase: mr-sitting gives seed <L>'s passphrase itself; mr-gui leaves it out` |
| ST-CI-04 | T | `the closing file has no --seeds -` |
| ST-CI-05 | T | `the closing file's command does not read: <clap's first line>` |
| ST-CL-01 | T | `phone wallet check, before any deposit. mr-gui, in its own window on this computer, now makes the card from the hand-back. The check then proves that the card's phone wallet is seed <L>'s BIP-85 child, so <from> restores it. It needs both programs: the card is only in mr-gui, and seed <L> only in this sitting's memory. Make the card in mr-gui; when mr-gui says the closing file is written, type the word ready here. Or type the word later to end the sitting now: you then run this check yourself before any deposit, typing seed <L>'s words from <from>:` (`<from>`: `its plate SEED <L>`; `root <n>'s plate, through mr-sitting child`; `its own backup`, as ST-CL-02's `<source>` (a), (b), (c); E-SIT-58) |
| ST-CL-02 | T | `the phone wallet check is not run. Run it yourself before the first deposit to this card, on an offline computer that has mr: mr-gui shows its command with the card, in its list of checks to run before any deposit (the mr verify line that holds --hot-record). Where that command says SEEDS_YOU_HOLD, type seed <L>'s words and the words of every other seed of <person>'s that has no passphrase of its own; <source>` (`<source>`: (a) `seed <L>'s words are on plate SEED <L>`; (b) `seed <L> has no plate of its own: regrow its words from root <n>'s plate with mr-sitting child --network <net> --letters <L> first`; (c) `seed <L>'s words are on its own backup`; E-SIT-58) |
| ST-CL-03 | T | `closing check passed: the phone wallet seed is seed <L>'s child` |
| ST-CL-04 | T | `closing check failed: make no deposit to this card; the lines above say why` |
| ST-CL-06 | T | `closing result written: <path>` |
| ST-CL-07 | T | `the closing result could not be written to <path> (<os error>): fix the drive and press Enter to try again` (E-SIT-26; `<os error>` as ST-HB-W2's, E-SIT-46) |
| ST-END-01 | T | `the sitting is done: every plate is checked or its check skipped, and the hand-back is written to <path>. Press Enter to end: mr-sitting then wipes the plates file and the seeds in its memory, and clears this screen` (line mode, which clears no screen: the text ends at `memory`; E-SIT-58) |
| ST-END-02 | E | `session over: the plates file and the seeds in mr-sitting's memory are wiped. Next, in order: (1) in mr-gui, make the card from the hand-back <path>; (2) before any deposit, run every check mr-gui lists with the card; (3) keep every plate that passed its check; destroy paper copies of words or ms1 strings only when those checks pass, as that list says` (E-SIT-58) |
| ST-END-03 | E | `mr-sitting: the session stopped before the hand-back was written: the plates file and the seeds in mr-sitting's memory are wiped, and nothing is kept. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)` (I2 not yet written, ST-HB-W2's wait included; E-SIT-20, E-SIT-58) |
| ST-END-04 | E | `mr-sitting: the session stopped after the hand-back was written: the hand-back <path> is kept (take it to mr-gui to make the card), and the plates file and the seeds in mr-sitting's memory are wiped; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says` (once ST-HB-W1 is printed; the clause from `; the phone wallet` only when I2 has a `hot` block and no I9 is written, else the text ends at `wiped`; E-SIT-20, E-SIT-58) |
| ST-END-16 | E | `mr-sitting: the session stopped before the hand-back was written: <plates>nothing is kept, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)<replaced>` (§3.5's fallback, replacing ST-END-03: a thread still holds secrets when the grace of 5 seconds ends and no end text was printed, no I2 written; `<replaced>` as ST-END-03's; `<plates>`: `the plates file is wiped and ` when the session registered a plates file and no wipe failed (the stop code is not 32), else empty (E-SIT-70); also the emergency stop of E-OS-1.3, with no grace and exit 32; E-SIT-62) |
| ST-END-17 | E | `mr-sitting: the session stopped after the hand-back was written: the hand-back <path> is kept (take it to mr-gui to make the card)<plates>, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says` (§3.5's fallback, replacing ST-END-04; the clause from `; the phone wallet` only when the check was not run; when it failed the text ends `anything else; the wallet check failed: mr-gui will not take deposits to this wallet` (ST-END-04's failed clause); when it passed the text ends at `anything else`; `<plates>`: ` and the plates file is wiped` on ST-END-16's condition, else empty (E-SIT-70); also the emergency stop of E-OS-1.3, with no grace and exit 32; E-SIT-62) |
| ST-END-18 | E | `mr-sitting: a check was still running after the stop, so mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else` (§3.5's fallback after ST-END-03 or ST-END-04 was already printed: it replaces a second end text, so no end text prints twice; also the emergency stop of E-OS-1.3, with no grace and exit 32; E-SIT-62) |
| ST-END-20 | E | `mr-sitting: a photo was still being read, so mr-sitting ended before it could wipe that photo from its memory: turn this computer off before you use it for anything else` (a photo's read goes on 5 seconds after the end of a run that has no stop text: a sitting or practice that came to its end, or `restore-sheet`, whose emergency stop says it at once; E-SIT-94) |
| ST-UI-01 | T | `press Enter to go on` |
| ST-UI-02 | T | `answer y or n` |
| ST-UI-03 | T | `Ctrl-C stops the session and wipes its plates file` (TUI only) |
| ST-V-01 | T | `type the plate as recorded, from the steel or the paper: its 12 or 24 words or its ms1 string, then an empty line:` |
| ST-V-02 | O | `plate <TITLE> is <block>: matches; check the title on your backup: <TITLE>` where `<TITLE>` is `<steel> (paper: <full>)` per E-SIT-83. For phone seeds use `plate <TITLE> is <block>: matches; its title must read "<TITLE>"` (`<block>`: `root <n> (<person>, <role>)`, `key <L> (<person>, <role>)`, `the phone wallet seed (<person>)`) |
| ST-V-03 | O | `verify code <XXXX-XXXX>` |
| ST-V-04 | E | key form: `this plate has letter <L>; key <L> (<person>, <role>) does not match it: a wrong passphrase, or another set's seed <L>. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) <regrow>. A forgotten passphrase cannot be rebuilt: the seat is lost and needs a new card`; `<regrow>` for a grown key: `if it still fails, keep this plate: it reads as a whole seed, which can be another card's. The creator regrows seed <L> from root <n>'s plate with mr-sitting child (with seed <L>'s own passphrase, if it has one), and engraves and checks a fresh plate for it` (E-SIT-89); for a drawn or brought key: `if it still fails, this plate does not restore seed <L>, and no other plate rebuilds it; keep this plate: it reads as a whole seed, which can be another card's`. Root form: `this plate has letter A and names letters <list or no letter>; root <n> does not match it: a wrong passphrase (the root's, or a grown seed's own), or another set's root. Next: (1) type the plate again from the steel; (2) check the passphrases; (3) if it still fails, this plate does not restore root <n>'s seeds; keep this plate: it reads as a whole seed, which can be another card's`. Phone form: `this plate has letter <L>; the phone wallet seed does not match it: a wrong passphrase, or another set's seed. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, keep this plate: it reads as a whole seed, which can be another card's` |
| ST-V-05 | E | `you named <block>; this plate has letter <L>` |
| ST-V-06 | E | `this plate's letter, <L>, is on no plate of this plan` |
| ST-V-07 | E | `mr-sitting: this plate could be <each candidate block, joined by ", " and a final " or ">: run again with one of <the selector of each candidate: --root <n> | --key A | --hot, joined by ", ">; the one that exits 0 is this plate's` |
| ST-V-08 | E | `mr-sitting: this plan has no <block>` |
| ST-V-09 | E | `mr-sitting: stopped: the plate was not checked` (end of input in `verify`; exit 1; E-SIT-28) |
| ST-V-10 | E | `mr-sitting: incomplete or inconsistent hand-back: <reason>` (`<reason>` is one of: `the number of roots or keys differs`; `key <L> occurs more than once`; `a planned key has no seat`; `no key covers planned seat @<N>`; `key <L> differs from its planned owner, seats or paths`; `root <N> differs from its planned children or their keys`; `the hand-back contains an unplanned phone wallet`; exit 1; §12.1; E-SIT-64) |
| ST-V-11 | E | `mr-sitting: the phone wallet seed's plate matches, but the hand-back's phone wallet block does not: <reason>. No verify code: a card made from this hand-back would not regrow this seed from its parent. Next: verify with the hand-back the sitting wrote, unchanged` (`<reason>` is one of: `it records <n> words, and this plate has <m>` (`<n>` I2's `hot` length, `<m>` the plate's, 12 or 24); `it records parent seed <L>, and the plan's parent is seed <P>` (`hot <P>`); `it records parent seed <L>, and the plan's parent is the brought key of <person> (<role>)` (`hot ?`; `<person>`, `<role>` the `hot-parent` line's); `<L>` I2's `hot` letter; exit 1; §12.3; E-SIT-68) |
| ST-V-12 | T | `warning: this hand-back is of a practice: its seeds are published, so anyone can have them. A plate that matches here is no backup of a real wallet` (§12.1; E-SIT-96) |
| ST-R-01 | E | `type your dice rolls (1 to 6) as they land, on as many lines as you like, then an empty line to end: 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; 237 bits are needed, about 142 rolls` |
| ST-C-01 | E | `load these words with the passphrase this seed was given when it was made, or with none if it was given none, and export their keys with the same` (replaces K13 in `mr child` and `mr-sitting child`, E79; built in phase 0, §14.9) |
| ST-C-02 | E | `if root <n> has a passphrase, it is your secret alone; no heir needs it (an heir needs only the passphrase their own seed was given, if any); with the root plate it spends every shape at once; keep it apart from every plate and every kit` (replaces K16, E79) |
| ST-RR-01 | E | (ST-RR refusals say `file` for a path and `-` for stdin.)  ``` `--root-record` file: cannot read the file: <os error> ``` (exit 1) |
| ST-RR-02 | E | ``` `--root-record` file line <n>: <reason> ``` (`<reason>`: the I2 parser's reason, the text of ST-FILE-01 … ST-FILE-10 after `line <n>: `; exit 1) |
| ST-RR-03 | E | ``` `--root-record` file: this hand-back is for network <net'>; this run is on <net> ``` (exit 1) |
| ST-RR-04 | E | ``` `--root-record` file: this hand-back has no root: give its keys with `--keys-file`, without `--root-record` and `--root-first-card` ``` (exit 1) |
| ST-RR-05 | E | ``` `--root-record` file line <n>: the hand-back does not hold together: <what> ``` (`<what>`: (a) `root <r> lists letter <L>, but has no child <L> line`; (b) `root <r> has a child <L> line, but its letters do not list <L>`; (c) `root <r> (letters none) has no child line`; (d) `child <L> of root <r> has no key <L> block`; (e) `key <L>'s fingerprint <fp> is not that of root <r>'s child <L>, <fp'>`; (f) `letter <L> has a child line in root <r> and in root <r'>`; exit 1) |
| ST-RR-06 | E | ``` seat @<j> (letter <L>) is root <r>'s child <L> by the hand-back file, but the key given for seat @<j> is not the hand-back's: <why>. Give each seat of a root's seed the key of the hand-back's record line for that seat ``` (`<why>`: (a) `its fingerprint is <fp>; the hand-back's is <fp'>`; (b) `the fingerprints match, but the path or the xpub differs`; (c) `key <L>'s block in the hand-back has no record for seat @<j>`; exit 1) |
| ST-RR-07 | O | ``` root <n>'s plate is not checked yet: the hand-back says verified no. Before any deposit, on the computer that ran the sitting, type the plate as engraved into `mr-sitting verify --plan PLAN --hand-back HAND_BACK --root <n>`, PLAN and HAND_BACK being that sitting's files; it must exit 0. If it does not: deposit nothing, destroy nothing and keep the plate; <the procedure pointer "When a day-0 check fails"> ``` (the pointer as K41 ends with it) |
| ST-RR-08 | O | K42's text (its `<chain cards>` empty: a first card) with three spans changed: (1) ``` not the file given to `create`, which `create` already checked ``` reads ``` not the hand-back's records given to `create` ```; (2) ``` SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists that has no passphrase of its own ``` reads ``` SEEDS_YOU_HOLD every seed your role lists that has no passphrase of its own ```; (3) the span from ``` for a word set `mr child` printed ``` through T23's last words `with other keys` reads ``` for a seed a root made, check that root's plate with `mr-sitting verify`, typing it from the steel, with that sitting's plan and hand-back ``` |
| ST-RR-09 | O | `export each root child's key with the passphrase that seed was given when it was made, or with none if it was given none` (in K44's place) |
| ST-RR-10 | O | `for <name>'s kit: letter <L>; load it with the passphrase it was given when it was made, or with none if it was given none` (in K46's place, its channel) |
| ST-RR-11 | E | the "has no key" refusal's root tail: ``` `mr` never generates a seed: the hand-back file holds seat @<j>'s key in key <L>'s record lines; give it to `create` with the other records ``` ; when key `<L>`'s block has no `record @<j>`: ``` `mr` never generates a seed: the hand-back file has no record for seat @<j>: that sitting's plan did not seat key <L> there; re-plan in mr-gui ``` |
| ST-RR-12 | O | `root mode from a mr-sitting hand-back: this run reads no root and no seed; every closing-checklist line that types words runs on the offline computer, in a shell with history off` (the report's first line, K40's place) |
| ST-RR-13 | O | ``` destroy nothing until the closing checklist's `verify` lines pass; then destroy every paper copy of words or of an ms1 string the mr-sitting session showed, and every plate that failed its check and was engraved again (grind or cut through every character); never a plate that passed its check, in the session or later (each root's plate, each seed's own plate, the hot child's plate): each is a root or a seed of this set; <the procedure pointer "The first sitting"> ``` (the pointer as K45's line ends with it) |
| ST-C-03 | E | `seed <L>'s own passphrase, if it was given one (empty for none; not shown):` (`mr child` with a card, a prompt, §14.9 item 3, E85) |
| ST-C-04 | O | `letter <L> (seat @<i>): not a child of this root with the passphrase typed for seed <L> either; a mistyped passphrase gives another fingerprint: run again and type it` (§14.9 item 4, E85) |
| ST-C-05 | same | K75's text with one span changed: ``` load the words on a signer at this sitting with no passphrase, export the key ``` reads ``` load the words on a signer at this sitting with the passphrase that seed was given when it was made, or with none if it was given none, export the key ``` (in K75's place, every run that prints it; AT29, in a later card's run (a seat root-made and on no signer of the creator's)) |
| ST-C-06 | same | K76's text with two spans changed: ``` typing that plate at its prompt: {} ``` reads ``` typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): {} ``` and ``` a key was exported with a passphrase or from another seed: export it again with none and run `create` again ``` reads ``` a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again ``` (in K76's place, every run that prints it; AT28, in a later card's move check) |
| ST-C-07 | same | K77's text with one span changed: ``` that root's passphrase from memory (none if it has none): {} ``` reads ``` that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): {} ``` (in K77's place, every run that prints it; the successor's root rehearsal line) |
| ST-C-08 | same | K78's text with one span changed: ``` its passphrase from memory (none if it has none), prints their words ``` reads ``` its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words ``` (in K78's place, every run that prints it; the creator's regrow warning of a refuge with no seat of the creator's) |
| ST-C-09 | same | K79's text with one span changed: ``` no heir needs it (the heirs' plates carry no passphrase) ``` reads ``` no heir needs it (an heir needs only the passphrase their own seed was given, if any) ``` (in K79's place, every run that prints it; procedure "Choosing a root passphrase", item 4) |
| ST-C-10 | same | K80's text with one span changed: ``` 5. **The children carry none.** Every word set `mr child` prints is loaded with no passphrase and its keys exported with none. ``` reads ``` 5. **A child's own passphrase.** Every word set `mr child` prints is loaded with the passphrase that seed was given when it was made, or with none if it was given none, and its keys exported with the same. ``` (in K80's place, every run that prints it; procedure "Choosing a root passphrase", item 5) |
| ST-C-11 | same | K81's text with one span changed: ``` load the words `mr child` printed with no passphrase, export again ``` reads ``` load the words `mr child` printed with the passphrase that seed was given when it was made, or with none if it was given none, export again ``` (in K81's place, every run that prints it; procedure "When a day-0 check fails", (a)) |
| ST-C-12 | same | K82's text with one span changed: ``` load the words with no passphrase, export again ``` reads ``` load the words with the passphrase that seed was given when it was made, or with none if it was given none, export again ``` (in K82's place, every run that prints it; procedure "When a day-0 check fails", (c)) |
| ST-C-13 | same | K83's text with one span changed: ``` the root's passphrase from memory (none if it has none). ``` reads ``` the root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none). ``` (in K83's place, every run that prints it; procedure "Restoring from the root plate", step 2) |
| ST-C-14 | same | K84's text with one span changed: ``` **with no passphrase**. Heirs' letters ``` reads ``` **with the passphrase that seed was given when it was made, or with none if it was given none**. Heirs' letters ``` (in K84's place, every run that prints it; procedure "Restoring from the root plate", step 3) |
| ST-C-15 | same | K85's text with two spans changed: ``` (or load the words on a signer with no passphrase and export the key at the seat's path) ``` reads ``` (or load the words on a signer with the passphrase that seed was given when it was made, or with none if it was given none, and export the key at the seat's path) ``` and ``` 2. Give the words in `--seeds`, and the seat's key ``` reads ``` 2. Give the words in `--seeds` (with `--passphrase <n>=…` if that seed was given its own passphrase), and the seat's key ``` (in K85's place, every run that prints it; procedure "Re-minting a lost card", steps 1-2) |
| ST-C-16 | same | K86's text with one span changed: ``` signer, with no passphrase. ``` reads ``` signer, with the passphrase that seed was given when it was made, or with none if it was given none. ``` (in K86's place, every run that prints it; procedure "Recovery without mr", step 5) |
| ST-C-17 | same | K87's text with one span changed: ``` at its prompt and its passphrase from memory (none if it has none). ``` reads ``` at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none). ``` (in K87's place, every run that prints it; procedure "Rehearsing the root", step 1) |
| ST-C-18 | same | K88's text with one span changed: ``` Root children carry no passphrase and need no rehearsal. ``` reads ``` A root child's own passphrase, if it was given one, is checked by `mr child --check` in "Rehearsing the root", which asks it: a root child needs no rehearsal on a signer. ``` (in K88's place, every run that prints it; procedure "Rehearsing a seed's passphrase", opening paragraph (STOP-10)) |
| ST-C-19 | same | K89's text with one span changed: ``` with the signer's import by words, with no passphrase. ``` reads ``` with the signer's import by words, with the passphrase that seed was given when it was made, or with none if it was given none. ``` (in K89's place, every run that prints it; procedure "An heir spending", step 3) |
| ST-RR-14 | O | clap help of `--root-record <file>` and the manual's flag-table row: ``` Read the roots of a seed set's first card from the hand-back file `mr-sitting sit` wrote: each root's letters, its grown seeds' indexes and fingerprints, and their seats' records; no root or seed is typed. In place of `--root -`; give `--root-first-card` with it. `-` reads stdin; a file named `-` is `./-`. ``` |
| ST-RR-15 | O | K63's text with one span changed: ``` at its prompt and its passphrase from memory (none if it has none), must exit 0 ``` reads ``` at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none), must exit 0 ``` (in K63's place, kit notes) |
| ST-RR-16 | O | K66's text, either form, with one span changed, one in each form: ``` typed at its prompt ``` reads ``` typed at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none) ``` (in K66's place, kit notes) |
| ST-RR-17 | O | K68's text with one span changed: ``` these words carry none ``` reads ``` give each with the passphrase that seed was given when it was made, in `--passphrase <n>=…`, or with none if it was given none ``` (in K68's place, kit notes) |
| ST-RR-18 | O | K67's text with two spans changed: ``` given in `--seeds`; ``` reads ``` given in `--seeds` (with `--passphrase <n>=…` if that seed was given its own passphrase); ```; ``` (no passphrase) ``` reads ``` (with the passphrase that seed was given when it was made, or with none if it was given none) ``` (in K67's place, kit notes) |
| ST-RR-19 | E | ``` `--root-record` file: seed <L> is root <r>'s child: this run makes no hot child of it; give the one the sitting made, from the hand-back's `hot` block, with `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and `--hot-parent-fp` ``` (exit 1) |

In line mode every T text that starts a screen is preceded by its ST-NAME and `: ` on the same line
(e.g. `Seed C (bob, cosigner): passphrase. Only bob types it; …`). A key's screens, each named by its ST-NAME at the
time and started by the text given (E-SIT-17): brought-seed input (ST-BR-01); method and draws, one screen (ST-M-01; the
draws prompt follows on it, unnamed); passphrase (ST-PP-05 where §10 shows it, else ST-PP-01 or ST-PP-02); phone wallet
seed (ST-HOT-09, else ST-HOT-06, else ST-HOT-04 or ST-HOT-02); each words screen (§11.2 step 1, ST-PL-13's, the phone
wallet seed's: no T text starts it, so in line mode the ST-NAME is a line alone); ST-PL-12; each check (ST-PL-03,
ST-PL-14); ST-PL-15 and ST-PL-16 are lines of the check screen whose text begins with the asked key's
ST-NAME (the root's ST-NAME-01, a key's ST-NAME-02 or ST-NAME-04), no second prefix (E-SIT-30). A screen starts again each time its step is entered (ST-PL-09's `a` and `e`; step 3 after ST-PL-05 or
ST-PL-06); a prompt repeated after a refusal or ST-UI-02 on its screen (ST-M-02's ST-M-01, ST-PP-04's ST-PP-01, a draws
refusal's prompt, ST-BR-01 after ST-BR-02 … ST-BR-05, ST-PL-09 again) is not named again. The start screen, ST-HB-W1,
ST-HB-W2, the closing check and ST-END-01 belong to no key and are not named. In `verify` (E-SIT-38) ST-V-01 belongs to no
key and is not named; its ST-PL-15 and ST-PL-16 lines begin with the compared block's names, as in `sit`.

## 16. Quoted shipped texts (each must occur, whitespace-normalised, at its cite)

| Q | Cite | Text |
|---|---|---|
| Q1 | design/SPEC_refugium_mr1.md@4e927cc7:L14510-14511 | Every BIP-39 seed has a letter, **A … P**: the top 4 bits of its entropy |
| Q2 | design/SPEC_refugium_mr1.md@4e927cc7:L14612-14616 | fixes that id to `entr` for every seed plate |
| Q3 | design/SPEC_refugium_mr1.md@4e927cc7:L15173-15174 | may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device |
| Q4 | design/SPEC_refugium_mr1.md@4e927cc7:L14637-14638 | only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead |
| Q5 | design/SPEC_refugium_mr1.md@4e927cc7:L15055-15059 | on the offline computer, before typing a root or any words: start a shell that keeps no history |
| Q6 | design/SPEC_refugium_mr1.md@4e927cc7:L14816-14819 | ‖ 237 random bits |
| Q7 | design/SPEC_refugium_mr1.md@4e927cc7:L30342-30348 | coins: give exactly 237 flips (H/T), you gave <n> |
| Q8 | design/SPEC_refugium_mr1.md@4e927cc7:L30353-30354 | root fingerprint with this passphrase: <fp> (screen only: |
| Q9 | design/SPEC_refugium_mr1.md@4e927cc7:L14885-14886 | every source gives mixed bits: this input is a test pattern or a mistake |
| Q11 | design/SPEC_refugium_mr1.md@4e927cc7:L15198-15201 | seed-set root; it holds no coins itself and rebuilds the set's seeds, by `mr child` on the offline computer |
| Q12 | design/SPEC_refugium_mr1.md@4e927cc7:L27973-27975 | the root plate stands in for the ms1 plates of every letter the creator lists that a root made |
| Q13 | design/SPEC_refugium_mr1.md@4e927cc7:L26828-26829 | Keys may also come from a file (`--keys-file`, one `@i=<card>` per line |
| Q14 | design/SPEC_refugium_mr1.md@4e927cc7:L27656-27657 | whose grammar refuses a space, `,`, `:`, `#` or `=` in a role name |
| Q15 | design/SPEC_refugium_mr1.md@4e927cc7:L30433-30434 | these words carry no passphrase: load them with none |
| Q16 | design/SPEC_refugium_mr1.md@4e927cc7:L15304-15305 | no heir needs it (heirs' plates carry no passphrase) |
| Q17 | design/SPEC_refugium_mr1.md@4e927cc7:L30355-30356 | engrave this root only after `create` accepts it |
| Q18 | design/SPEC_refugium_mr1.md@4e927cc7:L15133-15134 | engrave the root plate only now, after `create` accepts the words |
| Q19 | design/SPEC_refugium_mr1.md@4e927cc7:L28050-28051 | letter <L>, no passphrase |
| Q20 | design/SPEC_refugium_mr1.md@4e927cc7:L15309-15313 | **Children carry no passphrase** |
| Q21 | design/SPEC_refugium_mr1.md@4e927cc7:L15198-15199 | prints the **plain label** in place of the default |
| Q22 | design/SPEC_refugium_mr1.md@4e927cc7:L14615-14616 | engrave letter <L> as a plain label next to this ms1 plate |
| Q23 | rw:design/SPEC_ui_refugium_wallet.md@02fa78a:L1304 | **Cold seeds are 24 words** |
| Q24 | rw:design/SPEC_ui_refugium_wallet.md@02fa78a:L3403-3404 | and one seed may fill several seats |
| Q25 | design/SPEC_refugium_mr1.md@4e927cc7:L27859 | checks the `--keys` key against the child |
| Q26 | design/SPEC_refugium_mr1.md@4e927cc7:L28193 | "on the offline computer, with root <n> read from its plate, run `mr |
| Q27 | design/SPEC_refugium_mr1.md@4e927cc7:L28239-28240 | per root, in command-line order, its lines, then the root-form refusal, T4 and T4m |
| Q28 | design/SPEC_refugium_mr1.md@4e927cc7:L30404 | "seat @<i> letter <L>: not a child of this root" |
| Q29 | design/SPEC_refugium_mr1.md@4e927cc7:L28031 | "export each root child's key with no passphrase" |
| Q30 | design/SPEC_refugium_mr1.md@4e927cc7:L27687 | [--root - … --root-first-card [--root-label-set-id]] |
| Q31 | design/SPEC_refugium_mr1.md@4e927cc7:L15197 | "`--root-label-set-id` labels a root plate: give it with `--root -`" |
| Q32 | design/SPEC_refugium_mr1.md@4e927cc7:L30399 | `--letters` defaults, with a card, to every letter of its seats but A and the hot seat's |
| Q33 | design/SPEC_refugium_mr1.md@4e927cc7:L30389-30390 | nothing else is read. A piped run gives `ROOT`, an empty line, `PASS`, `PASS`. |
| Q34 | design/SPEC_refugium_mr1.md@4e927cc7:L30407-30409 | A letter is **matched** iff some seat with that letter matches and no seat with that letter is checked and fails. |
| Q35 | crates/mr-cli/src/root.rs@4e927cc7:L68 | type your 237 coin flips (H or T), |
| Q36 | crates/mr-cli/src/root.rs@4e927cc7:L72 | type your dice rolls (1 to 6; at least 92, 99 recommended), |
| Q37 | crates/mr-cli/src/root.rs@4e927cc7:L76 | type the 22 words that landed face up, |

## 17. Code symbols cited (each must occur at its cite on mr master 4e927cc7)

| K | Cite | Symbol |
|---|---|---|
| K1 | crates/mr-codec/src/par.rs@4e927cc7:L31 | STACK_BYTES |
| K2 | crates/mr-codec/src/root.rs@4e927cc7:L149 | read_root |
| K3 | crates/mr-codec/src/root.rs@4e927cc7:L50 | root_from_draws |
| K4 | crates/mr-codec/src/app/root.rs@4e927cc7:L10 | TOSS_RULE |
| K5 | crates/mr-codec/src/bip85.rs@4e927cc7:L164 | pub fn grown |
| K6 | crates/mr-codec/src/root.rs@4e927cc7:L241 | entropy_plate_string |
| K7 | crates/mr-codec/src/hot.rs@4e927cc7:L256 | hot_child_search |
| K8 | crates/mr-codec/src/history.rs@4e927cc7:L666 | search_above |
| K9 | crates/mr-codec/src/error.rs@4e927cc7:L1392-1420 | HotChildExhaustedAll |
| K10 | crates/mr-codec/src/bip85.rs@4e927cc7:L297 | PUBLISHED_TEST_TAILS |
| K11 | crates/mr-codec/src/error.rs@4e927cc7:L348 | T22_ROOT_FORM |
| K12 | crates/mr-codec/src/app/root.rs@4e927cc7:L81 | screen_fingerprint_line |
| K13 | crates/mr-codec/src/error.rs@4e927cc7:L356 | CHILD_WORDS_END |
| K14 | crates/mr-codec/src/app/create/hotrun.rs@4e927cc7:L1293 | parentage_step |
| K15 | crates/mr-codec/src/api.rs@4e927cc7:L255 | pub fn verify |
| K16 | crates/mr-codec/src/error.rs@4e927cc7:L625 | root_passphrase_line |
| K17 | crates/mr-codec/src/error.rs@4e927cc7:L326 | HISTORY_OFF_LINE |
| K18 | crates/mr-codec/src/error.rs@4e927cc7:L317 | t22_seed_form |
| K19 | crates/mr-codec/src/seeds.rs@4e927cc7:L1414 | letter_of |
| K20 | crates/mr-cli/src/main.rs@4e927cc7:L7-31 | mod root; |
| K21 | crates/mr-cli/src/root.rs@4e927cc7:L53 | pub fn run |
| K22 | crates/mr-cli/src/child.rs@4e927cc7:L70 | pub fn run |
| K23 | crates/mr-cli/build.rs@4e927cc7:L1-40 | git |
| K24 | crates/mr-codec/src/app/request.rs@4e927cc7:L306 | pub struct VerifyRequest |
| K25 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L171 | labels a root plate: give it with |
| K26 | crates/mr-codec/src/kits.rs@4e927cc7:L2219 | engrave letter {} as a plain label |
| K27 | crates/mr-codec/src/app/create/kitrun.rs@4e927cc7:L237 | a child you use at any index |
| K28 | crates/mr-cli/src/create.rs@4e927cc7:L94-97 | pub root: Vec<String> |
| K29 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L149 | pub fn step1 |
| K30 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L274 | pub fn read_roots |
| K31 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L330 | pub fn t5 |
| K32 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L391 | pub fn mask_checks |
| K33 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L505 | pub fn assign_seats |
| K34 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L221 | pub fn t10 |
| K35 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L599 | pub fn signer_check |
| K36 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L793 | pub fn join_seed_set |
| K37 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L1058 | pub fn plate_lines |
| K38 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L1117 | pub fn checklist_lines |
| K39 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L1151 | pub fn root_plate_lines |
| K40 | crates/mr-codec/src/error.rs@4e927cc7:L397 | ROOT_MODE_FIRST_LINE |
| K41 | crates/mr-codec/src/error.rs@4e927cc7:L758 | pub fn t8_line |
| K42 | crates/mr-codec/src/error.rs@4e927cc7:L787 | pub fn t20_line_chain |
| K43 | crates/mr-codec/src/error.rs@4e927cc7:L842 | pub fn heir_plate_rerun |
| K44 | crates/mr-codec/src/error.rs@4e927cc7:L869 | EXPORT_NO_PASSPHRASE |
| K45 | crates/mr-codec/src/error.rs@4e927cc7:L335 | DESTROY_LINE_BODY |
| K46 | crates/mr-codec/src/kits.rs@4e927cc7:L2232 | for {}'s kit: letter {}, no passphrase |
| K47 | crates/mr-codec/src/error.rs@4e927cc7:L411 | pub fn has_no_key_root_tail |
| K48 | crates/mr-codec/src/app/keys.rs@4e927cc7:L728 | cannot read the file |
| K49 | crates/mr-codec/src/chain_text.rs@4e927cc7:L2165 | pub fn at23 |
| K50 | crates/mr-codec/src/app/create.rs@4e927cc7:L1715 | let root_mode = !a.root.is_empty(); |
| K51 | crates/mr-codec/src/error.rs@4e927cc7:L617 | pub fn root_fingerprint_line |
| K52 | crates/mr-codec/src/error.rs@4e927cc7:L632 | pub fn t24_label_warning |
| K53 | crates/mr-codec/src/kits.rs@4e927cc7:L3442 | error::t8_line |
| K54 | crates/mr-codec/src/guard.rs@4e927cc7:L3209 | t20_line_chain( |
| K55 | crates/mr-codec/src/app/create.rs@4e927cc7:L4974 | destroy_line() |
| K56 | crates/mr-cli/src/create.rs@4e927cc7:L104 | requires = "root" |
| K57 | crates/mr-cli/src/create.rs@4e927cc7:L107-112 | pub accept_grown_cosigner |
| K58 | crates/mr-cli/src/create.rs@4e927cc7:L288 | pub hot_record |
| K59 | crates/mr-codec/src/app/create/rootrun.rs@4e927cc7:L530 | fn excluded |
| K60 | crates/mr-cli/src/create.rs@4e927cc7:L61 | conflicts_with_all = ["supersedes" |
| K61 | crates/mr-codec/src/kits.rs@4e927cc7:L3494 | error::destroy_line() |
| K62 | crates/mr-cli/tests/fj2_root.rs@4e927cc7:L51 | the following required arguments were not provided:\n  --root <-> |
| K63 | crates/mr-codec/src/error.rs@4e927cc7:L860-865 | pub fn root_rehearsal_line |
| K64 | crates/mr-codec/src/bip85.rs@4e927cc7:L144-145 | pub fingerprint: bitcoin::bip32::Fingerprint |
| K65 | crates/mr-codec/src/seeds.rs@4e927cc7:L698-708 | pub fn from_entropy |
| K66 | crates/mr-codec/src/error.rs@4e927cc7:L902-925 | pub fn j11_line |
| K67 | crates/mr-codec/src/error.rs@4e927cc7:L994-999 | pub fn remint_child_source |
| K68 | crates/mr-codec/src/error.rs@4e927cc7:L1003-1008 | pub fn remint_mismatch_line |
| K69 | crates/mr-cli/src/common.rs@4e927cc7:L904 | pub fn ask_secret |
| K70 | crates/mr-cli/src/child.rs@4e927cc7:L287 | not grown from this plate (an independent seed, or one grown from another parent): no words printed |
| K71 | crates/mr-codec/src/kits.rs@4e927cc7:L3445 | error::root_rehearsal_line( |
| K72 | crates/mr-codec/src/kits.rs@4e927cc7:L3519 | error::j11_line( |
| K73 | crates/mr-codec/src/kits.rs@4e927cc7:L4625 | error::remint_mismatch_line( |
| K74 | crates/mr-codec/src/kits.rs@4e927cc7:L4663 | error::remint_child_source( |
| K75 | crates/mr-codec/src/chain_text.rs@4e927cc7:L1630 | is root-made and on no signer of yours |
| K76 | crates/mr-codec/src/chain_text.rs@4e927cc7:L2116 | export it again with none |
| K77 | crates/mr-codec/src/chain_text.rs@4e927cc7:L2126 | rehearse yearly, on the offline computer, each root plate |
| K78 | crates/mr-codec/src/kits/refuges.rs@4e927cc7:L695 | has no seat of creator |
| K79 | crates/mr-codec/src/root_procedures.in@4e927cc7:L72-73 | How to keep it |
| K80 | crates/mr-codec/src/root_procedures.in@4e927cc7:L79-82 | The children carry none |
| K81 | crates/mr-codec/src/root_procedures.in@4e927cc7:L319-321 | If the seat is a root child |
| K82 | crates/mr-codec/src/root_procedures.in@4e927cc7:L333-334 | For a root child: wipe it |
| K83 | crates/mr-codec/src/root_procedures.in@4e927cc7:L545-547 | Run your restore line from the notes |
| K84 | crates/mr-codec/src/root_procedures.in@4e927cc7:L575-576 | Load each letter's words into its own new signer |
| K85 | crates/mr-codec/src/root_procedures.in@4e927cc7:L615-622 | child of root N |
| K86 | crates/mr-codec/src/root_procedures.in@4e927cc7:L712-713 | Load each of your own letters' words |
| K87 | crates/mr-codec/src/root_procedures.in@4e927cc7:L729-733 | mr child --check |
| K88 | crates/mr-codec/src/root_procedures.in@4e927cc7:L744-747 | Which seeds |
| K89 | crates/mr-codec/src/root_procedures.in@4e927cc7:L817-818 | with the signer's import by words |

## 18. TRACE rows

Test functions carry these names exactly; they go in a new `design/TRACE_mr_sitting.md` written by
the build (Build impact 14; phase 0 writes the file with its own rows, each later phase adds its
rows). Codec rows are in `crates/mr-codec/tests/` (file `sitting.rs`); phase 0's `create` rows
(`ms_rr_*` but `ms_rr_handback_reader`, a codec row) in `crates/mr-cli/tests/w1p0_root_record.rs`
(listed in `crates/mr-cli/tests/all.rs`); phase 0's `mr child` rows (`ms_child_pass_*` and
`ms_child_words_end_text`) in `crates/mr-cli/tests/w1p0_child_pass.rs` (listed there too); phase 0's `ms_stop7_*` rows in `crates/mr-cli/tests/w1p0_stop7_texts.rs` (listed there too); the rest
in `crates/mr-sitting/tests/`. Unless a row says otherwise, `sit` and `verify` rows run line
mode inside the unshare wrapper of §13.3 (no network text), with `XDG_RUNTIME_DIR` a fresh folder
under `/dev/shm` (tmpfs).

### 18.1 Fixtures (`crates/mr-sitting/tests/fixtures/`, fixed files; strings from §9.6)

- `plan-full.txt`: §4.4. `plan-c.txt`: header (`signet`, `plan-id 0000000c`) and one block `key C`,
  `person bob`, `role cosigner`, `make draws`, `seat @1 m/270028h/1h/1h`. `plan-c-main.txt`: as
  `plan-c.txt` with `network main` and `m/270028h/0h/1h`. Every plan fixture but `plan-full.txt`, `plan-c.txt` and `plan-c-main.txt` has `plan-c.txt`'s header with its own `plan-id` (E-SIT-4): `plan-k` `0000001a`, `plan-kb` `0000001b`, `plan-root` `0000002a`, `plan-root-e` `0000002b`, `plan-hotq` `0000003a`, `plan-none2` `0000004a`. `plan-k.txt`: one block `key ?`, `person
  dave`, `role heir`, `make existing`, `seat @4 m/270028h/1h/4h`. `plan-kb.txt`: `key B` (`alice`,
  `creator`, `make draws`, `@0 m/270028h/1h/0h`), then `plan-k.txt`'s block. `plan-root.txt`: `root 1`
  (`letters B,D`, `alice`, `creator`), `key B` (`alice`, `creator`, `grown root 1`, `@0`), `key D`
  (`carol`, `heir`, `grown root 1`, `@2`). `plan-root-e.txt`: `root 1` (`letters B,D,E,F`, `alice`, `creator`), `key B` (`alice`, `creator`, `grown root 1`, `@0`), `key D` (`carol`, `heir`, `grown root 1`, `@2`), `key E` (`alice-emergency`, `creator`, `grown root 1`, `@1`), `key F` (`bob-emergency`, `creator`, `grown root 1`, `@3`). `plan-hotq.txt`: `plan-k.txt`'s block with `role cosigner`, then `hot ?`,
  `hot-holder dave`, `hot-parent dave cosigner`, `hot-taken none`,
  `hot-plate yes`, the four signet hot-paths (no length and no floor line).
  `plan-none2.txt`: roots 1 and 2 `letters none` (`alice`, `creator`), `key B` grown root 1, `key D`
  grown root 2. `w2-hot-vectors.txt`: a copy of rw `design/fixtures/w2-hot-vectors.txt` (signet test seeds only), whose SEED B (fp 863fd901) is the brought parent of the `ms_sit_hot_brought_*` rows, its child 24/5 `C5WORDS`, child 24/1 `C1WORDS` and `SEED Z`.
- Phase 0 (`crates/mr-cli/tests/`, built from `root_fixtures`, its journeys J1, J3, J4 and
  their fixture roots, signet, every root passphrase empty): **J1's hand-back** is the I2 the test
  writes with `handback::write` for J1: header `refugium-handback 1`, `network signet`, `plan-id
  00000001`, `plan-sha256` 64 × `0`, `made-by mr-sitting 0.1.0 (00000000)`, `networked no`; `root
  1`, `letters B,D`, `child B <i> <fp>` and `child D <i> <fp>` (`bip85::grown` of FX1's master on
  coin 1: index, and the child's fingerprint with an empty passphrase), `verified yes`; `key B`
  (`person alice`, `role creator`, its `fingerprint`, `record @0=<J1's key @0>`, `verified yes`);
  `key D` (`person bob`, `role heir`, `record @1=<J1's key @1>`, `verified yes`). **J1's
  `--root-record` command** is J1's `create` command on signet (`Journey::create_args`, root mode)
  with `--root -` replaced by `--root-record <J1's hand-back>`, and J1's stdin without its root
  lines (no root, no root passphrase). J3's and J4's are made the same way from their journeys.
  **D's own passphrase** is `own-pass-D`. **J1's card** is the card J1's `--root -` run makes
  (seat @0 letter B, seat @1 letter D, each its bare child's fingerprint); **J1p's card** is the
  card row `ms_rr_grown_passphrase_minted`'s run makes (seat @1 D's fingerprint with
  `own-pass-D`). **The child stdin** is FX1's words, an empty line and two empty lines (the root's
  passphrase none, twice), then the lines a row names.
- "the C answers" = Enter; `3`; the §9.6 coins; empty line; empty passphrase twice; Enter (plate);
  `y`; the §9.6 words; empty line; empty passphrase; Enter (end).

### 18.2 Rows

| Row | Covers | Run | Expected |
|---|---|---|---|
| ms_plan_example_parses | §4.2, §4.4 | `sitting::plan::parse(plan-full.txt)`, then `write` | 1 root, 4 keys, hot B 12; `write` returns the input bytes |
| ms_plan_text_rules | §4.1 | one file per `<what>` of ST-FILE-01 | `FileError` line = the bad line; text ST-FILE-01 with that `<what>` |
| ms_plan_magic_and_version | §4.1 | first line `refugium-plans 1`; `refugium-plan 2` | ST-FILE-02 line 1; ST-FILE-03 `version 2` |
| ms_plan_block_rules | §4.1 | an unknown key; a repeated `person`; a key block without `role`; a block `keys B`; a key before a root | ST-FILE-04; ST-FILE-05; ST-FILE-06 at the block's first line; ST-FILE-07; ST-FILE-08 |
| ms_plan_coin_mismatch | §4.2 | `plan-c.txt` with `m/270028h/0h/1h` | ST-PLAN-10 `coin 0h, but network signet uses 1h`, exit 2 |
| ms_plan_mask_rules | §4.3 item 2 | `plan-root.txt` with `letters B,D,F`; with key D's `grown root 1` and `letters B`; a `letters none` root no key uses; `grown root 2` with no root 2 | ST-PLAN-11; ST-PLAN-12; ST-PLAN-13; ST-PLAN-14; each exit 2 |
| ms_plan_unique_letters_seats_roles | §4.3 item 3 | two `key C`; two `seat @1`; two keys of bob as cosigner | ST-PLAN-15; ST-PLAN-16; both keys accepted |
| ms_plan_two_keys_one_person | §4.3 item 3, §8.2 | bob as cosigner with C and D, then C alone | round trip unchanged, numbers 1 and 2 in file order, no number for C alone |
| ms_plan_hot_parent_not_certain | §4.3 item 5 | two brought creator keys for alice and a phone wallet, then either key drawn instead | ST-PLAN-30 on the hot-parent line (19), then both mixed plans parse |
| ms_hot_parent_number_follows_plan_order | §8.2, ST-START-06 | Dave draws one seed and brings a second, read first | start and phone wallet both name brought seed 2 |
| ms_two_brought_seeds_are_numbered | §8.2, ST-NAME-03 | parsed plan in the internal UI harness, two brought creator keys, then one | start, step and plate names use 1 and 2 until a letter is read, single seed name unchanged |
| ms_brought_prompt_titles_same_display_name | §8.2, ST-SF-05 | two creator keys and one emergency key under the same display name | both prompt labels and titles numbered 1, 2 and unnumbered |
| ms_brought_numbers_on_the_approval_route | §8.2, ST-START-06 | approval in the terminal UI, two creator seeds and a separate emergency seed with the same display name | names and prompts in order, no third number, hand-back B, C, K |
| ms_two_keys_one_person_whole_sitting | §8.1 | signet approval and test finalizer, one creator draws B and C for a 2 of 2 | both hand-back seats, wallet check passed, both backups verified without skipping |
| ms_trial_names_two_brought_seeds_of_one_role | E-SIT-91 | two creator seeds and the creator's emergency key | the two numbered seats have distinct names and the third has no number |
| ms_brought_same_words_twice_says_so | §8.2, ST-BR-13 | enter the first brought seed again at the second prompt | names both prompts, no advice to replace either seed, exit 2 without a hand-back |
| ms_brought_exchanged_pair_is_said | §8.2, SI-FP | enter C then B at the two numbered prompts followed by a single emergency seed | name each number and warn that the exchange cannot be detected, no such warning for the sole key |
| ms_sit_hot_brought_beside_a_drawn_key | §4.3 item 5 | a drawn key followed by a brought key with the same person and role | the phone wallet grows from the brought key, hand-back B at index 5 |
| ms_plan_existing_question_mark | §4.2 | `key ?` with `make draws`; `key K` with `make existing` | ST-PLAN-17 both |
| ms_plan_grown_seed_reserved | §4.2 | `make grown seed B` | ST-PLAN-18 |
| ms_plan_hot_holder_own_seed | §4.3 item 5, W-walk-4 | `plan-full.txt` with `hot-holder carol` | ST-PLAN-20 naming alice and carol, exit 2 |
| ms_plan_hot_parent_missing | §4.3 item 5 | `hot E 12`; `hot ?` with `hot-parent erin cosigner` | ST-PLAN-21; ST-PLAN-22 |
| ms_plan_hot_parent_heir_refused | §4.2 (ST-PLAN-28), E-SIT-2, E-SIT-60 | `plan-hotq.txt` with dave's `role` and `hot-parent` role `heir`; that with `hot-parent erin heir`; that with its first `hot-path` `m/86h/1h/1h`; that with a 65-byte `<name>` | ST-PLAN-28 line 13 for the first three; ST-FILE-09 line 13 ending `: hot-parent is a person's name and a role (creator, cosigner or executor)` |
| ms_plan_hot_parent_other_roles_accepted | §4.2, E-SIT-60 | `plan-hotq.txt` with dave's `role` and `hot-parent` role `creator`, `cosigner`, `executor` in turn | each parses, `hot-parent` read as dave and that role |
| ms_plan_hot_letter_heir_refused | §4.3 item 5 (ST-PLAN-29), E-SIT-2, E-SIT-60 | `plan-full.txt` with `hot D 12` (carol's key, role heir) and `hot-holder carol`; that with `hot-holder alice`; `plan-full.txt` with `hot C 12` (bob's key, role cosigner) and `hot-holder bob` | ST-PLAN-29 line 35 naming D for the first two (before ST-PLAN-20 in the second); the third parses |
| ms_plan_hot_paths | §4.2 | hot-paths 84 before 86; a hot-seat whose path is not the fifth hot-path | ST-PLAN-23; ST-PLAN-24 |
| ms_plan_hot_floor_15_refused | §4.3 item 6, B44 | `hot-floor 15` | ST-FILE-09 `hot-floor is none or 0 to 14` |
| ms_plan_hot_seat_optional | AW 14 | `plan-full.txt` (no hot-seat, four hot-paths) | parses; I2 written by a session has no `hot-seat` line |
| ms_plan_root_numbering | §4.3 item 1 | roots `root 1`, `root 3` | ST-PLAN-26 |
| ms_plan_letter_a_warns | §4.3 item 4 | `plan-c.txt` with `key A` and the C answers (coins give letter A) | ST-PLAN-W1 on stderr, then the session runs to exit 0 |
| ms_plan_grown_letter_a | §4.3 item 2 | plan-none2.txt with key B changed to `key A` | ST-PLAN-27; exit 2 |
| ms_handback_roundtrip | §5 | the I2 of ms_sit_drawn_coins through `handback::parse`, `write` | bytes equal; block order header, roots, keys, hot |
| ms_handback_pairing | §12.1 | `verify --plan plan-c.txt --hand-back <I2 of a plan-c.txt copy with one byte changed>` | ST-HB-02 `plan-sha256`, exit 2, no prompt printed |
| ms_payload_one_block | §6 | read I3 while plate SEED C is shown (ms_sit_drawn_coins) | `refugium-plates 1`, `network signet`, empty line, `plate key C`, `title SEED C`, `ms1 <entropy_plate_string(§9.6 entropy)>`; mode 0600; folder 0700 |
| ms_payload_titles_fit | §6, B43 P1 | `KEEP; DO NOT LOAD`, `SEED A` … `SEED P`, `HOT SEED A` … `HOT SEED P` | each at most 18 bytes, upper case; a title of 19 refused by `payload::write` |
| ms_closing_files_roundtrip | §7 | I8 with three `arg` lines; I9 `result pass` | parse then write gives the bytes |
| ms_closing_i8_parse | §7.1, §2.1 | I8 holding K14's parentage line verbatim (with `--network signet`); the same with `--network main` | the first parses through `mr_cli::parse_cli`; the second gives ST-CI-02 (`network`) |
| ms_verify_code_vector | §12.4 | `verify_code("ab"×32, "key C", "deadbeef")`; `verify_code("ab"×32, "root 1", "0badf00d,12345678")` | `D787-A81C`; `8DA4-EB7F` |
| ms_start_hardening_warning | §3.3 item 1 | the hardening step with `mlockall` made to fail (test seam in the unit test, not in the binary's flags) | ST-HARD-01 `lock its memory in RAM`, the run goes on |
| ms_start_hardening_real | §2.1, §3.3 item 1 | the `mr-sitting` binary under `prlimit --memlock=8388608` runs `root` (`--network signet --letters B,D`, the §9.6 root coins) | exit 0; no ST-HARD-01 (W1b: the lock holds at 8 MiB) |
| ms_start_stale_wipe | §3.5 | a `refugium-sitting/plates` left in `XDG_RUNTIME_DIR`, then `sit` plan-c.txt and the C answers | ST-START-01 first on stderr; the old file's bytes are zero before unlink (checked by a hard link made beforehand); exit 0 |
| ms_start_lock_held | §3.5 | hold the lock in the test, run `sit` | ST-START-02, exit 2 |
| ms_start_file_refusals | §3.3 item 4 | an existing `--hand-back`; a hand-back in a missing folder; an existing `--closing-out` | ST-START-03; ST-START-04; ST-START-07; each exit 2 before any prompt |
| ms_start_closing_flags | §3.1 | `plan-full.txt` without `--closing-in`; `plan-c.txt` with both | ST-START-08; ST-START-09; exit 2 |
| ms_ram_none_warns | §3.5, M13 | `XDG_RUNTIME_DIR` unset, plan-c.txt, the C answers | ST-RAM-01; ST-PL-01b in place of ST-PL-01; no `refugium-sitting` anywhere; exit 0 |
| ms_line_mode_history_off | §3.7 | stdin a pty, stderr a pipe, plan-c.txt | first stderr line = K17's text |
| ms_tui_restores_terminal | §3.7 | stdin and stderr one pty; the C answers as keys; Ctrl-C at the plate screen | output holds `ESC[?1049h`, `ESC[?1000h`, then `ESC[3J` and `ESC[?1049l`; termios after = before; ST-END-03 after the alternate screen is left; exit 1 |
| ms_logger_detected | §3.6 | `TMUX=/x`; `STY=1.x`; `ZELLIJ=0`; `ASCIINEMA_SESSION=x`; `ASCIINEMA_REC=1`; run under `script -qc` | ST-LOG-01 with `tmux`; `screen`; `zellij`; `asciinema`; `asciinema`; `script` |
| ms_stick_detection | §3.4 | the detector on a fake root (markers and property all true; markers without property; property without markers; `/proc/modules` absent) | stick; not; not; stick |
| ms_net_none_silent | §3.4 | plan-c.txt in the wrapper | no ST-NET text; I2 `networked no` |
| ms_net_signet_warns | §3.4, M3 | plan-c.txt with the host's netdevs | ST-NET-01 with the host's sorted names; I2 `networked yes`; exit 0 |
| ms_net_main_refused | §3.4, B2 | plan-c-main.txt with netdevs, answer `no` | ST-NET-02, ST-NET-03, ST-NET-04, ST-NET-06; exit 1; no draw prompt |
| ms_net_main_override | §3.4, M5 | plan-c-main.txt with netdevs; ST-NET-03 typed in upper case with doubled spaces; `YES` | ST-NET-05 then the session; I2 `networked yes`; exit 0 |
| ms_net_main_wrong_sentence | §3.4 | a sentence missing its last word | ST-NET-06, exit 1 |
| ms_net_unreadable_fail_closed | §3.4 | the test on an unreadable folder (unit) | one network named `unreadable` |
| ms_net_retest_new_name | §3.4, M4 | the re-test rule (unit): accepted {eth0}, then {eth0}, then {eth0, wg0} | no text; no text; fires for `eth0, wg0` |
| ms_sit_drawn_coins | §8, §9.1 | plan-c.txt, the C answers | stderr shows the §9.6 words; I2: `key C`, `fingerprint` = `Seed::from_entropy(English, §9.6 entropy, "")`'s, `record @1=[<fp>/270028h/1h/1h]<tpub>` (tpub derived in the test), `verified yes`; ST-END-02; exit 0 |
| ms_sit_drawn_dice_hand_equals_coins | §9.2, note §2.4 | as ms_sit_drawn_coins with `1` and the §9.6 rolls | I2 byte-equal to ms_sit_drawn_coins's |
| ms_sit_drawn_pills_equals_coins | §9.4, M17 | as above with `4`, the §9.6 flips7, pill words, flips3 (TOSS_RULE printed before ST-D-13b) | I2 byte-equal to ms_sit_drawn_coins's |
| ms_sit_drawn_dice_hashed | §9.3 | `2` and the first 99 digits of the §9.6 rolls | entropy = `0010` ‖ first 252 bits of SHA-256(those 99 ASCII digits); I2 fingerprint from it |
| ms_sit_dice_hand_too_few | §9.2 | `1` and the first 125 rolls | ST-D-07 `125 rolls make 250 of the 252 bits`; ST-D-01 again |
| ms_sit_dice_hand_too_many | §9.2 | `1` and the 126 rolls plus `5` | ST-D-08 `roll 126 reached the 252 bits needed, but 127 rolls were given` |
| ms_sit_draws_bad_character | §9.1, §9.2 | coins with `X` at 10; rolls with `7` at 3 | ST-D-16 `character 10`; `character 3`; the input never echoed |
| ms_tui_dice_keys | §9.2, W-walk-10, 11 | pty: `7`; `1`; Backspace; rolls to 252 bits; `3`; Enter early in a second run | ST-D-03 and count unchanged; ST-D-02 shows the last rolls; Backspace removes one; ST-D-04 at 252; ST-D-05 and no count; ST-D-06 |
| ms_sit_coins_count | §9.1 | 251 flips | ST-D-12 `you gave 251` |
| ms_sit_pills_counts_and_words | §9.4 | 6 flips; then pill 3 = `zzz` | ST-D-14 `exactly 7 flips`, `you gave 6`; `pills: draw 3 is not a word of the BIP-39 English list` |
| ms_sit_all_equal | §9.5 | 252 `H` | Q9's text; prompt again |
| ms_sit_published_drawn | §9.5, AW 6 | drawn coins: 15 `T`, then the 237 flips of K10's `spec coins vector` input | ST-D-17 |
| ms_sit_method_default | §8.3, W-walk-9 | empty answer; `5` | ST-D-01 (hand-checkable); ST-M-02 |
| ms_sit_passphrase_prompts | §10, W-walk-12 | the C answers with `a` then `b` | ST-PP-01 `Only bob types it; bob will need it`; ST-PP-04 then the prompt again |
| ms_sit_passphrase_edge_space | §10 | the C answers with `x` and a space, then `x` twice | ST-PP-10, then the prompt again; I2 key C fingerprint = with `x` |
| ms_sit_passphrase_edge_space_stop_then_exact | §10 | the C answers with `x` and a space; Ctrl-C, `y`; the same plan and hand-back path with `sit --passphrase-exact`, then `x` and a space twice | ST-PP-10; exit 130, no hand-back; then exit 0, I2 key C fingerprint = with `x` and a space |
| ms_verify_passphrase_edge | §10, §12.3, E196 | plan-root.txt's session (root passphrase `r`, key B's `bb`) and plan-c.txt's: `verify` with a space, tab or byte-order mark at an answer's ends; the same with `--passphrase-exact`; empty; only spaces at a root's, a grown seed's and a key's question | removed: exit 0, the clean run's stdout, the note once per question; kept: mismatch, exit 1, no note; empty: as before; only spaces: exit 8, the refusal, no result |
| ms_verify_passphrase_edge_held | §3.7, §10, E196 | unit: `verify::run` as the TUI and as line mode, plan-c-main's key C, the answer with spaces, without, and only spaces | TUI: the note, ST-UI-01, then the result; no wait without a note, none in line mode; only spaces: exit 8, no result |
| ms_kit_seed_passphrase_edge | §10, E196 | unit: `kit-seed` with spaces at KS-11, KS-12, KS-10 and the root's retry; with `--passphrase-exact`; empty; only spaces at each of the four | removed: the note once per question, the seed matches; kept: KS-12; empty: KS-13; only spaces: exit 8, the refusal, then KS-34 and KS-45, no check file |
| ms_kit_seed_passphrase_edge_terminal | §10, E196 | the built binary on a terminal, plan of the kit request with bob's passphrase: spaces at KS-11, without and with `--passphrase-exact`; only spaces; `kit-seed --help` and `verify --help` | the note stands beside KS-14; KS-12 with the flag; exit 8 with the refusal; both helps name the flag |
| ms_restore_sheet_reads_a_passphrase_as_verify_does | §10, E196 | the built binary on a terminal, `restore-sheet --scan`: a one-seed card whose passphrase is `TREZOR`, then `TREZOR` and a space, each typed with the space, without and with `--passphrase-exact` | without the flag: the note, and the card of `TREZOR` opens; with it: no note, and the card of `TREZOR` and a space opens |
| ms_restore_sheet_refuses_a_passphrase_of_only_spaces | §10, E196 | the same, the answer two spaces | exit 8, the refusal |
| ms_restore_sheet_older_creator_sheet_reads_a_passphrase_as_verify_does | §10, E196 | the built binary on a terminal, `restore-sheet --scan`: an older creator sheet of a one-seed wallet whose passphrase is `TREZOR`, typed with a space at its end | the note, and the sheet verifies |
| ms_restore_sheet_older_holder_sheet_reads_a_passphrase_as_verify_does | §10, E196 | the same with `--holder` and the holder's sheet of that seed | the note, and the packet is read |
| ms_sit_brought_24 | §8.2 | plan-k.txt, the §9.6 brought 24 | ST-BR-06 `its letter is K`; ST-PP-02; I2 `key K`, fingerprint of that seed |
| ms_sit_brought_12_yes | §8.2, AW 13 | brought 12, `y` | ST-BR-08 with Q4's text; I2 `key M`; I3 ms1 of 16 bytes |
| ms_sit_brought_12_no | §8.2, B44 | brought 12, `n` | ST-BR-09; exit 1; no I2; no `refugium-sitting` |
| ms_sit_brought_clash | §8.2, W-walk-13 | plan-kb.txt, the brought B seed | ST-BR-07 names `Seed B (alice, creator)`; exit 1; ST-M-01 never printed |
| ms_sit_brought_first | §8.1, W-walk-13 | plan-kb.txt, brought 24 | ST-BR-01 is printed before ST-M-01 |
| ms_sit_brought_refusals | §8.2 | word 5 `zzzz`; 23 words; the last word swapped; an ms1 string with one character changed | ST-BR-02 `word 5`; ST-BR-03 `this has 23`; ST-BR-04; ST-BR-05; `zzzz` never on stderr |
| ms_sit_root_grown | §8.4, §11.1 | plan-root.txt, `3`, the §9.6 root coins | I2 `root 1`, `child B <i> <fp>`, `child D <i> <fp>` = `bip85::grown`'s index and fingerprint; key B: ST-PL-13, no payload; plates in order `KEEP; DO NOT LOAD`, `SEED D`; all `verified yes` |
| ms_sit_grown_passphrase | §10, B29, B51, AW 12 | as above, key B passphrase `x` | ST-PP-05 before B's prompt; I2 key B fingerprint = with `x`; `child B` the same; no passphrase prompt for D or for the phone wallet seed |
| ms_sit_grown_emergency_passphrase | §8.4, §10, E-W2-9 | plan-root-e.txt, `3`, the §9.6 root coins, root passphrase empty, key B passphrase `x`, key E passphrase `y` | ST-PP-05 naming seed B before B's prompt and seed E before E's, no other ST-PP-05; no passphrase prompt for D or F; I2 key E fingerprint = with `y`; `child E` the same; key F's fingerprint and `child F` with no passphrase |
| ms_sit_root_fp_screen_only | §10 | as ms_sit_root_grown | the K12 line on stderr; no I2 or I3 line holds the root's fingerprint |
| ms_sit_plate_order | §11.1 | plan-full.txt to the end | payload titles in order `KEEP; DO NOT LOAD`, `SEED D`, `SEED C`, (brought `y`) `SEED K`, `HOT SEED <letter>` |
| ms_sit_engrave_no_resends | §11.2 step 2, W-walk-14 | `n` at ST-PL-02 | the words screen again; I3 bytes unchanged |
| ms_sit_wrong_plate_checked | §11.2 step 4, W-walk-15 | plan-root: at plate `SEED D`, type root 1's words | ST-PL-05 `this is plate KEEP; DO NOT LOAD, already checked; type plate SEED D, just engraved` |
| ms_sit_wrong_plate_not_yet | §11.2 step 4 | plan-root: at the root plate, type D's words | ST-PL-06 |
| ms_sit_plate_mistyped | §11.2 | one word changed | ST-PL-07, ST-PL-09 |
| ms_sit_plate_wrong_passphrase | §11.2 | plan-root, key B (alice, creator) passphrase `x` at sit; at the root check, root passphrase empty, type `y` for B | ST-PL-08 naming `Seed B (alice, creator), grown from root 1` |
| ms_sit_skip_ack | §11.2 step 5, M6 | `s`, then `PLATE  seed c is NOT checked` | I2 key C `verified no`; exit 0 |
| ms_sit_skip_ack_wrong | §11.2 step 5 | `s`, then `plate SEED C` | ST-PL-11, ST-PL-09 again |
| ms_sit_root_skip_covers | §5, M6 | plan-root, skip the root plate | I2 `root 1`, `key B`, `key D` `verified no` |
| ms_sit_wipe_on_sigterm | §3.5 | SIGTERM while plate SEED C is shown | the folder is gone; ST-END-03; exit 1; no I2 |
| ms_sit_eof_stops | §3.7 | stdin ends at the plate check | ST-END-03; exit 1 |
| ms_sit_handback_atomic | §5 | ms_sit_drawn_coins | I2 mode 0600; no `.tmp` left; I2 first line `refugium-handback 1`; `made-by mr-sitting <version> (<commit8>)` |
| ms_sit_hot_basic | §8.5, §5 | plan-full.txt to the end, empty passphrases | ST-HOT-04; I2 `hot B 12 <i> <word1>` with `<i>` = `search_above(B, 12, {B,C,D,K}, None)`'s index; four `hot-key` lines; `hot-parent-passphrase no`; `verified yes` |
| ms_sit_hot_taken_read_letters | §8.5 | the taken set (unit), plan-full, brought K: `hot::taken(&plan, &['K'])` (E-SIT-43) | {B, C, D, K}: the nibbles {1, 2, 3, 10} |
| ms_sit_hot_other_length | §8.5, B44 | plan-full.txt with `hot-floor 14` and `hot-taken` holding child 15's letter at 12 words (computed in the test), `y` | ST-HOT-02 with HotChildExhaustedFloor's text; I2 `hot B 24 15 …` when child 15 at 24 words is free, else ST-HOT-03 |
| ms_sit_hot_exhausted_no | §8.5, B44 | as above, `n` | ST-HOT-03; no `hot` block; exit 0 |
| ms_sit_hot_brought_child | §8.5, §5 | plan-hotq.txt, SEED B's words as the brought seed, `n` at ST-HOT-09, then child 24/5's words (`C5WORDS`, `crash …`) at ST-HOT-06 | ST-HOT-04 `phone wallet seed: child 5 of seed B at 24 words, letter D`; I2 `hot B 24 5 crash` |
| ms_sit_hot_brought_not_child | §8.5 | as ms_sit_hot_brought_child, `SEED Z`'s words at ST-HOT-06 | ST-HOT-07 |
| ms_sit_hot_brought_letter_taken | §8.5 | as ms_sit_hot_brought_child, child 24/1's words (`C1WORDS`, letter B) at ST-HOT-06 | ST-HOT-08 |
| ms_sit_hot_brought_none | §8.5 | as ms_sit_hot_brought_child, an empty line at ST-HOT-06 | ST-HOT-03; no `hot` block in I2 |
| ms_sit_hot_brought_made_before | §8.5 | plan-hotq.txt, SEED B's words as the brought seed, `y` at ST-HOT-09 | ST-HOT-03; no ST-HOT-06; no `hot` block in I2 |
| ms_sit_hot_words_screen | §11.1, W-walk-22 | plan-full.txt | ST-HOT-05 on the phone wallet seed's screen |
| ms_sit_closing_ready_pass | §8.7, B44 | plan-full.txt; the test runs `mr create` from I2 (keys file, seat map, roles, the hot record route) and writes I8 from its parentage line; `ready` | the parentage form's lines; ST-CL-06; I9 `result pass`; ST-CL-03; exit 0 |
| ms_sit_closing_later | §8.7 | `later` | ST-CL-02; no I9; exit 0 |
| ms_sit_closing_later_no_plate | §8.7, ST-CL-02 | plan-full.txt (`hot B`, key B a creator's grown key), `later` | ST-CL-02 in its form (b): `seed B has no plate of its own: regrow its words from root 1's plate with mr-sitting child --network signet --letters B first`; no I9; exit 0 |
| ms_sit_closing_bad_files | §7.1 | I8 missing; I8 with `arg --passphrase`; without `--seeds -` | ST-CI-01; ST-CI-03; ST-CI-04; each followed by ST-CL-01 |
| ms_verify_key_match | §12 | plan-c.txt, I2 of ms_sit_drawn_coins, the §9.6 words, empty passphrase | stdout `plate SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY) is key C (bob, cosigner): matches; check the title on your backup: SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY)` and `verify code <verify_code(plan-sha256, "key C", fp)>`; exit 0 |
| ms_verify_root_match | §12.3 | plan-root.txt and its I2, root words, passphrases | `plate KEEP; DO NOT LOAD is root 1 (alice, creator): matches; …`; code over `<fpB>,<fpD>` |
| ms_verify_grown_mismatch | §12.3, W-walk-21 | plan-root I2 of the session with root passphrase `r` (key B passphrase `x`), the words of `bip85::grown(root 1's master with no passphrase, coin 1, letter D)`, no selector (E-SIT-44) | ST-V-04 grown form for key D (`key D (carol, heir)`, `<regrow>` naming root 1); no passphrase prompt; no ST-V-03; exit 1 |
| ms_verify_selector_disagrees | §12.2, B40 | `--key D`, C's words | ST-V-05 `you named key D (carol, heir); this plate has letter C`; exit 1 |
| ms_verify_no_block | §12.2 | plan-c.txt, brought 24 | ST-V-06 `K`; exit 1 |
| ms_verify_ambiguous | §12.2 | plan-none2.txt, root 1's words, no selector; then the same with `--root 1` | ST-V-07 with `run again with one of --root 1, --root 2;`, exit 2; the second run exits 0 |
| ms_verify_hot_letter_a | §12.2 | a plan whose hot child at the computed index has letter A (chosen in the test), I2 of its session, the phone wallet seed's words | `plate HOT SEED A is the phone wallet seed (<person>): matches; …`; exit 0; not ST-V-06 |
| ms_verify_selector_absent | §12.1 | plan-c.txt, `--hot` | ST-V-08 `the phone wallet seed`; exit 2 |
| ms_hard_consent_main_given | §3.3 step 4, E-SIT-63 | plan-c-main.txt under `prlimit --memlock=0` (the lock fails); the phrase, then the §9.6 answers | exit 0; ST-HARD-01, then ST-HARD-12 once, before the plan's first line; no ST-HARD-14; the hand-back is written |
| ms_hard_consent_main_refused | §3.3 step 4 | the same; `no`, an empty line, `accept`, `ACCEPT MEMORY RISK now` in turn | ST-HARD-12, ST-HARD-14; exit 130; empty stdout; no hand-back |
| ms_hard_consent_main_end_of_input | §3.3 step 4 | the same; empty stdin | ST-HARD-12, ST-HARD-14; exit 2 |
| ms_hard_consent_main_phrase_folded | §3.3 step 4 | the same; `  accept   memory RISK ` | exit 0 |
| ms_hard_consent_test_network_unchanged | §3.3 step 4 | plan-c.txt (signet), the lock fails | ST-HARD-01, no ST-HARD-12, exit 0 |
| ms_hard_consent_not_asked_when_protected | §3.3 step 4 | plan-c-main.txt under `prlimit --memlock=8388608` | exit 0; no ST-HARD-01, no ST-HARD-12 |
| ms_hard_consent_verify_main | §3.3 step 4, §12.1 | `verify` of a plan-c-main hand-back, lock failing, answer `no`; then a hand-back with a key removed | ST-HARD-12, ST-HARD-14, exit 130; then ST-V-10, exit 1, nothing asked |
| ms_hard_consent_root_main | §3.3 step 4 | `root --network main`, lock failing, answer `no` | ST-HARD-12, ST-HARD-14, exit 130, empty stdout |
| ms_hard_valve_gate_main_given | §3.3 step 4, E-SIT-63 | unit: `main`, the valve fired (test seam), `Session::ask_z` then `ask_hidden` with the phrase first | the phrase asked once (ST-HARD-13), both secrets read |
| ms_hard_valve_gate_main_refused | §3.3 step 4 | unit: the same, answer `no` | `ask_z` stops, code 130, the secret not read |
| ms_hard_valve_gate_main_end_of_input | §3.3 step 4 | unit: the same, no input | stop, code 2 |
| ms_hard_valve_gate_hidden_read | §3.3 step 4 | unit: the same through `ask_hidden` | stop, code 130 |
| ms_hard_valve_gate_dice_live | §3.3 step 4 | unit: the same through `dice_live` | refused: the dice screen is not drawn; phrase: it is |
| ms_hard_valve_gate_test_network_silent | §3.3 step 4 | unit: `signet`, the valve fired | nothing asked; the secret read |
| ms_hard_valve_gate_not_fired_silent | §3.3 step 4 | unit: `main`, the valve not fired | nothing asked |
| ms_hard_valve_gate_verify_refused | §3.3 step 4, §12.1 | unit: `verify::run`, `main`, valve fired, answer `no` | ST-V-09's stop with 130; ST-V-01 not shown |
| ms_hard_valve_gate_verify_given | §3.3 step 4, §12.1 | unit: the same with the phrase | ST-HARD-13, then ST-V-01 |
| ms_hard_valve_gate_verify_passphrase | §3.3 step 4, §12.1 | unit: memory lock lost after the plate, refusal | ST-HARD-13, ST-V-09, exit 130, passphrase neither prompted nor read |
| ms_hard_valve_gate_verify_plate_line | §3.3 step 4, §12.1 | unit: memory lock lost between plate lines, refusal | ST-HARD-13, ST-V-09, exit 130, second line unread |
| ms_hard_valve_gate_dice_site_pw | §3.3 step 4 | unit: mainnet, password dice source 1, consent refused | one ST-HARD-13, no dice screen, exit 130 |
| ms_hard_valve_gate_dice_site_root | §3.3 step 4 | unit: mainnet, root dice by hand, consent refused | one ST-HARD-13, no dice screen, exit 130 |
| ms_hard_valve_gate_dice_site_drawn | §3.3 step 4 | unit: mainnet, drawn seed dice by hand, consent refused | one ST-HARD-13, no dice screen, exit 130 |
| ms_hard_valve_gate_pending_probe_reports_first | §3.3 step 4, E-SIT-63, E-SIT-67 | unit: `valve::probe` of a size the kernel refuses (a pending refusal, nothing unlocked), then `take_report` | `fired()` is true and ST-HARD-01 (`lock its memory in RAM`) is reported, so it shows above ST-HARD-13 |
| ms_hard_valve_gate_root_refused | §3.3 step 4, §13.1, E-SIT-69 | unit: `main`, the valve fired (test seam); `root --from coins --letters B`; stdin `no`, the §9.6 coins, three empty lines | stop: ST-HARD-15, code 130; stdin still holds the coins and the empty lines (nothing read) |
| ms_hard_valve_gate_root_end_of_input | §3.3 step 4, E-SIT-69 | unit: the same, empty stdin | stop: ST-HARD-15, code 2 |
| ms_hard_valve_gate_root_given | §3.3 step 4, E-SIT-69 | unit: the same; the phrase, the coins, three empty lines | code 0; stdin read to its end (the phrase asked once: a second ask would take the passphrase's empty line as a refusal) |
| ms_hard_valve_gate_root_passphrase | §3.3 step 4, E-SIT-69 | unit: `main`, the gate set, the valve fired after the draws; `mr_cli::root::run_with_input` with the coins; stdin `no`, two empty lines | stop: ST-HARD-15, code 130; the two empty lines unread (the passphrase is not read) |
| ms_hard_valve_gate_root_dice_hand | §3.3 step 4, §13.1, E-SIT-69 | unit: `main`, the valve fired; `root --from dice-hand --letters B`; stdin `no`, `1234561234`, an empty line | stop: ST-HARD-15, code 130; the rolls unread |
| ms_hard_valve_gate_child_refused | §3.3 step 4, §13.2, E-SIT-69 | unit: `main`, the valve fired; `child --network main --letters B` (parsed by `mr-sitting`'s clap); stdin `no`, 24 words, three empty lines | code 130; the first trailer line `mr: ` then ST-HARD-15's message; the words unread |
| ms_hard_valve_gate_root_test_network_silent | §3.3 step 4, E-SIT-69 | unit: `signet`, the valve fired; `root --from coins --letters B`; the coins, three empty lines | code 0; nothing asked |
| ms_hard_valve_gate_root_buffered_answer | §3.3 step 4, E-SIT-69 | unit: `main`, the gate set; stdin the §9.6 coins, an empty line, the phrase, two empty lines; the draws read through `ask_until_empty` (it buffers the rest of the pipe), then the valve fires, then `mr_cli::root::run_with_input` | code 0; stdin read to its end (the consent's answer comes from the buffered stdin) |
| ms_hard_valve_gate_root_consent_before_prompt | §3.3 step 4, E-SIT-69 | unit: `main`, the valve fired; `root --from coins --letters B`; stdin `no`; stderr captured | code 130; stderr holds ST-HARD-13 and not the draws' prompt (`type your 237 coin flips`) |
| pre_read_root_each_read | §13.1, E-SIT-69 | `crates/mr-cli/tests/pre_secret_read.rs` (its own test binary): a counting hook; `mr root --from coins --letters B` on `signet` | code 0; the hook ran three times (the draws, the passphrase, its repeat) |
| pre_read_child_each_read | §13.2, E-SIT-69 | the same binary: a counting hook; `mr child --letters B` on `signet` with a root that is no published vector (entropy 0x5a × 32) | code 0; the hook ran three times (the root, the passphrase, its repeat) |
| pre_read_refusal_reads_nothing | §13.1, E-SIT-69 | the same binary: a hook that returns the failure (130, `hook refused`); `mr root --from coins --letters B` on `signet` | that failure; the hook ran once; stdin unread |
| ms_verify_handback_incomplete | §12.1, E-SIT-64 | plan-c.txt; a hand-back of a complete sitting with its key removed | ST-V-10 `the number of roots or keys differs`; exit 1; no prompt; empty stdout |
| ms_verify_handback_sessions_cover | §12.1 | the hand-backs of the plan-c, plan-root and plan-full sittings | `check_plan_coverage` is Ok for each |
| ms_verify_handback_coverage_reasons | §12.1 | a complete hand-back, mutated one reason at a time | each mutation gives its ST-V-10 reason |
| ms_verify_hot_match | §12 | plan-full I2, the phone wallet seed's words | `plate HOT SEED <C> is the phone wallet seed (alice): matches; …`; exit 0 |
| ms_verify_hot_words_differ_refused | §12.3 hot, E-SIT-68 | plan-full.txt's session (`hot B 12`); its I2 with the `hot` length 12 changed to 24; the phone wallet seed's 12 words | ST-V-11 `it records 24 words, and this plate has 12`; exit 1; empty stdout (no ST-V-02, no ST-V-03) |
| ms_verify_hot_parent_differs_refused | §12.3 hot, E-SIT-68 | plan-full.txt's session; its I2 with the `hot` parent B changed to C; the phone wallet seed's words | ST-V-11 `it records parent seed C, and the plan's parent is seed B`; exit 1; empty stdout |
| ms_verify_hot_brought_parent_differs_refused | §12.3 hot, E-SIT-68 | plan-hotq.txt's session (seed B brought for dave, `n` at ST-HOT-09, C5's words as the phone wallet seed); its I2 with the `hot` parent B changed to C; C5's words | ST-V-11 `it records parent seed C, and the plan's parent is the brought key of dave (cosigner)`; exit 1; empty stdout |
| ms_verify_hot_brought_parent_by_seat | §12.3 hot, E-SIT-68 | plan-hotq2.txt (`key ?` dave, then `key ?` erin; `hot-parent dave cosigner`) and plan-hotq.txt's session I2 with plan-hotq2's `plan-id` and `plan-sha256`, a key C for erin (seat @5) put before dave's key B, and the `hot` parent C; C5's words | ST-V-11 with the reason of `ms_verify_hot_brought_parent_differs_refused`; exit 1; empty stdout (a pairing by position passes it) |
| ms_verify_hot_other_length_matches | §12.3 hot, §8.5 ST-HOT-02, E-SIT-68 | plan-full.txt (`hot B 12`) with a `hot-floor` and `hot-taken` (computed in the test) that leave no free 12-word child and a free 24-word one; `y` at ST-HOT-02; its I2 (`hot B 24 <i>`) and the 24-word child's words | ST-V-02 for the phone wallet seed (alice) and ST-V-03 over the `hot-key` fingerprint; exit 0 |
| ms_verify_hot_brought_match | §12.3 hot, E-SIT-68 | plan-hotq.txt's session as above and its I2 unchanged; C5's words | `plate HOT SEED D is the phone wallet seed (dave): matches; …` and ST-V-03; exit 0 |
| ms_verify_writes_nothing | B38 | any verify row | the folders of I1, I2 and `XDG_RUNTIME_DIR` unchanged |
| ms_root_dice_hand | §13.1 | `mr-sitting root --network signet --letters B,D --from dice-hand`, the first 119 §9.6 rolls | ST-R-01; words of `0000` ‖ mask(B,D) ‖ the 237 bits (dropped last bit); exit 0 |
| ms_root_dice_hand_equals_coins | §13.1 | `mr-sitting root --network signet --letters B,D --from dice-hand` with the first 119 §9.6 rolls, and `--from coins` with the 237 bits those rolls give | the dice-hand run's stderr equals the coins run's with the coins prompt line replaced by ST-R-01; stdout equal; exit 0 each |
| ms_root_dice_hand_letters_none_mixed | §13.1 | `mr-sitting root --network signet --letters none,B --from dice-hand` | stderr exactly `` mr: `--letters none` names no letter: give it alone ``, exit 2; no ST-R-01; nothing read |
| ms_root_dice_hand_counts | §13.1 | 118 rolls; 120 rolls | ST-D-07 with N 237; ST-D-08; exit 1 |
| ms_parity_root | §13.3 | the matrix rows for `root` (named `ms_parity_root_<source>_<mask>_<network>`) | equal exit codes, byte-equal stdout and stderr |
| ms_parity_child | §13.3 | `child` without a card, with a card, `--check`, `--card` chains | as above |
| ms_parity_refusals | §13.3 | every `mr root` / `mr child` refusal row the build lists from TRACE | as above (clap errors: exit codes only) |
| ms_child_words_end_text | E79, §14.9 | phase 0: `mr child --network signet --letters B,D` without a card, the child stdin; `mr-sitting child` by the parity suite (§13.3) | exit 0; each words print ends with ST-C-01; no K13 text in any output |
| ms_create_root_passphrase_line_text | E79 | `mr create --root -` run of fixture `fi6` | ST-C-02 in place of K16's text |
| ms_fixtures_not_published | §9.6 | every §9.6 string | none in `PUBLISHED_TEST_TAILS` (input or tail) |
| ms_exit_codes_pinned | §3.2 | `mr_codec::app::exit_codes` | `(SUCCESS, FAILURE, USAGE) == (0, 1, 2)` |
| ms_rr_handback_reader | §2.2, §5, §14.2 | J1's hand-back bytes through `handback::parse`, then `write` | the values written; `write(parse(b)) == b`; a hand-back with `refugium-handback 2` gives `FileError` line 1, ST-FILE-03's reason |
| ms_rr_matches_root_run | §14.4, §14.6 | J1's `--root -` run, then J1's `--root-record` command | both exit 0; the record run's stdout equals the root run's with every row of §14.6's table applied (the expected lines built with K40-K46 and the ST-RR texts); its stderr holds none of K30's prompts, no K51 line and no `engrave this ms1 string`; the two cards' strings are equal |
| ms_rr_matches_root_run_seven | §14.6 | J3, as ms_rr_matches_root_run | as ms_rr_matches_root_run |
| ms_rr_grown_passphrase_minted | §14.4, B29 | J1's `--root-record` command whose hand-back's `child D` fingerprint, key D `fingerprint` and `record @1`, and whose `--keys` @1, are D's with D's own passphrase | exit 0; stdout holds `root 1 makes seats @0 and @1`, ST-RR-10 for bob, letter D, and, at each line where J1's `--root -` run prints K63's, K66's, K68's or K67's text, ST-RR-15, ST-RR-16, ST-RR-17 or ST-RR-18 in its place (no output holds the four shipped spans ST-RR-15 … ST-RR-18 change); `mr decode` of the card gives seat @1 D's fingerprint with `own-pass-D`; `own-pass-D` is in no output |
| ms_rr_root_dash_refuses_grown_passphrase | §14.4, B46 | J1's `--root -` run with `--keys` @1 D's key with `own-pass-D` | exit 1; T20c for seat @1 (letter D) naming seat @0 as matched (fi6's `t20c` helper); no card |
| ms_rr_flag_conflicts | §14.1 | J1's `--root-record` command plus `--root -`; plus `--addendum-to <J1's card>`; plus `--supersedes <J1's card>`; with `--root-record` twice | exit 2 each; stderr: clap's conflict text naming `--root-record <file>` and `--root <->`; `--addendum-to <mr1>`; `--supersedes <mr1>`; `cannot be used multiple times`; nothing read from stdin |
| ms_rr_needs_first_card | §14.1 | J1's `--root-record` command without `--root-first-card` | AT23 (K49) with one root and `signet`, verbatim; exit 2 |
| ms_rr_group_requirement | §14.1, §19 | J1's command without `--root -` (so with `--root-first-card` and no root source); the same with `--accept-grown-cosigner` in place of `--root-first-card` | stderr holds `the following required arguments were not provided:` then `<--root <->|--root-record <file>>`; exit 2 each |
| ms_rr_label_set_id | §14.1, E81 | J1's `--root-record` command plus `--root-label-set-id`; J1's command without `--root -` and `--root-first-card`, plus `--root-label-set-id` | T24's warning (K52) for root 1 once on stderr, exit 0; Q31's text, exit 2 |
| ms_rr_file_refusals | §14.2 | J1's `--root-record` command with: a path that does not exist; J1's hand-back with line 1 `refugium-handback 2`; J1's hand-back with `network main` and each `record` xpub re-encoded at main's kind (the same key); J1's hand-back with only `network main` changed; a hand-back with key blocks only | ST-RR-01; ST-RR-02 `line 1: version 2 is newer than this release reads (1): use a newer release of mr and mr-sitting`; ST-RR-03 `network main; this run is on signet`; ST-RR-02 at the first `record` line (line 18), `record: ` and RULE_RECORD's text (§5); ST-RR-04; exit 1 each, no prompt |
| ms_rr_record_holds_together | §14.2 | J1's hand-back changed one way per form: `letters B,D,F`; `letters B`; `letters none` with both `child` lines removed and key blocks kept; key D's block removed; key D's `fingerprint` changed; a second `child D` line; and one tie case: a `child C` line added to root 1 (`letters B,D`), no key C block | ST-RR-05 forms (a) `root 1 lists letter F, but has no child F line`; (b) `root 1 has a child D line, but its letters do not list D`; the tie case: (b) `root 1 has a child C line, but its letters do not list C` (items 2 and 4 both name the line; the lowest-numbered wins); (c); (d) `child D of root 1 has no key D block`; (e); (f) `letter D has a child line in root 1 and in root 1`, each at its line; exit 1 each |
| ms_rr_reads_only_its_fields | §14.2 | J1's hand-back with `plan-id`, `plan-sha256`, `made-by`, `networked yes`, both `person` lines and key D's `verified` (`no`) changed | stdout byte-equal to ms_rr_matches_root_run's record run; exit 0 |
| ms_rr_record_check | §14.5 | J1's `--root-record` command with `--keys` @1: (a) D's record with fingerprint `00000000`; (b) another seed's xpub with D's fingerprint written in; (c) J1's own key, the hand-back without key D's `record @1` line | ST-RR-06 for seat @1 (letter D), root 1: (a) `its fingerprint is 00000000; the hand-back's is <D's fp>`; (b) `the fingerprints match, but the path or the xpub differs`; (c) `key D's block in the hand-back has no record for seat @1`; exit 1 each; no card |
| ms_rr_record_check_root_made_excluded | §14.5 | J1's `--root-record` command, roles `alice=creator:B`, `bob=heir:D`, `ed=executor:D` unless a leg says otherwise; "forged" = `--keys @1=` another seed's path and xpub with D's fingerprint written in (`ms_rr_record_check` (b)'s key): (1) forged; (2) roles `alice=creator:B`, `bob=cosigner:D`, `--accept-grown-cosigner`, forged; (3) roles `alice=creator:B`, forged; (4) J1's own key, the hand-back without key D's `record @1` line; (5) J1's own key; (6) `--keys @1=` another seed's record with its own fingerprint; (7) roles `alice=creator:B`, `bob=heir:D`, `--seeds` the words of another seed (`own_seed('D', 1, "")`), forged | (1)-(3) ST-RR-06 for seat @1 (letter D), root 1, `the fingerprints match, but the path or the xpub differs`, exit 1, no card; (2) no G5 override warning; (3) no `no kit holds seed D`; (4) ST-RR-06, `key D's block in the hand-back has no record for seat @1`, exit 1, no card; (5) exit 0, stdout `root 1 makes seats @0 and @1`, stderr G6 for ed, seat @1, letter D, root 1; (6) exit 0, no ST-RR-06, stdout without `root 1 makes seats @0 and @1`; (7) exit 0, stdout without `root 1 makes seats @0 and @1`, with `seat @1 (letter D): ms1 plate D` |
| ms_rr_has_no_key_tail | §14.4 | J1's `--root-record` command without a key for @1 | the "has no key" refusal for @1 with ST-RR-11's first form (key D); exit 1 |
| ms_rr_root_not_verified | §14.6 | J1's hand-back with root 1 `verified no` | exit 0; ST-RR-07 for root 1 in the closing checklist and in the kit notes; no K41 line anywhere |
| ms_child_pass_check_matches | §14.9 items 2-5, B48 | `mr child --check --network signet --letters B,D <J1p's card>`, the child stdin then `own-pass-D` | exit 0; stderr holds ST-C-03 for D once, after the `root fingerprint with this passphrase:` line, and no ST-C-03 for B; stdout holds `seat @0 letter B: child of this root at index <B's index>: matches`, `seat @1 letter D: child of this root at index <D's index>: matches`, `letter B: matched` and `letter D: matched`, and no ST-C-04; `own-pass-D` is in no output |
| ms_child_pass_words | §14.9 item 4, E79 | J11's form: `mr child --network signet --letters D <J1p's card>`, the child stdin then `own-pass-D` | exit 0; the seed-print channel holds D's 24 words (walk 2b of FX1 on coin 1) then ST-C-01; no K13 text; `own-pass-D` is in no output |
| ms_child_pass_empty | §14.9 items 3-4 | ms_child_pass_check_matches's command with the child stdin then an empty line; again with the child stdin alone (end of input at ST-C-03) | exit 1 each; stderr holds ST-C-03 for D once; stdout holds `seat @0 letter B: child of this root at index <B's index>: matches`, `seat @1 letter D: not a child of this root`, `letter B: matched` and `letter D (seat @1): not a child of this root as read: no words printed`, and no ST-C-04 |
| ms_child_pass_wrong | §14.9 item 4 | ms_child_pass_check_matches's command, the child stdin then `own-pass-X` | exit 1; stdout as ms_child_pass_empty's, with ST-C-04 for D and seat @1 as the line directly after `letter D (seat @1): not a child of this root as read: no words printed` |
| ms_child_pass_default_walk | §14.9 item 2, STOP-6 | (a) `mr child --check --network signet <J1p's card>` (no `--letters`), the child stdin then `own-pass-D`; (b) `mr child --check --network signet <J1's card>`, stdin FX1's words, an empty line, `wrong` twice, then two empty lines | (a) exit 0; no ST-C-03 on stderr; stdout holds K70's line for D (`letter D: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters``); (b) exit 1; stderr holds ST-C-03 for B, then ST-C-03 for D, and later the shipped refusal line (`mr: the root words or passphrase given differ from those used for` … `this root made no seat of this card; ` then T23), then the procedure-end lines |
| ms_child_pass_no_card | §14.9 item 2 | `mr child --network signet --letters D` (no card), the child stdin then `own-pass-D` | exit 0; no ST-C-03 on stderr; D's 24 words, then ST-C-01 |
| ms_child_pass_unchanged | §14.9, B48 | `mr child --check --network signet --letters B,D <J1's card>` and the same without `--letters`, the child stdin | exit 0 each; no ST-C-03 on stderr; stdout holds the two `matches` lines of @0 and @1, and, in the first, `letter B: matched` and `letter D: matched`; no ST-C-04 |
| ms_rr_hot_record_route | §14.2 | J4 as a `--root-record` run: its hand-back with the hot child of FX1's child B as a `hot B 24 <i> <word 1>` block, and J4's hot flags in the shipped hot record route form (K58) filled from that block | exit 0; the card's hot seat key is the block's `hot-key` record for @2; no `engrave this ms1 string` on stderr |
| ms_rr_hot_search_refused | §14.4, ST-RR-19 | J4 as a `--root-record` run with its hand-back's `child B` line and J4's flags unchanged (they hold `--hot-child B:24 --hot @2 --first-hot-child B`, no `--hot-record`), plus B's child words in `--seeds` | exit 1; stderr holds ST-RR-19 for seed B and root 1; no card |
| ms_rr_remint_grown_passphrase | §14.6, ST-RR-17, ST-RR-18, ST-C-15 | J1p's re-mint as J1p's kit re-mint sheet prints it: `mr child --network signet --letters D` (no card) with the child stdin for D's words, then `create` with every input the sheet prints, no `--root`/`--root-record`, `--seeds` B's and D's words, `--passphrase 2=own-pass-D` | exit 0; the re-mint's card strings equal J1p's card's; `mr verify <J1p's card> --network signet --digest <the digest J1p's kit notes give>` exits 0 |
| ms_stop7_at29_text | §14.10, ST-C-05 | the run of `crates/mr-cli/tests/fj2_t21.rs` L88's test on mr master 4e927cc7 (a later card with seat @1 root-made and on no signer of the creator's) | exit as shipped; the line is AT29 (K75) with ST-C-05's span, once; `at this sitting with no passphrase` is in no output |
| ms_stop7_at28_text | §14.10, ST-C-06 | the runs of `crates/mr-cli/tests/w14s1_cli.rs` L1385's test (two roots) and `crates/mr-cli/tests/fj2_root.rs` L156's test (one root) | exit as shipped; the line is AT28 (K76) with both of ST-C-06's spans; in the one-root form `AT28_ONE_ROOT` still follows `deposit anything: `; `export it again with none` and `exported with a passphrase` are in no output |
| ms_stop7_successor_line_text | §14.10, ST-C-07 | the run of `crates/mr-cli/tests/w14s1_cli.rs` L1407's test | exit as shipped; the line is K77's with ST-C-07's span; every other line as shipped |
| ms_stop7_refuge_regrow_text | §14.10, ST-C-08 | the run of `crates/mr-cli/tests/w14s2_cli.rs` L2020's test | exit as shipped; the warning is K78's with ST-C-08's span; the `; and … with root <m>'s plate` tail as shipped |
| ms_stop7_procedures_text | §14.10, ST-C-09 … ST-C-19 | `mr procedure <name>` for each of "Choosing a root passphrase", "When a day-0 check fails", "Restoring from the root plate", "Re-minting a lost card", "Recovery without mr", "Rehearsing the root", "Rehearsing a seed's passphrase", "An heir spending", and `mr --help` | exit 0; each page equals the spec's section (`SPEC_refugium_mr1.md` §5c) with the spans of ST-C-09 … ST-C-19 that belong to it applied, whitespace-normalised; none of those spans' old text occurs in the page or in `mr --help` |
| ms_stop7_first_card_unchanged | §14.10, B49 | the `create --root -` first-card runs of `fj1_base/runs.json` and `fj2_base/runs.json`, and `mr procedure` for "The first sitting" and "When create refuses a root" | every line equals the shipped golden, but the passphrase line (ST-C-02) and a words end (ST-C-01), E79; K44, K46, K47, K63, K66, K67, K68 print as shipped; the two pages equal their shipped text |

## 19. Existing tests and goldens that change

Phase 0 (`create --root-record`, §14), on mr master 4e927cc7:

- `crates/mr-cli/tests/fj2_root.rs` L51 (`fj2_flag_root_first_card_needs_root`, K62): the held text
  `the following required arguments were not provided:\n  --root <->` reads
  `the following required arguments were not provided:\n  <--root <->|--root-record <file>>`
  (§14.1's group; its comment's "naming `--root`" reads "naming the root-source group").
- `crates/mr-cli/src/create.rs`: `--root-first-card` (K56) and `--accept-grown-cosigner` (K57)
  require the group `root_source`; `--addendum-to`'s `conflicts_with_all` (K60) gains
  `root_record`; `--root-record` conflicts with `root` and `supersedes`. No other printed text of a
  run without `--root-record` changes: the whole `cli_tests` suite is the check; a test outside
  this list that changes is a miss of this list (STOP and report, never edit the test to pass).
- The `mr create --help` tests (`fjf_create.rs` L204, `fj1_add.rs` L1990-2008, `fj1_succ.rs`
  L1446-1456) hold other flags' lines: unchanged; the help gains ST-RR-14.
- `design/TRACE_mr_v0_1.md`: no row quotes K62's text; `trace-quote-check.py` is unaffected (no
  shipped spec text is edited; E84 is an erratum).
- ST-RR-15 … ST-RR-18 print only in a `--root-record` run: no test or golden of a `--root -` run
  changes (K63, K66, K67, K68 keep their text there).
- `mr child` (§14.9, E85, E79's ST-C-01): `crates/mr-cli/tests/fi3_root_child.rs` L67 `WORDS_END`
  -> ST-C-01 (E79); `crates/mr-cli/tests/w14s2_cli.rs` L1778, L1785, L1789: `lacks(…, "these words
  carry no passphrase")` stay true; also assert `lacks(…, ST-C-01's first 30 bytes)` (no change of
  meaning). A run with a card that asks a letter (§14.9 item 2) now prints ST-C-03 on stderr and
  reads one more stdin line, the end of input reading as empty, so its stdout and exit code are
  unchanged: this spec's author found, by grep on mr master 4e927cc7, no test that asserts the
  whole stderr of a `mr child` run with a failing letter or the stdin it leaves unread; the
  `cli_tests` suite run unchanged is the check (a test outside this list that changes is a miss of
  this list: STOP and report, never edit the test to pass). `api_parity.rs` compares `mr` with the
  library through the same `child` code: unchanged.
- `design/TRACE_mr_v0_1.md` rows quoting Q15 and Q16 (L5887 quotes Q16): the spec text they quote
  is unchanged (E79 and E85 are errata), so `trace-quote-check.py` still passes.

- B49, STOP-7 texts (§14.10), on mr master 4e927cc7: AT28 (K76): `crates/mr-cli/tests/fj2_root.rs`
  L156, L550, L1497 and `crates/mr-cli/tests/w14s1_cli.rs` L1385 hold the whole text: -> ST-C-06;
  AT29 (K75): `crates/mr-cli/tests/fj2_t21.rs` L88 -> ST-C-05; the successor line (K77):
  `crates/mr-cli/tests/fj1_guard.rs` L206 (`g_successor_rehearsal_head`, which `fj3_kits.rs` uses) and `crates/mr-cli/tests/w14s1_cli.rs` L1407 (`k_rehearsal`, its own literal, which `fj2_t21.rs` uses) -> ST-C-07; `crates/mr-cli/tests/fj3_kits.rs` L355 `G_RS_REHEARSAL_BASE`
  is the frozen J3 base's fold-J form of that line (the base holds SHA-256 hashes, L590-597):
  unchanged; `g_unstage1` reaches ST-C-07 through `g_successor_rehearsal_head` (`fj1_guard.rs`
  L206) only; the regrow warning (K78): `crates/mr-cli/tests/w14s2_cli.rs`
  L1685 `RG2_WREGROW`, L2020 `regrow`, L2242 `RG1_WREGROW` -> ST-C-08; the procedures (K79-K89):
  `crates/mr-cli/tests/fi10_pointer.rs` L395 (the loop that holds each `ROOT_PROCEDURES` body equal
  to the spec's section word for word) applies the spans of ST-C-09 … ST-C-19 to the sections they
  belong to and compares those sections whitespace-normalised; the other sections compare exactly, as
  today. `crates/mr-cli/tests/fj1_proc.rs` and `fj2_pages.rs` compare `mr procedure`
  and `mr --help` with the constants: unchanged by construction (the `cli_tests` suite is the
  check). The tests that compare a page or the help with the spec's section word for word put each
  section a span touches in its phase-0 form (`c8_body` and `c8_block` in
  `crates/mr-cli/tests/w1p0_stop7_texts.rs`: the held body, once it equals the spec's section with
  its spans applied, whitespace-normalised): `fj3_pages.rs` L603, `fh_items.rs` L539,
  `fi10_pointer.rs` L313 and L1099; `w14s1_cli.rs` L723 holds K87's step 1 -> ST-C-17; AT28's command
  (`crates/mr-cli/tests/fj2_common/mod.rs` L1439, `at28_command`) is its first span beginning
  `mr child ` (ST-C-06 puts the span `mr child` before it). `design/SPEC_refugium_mr1.md` and `design/PROCEDURES_refugium_root_mode.md` are not
  edited (E86 overrides them); `design/TRACE_mr_v0_1.md` rows L6645, L6652, L6655, L7341 quote the
  unedited spec: `trace-quote-check.py` still passes. No golden `runs.json` holds AT28, AT29 or the
  successor line; the `fj1_base` and `fj2_base` goldens hold one procedure line, the no-`mr` sheet's
  step 5 (K86) in each root run's creator kit notes (`fj1_base` 3 runs, `fj2_base` 9). They are not
  edited: `fj1_guard.rs` and `fj2_guard.rs` map that base line to ST-C-16's two lines (`g_st_c16`),
  as they map W-14 stage 1's lines, and `fj3_kits.rs` puts ST-C-16's lines back to K86's before its
  hash (`g_unstage_c8`, `run/rn` only), its L355 `G_RS_REHEARSAL_BASE` and `tests/fj3_base/kits.json`
  unchanged (grep).

The mr-sitting phases:

- (ST-C-01's tests moved to phase 0, above.)
- `crates/mr-cli/tests/fi6_create_root.rs` (`fi_create_root_passphrase_line_every_root_run`),
  `crates/mr-cli/tests/fi7_kits.rs`, goldens `crates/mr-cli/tests/fj1_base/runs.json` (3 lines) and
  `fj2_base/runs.json` (9 lines): the passphrase line -> ST-C-02 (E79).
- `design/TRACE_mr_v0_1.md` rows quoting Q15 and Q16: as in phase 0's list; the build changes only
  the tests' expected strings.
- `crates/mr-cli/src/main.rs` -> `src/lib.rs` split: no output change; `cli_tests` unchanged.
- Nothing else prints differently in W1 (W1-R changes the callers, §13.4).

## 20. Errata

mr spec errata are E79-E86 in `design/SPEC_ERRATA_mr_v0_1.md` (E84: phase 0, `create
--root-record`, with this draft's §14; E85: phase 0, `mr child`'s seed passphrase, §14.9; E86: phase 0, the texts a run cannot tell, §14.10). Errata against other
documents, which this repository does not hold or which are not specs, are written here and
carried by their owners (W2 for rw).

- **E-UI-1 (rw UI spec D15, Q23)**: "Cold seeds are 24 words" gains: "a seed a holder brings to a
  `mr-sitting` session may be 12 or 24 English words (or an ms1 string); a 12-word one is asked
  create's one-time consent (Q4); `mr-sitting` creates only 24-word seeds". Justification: M8
  amended (Brian: existing seeds may be 12 or 24 words), B44 (O5).
- **E-UI-2 (rw UI §4.6.3 item 3 and step 2, Q24; rw S4C L150)**: one seed may fill
  several seats. A person may hold several keys in the same role, each with its own seed.
  The numbered names of §8.2 distinguish those seeds before their letters are read.
- **E-DN-1 (`design/DESIGN_w14_refugium_roles_seeds.md` L2344 role chips, L380 gift token)**: gift
  excised. Justification: B23. DN §3.6's Sitting file contract and §2.8 "a grown seed carries no
  passphrase": superseded by this spec (§5-§7) and B29.

- **Note errata (rw §W2-25 E-W2-11; Brian 2026-11-17)**: B42 is superseded: a brought parent's phone wallet seed is brought and its index found in the sitting. `design/DESIGN_refugium_os.md` §2.4, Hot child row: "… or, for a brought parent, the child its holder brings, its index found in the sitting"; §2.11: no floor for a brought parent.
- **E-SIT-1 (this spec §4.3 lines; W1 build STOP-B1 Q1; architect 2026-11-18)**: §4.3 gains the line each ST-PLAN text names. Justification: §4.3's heading said "`line` = the line named" and no text named one; the number is printed, so it is fixed here: the line whose value is refused, the later of two for a repeat, the block's first line for a missing one (§4.1's ST-FILE-06; phase 0's ST-RR-05 form c names a `letters none` root by its `root` line likewise).
- **E-SIT-2 (this spec §4.3 order; STOP-B1 Q2; architect 2026-11-18)**: §4.2's ST-PLAN refusals run with the grammar, §4.3's after it in item order; a wrong-coin `hot-path` is ST-PLAN-23. Justification: §4.2 lists those refusals as value rules (its "Values"), §4.3 is "after the grammar"; the shipped I2 reader checks values block by block after the block's structure (`handback.rs` `parse_hot`, `text::walk_block`); §4.2 ties `<c>` to ST-PLAN-10 for `seat` and `hot-seat` only, and ST-PLAN-23's text names the coin.
- **E-SIT-3 (this spec §2.2, §6; STOP-B1 Q3; architect 2026-11-18)**: `payload::write` returns `Result` and refuses a bad title with ST-FILE-09, as `payload::parse` does. Justification: row `ms_payload_titles_fit` requires `write` to refuse, which §2.2's `-> Vec<u8>` could not; an `Err` is testable and the one rule serves the writer and W6's reader, so `sit` cannot write a payload W6 refuses.
- **E-SIT-4 (this spec §18.1; FOLLOWUPS `w1-plan-r1-m12`; architect 2026-11-18)**: the plan fixtures' `plan-id`s. Justification: §18.1 left them open; distinct values, none equal to another fixture's (`0000000c`, `3f9a0c1e`, J1's `00000001`).
- **E-SIT-5 (this spec §2.1, §19; build STOP-B2; architect 2026-11-18)**: `cli_tests` unchanged means every output test; the source scans that name the moved file (m12_fold_e45 L314, m13a_fold_r5 L849, L860) follow `finish` and `install_panic_hook` into `lib.rs`. Justification: §2.1's own move of main.rs's items into lib.rs forces those three scan values.
- **E-SIT-6 (this spec §15 ST-START-06; W1 build question 1; architect 2026-11-18)**: on the start screen a `hot ?` plan's phone wallet seed reads `Phone wallet seed (<person>), from brought seed (<person'>, <role'>)` (the `hot-parent` line's name and role, with ` <n>` after `brought seed` if §8.2 numbers that key); every later ST-NAME-05, the phone wallet screen's included, has `from seed <L>` with the letter read at §8.1 step 2. Justification: the parent's letter is the top 4 bits of words not yet typed (§8.2), and its key's start-screen name is ST-NAME-03, which this line reuses.
- **E-SIT-7 (§4.2 `hot-taken`; build reading 1; architect 2026-11-18)**: letters A-P, strictly ascending, no repeats. Justification: `letters`' rule, with A allowed because a child's letter can be A; mr-gui (W2) writes the line to it.
- **E-SIT-8 (§4.1; build reading 2; architect 2026-11-18)**: a bare `<key>` where a value is due is ST-FILE-09, `<key> <value>` the key alone. Justification: it is a bad value, not an unknown line; the reason names the key's rule.
- **E-SIT-9 (§6 `ms1`; build reading 3; architect 2026-11-18)**: I3's ST-FILE-09 for `ms1` prints `ms1` without the value. Justification: the value is a secret (RS Q5: kept from output where it costs nothing).
- **E-SIT-10 (§7; build reading 4; architect 2026-11-18)**: a second block in I8 or I9 is ST-FILE-07, as in I3. Justification: §7's grammars are one block; I3's rule is the spec's own.
- **E-SIT-11 (§3.1; build reading 7; architect 2026-11-18)**: `mr-sitting`'s usage errors are clap's rendered errors. Justification: `mr`'s E47 message builder (`mr_cli::common::clap_message`) prints `mr`'s own verb usage lines (`verb_usage` reads `mr`'s `Cli`), which would name the wrong program and flags; quoting the typed value was a secret-handling follow-up, closed 2026-12 (secmn row w1-clap-errors-echo-typed-value): §3.3 step 1 now prints `clap_message`'s allowlisted text, naming a value by position.
- **E-SIT-12 (§3.7; build reading 8; architect 2026-11-18)**: end of input: `sit` stops at any ST-UI-01, the start's included; ST-NET-04/05 read it as a refusal; `verify`, `root` and `child` go on at ST-UI-01. Justification: §3.7's rule is the session's; ST-NET-06 is §3.4's answer to "anything else"; the three runs without a session have no wipe and their next read meets the same end.
- **E-SIT-13 (§13.1, §15 ST-D-16; build reading 9; architect 2026-11-18)**: ST-D-16's `<n>` counts non-whitespace characters from 1. Justification: `mr root`'s `RootCoinsCharacter`/`RootDiceCharacter` count so (`crates/mr-codec/src/root.rs`, the `position(…) + 1` over the whitespace-free input).
- **E-SIT-14 (§13.1; build reading 10; architect 2026-11-18)**: `--from dice-hand` checks ST-D-16, then the counts, then all-one-digit; no rolls is ST-D-07 with 0 and 0. Justification: a roll's bits are known only once its character is valid; `mr root` ends a run on an empty draw with its count refusal, as this does.
- **E-SIT-15 (§3.3 item 4, §3.5, §15; build reading 13; architect 2026-11-18)**: ST-FILE-11 (a plan or hand-back that cannot be read) and ST-START-11 (the lock cannot be taken), exit 2. Justification: the builder's texts were not the spec's; ST-FILE-11 has `create`'s ST-RR-01 wording for the same hand-back (`cannot read the file: <os error>`).
- **E-SIT-16 (§3.3 item 4; build reading 14; architect 2026-11-18)**: ST-START-08 and ST-START-09 come right after the plan is read, before ST-START-03, -04 and -07. Justification: they depend on the plan and the flags alone, and ST-START-09 makes a `--closing-out` refusal moot (one fix for the holder, not two).
- **E-SIT-17 (§11.2 step 1, §15 line mode; build readings 18, 19; architect 2026-11-18)**: the words screen's layout and the closed list of a key's screens. Justification: the spec said "four columns" and "a T text that starts a screen" without either; the builder's layout is kept, and §11.2 step 2's "the screen is cleared" makes the check a screen of its own, so ST-PL-03 is named.
- **E-SIT-18 (§11.2 step 5; build reading 20; architect 2026-11-18)**: another answer to ST-PL-09 asks it again, with no ST-UI-02. Justification: ST-PL-09 is no y/n question; its own text lists the answers, as ST-CL-01 does (§8.7).
- **E-SIT-19 (§15 ST-PL-10; build reading 21; architect 2026-11-18)**: `<the keys it covers>` names the blocks §5's `verified` rule lets the plate cover. Justification: the fill had no form; a root's plate covers the root and its grown keys (§5).
- **E-SIT-20 (§15 ST-END-03, ST-END-04; build reading 23; architect 2026-11-18)**: the stop's text is ST-END-04 once I2 is written; its clause `the closing check was not run` only when one is due and its result is not written. Justification: printed at ST-END-01, or for a plan with no `hot` block, the clause was false.
- **E-SIT-21 (§11.2 step 1; build reading 25; architect 2026-11-18)**: a failed I3 write shows ST-PL-01b, after ST-HARD-01, with the earlier plate's payload wiped. Justification: ST-PL-01 says I3 holds this plate; after a failed write it held none or the previous plate's.
- **E-SIT-22 (§9.4; build readings 27, 28; architect 2026-11-18)**: which prompt a pills refusal returns to. Justification: §9.5 says "the prompt again" and pills have three; a whole-bits refusal cannot be fixed by one part.
- **E-SIT-23 (§8.2; scan for S14-S15; architect 2026-11-18)**: what makes an input an ms1 string and the order of ST-BR-02, -03, -04. Justification: §8.2 listed the refusals without an order; mr's own `is_ms1` is the test.
- **E-SIT-24 (§11.2 step 4, §11.3; scan for S14-S17; architect 2026-11-18)**: a brought key checked from its own backup is titled `SEED <L>` in the check texts, is compared with itself only, and ST-PL-09's `e` makes its plate. Justification: the texts need a `<TITLE>` and §11.3 has no step 1 for `e` to return to.
- **E-SIT-25 (§11.1; scan for S17, S19; architect 2026-11-18)**: the layout of ST-PL-13's and the phone wallet seed's screens. Justification: §11.1 named their texts without an order.
- **E-SIT-26 (§8.7, §15 ST-CL-07; scan for S21; architect 2026-11-18)**: a failed I9 write retries as I2's does. Justification: §8.7 had no failure path.
- **E-SIT-27 (§12.3, §15; scan for S23; architect 2026-11-18)**: verify's result texts print as shown; the `<block>` forms of ST-V-05, -07, -08; ST-V-04's root letters; a creator's grown key is no candidate. Justification: the fills had no form and §15's prefix sentence contradicted ST-V-05/06.
- **E-SIT-28 (§12.1, §15 ST-V-09; scan for S23; architect 2026-11-18)**: end of input in `verify` is ST-V-09, exit 1. Justification: E-SIT-12 left it to S23; a silent exit 1 could not be told from a mismatch.
- **E-SIT-29 (§3.7; scan for S25; architect 2026-11-18)**: the TUI reads answers as line mode does. Justification: §3.7 named the input line but not its keys; one reader serves both modes.
- **E-SIT-30 (§15 line mode, §11.1, the plan's root transcript row; build resume 5 question (a); architect 2026-11-18)**: a root sitting prints its screens in §8.1's order: the root's draws and passphrase screens, the keys' passphrase screens, then the plates in §11.1's order, so the root's plate and its check (ST-PL-03, ST-PL-15 for the root, ST-PL-16 per grown key §10 asks) come before a creator's grown key's ST-PL-13 screen; ST-PL-15 and ST-PL-16 carry the asked key's ST-NAME in their own text and no second prefix. Justification: the plan's list put ST-PL-13 before ST-PL-15 and ST-PL-16, against §8.1 step 6 and §11.1.
- **E-SIT-31 (§8.3, §10; build resume 5 question (b); architect 2026-11-18)**: a root's draws screen shows `mr root`'s whole prompt line and ends at the first empty line; its passphrase screen is ST-PP-01, ST-PP-03, K11, the K12 line; `mr root`'s HISTORY_OFF_LINE (ST-START-05 printed it) and `--letters none` warning (mr-gui chose the letters) are not printed; a grown key asked no passphrase prints nothing before its plate. Justification: §8.3 cited the prompts with `…` and §8.4 named a screen with no text.
- **E-SIT-32 (§11.2 step 4; build reading 35; architect 2026-11-18)**: a brought key whose ST-PL-12 is not yet answered counts as a plate with a payload (ST-PL-06); after `n` it is none. Justification: its plate may still be made, so the typed seed is this session's, not a mistyped one (ST-PL-07 would send the holder to re-engrave a correct plate).
- **E-SIT-33 (§3.7; scan for S17, S25; architect 2026-11-18)**: in the TUI a screen whose last text follows its last answer waits ST-UI-01. Justification: the next screen clears it, so K11's warning and the K12 line §10 says are shown would not be seen.
- **E-SIT-34 (§11.2 step 4; scan for S17; architect 2026-11-18)**: a root plate's check compares the root's own fingerprint first, then its grown keys in plan order; a root difference is ST-PL-08 naming ST-NAME-01. Justification: a mistyped root passphrase changes every child, so naming the first grown key would ask the holder to retype the wrong passphrase.
- **E-SIT-35 (§8.5, §11.1, §15 ST-HOT-02; scan for S19; architect 2026-11-18)**: ST-HOT-02 is one line, K9's `Display` with no `mr: `, asked once a session (a second refusal is ST-HOT-03 alone); ST-HOT-06 takes only ST-BR-02, -03 and -04 (an ms1 string is ST-BR-02); the phone wallet plate is `HOT SEED <C>`, the child's own letter. Justification: §8.5 left the second refusal's text and ST-HOT-06's refusal set open, and §11.1's `<L>` read as the parent's letter against §6 and rows `ms_verify_hot_*`.
- **E-SIT-36 (§3.7; scan for S19, S21, S25; architect 2026-11-18)**: E-SIT-33's list made whole (ST-HOT-03, ST-HOT-04, ST-PL-04, ST-PL-05, ST-PL-06), and ST-HB-W1 to ST-END-01 one screen. Justification: each of those texts follows its screen's last answer (or `hot <L>`'s screen has none), so the next clear would hide it; one end screen keeps ST-CL-03/04 in view with no extra Enter.
- **E-SIT-37 (§7.1, §8.7, §15 ST-CI-01; scan for S21; architect 2026-11-18)**: ST-CL-01's answers, I8's refusal order, ST-CI-01's reason form, and the parentage form's lines and questions. Justification: §8.7 said "show its lines" and "Refusals" with no order, stream or prompt rule, and `sit` has no stdout.
- **E-SIT-38 (§3.7, §12.2, §15 line mode; scan for S23, S25; architect 2026-11-18)**: `verify`'s order (candidates, selector, ambiguity), its passphrase prompts and names, no ST-UI-03 in its TUI, and its results after the restore. Justification: ST-UI-03 names a session and a plates file `verify` has not, and a result printed on the alternate screen is erased when the TUI ends.
- **E-SIT-39 (§3.7; scan for S25; architect 2026-11-18)**: what a TUI screen shows, what prints before the TUI and after its restore. Justification: §3.7 named a screen's parts but not where answers, refusals, E texts and ending texts go.
- **E-SIT-40 (§9.2, §15 ST-D-02; scan for S25; architect 2026-11-18)**: the live dice screen's lines and its one status line. Justification: §9.2 named ST-D-02 … ST-D-06 but not where or for how long each shows.
- **E-SIT-41 (§9.2, §15 ST-PL-17; scan for S25; architect 2026-11-18)**: ST-PL-17 is shown when the words screen opens, `b` toggles it, and word 1, word 2 (a root) and word 24 name their letter, mask and checksum bits. Justification: ST-PL-17's form had no source for the bits no roll made, and no start state.
- **E-SIT-42 (§21 item 15; scan for S30; architect 2026-11-18)**: the manual page's form, its one paragraph and its closed list of texts. Justification: item 15 named the page's parts but left its prose and its list of texts to the builder.
- **E-SIT-43 (§8.5, row `ms_sit_hot_taken_read_letters`; build resume 6 S18 question; architect 2026-11-18)**: the taken set is `hot::taken(plan, read) -> BTreeSet<u8>` of nibbles. Justification: the row named a unit `taken` with no module, arguments or type; `search_above` takes nibbles, and a pure function of the plan and the read letters is testable without a session.
- **E-SIT-44 (§18.2 row `ms_verify_grown_mismatch`; build resume 8 S22 question; architect 2026-11-18)**: the row checks key D, a grown key with a plate, against seed D grown from root 1 with another root passphrase. Justification: its key B is a creator's grown key, which has no plate and is no candidate (§11.1, §12.3, E-SIT-27), so B's words give ST-V-06, never ST-V-04's grown form; the plate-bearing grown key D has no passphrase to mistype, so the mismatch is another seed D.
- **E-SIT-45 (§3.5, §3.7, §15 ST-LINK-01, ST-RAM-01, ST-START-01; whole-diff review s1 I-1, M-5; Brian 2026-11-18; architect 2026-11-18)**: at step 3, a link at the lock file's path is unlinked before the lock is taken (the open then has `O_NOFOLLOW`); at the RAM folder's path a folder of this user is wiped as before (ST-START-01), any other entry (a link of any kind, a file, a fifo, a socket, a device) is unlinked, never followed or opened, with ST-LINK-01 in place of ST-START-01; a folder of another user is neither wiped nor used: the runtime folder is not usable (no lock, no stale check, ST-RAM-01 with its new `<why>`). Each ST-LINK-01 printed at step 3, then one ST-UI-01 and one answer line in either mode (the ST-NET-01 mechanism, not E-SIT-36's TUI-only hold); the end of input there is ST-END-03, exit 1, no start screen. Exit codes unchanged. Justification: Brian's ruling ("Remove link, warn that the link existed and this might mean an invalid/malicious actor may be present, require acknowledgement, and move on"), in definite words; mr-sitting never makes a link or a file there, so nothing honest is lost by the unlink, while following it zeroed and deleted another folder's files; ST-START-01 says a session left its plates file, untrue for anything but the folder; another user's folder holds that user's files, which this user's wipe must not zero.
- **E-SIT-46 (§3.5, §5, §7.2, §15 ST-LINK-01, ST-HB-W2, ST-CL-07; whole-diff review s1 I-2 and its STOP; Brian 2026-11-18; architect 2026-11-18)**: every atomic write (I3 `plates`, I2, I9) unlinks a link at `<path>.tmp` (ST-LINK-01), unlinks any other entry there but a folder with no text, fails on a folder there (`<os error>` `<path>.tmp is a folder`), then creates `<path>.tmp` with `O_EXCL`; the one-file wipe of E-SIT-21 unlinks a link at `plates`. Each ST-LINK-01 printed follows the write's success text (ST-HB-W1, ST-CL-06; I3's before the plate's screen), then ST-UI-01 and one answer line in either mode; on the end screen they are its lines (no clear). The end of input there is the stop: ST-END-04 after ST-HB-W1, ST-END-03 before. Exit codes unchanged. Justification: Brian's ruling, as E-SIT-45; `create` + `truncate` on a link at `<path>.tmp` overwrote the file it named and left the hand-back a link to it; a regular file there is an earlier write's leftover (a crash between create and rename), and unlinking it, never opening it, also keeps a hard link's other name intact; a folder cannot be removed without deleting its contents, so the write fails and names the folder, which "fix the drive" can then act on (the review's STOP: ST-HB-W2 named only `<path>`).
- **E-SIT-47 (§3.3, §15 ST-START-08, ST-HARD-01; walk divergences 1, 2) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: ST-START-08 says that neither closing file exists yet, who writes each and that mr-gui's command gives both; ST-HARD-01 names the risk of each failed step and the next step (the mr-sitting-stick on an offline computer), the run still going on (on `main` reversed by E-SIT-63). Justification: the old ST-START-08 sent the holder looking for files that do not exist at start; "goes on" hid the risk and named no step (Brian: "warning should name using the stick and an offline computer").
- **E-SIT-48 (§2.1, §3.3; walk divergence 3) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: hardening is step 4, after the argument parse, the session lock and the input-file refusals, at the first `start::host_checks` call; `--help`, `--version`, a usage error and every refusal of steps 1-3 print no ST-HARD-01. Justification: those paths read no secret (Brian agreed); every subcommand that passes step 3 reads one, so the lock still comes before the first secret.
- **E-SIT-49 (§8.2, §15 ST-BR-12, ST-PP-02; walk divergences 4, 4+, 11) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: a brought seed's screen says, before ST-BR-01, that the plan needs no letter, that the letter is read from the words, and which letters end the session; ST-PP-02 says the passphrase must be the one the seed already uses and that a new one makes another wallet. Justification: the holder asked what letter the seed needs; a `key ?` never has one (ST-PLAN-17); the holder asked whether to give the seed a passphrase, which is no choice.
- **E-SIT-50 (§8.1 steps 2 and 4, §8.2, §10; walk divergence 5) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: a brought seed's passphrase is asked right after its letter (ST-BR-06, ST-BR-10, ST-BR-08's `y`), before the next brought seed and the first root; step 4 prints nothing for an existing key. Justification: at the plan-order turn its holder must still be present, or someone types nothing and the seed's keys are wrong; a clash or a 12-word `n` still ends the session before that seed's passphrase.
- **E-SIT-51 (§8.2, §15 ST-BR-11; walk divergence 14c) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: every word prompt of `sit` and `verify` reads a word by its first 4 letters (letters after the 4th are not read), or by exactly 3 letters that are a list word or begin exactly one; 3 letters that begin several words are ST-BR-11 naming the position; anything else is ST-BR-02. A full mistyped word whose first 4 letters are a list word's is read as that word; one whose first 4 letters are not is refused. Justification: Brian asked for the fill after letter 4 always and after letter 3 when unique; BIP-39 (bip-0039.mediawiki L73) makes the first four letters identify a word, so letters 5 on carry nothing the checksum and the key compare need; correcting inside the first 4 letters would guess (a distance metric can pick a wrong word). `mr-sitting root` and `child` keep `mr`'s reader (parity, §13.3).
- **E-SIT-52 (§8.3, §10, §15 ST-PP-07, ST-PP-08, ST-PP-09; walk divergences 7, 8, 9) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: every passphrase screen confirms its outcome (ST-PP-07 none, ST-PP-08 set) and then waits on ST-UI-01; a root's fingerprint line is the sitting's own ST-PP-09, which drops `mr root`'s compare clause and gives the reason not to write it down. Justification: after an ST-PP-04 mismatch an empty passphrase was silent (Brian: "it should say no password applied"); nothing in a sitting or in mr-gui compares the root fingerprint a holder saw (I2 holds none, §5 L414-417; a `--root-record` run does not print it, §14.6; W2 compares key fingerprints from I2 only), so a compare clause made the holder write it down, which Q8 forbids.
- **E-SIT-53 (§8.3, §8.4, §15 ST-GR-01; walk divergence 10) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: a grown key that §10 asks no passphrase has one screen at its turn: ST-NAME-04, ST-GR-01, ST-UI-01 (the TUI's wait; line mode reads no line). Justification: the start screen listed it and the holder never saw it made.
- **E-SIT-54 (§11.2, §15 ST-PL-01 … ST-PL-10, ST-PL-18, ST-PL-19, ST-HARD-03; walk divergences 13a-13e, 13g, 13h, 15b, 15c) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: the plate screen says what the words and the ms1 string are, that they are secrets and what they make, that paper or steel is fine and what the plates file is for; every plate text names whose plate it is and quotes its title (`<PLATE>`); ST-PL-03 says one of the two forms, not both, and which passphrases are asked next; a failed I3 write is ST-HARD-03. Justification: Brian's walk read `engrave plate KEEP; DO NOT LOAD now` as a sentence, read ST-PL-03 as "the ms1 string of 24 words", and typed a non-empty answer at the root's passphrase prompt that he did not know was coming.
- **E-SIT-55 (§11.2 steps 3 and 4, §15 ST-PL-07, ST-PL-20; walk divergence 14b) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: a typed plate that §8.2 refuses gets ST-PL-20 with the refusal's reason and position; another seed's words get ST-PL-07 naming the first word that differs. Justification: Brian asked to be told where the error was or that words were missing; positions echo nothing typed.
- **E-SIT-56 (§8.5, §15 ST-HOT-04; walk divergence 12) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: ST-HOT-04's form (a) says the phone wallet seed is a BIP-85 child of seed L, the first whose letter is free, and what it is for; form (b) on the `hot ?` path says the typed words are that child. Justification: Brian: "should say more clearly the phone wallet seed was calculated via BIP-85 somehow to get a free letter".
- **E-SIT-57 (§15 ST-M-01; walk divergence 6) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: ST-M-01 says in one clause each what hand-checkable and hashed dice mean; the offline glossary is FOLLOWUPS `w1-walk-glossary`. Justification: the terms meant nothing to Brian at that step; one clause on the screen costs the holder no command, a glossary subcommand costs a new verb, its manual lockstep and its rows.
- **E-SIT-58 (§8.7, §15 ST-CL-01, ST-CL-02, ST-END-01 … ST-END-04; walk divergences 17, 18) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: ST-CL-01 says mr-gui runs on this computer, what the check proves, why it needs both programs, that `ready` and `later` are words to type and what `later` costs; ST-CL-02 and the end texts say what was written where, that the plates file and the seeds in memory are wiped and the next steps in order, with no unexplained word (no "parentage check", "closing checklist" or "gloss"; SEEDS_YOU_HOLD is said where to type). Justification: Brian: "That makes almost no sense to me...why the back and forth? what am I supposed to type later?" and "The end screen needs rewording too".
- **E-SIT-59 (§11.2 step 1's layout; walk divergence 13f) (Brian's walk 2026-11-18, status/walk-mr-sitting-w1-2026-11-18.md; architect-w1-walk 2026-11-18)**: the ms1 string is laid out at most 10 groups to a line. Justification: the stray "see" line Brian saw is the last group of root 1's ms1 string (`… sm2p see`; 19 groups, 93 characters on one line at 69fca21dc), wrapped by his terminal onto a line of its own; two lines of at most 49 characters fit an 80-column terminal, and the typed check joins lines (§8.2).
- **E-SIT-39 worded (build resume 9 S25 reading 2; architect 2026-11-18)**: a multi-line answer's lines leave the TUI screen when its input ends; a one-line answer stays. Justification: E-SIT-39's sentence read both ways; the built reading shows typed words for less time and costs no step.
- **B51 widened (rw §W2-25 E-W2-9; Brian 2026-11-17)**: the root holder's grown emergency key (role `creator`, person = its root's `person` followed by `-emergency`) is asked its own passphrase, like the Creator's own grown key (§8.4, §10); every other exclusion of B51 stands.
- **E-SIT-60 (§4.2, §4.3 item 5, §15 ST-PLAN-28 and ST-PLAN-29, §18.1 `plan-hotq.txt`; Brian 2026-11-19, the `hot <L>` form coordinator 2026-11-19, FIX_hot_parent_heir)**: a plan's phone wallet parent is never an heir, whichever form names it. A `hot ?` plan's `hot-parent` role is creator, cosigner or executor; `hot-parent <name> heir` is ST-PLAN-28, a §4.2 value rule, exit 2. A `hot <L>` plan whose key L has `role heir` is ST-PLAN-29, a §4.3 item 5 check right after ST-PLAN-21, exit 2. Justification: `mr create` refuses an heir role that lists the hot child's parent (`HotParentHeir`, `check_hot_parent_roles`), whatever the plan form, so a plan with an heir parent could never get a card; the owner ruled "Then modify plan grammar accordingly", and the coordinator ruled that the `hot <L>` form is refused for the same reason. `plan-hotq.txt`'s dave becomes a cosigner (key and `hot-parent`), the role an heir parent would have taken on the card under the architect's W1T Q1 mapping. Rows `ms_plan_hot_parent_heir_refused`, `ms_plan_hot_parent_other_roles_accepted` and `ms_plan_hot_letter_heir_refused`.
- **E-SIT-61 (§7.1, §8.7, §15 ST-CI-04; mr errata E92; architect 2026-11-20)**: `create`'s printed parentage command carries `--seeds -` (mr E92: seeds are never taken on the command line), so I8 carries the `arg` `--seeds` directly followed by the `arg` `-`, and `sit` puts the seeds value in place of that `-`; ST-CI-04 is refused when no `arg` `--seeds` is directly followed by the `arg` `-` (or by the `arg` `SEEDS_YOU_HOLD`, which an I8 written from an older mr-codec carries and `sit` still takes in its place), text `the closing file has no --seeds -`.
- **E-SIT-62 (§3.5, §15 ST-END-03, ST-END-04, ST-END-16, ST-END-17, ST-END-18; Brian 2026-11-20 "Wording approved", FOLLOWUPS `w1t-signal-fallback-wording`)**: the 5 second fallback of §3.5 (the grace after a SIGINT, SIGTERM or SIGHUP ends while a thread still holds secrets) prints its own end text, not ST-END-03 or ST-END-04, because those say the seeds in mr-sitting's memory are wiped when the fallback's `_exit` leaves a thread's seeds live. With no hand-back written it prints ST-END-16 (with ST-END-03's `<replaced>` fill), with one written ST-END-17 (the `<check>` state decides its end: not run, the phone wallet clause; failed, ST-END-04's `the wallet check failed` clause; passed, no clause), and if the session had already printed ST-END-03 or ST-END-04 it prints ST-END-18 only, so no end text prints twice. A failed plates wipe keeps ST-HARD-02, including the texts of the session's own wipe not yet shown. ST-END-03 and ST-END-04 are unchanged for the cooperative stop. Justification: a text that says "wiped" while seeds are live tells the holder a falsehood at the one moment the holder must turn the computer off.
- **E-SIT-63 (§3.3 step 4, §15 ST-HARD-01, ST-HARD-12, ST-HARD-13, ST-HARD-14; Brian 2026-12-03, `memory/codex-merge-rulings-1203.md` Q1-Q4; reverses E-SIT-47's "the run still going on" on `main`; adapted from Astra's 034b8a9e9 (Codex workspace) for the startup half)**: on `main`, a failed hardening step at startup, or the allocator valve's unlock mid-sitting, needs the holder to type `ACCEPT MEMORY RISK` before the next secret is read; a test network warns and goes on as before. ST-HARD-01 ends "For real funds, use the mr-sitting-stick on an offline computer." (no "stop now (Ctrl-C)" and no "mr-sitting goes on", which no longer holds on `main`). Decisions: the phrase is matched as ST-NET-03's sentence; the valve asks once per run even after ST-HARD-12 was consented to; the stop is 130 as ST-NET-06's (the §3.2 table's "1" for ST-NET-06 is stale: the code is `mr_cli::exit_codes::STOPPED`); the refusal text is ST-HARD-14, not ST-NET-06's. `root` and `child` are covered by the startup consent only (their reads are `mr` helpers; FOLLOWUPS `codex-mr-valve-root-child`). Justification: a seed typed where memory may reach swap or a core file is the loss the stick exists to prevent; the holder decides, knowingly.
- **E-SIT-64 (§12.1, §15 ST-V-10; Codex register finding `codex-mr-root-verify`; adapted from Astra's 034b8a9e9 (Codex workspace); coordinator grade 2026-12-03)**: `verify` first refuses a hand-back that does not cover its plan (ST-V-10, exit 1, so a truncated or edited hand-back cannot pass a plate "matching" a block the plan expects elsewhere). The exit is 1 as Astra's and the grade say, a refusal of holder material (§3.2); the §3.2 row for input files (exit 2) holds the plan and hand-back parse refusals, which come first. The check sits in `sit.rs::verify`, after the selector check (ST-V-08 first) and before the network test, so it runs before any prompt; Astra put it at the top of `verify::run`. The expected-children-empty clause of Astra's check is dropped: a parsed plan cannot have it (ST-PLAN-11, ST-PLAN-13).
- **E-SIT-65 (§11.2, §15 ST-PL-03, ST-BR-01, ST-V-01; mr#270, `SPEC_w1t_mr_sitting_tui.md` §T19.9 item S; Brian 2026-12-04 echo ruling, reaffirming 2026-12-03 Q3; coordinator 2026-12-04, the spec follows the build)**: in the TUI the entry of a brought seed (ST-BR-01), of the plate readback (ST-PL-03) and of `verify`'s plate (ST-V-01) is a full-screen form (the W1T `ST-SF` texts, §T15.1) whose field shows each line entered and the line being typed, as entered; only a passphrase is hidden. The form's readback instruction still tells the holder to type from the paper or steel, not from memory, as ST-PL-03 does; line mode prints ST-PL-03, ST-BR-01 and ST-V-01 as written above. The words screen, its review and the QR viewer (W1T §T19.9 item V) leave the screen before the readback form opens, and the readback stays mandatory.
- **E-SIT-66 (§15 ST-PL-19, ST-PL-19b; Brian 2026-12-05, "Allow with warning", `memory/photo-mode-allow-with-warning-1205.md`; mr#274 review s1 I2; architect-mr274-photo-warning 2026-12-05)**: the TUI's seed series reads the private print sheet whole, by `camera` (in memory) or by `photo` (a JPEG or PNG file the holder made, usually with a phone), on every network. Each is a photograph of every seed on the sheet, which ST-PL-19 forbids; ST-PL-19b makes the seed series the one exception. A `photo` file is a copy of every seed, so the series warns before it asks the path and, after every import whose path was given, tells the holder to delete the photo from the phone or camera, its recently deleted album and cloud photo backup, the drive and any computer that copied it (`SPEC_w1t_mr_sitting_tui.md` §T19.10, Erratum E-W1T-10). Line mode offers no seed series and is unchanged. Justification: Brian kept `photo` on every network because it checks every seed of the sheet at once, and on the mr-sitting-stick (whose kernel has no camera support) it is the only whole-sheet path; the warnings make the copy and its deletion definite.
- **E-SIT-67 (§3.3 step 4, §15 ST-HARD-01, ST-HARD-13; mr#274 review round 2 s1 I1 and M3; coordinator 2026-12-05, the spec follows the build)**: before a `photo` or `camera` read of the seed series the sitting asks the kernel, without allocating, whether the decode's working set fits the lock limit (`valve::probe`: an anonymous mapping made and unmapped at once). A refusal is pending: it counts as the valve firing for ST-HARD-01 and ST-HARD-13, so the gate asks ST-HARD-13 and ST-HARD-01 prints above it. `munlockall()` runs only once the read may go on (`valve::commit`: after the phrase on `main`, at once on a test network); a holder who refuses, or gives up the read, keeps every lock until the stop. Justification: the probe lets the holder consent before any lock is given up; the text order of §3.3 step 4 (ST-HARD-01, then the next text) and ST-HARD-13's "warned of above" hold for a pending refusal as for a failed allocation. Row `ms_hard_valve_gate_pending_probe_reports_first`.
- **E-SIT-68 (§12.3, §15 ST-V-11, §3.2; Codex audit 2026-12-05 item mrc-1, coordinator grade `grade-codex-audit-1205` answer 5; `design/FIX_cx1205_mr_verify_hot.md`)**: `verify` gave a verify code for the phone wallet seed's plate when I2's `hot` block recorded a length other than the plate's or a parent other than the plan's. mr-gui carries that length and parent into the card's phone wallet record (`<L>/<12|24>/<i>=<C>`), so the card would regrow another seed. After the keys match, I2's `hot` length must be the plate's and its parent the plan's, else ST-V-11 (exit 1, no verify code). The length binds to I2, not the plan: ST-HOT-02's `y` records the other length (§8.5). On `hot ?` the parent's I2 key is the one covering the `hot-parent` key's first planned seat, as `check_plan_coverage` pairs keys: I2's key order is not checked, so a pairing by position could take another key's letter. The check runs only after a match, so a plate that does not match is ST-V-04 as before; the length's reason comes before the parent's. It stays in `verify::run` (`mr-codec`'s `check_plan_coverage` is unchanged, so no consumer pin moves). Justification: a verify code tells mr-gui the holder checked this plate against this hand-back (§12.4); it must not be given for a hand-back whose phone wallet record does not regrow the plate's seed.
- **E-SIT-69 (§3.3 step 4, §3.2, §13.1, §13.2, §15 ST-HARD-13, ST-HARD-15; secret rows `codex-mr-valve-root-child` and `mra1205-ver6`, coordinator architect 2026-12-07 Q2; `design/FIX_rootchild_valve.md`)**: `root` and `child` read their secrets through `mr`'s ask helpers, which had no valve gate, so on `main` a run whose allocator valve fired went on reading the draws, the root and the passphrases with memory unlocked and no ST-HARD-13 (E-SIT-63 left them to ST-HARD-12 only). `mr_cli::common` now runs a pre-read hook first in `ask_until_empty` and `ask_secret`, before the prompt and before echo is turned off; `mr-sitting` sets it to the valve's consent in `root` and `child`, and `mr` sets none (no `mr` text changes). The consent is ST-HARD-13 unchanged, once per run; a refusal is a typed stop (130), the end of input 2, as `Session::valve_gate` maps them. The stop text is ST-HARD-15, ST-HARD-14's words under `mr`'s error prefix (`mr: `), since `mr`'s failure line would print ST-HARD-14 as `mr: mr-sitting: stopped: …`. This reverses E-SIT-63's "`root` and `child` are covered by the startup consent only". Justification: after the valve fires a mainnet secret must not be read without the holder's consent, whichever subcommand reads it.
- **E-SIT-70 (§3.5, §12, §13, §15 ST-END-01 … ST-END-04, ST-END-12, ST-END-16, ST-END-17, ST-END-19; DESIGN_refugium_os.md E-OS-1.5, E-OS-1.8; Brian 2026-12-01 M10, P-6; architect 2026-12-07 A1-1 … A1-3; FOLLOWUPS os-memlock-bi-4)**: every catchable termination signal (§3.5's list) goes through the cleanup; `verify`, `root`, `child` and `restore-sheet` install the same handlers before step 4, a signal is their stop (a pending read returns as an end of input, `verify` prints ST-V-09; nothing else is printed: no result, no end-of-input refusal; the run ends by the signal; no ST-END text); a signal that ends their read at ST-HARD-12 or ST-NET-02 … ST-NET-05 prints nothing more either (not ST-HARD-14, not ST-NET-06), while `sit` and `practice` print ST-END-03 then ST-END-19 there. The session drops every secret buffer and waits for live closing-check runs within 5 seconds of the stop before its report; runs still live then give ST-END-16 or ST-END-17 in place of ST-END-03 or ST-END-04. ST-END-01 … ST-END-04 say "mr-sitting's memory"; their plates-file clause prints only when a plates file was written and wiped without error, and so does ST-END-16's and ST-END-17's (E-SIT-62's texts change); ST-END-19 follows every post-cleanup report.
- **E-SIT-71 (§3.2, §3.3 step 4, §15 ST-HARD-05 … ST-HARD-12, ST-HARD-16, ST-HARD-17; DESIGN_refugium_os.md E-OS-1.2, E-OS-1.3, E-OS-1.8; Brian 2026-12-01 Q7, P3; architect 2026-12-07 A2-1 … A2-3; Brian 2026-12-08; FOLLOWUPS os-memlock-bi-2, os-memlock-bi-3)**: the memory modes. Default mode (no `--best-effort-memory`): a failed initial lock asks ST-HARD-05 on a test network and ST-HARD-12 on `main` (its phrase makes the run best-effort); stdin not a terminal: ST-HARD-09, exit 32, on every network, before ST-HARD-12; under a held lock nothing is unlocked: E-OS-1.3's reserve and stop (ST-HARD-07 in `sit` and `practice`, ST-HARD-11 in `verify`, `root`, `child` and `restore-sheet`; exit 32); a refused `photo` or `camera` probe refuses that read alone with ST-HARD-16 and the session goes on (ST-HARD-17 in the creator read-back and the scan batch; `restore-sheet --photo`: ST-HARD-11, exit 32); a signal at ST-HARD-05 prints ST-HARD-09 and ends the run by the signal. Best-effort mode keeps the valve: ST-HARD-06 on a test network, ST-HARD-01 then ST-HARD-13 on `main`. `restore-sheet` takes `--best-effort-memory`. Replaces E-OS-1.2's ST-HARD-05 and ST-HARD-06 on `main` (Brian 2026-12-01).
- **E-SIT-72 (BW SI-7d, SI-PHOTO; W1T ST-SF-09, ST-SW-01b, BW SI-10; MRS §15 ST-HARD-18; walk qr3 2026-12-12 W5, W6, W7, W9; FIX_walk_qr3_backups_1212)**: on the approval -2 route the seed read-back shows E-SIT-65's seed form (W6); the record screen of a paper copy offers P, one seed's printed page (W5); the public items can be printed, one page per kit, and are read back from the printed page (the first try may be skipped, receipt state "printed-not-read-back", BW D28), each extra key plate on a page of its own (W7); the recovery sheet is offered only when its photo check fits in locked memory (W9, ST-HARD-18).
- **E-SIT-73 (W1T ST-W-01d, §T19.11 item 6; BW SI-7d P, SI-PHOTO, SI-10, E-29; FIX_mr_print_purge; secret moh-arch-print-spool-copy)**: every note that told the holder to clear the printer's queue after a seed was printed now says that the print system (CUPS) keeps each printed page as a file on this computer's disk for a day (cupsd.conf(5) PreserveJobFiles, default 86400), that clearing the queue does not remove it and that this program cannot check that file, and gives the purge: lpstat -W all -o, then cancel -x <job> for each of your jobs it lists. The notes are the seed page's note (SI-7d P), the seed series' print line, ST-W-01d's four forms, SI-10's printer line, which now also shows after SI-PHOTO printed the recovery sheet (its own lead, and its left form names creator-recovery.html), and the creator recovery sheet's viewer line and SI-PHOTO's viewer line, which had no print note. Texts: FIX_mr_print_purge section 3.
- **E-SIT-74 (BW SI-6, BW 3.2 stop texts, RF-M10; FIX_mr_daybreak_d1; Daybreak MR-02, MR-03)**: on the approval -2 route, the wallet check (SI-6) also fails when the finalized result's card (core.card) is not, string for string and in order, the I8 cards of the closing input it checks: it says "The finalized wallet card does not match the card supplied for its check." before the SI-6 fail texts, and the sitting ends as on any SI-6 failure (SI-STOP-B, exit 2; no hand-back, nothing delivered). The two stage-B stops that printed the fixed SI-STOP-B text, the SI-6 failure and the unreadable kit inventory, now print the stage-B text of BW 3.2's stop rule: its wipe sentence is replaced when the stop beat the wipe, and the SeedHammer clause is added when one applies.
- **E-SIT-75 (§3.3 step 4, §15 ST-HARD-07, ST-HARD-08, ST-HARD-10, ST-HARD-11; DESIGN_refugium_os.md E-OS-1.2, E-OS-1.10 item 7; FIX_mr_daybreak_d2; Daybreak MR-01; FOLLOWUPS os-memlock-bi-7)**: strict mode is built. mr-sitting is in strict mode when `stat` of `/etc/mr-sitting/strict-memory` succeeds or fails with any error but `ENOENT`; then step 4 takes `mlockall(MCL_CURRENT | MCL_FUTURE)`, a failed lock prints ST-HARD-08 and exits 32 before any secret is read, `--best-effort-memory` prints ST-HARD-10 and is ignored, mr-sitting never unlocks, and ST-HARD-07's and ST-HARD-11's `<next>` take their stick forms. An unmarked host is unchanged. ST-HARD-08's and ST-HARD-10's rows drop "built with FOLLOWUPS os-memlock-bi-7".

E-SIT-73 … E-SIT-85 apply to an approval whose policy is owner-heir, except where an entry says "every policy". A policy is owner-heir when it has exactly one `preset` or `template` line (a second refuge is another wallet) and that line, without the spaces around it, is `preset owner-heir` or is `template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(<N>))))` with <N> digits only, no leading zero, from 1 to 499,999,999: the same wallet with another heir date (FIX_pq_protect_v0_1). A `-tr` form, another seat order, a time lock or an `older()` is not. The template form counts only when the approval has "owner_heir": true, which Refugium Wallet writes for it; an approval without the mark keeps the route it was approved with: it is owner-heir when any of its policy lines is `preset owner-heir`. "owner_heir": false, which Refugium Wallet writes for `preset owner-heir` beside a second refuge, is never owner-heir. mr-sitting sends "owner_heir": true in each request to mr-finalize-sitting; the finalizer refuses an approval with the mark when the request lacks it, before any seed is made. Their source is the minimal owner+heir brainstorm (coordinator `brainstorms/minimal-owner-heir-2026-12-13.md`, D1 … D12, A1 … A6); their exact texts, order and tests are in refugium-wallet `design/SPEC_minimal_owner_heir.md` (branch `spec/minimal-owner-heir`), cited below as MOH. Draft: every STOP there (MOH §0) is ruled (Brian 2026-12-13), and the create-journey walk (W-1 … W-32) and the restore walk (RW-1 … RW-21, with the architect's 16 rulings of 2026-12-14) are folded; the build starts after the heir walk.

- **E-SIT-73 (§8.1 and kit day K3 order; MOH §3.2)**: the sitting runs MOH's order B1 … B14: the tip check before the start screen (on this route only), one start screen listing every secret backup, randomness and dice, one "made and checked" screen, one backup-form question (and one more, words or ms1 string, when copies are by hand), then one backup at a time in a fixed order (root 1, seed B, seed C), each made and read back before the next and then confirmed on a screen that names what was checked and lists the status of every item, the owner's and the heir's seeds shown as CompactSeedQR (each with a "load later" key), the recovery-sheet offer, one deliver screen and the end. Brian: "I expect the user to be told to confirm date and blockheight before we get to this step" (W-7); "I expect confirmation that something was confirmed and to be told what that something was before moving on" (W-19). Brian: "All secrets done at the same time" (D6).
- **E-SIT-74 (§10, §15 passphrase rows; `SPEC_offline_sitting_finalization.md` "Ask explicitly whether each eligible seed uses a BIP39 passphrase")**: no passphrase question is asked unless the GUI turned one on for that seed (MOH STOP-2); the heir's seed may have one (MOH STOP-4). Brian: "Q4: that's a great idea" (D4: a seed has a passphrase only if the holder turns it on in the GUI). Root 1 is never asked; a switched-on seed's passphrase is asked after the sitting's last roll, before the wallet is made (MOH B5p).
- **E-SIT-75 (§11, §15 ST-PL-02 "written or engraved correctly?")**: the read-back follows the record screen at once; a match goes on with no Enter (MOH B8, B9). Brian: "I agree a2-a6" (A3).
- **E-SIT-76 (BW SI-7a, SI-7b, SI-7c; §11)**: no inventory screen, no root label plate or md1 card question, one paper-or-steel question for the whole sitting, Enter = a backup page on the sitting's screen, to photograph or print (MOH B7, B8, E-SIT-82); by hand the holder copies the 24 words or the ms1 string (MOH B7h); a seed's page carries a second QR, the CompactSeedQR, only when the approval's `configuration.sitting.words_qr` is true (MOH A4); root 1's page never does (E-SIT-84). Brian: "Backup form should be user choosing, but default to enter for paper and QR code in ms1 format" (D2); "Yes" (A1); "I agree a2-a6" (A2).
- Before keeping the finalized kits, recompute each refuge epoch from its card shape, the approved height and median time, and the default creation lead (30 days). As in the kit builder, use zero when no epoch can receive. A mismatched epoch is an invalid finalizer response even when the seat sets agree.
- **E-SIT-77 (BW SI-7d public items, SI-BAG, SI-8; E-SIT-72 W7)**: the sitting prints and reads back no public item and asks no `sealed`; the GUI's Kits page does both later (MOH §4). Brian: "The sitting should cover the owner for backup and kits can be prepared later in the gui" (D5).
- **E-SIT-78 (new; §8.1)**: after the first checked copy that covers it (paper or hand read-back, or the steel read-back when the form is steel; with both, the paper copy's: its own backup's, or root 1's for a grown owner seed), each signing seed is shown as a CompactSeedQR with its fingerprint, keys `w` (words) and `d` (another fingerprint) (MOH B10, B11). Each shows `l`, "load later": for a grown seed B it makes and checks seed B's own backup now (B8, B9, B9c), for a Drawn seed B it only records the choice; the receipt's `seeds[]` entry of the seed shown gains `"device": "sitting"` (Enter) or `"later"` (`l`), and a grown seed B's own backup is one more `items[]` entry, kind `seed`, state `verified` (the format name stays: no users, and mr and rw ship together). Brian: "I choose option for adding to signing device later which forces me to backup seed B now" (W-20); "Yes if seed grown. if seed is independent then also must insist on backup also, but seedqr on screen is still a good idea" (D10).
- **E-SIT-79 (every policy with an absolute lock; tipcheck texts; `SPEC_offline_sitting_finalization.md` "The user types today's block height and today's date")**: the sitting shows the approval's height and date prefilled, never a Unix time; Enter accepts, `e` asks today's two prompts and the 12-06 doubts, warnings and `KEEP APPROVED LOCKS` stay; each warning's line names its remedy, and `stop` there ends the sitting (exit 130); the approval review line shows dates, never Unix times (MOH B3, B3d, B3w, D11). Brian: "Let us prefill in date in human readable form (never show Unix time stamp ever)" (D11).
- **E-SIT-80 (every policy; `STOP_Q`)**: the stop question reads MOH B-STOP's text; `stop` still exits 130. Esc keeps today's step list (§T4) and Ctrl-Q and Ctrl-C keep today's quit question on every screen; the stop question is reached by `q` in the mismatch menu and by `stop` at the lock warnings, and never after delivery. After B10 or B11 has shown a QR, the stop question and the quit question add: "A seed already scanned into a device is not part of any wallet: wipe that device." Brian: "Yes" to a 20-word budget per screen (D7).
- **E-SIT-81 (§1a kit notes, NEVER_STORE and PASSPHRASE_TEST_NOTE in `crates/mr-codec/src/kits.rs`; MOH STOP-3, STOP-4, A4, K1)**: for `preset owner-heir` the GUI's wallet restore page (MOH K1; named "public page" before 2026-12-14) carries every seat's key plate, passphrase seeds included, so a passphrase seed's key plate sits with a backup that regrows it. On this route NEVER_STORE warns and does not refuse: the GUI shows a one-line warning beside the passphrase switch (MOH A4) and prints a warning line on each kit page (MOH K1), both based on PASSPHRASE_TEST_NOTE. mr's own kit assignment and notes are unchanged. Brian 2026-12-13: "I think a warning to user that passphrase protected seeds stored with keys lets a user check password guesses.  I don't think we need to prohibit them. And heir should be allowed a passphrase too."
- **E-SIT-82 (new; §11 record screen, ST-PL-19 "photograph neither", the print note of `session/print_r2.rs`, SI-PHOTO; MOH B8, B12, B13; Brian 2026-12-13 W-16, W-17, W-24)**: on this route a seed backup is a full-screen page drawn whole on the sitting's screen (the title (E-SIT-83), the ms1 QR, on a seed's page the CompactSeedQR beside it only when the Words QR switch is on (root 1's page has none, E-SIT-84), the 24 words in four columns, the ms1 string in groups of four, and for root 1 its fingerprint), so one photo holds all of it; no file is written (no `seed-backup.html`, no `seed-backups.html`, no "Open {path} in a local offline viewer" step); a window too small for the whole page shows only a resize line. The page overrides ST-PL-19's "photograph neither" and the print note's "do not photograph it" on this route only: the page says a photo of it, and the camera's memory card, is a seed backup to keep as safely as the backup or destroy. `p` prints only when `/usr/bin/lpstat -d` names a default printer (probed once, at the backup-form question, with a cleared environment): the sitting renders the page as a one-page PDF in memory and writes it to the stdin of `/usr/bin/lp -t "Refugium page"` (no word or ms1 string in `lp`'s arguments); when the page's read-back matches the sitting runs `/usr/bin/cancel -x <job id>`, and at the stop question, at quit and at the deliver screen it purges any job not yet purged, a failed purge showing one line on the deliver screen (CUPS keeps a printed job's file for a day by default: cupsd.conf(5) PreserveJobFiles). The stick never offers `p`. The recovery-sheet offer (SI-PHOTO) reads "to photograph or print", shows the on-screen sheet with the same warning, prints by the same `lp` path and writes no file on this route. Other routes keep today's files, viewer line and print note. Rulings: the codes show on this screen, to be photographed (W-16); a photo and a camera's memory are handled as secrets too, the user is warned, and no external file is opened (W-17); the recovery sheet can be photographed or printed (W-24).
- **E-SIT-83 (every policy; §6 payload titles, §11 record screen and backup page, B43 P1-P3 and P7, `crates/mr-codec/src/payload.rs` `title_fits`, `crates/mr-codec/src/blob.rs` `title_ok`; Brian 2026-12-14 RW-10 and STOP-A, "ROOT 1: OFFLINE PC", "SEED <L>: DEVICE"; MOH B8)**: a plate is titled by where it may go. On a backup page (B8) and in every sitting text that names a page, the full title: root n `ROOT <n>: OFFLINE COMPUTER ONLY` (root 1 on the owner-heir route), a seed `SEED <L>: SIGNING DEVICE ONLY` (`<L>` its letter). On steel and in the payload title, where a title is at most 18 characters, upper case (`title_fits`): `ROOT <n>: OFFLINE PC` for root number n of 1 to 9 (18 characters), and `ROOT: OFFLINE PC` (16) for a root numbered 10 or more (a plan numbers its roots 1, 2, 3 in order, every root grows a key and a root's keys are B to P, each letter once, crates/mr-codec/src/sitting/plan.rs@9775b438:L729-735, crates/mr-codec/src/sitting/plan.rs@9775b438:L769-809, so a plan for `mr-sitting` holds roots 10 to 15 at most, and the GUI's plans hold root 1 only; `ROOT 10: OFFLINE PC` would be 19 characters and refuse as ST-FILE-09; the numberless form loses nothing today's title holds, since every root is titled `KEEP; DO NOT LOAD` today, and the payload's `plate root <n>` line keeps the number), and `SEED <L>: DEVICE` (14). The phone wallet seed's `HOT SEED <L>` is unchanged. `blob.rs` `title_ok` accepts the new short forms (`ROOT <n>: OFFLINE PC` for n of 1 to 9, `ROOT: OFFLINE PC`, `SEED <L>: DEVICE`) and still accepts `KEEP; DO NOT LOAD` and `SEED <L>` (a stick or file written before this entry reads back as it did), and the title-letter reader reads `SEED <L>: DEVICE`; the titles block's length pins in `crates/mr-codec/tests/sitting.rs` (:2785-2793) move to the new lengths. Sites that name the old title and change: §6 (`title`, B43 P1-P3 and P7), §8.4's each-root title, §9's plate-title list, ST-PLAN-W1, ST-BR-10, ST-PL-02, ST-PL-03, ST-PL-04, ST-PL-05, ST-PL-06, ST-PL-07, ST-PL-08, ST-PL-13, ST-PL-20 (their `<PLATE>` forms), the rows `ms_payload_titles_fit`, `ms_sit_root_grown`, `ms_sit_plate_order`, `ms_sit_wrong_plate_checked`, `ms_verify_root_match`, and in code `mr-sitting`'s `session.rs`, `verify.rs`, `glossary.rs`, `seed_series.rs`, `sit.rs`, `steel_tests.rs` and the tests `sit_roots.rs`, `sit_core.rs`, `sit_brought.rs`, `sit_hot.rs`. Each site that shows a title to the holder shows the full form on a page and the short form where it names a steel plate. Brian's STOP-A answer fixes the two short forms and the two full titles.
- **E-SIT-84 (every policy; §13.1 `child`, §13.2 `root`, `crates/mr-cli/src/child.rs`, `crates/mr-sitting/src/session.rs`; Brian 2026-12-14 RW-13a and RW-13b; architect answer 10)**: the root prompt of `mr child` and `mr-sitting child` ends by itself at a complete root, on a terminal only (stdin a tty). The terminal prompt reads `root: type or scan its 24 words or its ms1 string; it ends by itself when the root is complete. An empty line ends an incomplete entry:`: the read stops when the text read so far is a complete root (24 words, or one whole ms1 string, `read_root`'s own test), so a keyboard-wedge scanner reading root 1's ms1 QR needs no empty line; an ms1 string split over two lines is complete only at its end, as today. Piped input keeps today's prompt (`root: type its 24 words or its ms1 string, on one line or several, then an empty line to end:`) and today's read to an empty line or end of input, so the `fi3`, `fi6`, `fj1` and `fj2` goldens and `fi_mr_child_root_over_two_lines_then_empty_line` stay unchanged. Root 1's backup page (E-SIT-83) carries only the ms1 QR and no CompactSeedQR: a wedge scanner types text and cannot type a CompactSeedQR's binary payload, and the ms1 QR is what the prompt reads. Brian said he scans "either as seedqr or as ms1 string" from the ROOT page; the architect removed the root's CompactSeedQR as the mechanism he could not make work (flagged for the heir walk). Toolkit manual: the `mr child` prompt text and the `mr-sitting child` page change in `docs/manual/src/40-cli-reference/` in the same PR (RULES "Builds and tests").
- **E-SIT-85 (every policy; §13.1 `mr-sitting child`; Brian 2026-12-14 RW-14 and RW-15; architect answer 11; MOH W1g)**: on a terminal, `mr-sitting child --network <net> --letters <L,...>` (the invocation is unchanged, so the manual's flag tables do not change) shows, for each letter in order, one full-screen load page drawn like B8's: the title `SEED <L>: SIGNING DEVICE ONLY` (E-SIT-83), the seed's CompactSeedQR (the encoder of B10), its 24 words in four numbered columns, and the line `Scan the QR with your signing device, or type the 24 words. Then press Enter.` Enter wipes the screen and shows the next letter's page; after the last the run ends (exit 0). A window too small for the whole page shows only a resize line, as B8 does. The root fingerprint, the letters and the card-note lines are not shown on a terminal; piped stdout keeps today's lines. The root passphrase prompts are unchanged. Brian: "I scan the onscreen QR code with my signing device or type in the numbered 24 words".
- **E-SIT-86 (`restore-sheet`)**: a seed is read as `mr` reads it: an ms1 string or words of 12, 15, 18, 21 or 24 words (`sit` and `root` still take 12 or 24). A plate that does not read asks for `?` marks only when the sheet scanned holds a manifest that can fill them in; otherwise the line names `ms repair --ms1 -`, with q for each symbol that cannot be read. An intact plate in another word list is told so, with `mr export`. An intact English plate typed in groups or in capitals is told how to type it: one string in small letters, with no spaces or hyphens. For a card without fingerprints whose kit gives no seat check, the prompt names `mr export` with `--accept-unconfirmed-seeds`.
- **E-SIT-87 (every policy; BW SI-7e, SI-MM; W1T ST-SF-09, ST-PF-28; kit day K7.3, K7.8; MOH B9m)**: the read-back of a seed's steel plate takes the plate's ms1 string alone, typed or scanned. The plate holds no words and no CompactSeedQR, so neither is read there. What is typed or scanned from a paper copy's ms1 string cannot be told from the plate's: the prompts say to read the steel itself.
  - The input, its spaces and line ends dropped, is read in small letters, whatever its capitals, and must begin with `ms1`. Letters alone in two or more words get ST-SH-09's text as the reason; anything else gets `the steel plate's string begins with ms1, and this does not`. Both refusals go on to the mismatch menu, as any refusal does. The hex and `raw12`/`raw24` scan forms are not read at a steel plate. A string that begins with `ms1` and does not read as a seed of 12 or 24 words gets `the ms1 string does not read as a 12- or 24-word seed: a character is mistyped or mis-cut, or this is no plate of this sitting` (a string of an ms1 version this release does not read keeps its own text).
  - Line mode asks `check <label>: type it from the steel itself, not from your paper copy or from memory: its ms1 string (spaces and capitals do not matter), then an empty line. The steel holds no words. <next>`. In the TUI the form's title is `Check root <n> from its steel plate`, `Check seed <L> from its steel plate` or `Check the phone wallet seed`; its field label is `The steel plate's ms1 string`; its instruction is `Use <plate>. Type its ms1 string from the steel itself, not from your paper copy or memory, or scan its QR code if it has one. Spaces and capitals do not matter. The steel holds no words: type none here.`
  - Another seed's ms1 string, of 12 or 24 words: `this is not the seed of <label>: the ms1 string read is a whole, valid seed, but another one. So the plate you typed is a good backup of another seed, not a mis-cut plate: keep it. Find <label>, the plate cut in this sitting, and type that one`.
  - `e` in the mismatch menu no longer shows the seed's words. It says `cut <label> again: on the SeedHammer open Sealed Payload again, type the plates password, skip to this plate and cut it on a new plate. The plate cut for it before in this sitting still holds the seed: once the new plate is checked, destroy that one (grind or cut through every character), and no plate of another seed or another sitting. Press Enter here once the new plate is cut.` and, after Enter, asks for the plate again. When a plate cut again matches, `Keep the plate you just typed: <label> is checked. Now destroy every other steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.` prints after the match (on the owner-heir route in B9c, E-SIT-96). After `f`, once the paper copy is checked, `<label> has no steel copy. Now destroy every steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.` prints. In the TUI each waits for Enter.
  - In the TUI the cutting instructions stay on the screen until Enter: `Wait here until every plate listed above is cut; mr-sitting then asks for each one.`
  - Practice fills in nothing here: the screen carries ST-PF-28, as every screen of the `Steel plates` row does, and the holder types the string from the plate the emulator draws. The form's help line is ST-SF-02 in practice too.
  - A paper copy is read back as before.
- **E-SIT-88 (every policy; §9, §10, §13.3; ST-D-18, ST-D-19)**: draws typed for one root, seed or the plates password are never taken for another in the same sitting. The sitting keeps every accepted draw in RAM until it ends (never on a disk, wiped with the other secrets) with its owner (`root <n>`, `seed <L>`, `the plates password`) and its kind (flips, rolls, pills; both dice methods are one kind). A new draw that shares, at any place in each, a run of 30 rolls, 64 flips or 8 pills with another owner's draw of the same kind, or the whole of the shorter draw where that has fewer, is refused with ST-D-19 and the prompt comes again. The 7 and 3 flips beside the pills are not compared. The same owner may type its draws again (Back, or a draw made again), and draws of two kinds are not compared. Two honest draws share such a run with a chance below 1 in 10^14. ST-D-18 stands before each prompt, since a sitting cannot see the draws of another one. The practice sitting's shown draws are each owner's own. (`mr root`: E166.)
- **E-SIT-89 (every policy; ST-V-04)**: a plate that reads and whose keys do not match is a whole, valid seed: it can be another card's good plate. So `verify` no longer calls a grown key's plate mis-engraved and no longer says to destroy it, and all four forms say to keep the plate.
- **E-SIT-95 (every file of §4 to §7; §4.1, §15 ST-FILE-04, ST-FILE-07, ST-FILE-09)**: a refused file is named by its line number, the name of the field and the field's rule. No reason repeats a value or an unknown word of the file, because a secret can stand in the wrong place. The version number of ST-FILE-03 is still shown: it is a whole number and nothing else. The same reader serves ST-RR-02. (E-SIT-8 and E-SIT-9 gave the value of a bad line; its key and rule are all that is left of that.)
- **E-SIT-96 (every policy; §3.6, §10, §12.1, §15 ST-LOG-01, ST-PP-11, ST-V-12; BW SI-2, SI-7d, SI-7e, SI-PHOTO; MOH B9, B9c)**: (1) The reader of a recovery sheet does not judge the sheet's `asks_passphrase` of a grown seed by the rule of one route: the seed's fingerprint, made with the passphrase typed, decides. (2) After a steel plate matches, one line prints when `e` was not pressed: "If more than one steel plate was cut for <label> in this sitting, keep the one you just typed and destroy the others (grind or cut through every character). Destroy no plate of another seed or another sitting." On the owner-heir route this line and E-SIT-87's stand in B9c, before its Enter. (3) After a paper copy matches, one line names the form that was read and the one that was not: "This read its <n> words. Its ms1 string on the same paper, if you wrote it too, was not read: if it ever fails, use the words.", "This read its ms1 string. Its <n> words on the same paper, if you wrote them too, were not read: if they ever fail, use the ms1 string." or, for a scanned CompactSeedQR, "This read a CompactSeedQR. The <n> words and the ms1 string on the same paper were not read: if they ever fail, use the code." (4) `verify` says with ST-V-12 that a hand-back is of a practice. (5) On the owner-heir route no passphrase is asked at a check for root 1, nor for a seed whose passphrase switch is off: none was set. The recovery sheet's text does not change. Where the two typed passphrases differ, the question that comes again names its seed in line mode too. (6) `zellij` and `asciinema` are known as terminals that record. (7) In the review, a character of the policy or of the kit assignments that cannot be seen, and can hide or turn round the text beside it, is written as its number, `\u{202e}`; a refuge's name that holds one is not used as a title. U+200C and U+200D, which some languages need, are left as they are. (8) ST-PP-11 has its number.
- **E-SIT-93 (every policy; §9.5, §9.6; §15 ST-D-20)**: a sitting that is no practice refuses draws that share a run of 30 rolls, 64 flips or 8 pills (or the whole of a shorter draw) with the draws a practice fills in for `root 1` to `root 9`, `key A` to `key P` or the plates password (W1T §T12.3): anyone can make those. ST-D-20 stands where ST-D-19 would, and the prompt comes again. A practice takes them. The 7 and 3 flips beside the pills are not compared. `mr-sitting root` and `mr root` keep §9.5 only.
- **E-SIT-94 (every policy; §3.5, §3.7; BW SI-PHOTO; `restore-sheet`)**: a photo is read for 60 seconds at most. The limit is counted in the waits for the thread that reads; no clock is read. The codes read by then count; with none it says "Reading this photo took more than a minute, so mr-sitting no longer waits for it, and no code was read. Take the photo again: the page fills the picture, on a plain background, in good light." The scans run on a thread of their own, with the memory lock in force; a scan under way cannot be stopped, so its thread may go on after the limit, holding that photo's pixels, which it wipes when it ends. At most one photo is read at a time: a second one waits, decoded, for a minute at most, and then says "The photo before this one is still being read. Wait a few minutes, then choose this photo again." Where no thread can start, the photo is read as before, with no limit. A signal ends the wait ("Scan cancelled."). While a read goes on, no text says that the memory is wiped: every end of the program but the emergency stop, which has no grace (E-OS-1.3), waits 5 seconds at most for it (§3.5). If it still goes on then, the stop texts have E-SIT-62's sentence in place of the one on the wipe, and an end with no stop text says ST-END-20, by a signal too; the exit code does not change. For `restore-sheet` ST-END-20 is the one exception to E-SIT-70's "nothing else is printed" and to ST-HARD-11's "nothing follows". The quit question adds "A photo is still being read in the background: if that has not ended 5 seconds after you quit, its copy stays in memory, and mr-sitting says so." A failure inside the reading library ends that read only: the full screen stays as it is, and in line mode the line on an internal error prints first. The prompts for a photo's path end with "Reading a photo can take up to a minute."
- **E-SIT-91 (the approval route; §3.3; BW SI-0, SI-2, RF-M9)**: after the terminal check and before the power-loss note, `sit` tries the approval: the hand-back of stand-in seeds, made from public words and the plan's hash, goes through the finalizer, and its answer is checked as at SI-5 (the card, the refuges, the executors) and at SI-7 (the key plates of each kit; an owner-heir wallet's kits list none). Nothing of it is written or kept. The run stops with exit 8 and one of three texts:
  - the finalizer refuses two different sets of stand-ins: `mr-sitting: this approval cannot be made into a wallet, so the sitting does not start. No seed was made and nothing was written. mr-sitting first tries the approval with seeds made up for the test, and mr-finalize-sitting refused:`, its reason on lines of its own, then (`An option with -- that this text names cannot be given here. `, only when the reason holds `--`) `Change the wallet in Refugium Wallet, approve it again, and run mr-sitting sit with the new approval.`;
  - its answer is not one that this program can use: `mr-sitting: this mr-sitting and the mr-finalize-sitting beside it do not fit together, so the sitting does not start. No seed was made and nothing was written. <why> mr-finalize-sitting comes with Refugium Wallet: install the releases of the two that are made for each other, then run this command again. If they are already, report this.` (`<why>`: `The offline finalizer returned invalid public records.`, `Finalized wallet belongs to another approval.` or `The key plates of the wallet made for the test are not plates this mr-sitting makes.`);
  - it gave no answer (it could not start, ended by a signal, left no reason, or ends its reason with `Finalizer worker failed.`), which says nothing of the wallet: `mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. <why> Close other programs, check that mr-finalize-sitting stands beside mr-sitting, and run this command again.`
  A plan with no free letter for a stand-in is not tried, and the sitting goes on. SI-2 opens with `Who can spend this wallet, and when:`, one line `- <refuge>: <who>, <when>` for each way in SI-8's words (a seed at several of a way's seats is named again at the end of <who>, `(<seed> holds <n> of these keys)`, in SI-8 too), a brought seed as `the seed <person> brings` (`… brings as <role>` where a person brings more than one; `brought seed <n> (<person>, <role>)` where the plan numbers it, §8.2), and `If that is not what you want, type stop at the end of this review: no seed has been made yet. Then change the wallet in Refugium Wallet and approve it again.`; then the policy's text. SI-2 ends with the question `Read above who can spend this wallet (PgUp if it is not on this screen). Type stop to end the sitting here, or press Enter to go on.` (its second sentence alone where the ways are not said), where `stop` was taken with no question before (not on the owner-heir route, which has no such prompt). A practice takes the ways from its stored wallet, runs no trial and has no such last line; the owner-heir route has the ways in B2. RF-M9 ends with `If the wallet is not what you want, change it in Refugium Wallet and approve it again first.` The power-loss note has its line from before the first question on, so the next run's SI-0a also names a sitting that ended before its first plate, by `stop` too: it now says `Destroy every plate and paper of the seeds made in it, if any were made.` An error of a finalizer that gave no answer now reads `The offline finalizer did not run to its end: <what it said or the error, or: it gave no reason>.` at every place. The finalizer runs in a process group of its own, so that Ctrl-C in the terminal reaches `mr-sitting` alone; a stop while the approval is tried is the stop of §3.5 before any seed (SI-STOP-A, ST-END-19), and no second set of stand-ins is tried after it. The trial comes before the memory lock of step 4 and its heap stays with the program (about 3.4 MB; the most that a sitting needs does not grow), so a lock limit that is too small is met at step 4, before the first question, where it was met in mid-sitting.
- **E-SIT-92 (the approval route; W1T §T5.3, §T7.3, §15 ST-BK-08; BW SI-5)**: a sitting of this route makes one wallet. Once the wallet is finalized, a changed answer (draws, a brought seed's words, a passphrase, the phone wallet) is asked about with ST-BK-01 and, as its only cost, ST-BK-08: `y` is the stop (SI-STOP-B, ST-END-19, exit 130), `n` keeps the answer and the wallet. A passphrase kept from before stays kept when the holder says that a brought seed's fingerprint is not the right one, so that another passphrase is a changed answer too. Going back without a change stays free (W1T Q11), and before the wallet is made nothing changes. No seed's words are shown before that on this route, so ST-BK-02 and ST-BK-03 are shown no more. A finalizing that fails prints `Wallet finalization stopped. <e>`, then (not in a practice) `If the reason above names a file or a disk, mend that and run a new sitting of this approval. If a new sitting stops here again for another reason, the approval cannot be made into a wallet: change the wallet in Refugium Wallet, approve it again, and use the new approval.`, then SI-STOP-A, or SI-STOP-B when a wallet had been finalized, and ST-END-19; exit 2.
- **E-SIT-90 (every policy; §3.5, §15 ST-END-19; W1T §T5.3, §15 ST-T-27; BW SI-2, SI-8, SI-9, SI-10)**: the seeds, passphrases and draws and the RAM folder are wiped after SI-8's Enter, once the receipt is made, and before SI-9 writes its first byte; SI-9 and SI-10 use public values only. From then on every row of the step list but the current one is locked with ST-T-27. A failed wipe prints its warning at the end, in the full screen at SI-10 too, and the run ends with exit 32; the wallet is delivered all the same. A photo that ran past its limit (E-SIT-94) keeps its pixels until its thread ends: while one does, SI-10 says `One photo of this sitting is still being read in the background, so a copy of it stays in memory until that ends: do not let this computer sleep or hibernate until then. End mr-sitting with Enter, not by closing the window. If it then says that a photo was still being read, turn this computer off before you use it for anything else.` SI-10 after a skip on a test network: `Backups were skipped on this test network. The seeds are wiped before the wallet is delivered: a seed whose words you did not write down is gone. Send this wallet test coins only.` SI-2 says right after the approval's hash `Do not let this computer sleep or hibernate until the sitting has ended: hibernation writes its memory, with the seeds in it, to the disk.` ST-END-19 closes every run that began the session.

## 21. Build impact (each a FOLLOWUPS `owed-to-build` line, closed by its GREEN commit)

**Build order.** Phase 0 first: items 1a and 16, and items 19 and 20, with item 14's file holding phase 0's
rows and item 15's manual rows for `--root-record` and `mr child`. Phase 0 is buildable, reviewable and landable on its own,
before any `mr-sitting` phase (it needs only the I2 reader, item 1a, and changes no output of a run
without `--root-record`, and of a `mr child` run that asks nothing, beyond §19's phase 0 list); its hand-backs in tests are written by
`handback::write`, not by a session. Then the `mr-sitting` phases, items 1, 3-12, 14, 15, 18 and 21, in the order the W1 plan sets; item 13 waits for mr's first release archive and item 17 is W1-R (§13.4).

1a. (phase 0) `mr_codec::sitting::{text, handback}`: the §4.1 rules and I2's parser and writer
   (§2.2, §5), row `ms_rr_handback_reader`.
1. `mr_codec::sitting` (I1, I3, I8, I9; `verify_code`), §2.2, rows `ms_plan_*`,
   `ms_handback_*`, `ms_payload_*`, `ms_closing_files_roundtrip`, `ms_verify_code_vector`.
2. (withdrawn: `bip85::PUBLISHED_TEST_SEEDS`; K10's `PUBLISHED_TEST_TAILS` covers every published vector, §9.5.)
3. `mr-cli` library target `mr_cli` (§2.1), no output change; `parse_cli` and `card_out_of_variadics` move to `lib.rs` as `pub fn`; `root::preamble` and `root::run_with_input` are split out of `run`, before its prompt and after its read (§13.1, B52).
4. Package `crates/mr-sitting`: start sequence, hardening (on the worker, after the spawn), lock, stale wipe, RAM folder (§3).
5. Stick detection and network test (§3.4).
6. TUI and line mode (§3.7), dice-hand live screen (§9.2).
7. `sit` session (§8-§11), I2/I3 writing.
8. Closing check (§7, §8.7) through `mr_cli::parse_cli` and `api::verify`.
9. `verify` subcommand and code (§12).
10. `root` / `child` subcommands (§13.1-13.2) and `--from dice-hand`.
11. Parity suite and its CI job with the `unshare -rnm true` preflight (§13.3; a `.github/` change:
    its PR says so; runner sysctl changes are Brian's alone, AW 9).
12. E79 text ST-C-02 in `error.rs` (K16) and the tests of §19 (ST-C-01 is built in phase 0, item
   19).
13. Release archive ships `mr-sitting` beside `mr` (M15; `.github/` release workflow). mr has no release workflow yet (`.github/workflows` holds `ci.yml` and `trace.yml`); the change that adds mr's release archive ships both binaries (FOLLOWUPS `w1-bi-13`).
14. `design/TRACE_mr_sitting.md` with §18's rows.
15. Toolkit manual: a `mr-sitting` page (synopsis, flags, the §15 texts that a holder answers) in
    `docs/manual/src/40-cli-reference/` with `ci/toolkit-manual.rev` (RULES "Builds and tests"). The page (E-SIT-42),
    `46-mr-sitting.md`, takes `44-mk-cli.md`'s form: the title `` # `mr-sitting` (mr-sitting) reference ``; one paragraph,
    ``The offline program of a Refugium sitting: `sit` makes or reads a plan's seeds and checks their plates, `verify` checks
    one plate against the hand-back, and `root` and `child` do the jobs of `mr root` and `mr child`. Linux only.``; per
    subcommand, in §3.1's order, `` ## `mr-sitting <sub>` `` with `### Synopsis` (§3.1's line), `### Flags` (each flag with its
    clap help as `--help` prints it) and, for `sit`, `verify` and `root`, `### What it asks` (the texts below, verbatim with their
    `<…>` fills, in the order a run asks them); last, `## Exit codes` (§3.2's table). The texts a holder answers: `sit`
    ST-UI-01, ST-NET-02 with ST-NET-03, ST-NET-04, ST-NET-05, ST-BR-01, ST-BR-08, ST-M-01, ST-D-01, ST-D-09, ST-D-11,
    ST-D-13a, ST-D-13b, ST-D-13c, ST-PP-01, ST-PP-02, ST-PP-03, ST-HOT-09, ST-HOT-06, ST-HOT-02, ST-PL-01, ST-PL-01b, ST-PL-02,
    ST-PL-03, ST-PL-09, ST-PL-10, ST-PL-12, ST-PL-14, ST-PL-15, ST-PL-16, ST-HB-W2, ST-CL-01, ST-CL-07, ST-END-01; `verify`
    ST-V-01, ST-PL-15, ST-PL-16; `root` ST-R-01 (`--from dice-hand`; its other prompts are `mr root`'s); `child` none of its
    own (its prompts are `mr child`'s).
16. (phase 0) `create --root-record` (§14): the flag and its clap group and conflicts (§14.1), the
    hand-back read and refusals (§14.2), the record roots and the run (§14.3-§14.5), the line
    table (§14.6), texts ST-RR-01 … ST-RR-14 and ST-RR-19, rows `ms_rr_*`, the tests of §19's phase 0 list; in
    lockstep, the toolkit manual's `mr create` flag table (`45-mr.md`) gains `--root-record <file>`
    with ST-RR-14 (its synopsis, clap's `mr create [OPTIONS] [template]`, is unchanged; Q30's form is E84's, in the spec), and a last subsection of its "Root-mode texts", "`create --root-record` texts", lists ST-RR-01 … ST-RR-13 and ST-RR-15 … ST-RR-19 once each, a replacing text under the bold name of the shipped text it replaces, and `ci/toolkit-manual.rev` moves to that
    toolkit merge (RULES "Builds and tests"; CLAUDE.md process gates).
17. W1-R (§13.4): callers, plain label text (W-walk-17), removal of `mr root` / `mr child`.
18. A brought parent's phone wallet seed is brought (rw §W2-23 item 18, §W2-25 E-W2-10, E-W2-11; Brian 2026-11-17): §4.2's `hot ?` form without `hot-floor-by-letter`, §5's `hot` bullet, §8.5's `hot ?` path, ST-HOT-03 and ST-HOT-06 … ST-HOT-09, fixtures `plan-hotq.txt` and `w2-hot-vectors.txt`, rows `ms_sit_hot_brought_*` (FOLLOWUPS `w1-bi-25`).
19. (phase 0) `mr child`'s seed passphrase (§14.9, B48, E85): the asked letters, ST-C-03 and its
   read, the re-check, ST-C-04, the exit codes; E79's ST-C-01 in `error.rs` (K13); texts
   ST-RR-15 … ST-RR-18 in `create`'s `--root-record` run (§14.6, with item 16); rows
   `ms_child_pass_*` and `ms_child_words_end_text`; §19's phase 0 `mr child` tests. In lockstep,
   the toolkit manual's `45-mr.md` `mr child` section (toolkit 9069ad83 L5345-5397): its stdin
   sentence gains "then, with a card, one line per letter it asks (below)", its card paragraph a
   sentence for §14.9 items 2 and 4, its words-end sentence ST-C-01; its "`mr child` texts" list
   (L7385) gains ST-C-03 (stderr, a prompt) and ST-C-04 (stdout); `ci/toolkit-manual.rev` moves
   to that toolkit merge.
20. (phase 0) the texts a run cannot tell (§14.10, B49, E86): ST-C-05 … ST-C-19 in `chain_text.rs`
   (K75-K77), `kits/refuges.rs` (K78) and `root_procedures.in` (K79-K89), rows `ms_stop7_*`, §19's
   B49 list. In lockstep, the toolkit manual's `45-mr.md` lines of §14.10's last paragraph
   (toolkit 9069ad83): the same new words; `ci/toolkit-manual.rev` moves to that toolkit merge.
21. The root holder's grown emergency key is asked its own passphrase (rw §W2-23 item 16, §W2-25 E-W2-9): §8.4, §10, fixture `plan-root-e.txt`, row `ms_sit_grown_emergency_passphrase` (FOLLOWUPS `w1-bi-26`).
22. A plan's phone wallet parent may not be an heir (E-SIT-60, Brian 2026-11-19; the `hot <L>` form coordinator 2026-11-19): `mr_codec::sitting::plan`'s `hot-parent` arm refuses `<name> heir` with ST-PLAN-28 and its ST-FILE-09 rule names three roles; its §4.3 item 5 check refuses a `hot <L>` whose key L has `role heir` with ST-PLAN-29, after ST-PLAN-21; fixture `plan-hotq.txt` to `cosigner`; rows `ms_plan_hot_parent_heir_refused`, `ms_plan_hot_parent_other_roles_accepted`, `ms_plan_hot_letter_heir_refused` (FOLLOWUPS `mr-hot-parent-heir`).
23. The restore walk's mr items (E-SIT-83, E-SIT-84, E-SIT-85; MOH §10 items 25, 28 and 29): the plate titles and their steel short forms (`payload`, `blob`, `mr-sitting` texts, the title-letter reader, the sites and tests E-SIT-83 lists); the terminal root prompt that ends at a complete root, and root 1's page without a CompactSeedQR; the `mr-sitting child` terminal load page. Rows `b8_titles_by_destination_and_steel_short_forms`, `child_root_prompt_ends_at_complete_root`, `child_root_prompt_pipe_keeps_empty_line_end`, `b8_root_page_has_no_compact_seedqr`, `sitting_child_shows_load_page_per_letter` (MOH §11 M-35 to M-39). Toolkit manual: the `mr child` prompt text and the `mr-sitting child` page, in lockstep.

## 22. STOPs (undecided; the spec is written to the standing ruling)

- **STOP-1 (B30, B29; scope and order): RULED, B46** (Brian: "Let's make it phase 0 of w1 spec").
  `create --root-record` is phase 0 of this spec, §14.
- **STOP-2 (W-walk-21; wording for drawn and brought plates).** The walk row's next steps name the
  regrow for a grown plate only. For a drawn or brought plate this spec says the plate "does not
  restore seed <L>, and no other plate rebuilds it" (ST-V-04). Whether the text should also send the
  holder to Fold J's lost-plate path (held) is a product point. Recommend: as written until Fold J.
- **STOP-3 (B42 × W-walk-4 × B44; a phone-wallet-only sitting): SUPERSEDED** (Brian 2026-11-17; rw §W2-25 E-W2-10, E-W2-11). A brought parent's phone wallet seed is brought and its index found in the sitting (§8.5), so B42's warning no longer exists, and there is no phone-wallet-only sitting.
- **STOP-4 (B43 P9 × B41; who reads the verify code).** The code is printed only by `mr-sitting
  verify` (§12.4); the in-session check records `verified yes` in I2 and prints no code. Recommend as
  written; mr-gui's typed-acknowledgement (W-walk-20) covers kit checks.

- **STOP-5 (B29 × `mr child` with a card; T8, the root rehearsal line, J11): RULED, B48** (option
  (a): `mr child` with a card, "on a letter whose bare child fails the seat fingerprint, asks ONCE
  for that seed's own passphrase (B29) and re-checks; runs that pass today are unchanged"). Written
  as §14.9 (ST-C-03, ST-C-04, E85), §13.2, and §14.6's rows ST-RR-15 … ST-RR-18; T8 needs no
  change (§14.6, after the table).
- **STOP-6 (B48; which failing letters a default-walk run asks): RULED, B49** (option (a), Brian,
  as written in §14.9). The options as put: B48 asks on "a letter whose bare
  child fails the seat fingerprint" and keeps "runs that pass today" unchanged. In a run without
  `--letters` (the default walk), a letter whose every checked seat fails prints K70's "not grown
  from this plate (an independent seed, or one grown from another parent)" and does not change
  the exit code, so such a run can exit 0 today (a second root's letters, a seed grown from another
  parent) and asking there would change a passing run. Options: (a) ask a failing letter only when
  `--letters` names it, or when no seat of the card matched (the run is refused today): every kit
  line (T8, the rehearsal line, J11, the re-mint lines) names `--letters`, and a single-letter root
  whose one grown seed has its own passphrase is still checked by the default walk; (b) ask only
  letters `--letters` names (simplest; a default-walk run never asks, so a one-seed root with its
  own passphrase reads "this root made no seat of this card", T23, in a default walk); (c) ask every
  failing letter in every run (a passing default-walk run with another root's letters gains
  prompts on stderr and reads more stdin; its stdout and exit code stay the same when they are
  answered empty). Ruled (a); §14.9 item 2 and row `ms_child_pass_default_walk` are written to it.
  Update 2026-12-24: §14.9 item 2 now also restricts the default walk to letters allowed by the plate mask.
- **STOP-7 (B48 × B29; texts beyond the first card that say a root child carries no passphrase):
  RULED, B49** (option (a), coordinator call, FYI to Brian: "AT28, AT29, the successor rehearsal line
  and the root procedures (and their toolkit manual mirrors, as owed-to-build lockstep) change to the
  ST-C-01 form in a phase-0 fold"). Written as §14.10 (ST-C-05 … ST-C-19, rows `ms_stop7_*`, E86,
  §21 item 20). Beyond the four named, §14.10 lists the regrow warning (K78) and each procedure
  line (K79-K89).
- **STOP-8 (B49; scope of "runs that hold no such seed print what they print today").** The fold
  brief asks every run whose set holds no such seed to print what it prints today, and STOP-7 (a) changes
  "every `--root -` later-card golden". A later card's run, and the static procedures, cannot tell
  (B44: no card or note records a passphrase), so the two cannot both hold for AT28, AT29, the
  successor line and the procedures. Options: (a) change them in every run (§14.10, as ruled in
  STOP-7 (a)), the first card's lines staying as shipped; (b) change them only where a run can tell:
  impossible for these texts. Recommend (a); §14.10 is written to it.
- **STOP-9 (B49; wording that is not a restatement of ST-C-01).** ST-C-06's cause clause reads "a
  key was exported with the wrong passphrase or from another seed" (shipped: "with a passphrase");
  ST-C-10's heading reads "**A child's own passphrase.**" (shipped: "**The children carry none.**");
  item 5's last sentence ("An heir who wants a passphrase brings an independent seed of their own,
  decided at sitting step 1, before the root is made") is left as shipped. Options: (a) as written;
  (b) other words for the clause and heading; (c) the sentence also says a `--root-record` set may
  give a grown seed its own passphrase. Recommend (a).
- **STOP-10 (B49; how a root child's own passphrase is rehearsed).** "Rehearsing a seed's passphrase"
  says "Root children carry no passphrase and need no rehearsal". ST-C-18 reads that `mr child
  --check` ("Rehearsing the root", ST-RR-15, ST-C-17) asks and so rehearses it each year, and a root
  child needs no rehearsal on a signer. Options: (a) as written; (b) a root child with its own
  passphrase is a "seed with a passphrase of its own" of that page, rehearsed on its signer against
  the kit's reference (the page's "Which seeds" then changes, its kit lines too); (c) both. Recommend
  (a): the yearly root rehearsal already types it and fails on a wrong one. Stands as written under
  B51: a root child with its own passphrase is its creator's, and the creator runs that rehearsal.

- **STOP-11 (B29 × B44; the parentage check derives the hot child bare): RULED, B51** (option (b),
  Brian: B29 is narrowed to the creator's own grown key). The parentage step of `api::verify` derives
  the phone wallet's child with no passphrase (`parentage.rs@4e927cc7` L460-461) and `VerifyRequest` has
  no field for one, so a phone wallet seed with its own passphrase would always fail the closing check
  (ST-CL-04). Options as put: (a) `mr verify`'s parentage form asks the hot child's own passphrase on a
  bare mismatch (a phase-0 item, `sit` answers from RAM); (b) the phone wallet seed is asked no
  passphrase in W1. Ruled (b), with B29 narrowed: only a grown key whose role is `creator` and whose
  person is its root's `person` may have its own passphrase; heir, co-signer and executor grown seeds
  and the phone wallet seed get none (§8.4, §8.5, §10, §5, §11.2, §12.3, ST-PP-05). B48 and B50's
  STOP-10 stand. For mr-gui (W2): its planning screen offers no passphrase choice for those keys (it has
  none today; passphrases are typed in `sit`).

## 23. What the gate does not cover

`scripts/spec-gate-mr-sitting.sh` checks cites, quotes, code symbols, text-id uniqueness and
references, and TRACE expected cells, phase 0's included (its K28-K74 on mr master 4e927cc7, Q25-Q34,
ST-RR-01 … ST-RR-19, ST-C-01, ST-C-03, ST-C-04, rows `ms_rr_*`, `ms_child_pass_*`,
`ms_child_words_end_text`); and for phase 0 (check 8): every ST-RR text is named in §14,
§14.8's map and the `ms_rr_` rows agree, §14.2's fields read and not read are exactly §5's I2
fields with the hot block's, every §14.6 row says "not printed" or names an ST-RR text, and §21
has phase 0's build-order paragraph; for B48 (check 9): ST-C-01, ST-C-03 and ST-C-04 are named in
§14.9, the `ms_child_pass_` rows and `ms_child_words_end_text` and §14.8's map agree, each
ST-RR-15 … ST-RR-18 names its K text and each span it changes occurs in that K's cited lines as
often as the row says (once; twice for ST-RR-16's "one in each form"), each of those four is a row
of §14.6's table naming its K text and its caller's K, §21 has item 19 and the build order names
it, and §22 marks STOP-5 ruled by B48; for B49 (check 10): ST-C-05 … ST-C-19 are each named once in §14.10's
table, each names its K text and every span it changes occurs in that K's cited lines (whitespace-normalised)
as often as the row says (once; the rows ST-C-06 and ST-C-15 have two spans), each `ms_stop7_` row is in §14.8's
map and every name there is a row, §21 has item 20 and the build order names it, and §22 marks STOP-6 and STOP-7 ruled by B49.
For B49 it does not check: that the new texts' wording is right (STOP-9, STOP-10), that every shipped text of
the class was found (the author's grep of mr master 4e927cc7 and of the toolkit manual at 9069ad83), the manual lines
of §14.10's last paragraph (toolkit repo), or the
line wrap of a changed procedure sentence. For B48 it does not check: that §14.9's walk matches K22's
code beyond the cited symbols (a reviewer reads K22), that no existing test asserts a whole stderr
or the unread stdin of a `mr child` run with a failing letter (the author's grep and, at build,
the `cli_tests` run), or the manual lines of §21 item 19 (toolkit repo). For phase 0 it does not check: that §14.6's table lists every
line that differs (row `ms_rr_matches_root_run` does, at build), that ST-RR-08's three spans occur
in K42's text (a reviewer reads them against K42), that the clap texts quoted in §14.1 and §19 are
clap's (the build's RED/GREEN), or the toolkit manual row (toolkit repo). The fold-r1 checks (11-13) test that each ruled text, row and shipped fact is present as ruled; they do not
check that any new row's command passes (`create --root-record` and `mr-sitting` do not exist at mr master
4e927cc7), that `run_with_input` can be split out of `run`, or that every other mention of a grown seed's
passphrase agrees with B51. It does not check: that a text reads well or is the right
decision; that a TRACE row's expected output is achievable (the build's RED/GREEN does); the
vectors beyond re-running `sitting_vectors.py` and comparing its output with §9.6; cites to the
coordinator status file (rulings are cited by B/M/W-walk number, not by line); the rw UI spec unless
`RW_REPO` holds commit 02fa78a.
