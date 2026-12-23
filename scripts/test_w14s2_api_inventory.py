#!/usr/bin/env python3
"""Adversarial fixtures for missing/ignored/misselected acceptance tests."""

from copy import deepcopy
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("inventory", Path(__file__).with_name("w14s2-api-inventory.py"))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class InventoryTests(unittest.TestCase):
    def setUp(self):
        self.plan = gate.PLAN.read_text()
        self.trace = gate.TRACE.read_text()
        self.names = gate.inventory(self.plan, self.trace)
        self.suite = "mr-codec::codec_tests"
        self.first = f"api::{self.names[0]}"
        self.data = {"rust-suites": {self.suite: {"testcases": {
            f"api::{name}": {"ignored": False, "filter-match": {"status": "matches"}}
            for name in self.names}}}}

    def test_complete_selection(self):
        gate.compiled(self.names, self.data)

    def test_missing_test(self):
        del self.data["rust-suites"][self.suite]["testcases"][self.first]
        with self.assertRaisesRegex(ValueError, "got 0"):
            gate.compiled(self.names, self.data)

    def test_duplicate_binary(self):
        self.data["rust-suites"]["duplicate"] = deepcopy(self.data["rust-suites"][self.suite])
        with self.assertRaisesRegex(ValueError, "got 2"):
            gate.compiled(self.names, self.data)

    def test_wrong_binary(self):
        self.data["rust-suites"]["mr-cli::cli_tests"] = self.data["rust-suites"].pop(self.suite)
        with self.assertRaisesRegex(ValueError, "wrong binary/module"):
            gate.compiled(self.names, self.data)

    def test_wrong_module(self):
        tests = self.data["rust-suites"][self.suite]["testcases"]
        tests[self.first.replace("api::", "other::")] = tests.pop(self.first)
        with self.assertRaisesRegex(ValueError, "wrong binary/module"):
            gate.compiled(self.names, self.data)

    def test_ignored(self):
        self.data["rust-suites"][self.suite]["testcases"][self.first]["ignored"] = True
        with self.assertRaisesRegex(ValueError, "ignored"):
            gate.compiled(self.names, self.data)

    def test_unselected(self):
        self.data["rust-suites"][self.suite]["testcases"][self.first]["filter-match"] = {"status": "mismatch"}
        with self.assertRaisesRegex(ValueError, "not selected"):
            gate.compiled(self.names, self.data)

    def test_empty_discovery(self):
        with self.assertRaisesRegex(ValueError, "rust-suites"):
            gate.compiled(self.names, {})

    def test_plan_duplicate(self):
        with self.assertRaisesRegex(ValueError, "duplicated plan"):
            gate.inventory(self.plan.replace(self.names[0], self.names[1]), self.trace)

    def test_plan_and_trace_cannot_both_drop_a_row(self):
        plan = "\n".join(line for line in self.plan.splitlines() if f"`{self.names[0]}`" not in line)
        trace = "\n".join(line for line in self.trace.splitlines() if self.names[0] not in line)
        with self.assertRaisesRegex(ValueError, "expected 10"):
            gate.inventory(plan, trace)

    def test_trace_mismatch(self):
        with self.assertRaisesRegex(ValueError, "inventories differ"):
            gate.inventory(self.plan, self.trace.replace(self.names[0], self.names[1]))

    def test_wrong_phase(self):
        with self.assertRaisesRegex(ValueError, "wrong kind/phase"):
            gate.inventory(self.plan, self.trace.replace("| W14S2API |", "| W14S2 |", 1))

    def test_plan_count_must_be_one(self):
        with self.assertRaisesRegex(ValueError, "invalid plan name/count"):
            gate.inventory(self.plan.replace(f"`{self.names[0]}` | 1 |", f"`{self.names[0]}` | 0 |"), self.trace)


if __name__ == "__main__":
    unittest.main()
