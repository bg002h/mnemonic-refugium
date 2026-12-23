#!/usr/bin/env bash
# Fetches the Bitcoin Core release the M14 regtest job runs on and checks it
# against a pinned SHA-256, then prints its bin directory.
#
# Usage: ci/regtest/get-core.sh [CACHE_DIR]   (default: $RUNNER_TOOL_CACHE,
#        else ~/.cache, + /bitcoin-core). Fails (non-zero, nothing on
#        stdout) when the download or the check fails. It deletes nothing:
#        on a runner each run's extract is in the job's temp directory
#        (removed after the job); elsewhere each run, failed or not,
#        leaves its own CACHE_DIR/run.XXXXXX (up to about 184 MB), for the
#        caller to remove.
#
# The pin was verified once, on 2026-10-01 (the M14 build): the tarball
# matched bitcoincore.org's SHA256SUMS for 31.1, and SHA256SUMS.asc carried
# 11 good signatures from the builder keys in bitcoin-core/guix.sigs, none
# bad or unknown. A changed pin needs the same check again; this script only
# compares the hash, so the pin is the trust anchor.
set -euo pipefail

VERSION=31.1
TARBALL=bitcoin-${VERSION}-x86_64-linux-gnu.tar.gz
SHA256=b80d9c3e04da78fb6f0569685673418cf686fadba9042d926d13fb87ff503f9e
URL=https://bitcoincore.org/bin/bitcoin-core-${VERSION}/${TARBALL}

[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || {
    echo "get-core.sh: only Linux x86_64 is pinned" >&2
    exit 1
}
cache=${1:-${RUNNER_TOOL_CACHE:-$HOME/.cache}/bitcoin-core}
mkdir -p "$cache"

# The run's own new directory, shared with no other run.
out=$(mktemp -d "${RUNNER_TEMP:-$cache}/run.XXXXXX")

# Only a tarball that matched the pin enters the cache. Each run copies it
# into its own directory, checks that copy and extracts that same copy, so
# nothing that changed in the cache after its check can run.
if [ ! -f "$cache/$TARBALL" ]; then
    curl -sSfL --retry 3 -o "$out/$TARBALL" "$URL"
    echo "$SHA256  $out/$TARBALL" | sha256sum -c - >&2
    cp "$out/$TARBALL" "$cache/$TARBALL.part"
    mv "$cache/$TARBALL.part" "$cache/$TARBALL"
else
    cp "$cache/$TARBALL" "$out/$TARBALL"
    echo "$SHA256  $out/$TARBALL" | sha256sum -c - >&2
fi
tar -xzf "$out/$TARBALL" -C "$out"
"$out/bitcoin-$VERSION/bin/bitcoind" -version | head -1 >&2
echo "$out/bitcoin-$VERSION/bin"
