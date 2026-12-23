#!/usr/bin/env python3
"""Check the W14S2API plan/TRACE inventory and, optionally, compiled discovery.

This checks test presence, uniqueness, placement, ignored status and selection;
it cannot judge assertions, fixture coverage, or whether a mutant fails for the
right reason. Use the phase gate plus independent review for those obligations.
"""

import argparse
from collections import Counter
import importlib.util
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / "design/PLAN_build_w14-stage2-typed-results.md"
TRACE = ROOT / "design/TRACE_mr_v0_1.md"
PREFIX = "w14s2_typed_"
PHASE = "W14S2API"
COUNT = 10


def require(condition, message):
    if not condition:
        raise ValueError(message)


def cells(line):
    # Reuse the quote checker's table splitter (bars in Rust/CLI code spans).
    return QUOTES.split_cells(line)


def inventory(plan, trace):
    begin, end = "<!-- gate-rows-begin -->", "<!-- gate-rows-end -->"
    require(plan.count(begin) == plan.count(end) == 1, "plan markers missing/duplicated")
    require(plan.index(begin) < plan.index(end), "plan markers out of order")
    block = plan.split(begin)[1].split(end)[0]
    names = []
    for line in block.splitlines():
        if not line.startswith("|"):
            require(not line.strip(), "unexpected content in plan inventory")
            continue
        row = cells(line)
        if row[0] == "Test" or set(row[0]) <= set("-:"):
            continue
        require(len(row) == 3, "malformed plan row")
        match = re.fullmatch(r"`(w14s2_typed_[a-z_]+)`", row[0])
        require(match is not None and row[1] == "1", "invalid plan name/count")
        names.append(match.group(1))
    require(len(names) == COUNT, f"expected {COUNT} plan rows, got {len(names)}")
    require(len(set(names)) == len(names), "duplicated plan row")

    trace_names = []
    for line in trace.splitlines():
        if not line.startswith("|"):
            continue
        row = cells(line)
        if len(row) == 8 and (row[5] == PHASE or row[6].strip("`").startswith(PREFIX)):
            require(row[4] == "A" and row[5] == PHASE, "API TRACE row in wrong kind/phase")
            trace_names.append(row[6].strip("`"))
    require(Counter(trace_names) == Counter(names), "TRACE and plan inventories differ")
    return names


def compiled(names, discovery):
    suites = discovery.get("rust-suites")
    require(isinstance(suites, dict) and bool(suites), "missing compiled rust-suites")
    found = {name: [] for name in names}
    for suite_id, suite in suites.items():
        require(isinstance(suite, dict), f"malformed suite: {suite_id}")
        tests = suite.get("testcases")
        require(isinstance(tests, dict), f"missing testcases: {suite_id}")
        for name, metadata in tests.items():
            leaf = name.rsplit("::", 1)[-1]
            if leaf in found:
                found[leaf].append((suite_id, name, metadata))
    for name, entries in found.items():
        require(len(entries) == 1, f"{name}: expected 1 compiled test, got {len(entries)}")
        suite_id, full_name, metadata = entries[0]
        require(suite_id == "mr-codec::codec_tests" and full_name == f"api::{name}",
                f"{name}: wrong binary/module ({suite_id} {full_name})")
        require(isinstance(metadata, dict), f"{name}: missing metadata")
        require(metadata.get("ignored") is False, f"{name}: ignored or unknown ignored status")
        require(metadata.get("filter-match", {}).get("status") == "matches",
                f"{name}: not selected")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nextest-json", type=Path,
                        help="unmodified cargo nextest list --message-format json output")
    parser.add_argument("--filter", action="store_true", help="print exact nextest filter only")
    args = parser.parse_args()
    try:
        names = inventory(PLAN.read_text(), TRACE.read_text())
        if args.nextest_json is not None:
            compiled(names, json.loads(args.nextest_json.read_text()))
        if args.filter:
            print("test(/(^|::)(" + "|".join(names) + ")$/)")
        else:
            mode = "plan/TRACE + compiled selection" if args.nextest_json else "plan/TRACE only"
            print(f"PASS: {len(names)} W14S2API rows ({mode})")
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    return 0


_spec = importlib.util.spec_from_file_location("w14s2_trace_quotes", ROOT / "scripts/trace-quote-check.py")
QUOTES = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = QUOTES
_spec.loader.exec_module(QUOTES)

if __name__ == "__main__":
    sys.exit(main())
