#!/usr/bin/env bash
# scripts/pr-merge-check.sh -- does an open mnemonic-refugium pull request
# pass SPEC.md section 4.3's merge rule (ci-skip-constellation)?
#
# It reads the PR's status check rollup (what GitHub shows at merge time)
# and the PR head's .github/workflows/ci.yml, prints one line per check and
# one line per problem, and a verdict. It never merges, approves, edits or
# pushes anything.
#
# The rule: the PR is OPEN; every job in the head's ci.yml has a check in
# the rollup from the workflow `CI` (a job's check name is its `name:`, or
# its job id when it has none; each `${{ ... }}` in a name matches any
# text, since a skipped matrix job keeps its unexpanded name); the rollup is
# not empty; and every rollup element is a completed check run that
# concluded SUCCESS, or SKIPPED beside a SUCCESS `run decision` check of
# the same workflow (`run decision` itself may not be SKIPPED).
#
# It checks CI only: not review state, not draft state. A PR that touches
# only paths ci.yml's paths-ignore lists has no CI checks and fails here: a
# human decides those.
#
# Exit 0 = PASS, 1 = FAIL, 2 = usage or environment error.
# Environment: PR_MERGE_CHECK_GH (default gh) names the gh command;
# PR_MERGE_CHECK_REPO (default bg002h/mnemonic-refugium) names the repo.
# Needs python3 with PyYAML.
#
# usage: bash scripts/pr-merge-check.sh <pr-number>
set -euo pipefail

usage() {
  echo "usage: bash scripts/pr-merge-check.sh <pr-number>" >&2
  exit 2
}
[ $# -eq 1 ] || usage
[[ $1 =~ ^[0-9]+$ ]] || usage
n=$1

if ! python3 -c 'import yaml' >/dev/null 2>&1; then
  echo "pr-merge-check: python3 with PyYAML is required" >&2
  exit 2
fi

GH=${PR_MERGE_CHECK_GH:-gh}
REPO=${PR_MERGE_CHECK_REPO:-bg002h/mnemonic-refugium}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Step 1 failed: no head sha is known, so no other step can run.
cannot_read_pr() {
  echo "problem: cannot read PR #$n"
  echo "pr-merge-check: FAIL (#$n): 1 problem(s)"
  exit 1
}

# The evaluator. `head PR_JSON` prints the head sha when PR_JSON is the
# object `gh pr view --json state,headRefOid,statusCheckRollup` prints, and
# exits 1 otherwise. `check N SHA PR_JSON CI_YML FETCH_RC` applies steps 2-7
# and exits 0 (PASS) or 1 (FAIL).
cat >"$tmp/evaluate.py" <<'PY'
import json
import re
import sys


def read_pr(path):
    """The PR object, or None when it is not the JSON gh prints."""
    try:
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
    except (OSError, ValueError):
        return None
    if not isinstance(d, dict):
        return None
    if not isinstance(d.get("state"), str):
        return None
    sha = d.get("headRefOid")
    if not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha):
        return None
    rollup = d.get("statusCheckRollup")
    if not isinstance(rollup, list) or not all(isinstance(e, dict) for e in rollup):
        return None
    return d


def text(v):
    """A rollup field as printed text; a missing or empty field is (none)."""
    if v is None or v == "":
        return "(none)"
    return str(v)


def expected_checks(path):
    """[(expected name, regex)] for every job in ci.yml, or None when it
    cannot be parsed (PyYAML raises, or the result is not a mapping whose
    `jobs` is a non-empty mapping of job ids to mappings)."""
    import yaml

    try:
        with open(path, encoding="utf-8") as f:
            doc = yaml.safe_load(f)
    except Exception:
        return None
    if not isinstance(doc, dict):
        return None
    jobs = doc.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        return None
    out = []
    for job_id, job in jobs.items():
        if not isinstance(job_id, str) or not isinstance(job, dict):
            return None
        name = job.get("name", job_id)
        if not isinstance(name, str):
            return None
        parts = re.split(r"\$\{\{.*?\}\}", name, flags=re.S)
        out.append((name, re.compile(".*".join(re.escape(p) for p in parts), re.S)))
    return out


def finish(n, sha, problems, lines):
    for line in lines:
        print(line)
    for p in problems:
        print("problem: " + p)
    if problems:
        print("pr-merge-check: FAIL (#%s %s): %d problem(s)" % (n, sha, len(problems)))
        sys.exit(1)
    print("pr-merge-check: PASS (#%s %s)" % (n, sha))
    sys.exit(0)


def check(n, sha, pr_path, ciyml_path, fetch_rc):
    d = read_pr(pr_path)
    if d is None:  # bash checked it already; fail closed all the same
        print("problem: cannot read PR #%s" % n)
        print("pr-merge-check: FAIL (#%s): 1 problem(s)" % n)
        sys.exit(1)
    problems = []
    # Step 2.
    if d["state"] != "OPEN":
        problems.append("PR #%s is %s, not OPEN" % (n, d["state"]))
    # Step 3: a ci.yml that cannot be read or parsed ends the check here.
    if fetch_rc != "0":
        problems.append("cannot read .github/workflows/ci.yml at %s" % sha)
        finish(n, sha, problems, [])
    expected = expected_checks(ciyml_path)
    if expected is None:
        problems.append("cannot parse .github/workflows/ci.yml at %s" % sha)
        finish(n, sha, problems, [])
    rollup = d["statusCheckRollup"]
    # Step 4. A check that another job's pattern also matches belongs to
    # that job unless it is this job's exact name, so it may not satisfy
    # this job's glob. Each job needs a check of its own: one check cannot
    # satisfy two jobs (two jobs with the same name need two checks).
    cands = []
    for i, (name, rx) in enumerate(expected):
        others = [o for j, (_, o) in enumerate(expected) if j != i]
        cands.append([
            k for k, e in enumerate(rollup)
            if e.get("workflowName") == "CI"
            and isinstance(e.get("name"), str)
            and rx.fullmatch(e["name"])
            and (e["name"] == name or not any(o.fullmatch(e["name"]) for o in others))
        ])
    owner = {}

    def take(i, seen):
        for k in cands[i]:
            if k not in seen:
                seen.add(k)
                if k not in owner or take(owner[k], seen):
                    owner[k] = i
                    return True
        return False

    for i, (name, _) in enumerate(expected):
        if not take(i, set()):
            problems.append("missing CI check '%s'" % name)
    # Step 5.
    if not rollup:
        problems.append("no checks on %s" % sha)
    # Step 6.
    decided = {
        e.get("workflowName")
        for e in rollup
        if e.get("name") == "run decision" and e.get("conclusion") == "SUCCESS"
    }
    lines = []
    for e in rollup:
        if e.get("__typename") != "CheckRun":
            label = text(e.get("context") or e.get("name"))
            problems.append("%s is a status context, not a check run" % label)
            lines.append("  %s  %s  FAIL" % (label, text(e.get("state"))))
            continue
        wf, name = text(e.get("workflowName")), text(e.get("name"))
        status, conclusion = e.get("status"), e.get("conclusion")
        if status != "COMPLETED":
            shown, problem = text(status), "%s/%s is %s" % (wf, name, text(status))
        elif conclusion == "SUCCESS":
            shown, problem = "SUCCESS", None
        elif conclusion == "SKIPPED":
            shown, problem = "SKIPPED", None
            if e.get("name") == "run decision" or e.get("workflowName") not in decided:
                problem = "%s/%s is SKIPPED without a successful '%s/run decision'" % (wf, name, wf)
        else:
            shown, problem = text(conclusion), "%s/%s is %s" % (wf, name, text(conclusion))
        if problem is not None:
            problems.append(problem)
        lines.append("  %s/%s  %s  %s" % (wf, name, shown, "ok" if problem is None else "FAIL"))
    # Step 7.
    finish(n, sha, problems, lines)


if sys.argv[1] == "head":
    d = read_pr(sys.argv[2])
    if d is None:
        sys.exit(1)
    print(d["headRefOid"])
elif sys.argv[1] == "check":
    check(*sys.argv[2:7])
else:
    sys.exit(2)
PY

# Step 1.
"$GH" pr view "$n" -R "$REPO" --json state,headRefOid,statusCheckRollup >"$tmp/pr.json" || cannot_read_pr
sha=$(python3 "$tmp/evaluate.py" head "$tmp/pr.json") || cannot_read_pr

# Step 3's fetch; the evaluator reports a failure after step 2.
fetch_rc=0
"$GH" api -H 'Accept: application/vnd.github.raw' "repos/$REPO/contents/.github/workflows/ci.yml?ref=$sha" >"$tmp/ci.yml" || fetch_rc=$?

# Steps 2-7.
python3 "$tmp/evaluate.py" check "$n" "$sha" "$tmp/pr.json" "$tmp/ci.yml" "$fetch_rc"
