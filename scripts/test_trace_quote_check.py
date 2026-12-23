#!/usr/bin/env python3
"""Tests for scripts/trace-quote-check.py: `python3 scripts/test_trace_quote_check.py`.

Python 3 standard library only, like the checker.
"""

import importlib.util
import io
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True  # no __pycache__ left in scripts/
_spec = importlib.util.spec_from_file_location("trace_quote_check", HERE / "trace-quote-check.py")
tqc = importlib.util.module_from_spec(_spec)
sys.modules["trace_quote_check"] = tqc
_spec.loader.exec_module(tqc)

SPEC = """\
# Spec

`mr verify <mr1>` checks the **whole** card, and
  prints "seat <i>: ok" on its own line.

> A block-quoted rule that wraps
> over two lines.

| Verb | Rule |
|---|---|
| `create` | refuses a key \\| a plate |
"""

TRACE = """\
Some prose with a | bar that is not a table.

| Spec § | Line | Quote | Rule (short) | Kind | Phase | Test-row prefix | Gate |
|---|---|---|---|---|---|---|---|
| §1 | L3 | "`mr verify <mr1>` checks the whole card" | r | P | M1 | row_found |  |
| §1 | L4 | "prints \\"seat <i>: ok\\" on its" | r | P | M1 | row_escaped_quotes |  |
| §1 | L6 | "A block-quoted rule that wraps over two lines." | r | P | M1 | row_block_quote |  |
| §1 | L9 | "refuses a key \\| a plate" | r | P | M1 | row_table_bar |  |
| §1 | L9 | "create … a plate" | r | P | M1 | row_elision_across_cells |  |
| §1 | L3 | "no such words" | r | P | M1 | row_one_missing |  |
| §1 | L4 | prints "seat \\<i\\>: ok" on its own line | r | P | M1 | row_bare |  |
| §1 | L4 | bare text the spec lacks | r | P | M1 | row_bare_missing |  |
| §1 | — | — | r | P | M1 | row_dash |  |
| §1 | — | (same) | r | P | M1 | row_same |  |
| §1 | — | (build reading, E57 "Nits") | r | P | M1 | row_errata_note |  |

| § | Line | Errata | Rule | Kind | Phase | Test | Status |
|---|---|---|---|---|---|---|---|
| §1 | L3 | "not a quote column" | r | P | M1 | row_other_table |  |
"""


def run(argv):
    buf = io.StringIO()
    with redirect_stdout(buf):
        code = tqc.main(argv)
    return code, buf.getvalue()


class CheckTests(unittest.TestCase):
    def setUp(self):
        self.res = tqc.check(TRACE, SPEC)
        self.missing = {(r.test, p) for r, p in self.res.misses}

    def test_only_quote_tables_are_read(self):
        tests = [r.test for r in tqc.trace_rows(TRACE)]
        self.assertNotIn("row_other_table", tests)
        self.assertEqual(self.res.rows, 11)

    def test_found_quotes_are_not_misses(self):
        found = {r.test for r, _ in self.res.misses}
        for t in (
            "row_found",
            "row_escaped_quotes",
            "row_block_quote",
            "row_table_bar",
            "row_elision_across_cells",
            "row_bare",
        ):
            self.assertNotIn(t, found, t)

    def test_each_missing_piece_is_reported(self):
        self.assertEqual(
            self.missing,
            {
                ("row_one_missing", "no such words"),
                ("row_bare_missing", "bare text the spec lacks"),
            },
        )

    def test_uncited_rows(self):
        self.assertEqual(
            [r.test for r in self.res.uncited], ["row_dash", "row_same", "row_errata_note"]
        )
        self.assertEqual(self.res.quoted, 8)

    def test_end_punctuation_is_ignored(self):
        res = tqc.check(
            '| § | Line | Quote | R | Test |\n|---|---|---|---|---|\n| §1 | L3 | "checks the whole card," | r | t |\n',
            SPEC,
        )
        self.assertEqual(res.misses, [])


ROW_TABLE = "| § | Line | Quote | R | Test |\n|---|---|---|---|---|\n"


class ShapeTests(unittest.TestCase):
    """Quote cells the r1 review found the first version skipped (I1)."""

    def one(self, cell, spec=SPEC):
        return tqc.check(ROW_TABLE + f"| §1 | L3 | {cell} | r | row |\n", spec)

    def test_open_quote_is_read(self):
        self.assertEqual(self.one('"checks the **whole** card, and `prints').misses, [])
        res = self.one('"checks the half card, and `prints')
        self.assertEqual([p for _, p in res.misses], ["checks the half card, and prints"])

    def test_doubled_quote_is_read(self):
        self.assertEqual(self.one('""checks the whole card""').misses, [])
        res = self.one('""no such words"')
        self.assertEqual([p for _, p in res.misses], ["no such words"])

    def test_bar_in_a_code_span_stays_in_its_cell(self):
        spec = SPEC + "\nRun `mr units <template|mr1|md1>` on it.\n"
        res = self.one('"`mr units <template|mr1>`"', spec)
        self.assertEqual([p for _, p in res.misses], ["mr units <template|mr1>"])
        self.assertEqual(self.one('"`mr units <template|mr1|md1>`"', spec).misses, [])

    def test_quote_marks_alone_are_unparsed(self):
        res = self.one('""')
        self.assertEqual([r.test for r in res.unparsed], ["row"])
        self.assertEqual(res.uncited, [])

    def test_inner_quote_marks_are_part_of_the_quote(self):
        # r2 I1: the text between the outer quote marks is one quote; the
        # short bits between inner marks ("seat <i>: ok") do not stand alone.
        self.assertEqual(self.one('"prints "seat <i>: ok" on its own line"').misses, [])
        res = self.one('"prints "seat <i>: ok" in another place"')
        self.assertEqual(
            [p for _, p in res.misses], ['prints "seat <i>: ok" in another place']
        )

    def test_text_after_an_inner_quote_mark_is_checked(self):
        # r3 I1: a change after the first inner quote mark fails the row.
        res = self.one('"prints "seat <i>: ok" on its own page"')
        self.assertEqual([p for _, p in res.misses], ['prints "seat <i>: ok" on its own page'])

    def test_escaped_quote_marks_inside(self):
        spec = SPEC + '\nit prints "1 epoch ≈ 102.4 days" there\n'
        self.assertEqual(self.one('"\\"1 epoch ≈ 102.4 days\\""', spec).misses, [])

    def test_unbalanced_backtick_column_count_is_unparsed(self):
        # r2 M1: a bar in a code span and an odd backtick later: neither
        # reading of the bars gives the header's columns.
        res = tqc.check(
            ROW_TABLE + '| §1 | L3 | "`mr units <template|mr1>`" | r ` | row |\n', SPEC
        )
        self.assertEqual([r.line for r in res.unparsed], [3])

    def test_an_ellipsis_of_the_spec_is_matched_whole(self):
        spec = SPEC + "\nchunks mr1…, then <s,…>] close.\n"
        self.assertEqual(self.one('"chunks mr1…, then <s,…>] close"', spec).misses, [])
        # Split only on a miss: each piece is then looked for alone.
        res = self.one('"chunks mr1… nowhere at all"', spec)
        self.assertEqual([p for _, p in res.misses], ["nowhere at all"])


class MainTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        d = Path(self.dir.name)
        self.trace, self.spec, self.allow = d / "TRACE.md", d / "SPEC.md", d / "allow.txt"
        self.trace.write_text(TRACE, encoding="utf-8")
        self.spec.write_text(SPEC, encoding="utf-8")
        self.args = ["--trace", str(self.trace), "--spec", str(self.spec), "--allowlist", str(self.allow)]

    def tearDown(self):
        self.dir.cleanup()

    def test_new_miss_fails(self):
        code, out = run(self.args)
        self.assertEqual(code, 1)
        self.assertIn('NEW: TRACE L', out)
        self.assertIn('"no such words"', out)

    def test_report_only_passes(self):
        code, out = run(self.args + ["--report-only"])
        self.assertEqual(code, 0)
        self.assertIn("2 new", out)

    def test_allowlisted_misses_pass_and_new_ones_fail(self):
        self.assertEqual(run(self.args + ["--write-allowlist"])[0], 0)
        code, out = run(self.args)
        self.assertEqual(code, 0, out)
        self.assertIn("0 new, 2 allowlisted", out)
        # A new stale quote fails even with the list in place.
        self.trace.write_text(
            TRACE + '\n| § | Line | Quote | R | Test |\n|---|---|---|---|---|\n| §1 | L3 | "a new stale quote" | r | row_new |\n',
            encoding="utf-8",
        )
        code, out = run(self.args)
        self.assertEqual(code, 1)
        self.assertIn("row_new", out)

    def test_new_row_copying_an_allowlisted_stale_quote_fails(self):
        run(self.args + ["--write-allowlist"])
        self.trace.write_text(
            TRACE + '\n| § | Line | Quote | R | Test |\n|---|---|---|---|---|\n| §1 | L3 | "no such words" | r | row_copy |\n',
            encoding="utf-8",
        )
        code, out = run(self.args)
        self.assertEqual(code, 1)
        self.assertIn("row_copy", out)

    def test_fixed_quote_makes_its_entry_stale(self):
        run(self.args + ["--write-allowlist"])
        self.spec.write_text(SPEC + "\nno such words\n", encoding="utf-8")
        code, out = run(self.args)
        self.assertEqual(code, 1, "a stale entry fails: the list only shrinks")
        self.assertIn('stale allowlist entry (the spec holds it, or that row no longer quotes it): ["row_one_missing", "no such words"]', out)

    def test_unparsed_row_fails(self):
        self.trace.write_text(TRACE + "\n" + ROW_TABLE + '| §1 | L3 | "" | r | row_empty |\n', encoding="utf-8")
        run(self.args + ["--write-allowlist"])
        code, out = run(self.args)
        self.assertEqual(code, 1)
        self.assertIn("UNPARSED: TRACE L", out)
        self.assertIn("row_empty", out)

    def test_unreadable_file_is_exit_2(self):
        code, _ = run(["--trace", str(self.trace) + ".none", "--spec", str(self.spec)])
        self.assertEqual(code, 2)

    def test_bad_allowlist_line_is_named(self):
        self.allow.write_text("not json\n", encoding="utf-8")
        err = io.StringIO()
        with redirect_stderr(err):
            code, _ = run(self.args)
        self.assertEqual(code, 2)
        self.assertIn("allow.txt:1", err.getvalue())


if __name__ == "__main__":
    unittest.main()
