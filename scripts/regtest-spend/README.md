# Regtest spend: spec §7a on Bitcoin Core

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Backward compatibility and availability are not guaranteed.

**The M14 job** (`run.sh`) runs `crates/mr-cli/tests/m14_regtest.rs`: one
test per TRACE M14 row, each on its own regtest `bitcoind`, driving `mr`
and Core through §7a's recipes (receive, migrate step by step, sweep on
stock Core with explicit `locktime` and `sequence`, the heir's and an
`older()` path, moving to a new set, a lost hot device).

```sh
scripts/regtest-spend/run.sh /path/to/bitcoin-31.1/bin
MR_EXTRA_CORES="/path/to/core-25/bin" scripts/regtest-spend/run.sh /path/to/core/bin
```

- Core is taken from the argument, else `MR_BITCOIN_BIN`, else `PATH`.
  Every row needs Core v26 or later (the spec's minimum for `tr()`
  leaves); the split-chain row (§9 Q4) admits Core 25 (the minimum for
  spending `wsh()` miniscript; the spec prints v24 for a watch-only
  wallet), so `MR_EXTRA_CORES` reruns it on older builds.
- The Core rows (the `#[ignore]`d rows of `m14_regtest.rs`) are listed
  as ignored by a plain `cargo nextest run`, and this job runs them
  (`--run-ignored all`).
- The job sets `MR_REQUIRE_BITCOIND=1`, so it never passes by skipping:
  nextest counts a skipped test as passed. Without that variable (a
  plain `cargo nextest run`, cloud CI) each M14 test prints one
  `skipped:` line and returns only when no `bitcoind` is found at all.
  A Core older than a test's minimum fails it wherever it was found
  (`MR_BITCOIN_BIN` or `PATH`), as does an `MR_BITCOIN_BIN` without the
  binaries; so a host with an old Core on `PATH` must name a newer one.
- Each passing row's stderr is printed (`--success-output final`): the
  logs show what each Core said of the multipath spelling.
- Each node's datadir is under `target/` (`CARGO_TARGET_TMPDIR`), never
  `/tmp`, and is removed when its test ends. Keys are public test seeds;
  a Core wallet holding one seat's account `tprv` stands in for that
  seat's signer.
- A test killed outright (SIGKILL, a nextest timeout) leaves its
  `bitcoind` running: `Drop` stops a node on success and on panic only.
- CI: the public CI does not run this script. `ci/regtest/get-core.sh`
  fetches Core 31.1 (checked against a pinned SHA-256) for a run by hand.
- Not covered: signer devices and their registration (the M15 signet
  rehearsal), a pruned node.

Runs recorded here:

| Log | Core | Result |
|---|---|---|
| `m14-core-v31.1-v30.99-v25.0.log` | v31.1.0 (official release, SHA256SUMS and builder signatures verified), then the split-chain row on v30.99.0-64a7c7cbb975 and Bitcoin Satellite v0.2.4 (Core v25.0) | 29 of 29; 1 of 1; 1 of 1 |
| `m14-core-v30.99.log` | v30.99.0-64a7c7cbb975 (a local build of Core master) | 29 of 29 |

On v30.99 and v31.1 the multipath spelling `<64;65>` is taken by
`importdescriptors` and derives the split-chain addresses; Core 25
refuses it.

**The earlier script** (`regtest_spend.sh`, logs `core-v25.0-satellite.log`
and `core-v30.99.log`) is the hand-built run the spec cites in §9 Q4
(receive, spend, migrate and the heir's path on `<64;65>` and
`<160;161>`); it is kept as that record. The M14 job's
`m14_regtest_core_split_chain` reruns it with cards `mr` reads.
