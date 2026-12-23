#!/usr/bin/env bash
# The M14 regtest job: spec §7a's recipes end to end on Bitcoin Core
# (crates/mr-cli/tests/m14_regtest.rs, one test per TRACE M14 row).
#
# Usage: scripts/regtest-spend/run.sh [CORE_BIN_DIR]
#   CORE_BIN_DIR, else MR_BITCOIN_BIN, else the directory of `bitcoind` on
#   PATH: a Core bin directory (bitcoind, bitcoin-cli), v26 or later (the
#   spec's minimum for tr() leaves).
#   MR_EXTRA_CORES: further bin directories, space-separated, on which the
#   split-chain row (spec §9 Q4) runs again; it admits Core 25, the minimum
#   for spending wsh() miniscript (the spec prints v24 for a watch-only
#   wallet), where it checks that the multipath spelling is refused.
#
# The Core rows (the #[ignore]d rows of m14_regtest.rs) are ignored by a
# plain `cargo nextest run`; this job runs them (--run-ignored all).
#
# The job never passes by skipping: it sets MR_REQUIRE_BITCOIND=1, so a
# missing Core fails every row instead of skipping it (nextest counts a
# skip as a pass). A Core older than a row's minimum always fails it, as
# does an MR_BITCOIN_BIN without the binaries. Without MR_REQUIRE_BITCOIND,
# as in cloud CI, the tests skip only when no bitcoind is found at all.
# Each passing row's stderr is printed (--success-output final), so the
# log shows what the split-chain row saw of the multipath spelling.
#
# What it does not cover: a signer device (the M15 signet rehearsal), a
# pruned node, and any Core other than the ones given.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ $# -gt 0 ] && [ -z "$1" ]; then
    echo "run.sh: CORE_BIN_DIR given but empty" >&2
    exit 1
fi
bin=${1:-${MR_BITCOIN_BIN:-}}
if [ -z "$bin" ]; then
    d=$(command -v bitcoind) || { echo "run.sh: no bitcoind: give CORE_BIN_DIR or set MR_BITCOIN_BIN" >&2; exit 1; }
    bin=$(dirname "$d")
fi
export MR_REQUIRE_BITCOIND=1

run() { # bin-dir [nextest filter]
    local b=$1; shift
    echo "== $("$b/bitcoind" -version | head -1) ($b)"
    if cargo nextest --version >/dev/null 2>&1; then
        MR_BITCOIN_BIN=$b cargo nextest run --locked -p mr-cli --test m14_regtest --no-fail-fast \
            --run-ignored all --success-output final "$@"
    else
        local f=()
        [ $# -gt 0 ] && f=(m14_regtest_core_split_chain --exact)
        MR_BITCOIN_BIN=$b cargo test --locked -p mr-cli --test m14_regtest -- --include-ignored --nocapture ${f[@]+"${f[@]}"}
    fi
}

run "$bin"
for extra in ${MR_EXTRA_CORES:-}; do
    run "$extra" -E 'test(=m14_regtest_core_split_chain)'
done
