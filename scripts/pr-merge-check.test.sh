#!/usr/bin/env bash
# Tests for scripts/pr-merge-check.sh. A stub gh in a scratch directory
# records its arguments one per line to $GH_ARGS, prints $FAKE_PR for
# `pr view`, prints $FAKE_CIYML for `api ... repos/*/contents/*`, and exits
# $FAKE_RC (default 0); the contents call exits $FAKE_API_RC instead when
# that is set. The base fixtures are PR #106's rollup (with state OPEN) and
# the jobs of ci.yml reduced to each job's id and name. Each row changes the
# base, runs the script, and checks its exit code and output. Exits
# non-zero, naming the row, when any row fails.
#
# usage: bash scripts/pr-merge-check.test.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
script="$here/pr-merge-check.sh"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cat >"$work/gh" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >>"$GH_ARGS"
if [ "${1-}" = pr ] && [ "${2-}" = view ]; then
  printf '%s\n' "$FAKE_PR"
elif [ "${1-}" = api ]; then
  hit=
  for a in "$@"; do
    case $a in repos/*/contents/*) hit=1 ;; esac
  done
  if [ -z "$hit" ]; then echo "stub gh: unexpected api call: $*" >&2; exit 97; fi
  printf '%s\n' "$FAKE_CIYML"
  exit "${FAKE_API_RC:-${FAKE_RC:-0}}"
else
  echo "stub gh: unexpected call: $*" >&2
  exit 97
fi
exit "${FAKE_RC:-0}"
STUB
chmod +x "$work/gh"
export PR_MERGE_CHECK_GH="$work/gh"
unset PR_MERGE_CHECK_REPO FAKE_RC FAKE_API_RC FAKE_CIYML ARGS

# old on purpose: the sample head commit of the recorded pull request below; the stubbed gh only compares it with itself, no release is fetched
SHA=181ca674d56944c0c114877ffde6e8b140658bdc

BASE_PR=$(cat <<'JSON'   # old on purpose: the same sample head commit as SHA above
{"headRefOid":"181ca674d56944c0c114877ffde6e8b140658bdc","state":"OPEN","statusCheckRollup":[
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SUCCESS","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730738645","name":"run decision","startedAt":"2026-10-24T00:50:23Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:33Z","conclusion":"SUCCESS","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730738799","name":"vendor/ satisfies Cargo.lock; git sources grounded","startedAt":"2026-10-24T00:50:23Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730813485","name":"cargo test (${{ matrix.os }})","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730814116","name":"cargo test (macos)","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730813757","name":"cargo clippy","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730813472","name":"cargo fmt","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730813286","name":"cargo doc","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"},
{"__typename":"CheckRun","completedAt":"2026-10-24T00:50:38Z","conclusion":"SKIPPED","detailsUrl":"https://github.com/bg002h/mnemonic-refugium/actions/runs/40046943231/job/120730813826","name":"regtest (Bitcoin Core 31.1)","startedAt":"2026-10-24T00:50:38Z","status":"COMPLETED","workflowName":"CI"}
]}
JSON
)

BASE_CIYML=$(cat <<'YAML'
jobs:
  decide:
    name: run decision
  test:
    name: cargo test (${{ matrix.os }})
  test-macos:
    name: cargo test (macos)
  clippy:
    name: cargo clippy
  fmt:
    name: cargo fmt
  doc:
    name: cargo doc
  vendor-freshness:
    name: vendor/ satisfies Cargo.lock; git sources grounded
  regtest:
    name: regtest (Bitcoin Core 31.1)
YAML
)

# pr_with STATEMENTS: the base PR JSON after the Python statements run on it
# (d = the PR object, r = its rollup list, by_name = the rollup by name).
pr_with() {
  python3 -I -c '
import json, sys
d = json.loads(sys.argv[1])
r = d["statusCheckRollup"]
by_name = {e["name"]: e for e in r}
exec(sys.argv[2])
print(json.dumps(d))' "$BASE_PR" "$1"
}

passed=0
failed=0
# row ID WANT_EXIT PR_JSON [WANT_TEXT]... : run the script on PR #106 with
# FAKE_PR=PR_JSON (FAKE_CIYML, FAKE_RC and ARGS from the environment of the
# call; ARGS unset = "106") and check its exit code and that its output
# (stdout and stderr) contains each WANT_TEXT.
row() {
  local id=$1 want=$2 pr=$3 out rc t bad=
  shift 3
  : >"$work/args"
  rc=0
  # shellcheck disable=SC2086
  out=$(GH_ARGS="$work/args" FAKE_PR="$pr" FAKE_CIYML="${FAKE_CIYML-$BASE_CIYML}" FAKE_RC="${FAKE_RC-0}" FAKE_API_RC="${FAKE_API_RC-}" \
    bash "$script" ${ARGS-106} 2>&1) || rc=$?
  [ "$rc" = "$want" ] || bad="exit $rc, want $want"
  for t in "$@"; do
    grep -qF -- "$t" <<<"$out" || bad="${bad:+$bad; }no line contains: $t"
  done
  if [ -z "$bad" ]; then
    passed=$((passed + 1)); echo "ok   $id"
  else
    failed=$((failed + 1)); echo "FAIL $id: $bad" >&2; printf '%s\n' "$out" | sed 's/^/     | /' >&2
  fi
}

row M1 0 "$BASE_PR" "pr-merge-check: PASS (#106 $SHA)"

# M14 reads the arguments M1's run recorded.
m14_bad=
for line in pr view 106 -R bg002h/mnemonic-refugium api -H 'Accept: application/vnd.github.raw' \
  "repos/bg002h/mnemonic-refugium/contents/.github/workflows/ci.yml?ref=$SHA"; do
  grep -qxF -- "$line" "$work/args" || m14_bad="${m14_bad:+$m14_bad; }no argument line: $line"
done
if [ -z "$m14_bad" ]; then
  passed=$((passed + 1)); echo "ok   M14"
else
  failed=$((failed + 1)); echo "FAIL M14: $m14_bad" >&2; sed 's/^/     | /' "$work/args" >&2
fi

# shellcheck disable=SC2016 # ${{ matrix.os }} is the literal check name
row M2 0 "$(pr_with '
for e in r:
    if e["conclusion"] == "SKIPPED":
        e["conclusion"] = "SUCCESS"
m = by_name["cargo test (${{ matrix.os }})"]
m["name"] = "cargo test (linux)"
r.append(dict(m, name="cargo test (windows)"))')" "PASS"

row M3 1 "$(pr_with 'by_name["run decision"]["conclusion"] = "FAILURE"')" \
  "problem: CI/run decision is FAILURE" \
  "problem: CI/cargo clippy is SKIPPED without a successful 'CI/run decision'"

row M4 1 "$(pr_with 'by_name["cargo fmt"]["conclusion"] = "FAILURE"')" \
  "problem: CI/cargo fmt is FAILURE"

row M5 1 "$(pr_with 'by_name["cargo doc"].update(status="IN_PROGRESS", conclusion="")')" \
  "problem: CI/cargo doc is IN_PROGRESS"

row M6 1 "$(pr_with 'by_name["cargo doc"]["conclusion"] = "CANCELLED"')" \
  "problem: CI/cargo doc is CANCELLED"

row M7 1 "$(pr_with 'r.remove(by_name["cargo fmt"])')" \
  "problem: missing CI check 'cargo fmt'"

row M8 1 "$(pr_with 'r.append(dict(r[0], workflowName="trace", name="TRACE quote check", conclusion="SKIPPED"))')" \
  "problem: trace/TRACE quote check is SKIPPED without a successful 'trace/run decision'"

row M9 1 "$(pr_with 'd["state"] = "MERGED"')" \
  "problem: PR #106 is MERGED, not OPEN"

FAKE_RC=1 row M10 1 "$BASE_PR" "cannot read PR #106"

row M11 1 "$(pr_with 'r.clear()')" "problem: no checks on"

row M12 1 "$(pr_with 'r.append({"__typename": "StatusContext", "context": "ci/x", "state": "SUCCESS"})')" \
  "problem: ci/x is a status context, not a check run"

ARGS="" row M13 2 "$BASE_PR" "usage: bash scripts/pr-merge-check.sh <pr-number>"

FAKE_CIYML='{"name": "ci.yml", "content": "x"}' row M15 1 "$BASE_PR" \
  "cannot parse .github/workflows/ci.yml at $SHA"

# `cargo test (macos)` is test-macos's own check, so it must not stand in
# for the test matrix's `cargo test (*)` glob.
row M16 1 "$(pr_with 'r.remove(by_name["cargo test (${{ matrix.os }})"])')" \
  "problem: missing CI check 'cargo test (\${{ matrix.os }})'"

# Nor may another templated job's check, `cargo test (linux, msrv)`.
FAKE_CIYML="$BASE_CIYML
  msrv:
    name: cargo test (\${{ matrix.os }}, msrv)" \
  row M17 1 "$(pr_with 'by_name["cargo test (${{ matrix.os }})"].update(name="cargo test (linux, msrv)", conclusion="SUCCESS")')" \
  "problem: missing CI check 'cargo test (\${{ matrix.os }})'"

# Two jobs named `cargo fmt` need two checks: one check satisfies one job.
FAKE_CIYML="$BASE_CIYML
  fmt-extra:
    name: cargo fmt" \
  row M18 1 "$BASE_PR" "problem: missing CI check 'cargo fmt'"
FAKE_CIYML="$BASE_CIYML
  fmt-extra:
    name: cargo fmt" \
  row M19 0 "$(pr_with 'r.append(dict(by_name["cargo fmt"]))')" "PASS"

# A check from another workflow may not stand in for a CI job (step 4's
# workflowName filter).
row M20 1 "$(pr_with 'by_name["cargo fmt"].update(workflowName="trace", conclusion="SUCCESS")')" \
  "problem: missing CI check 'cargo fmt'"

# `run decision` SKIPPED fails even beside a successful `run decision`.
row M21 1 "$(pr_with 'r.append(dict(by_name["run decision"], conclusion="SKIPPED"))')" \
  "problem: CI/run decision is SKIPPED without a successful 'CI/run decision'"

# `pr view` succeeds but the ci.yml fetch fails (step 3).
FAKE_API_RC=1 row M22 1 "$BASE_PR" \
  "problem: cannot read .github/workflows/ci.yml at $SHA"

# A headRefOid that is not 40 lowercase hex digits is not a PR object.
row M23 1 "$(pr_with 'd["headRefOid"] = "181ca674"')" "cannot read PR #106"

echo "pr-merge-check tests: $passed passed, $failed failed"
[ "$failed" = 0 ]
