#!/usr/bin/env python3
"""Tests for scripts/trace-runs-check.py: `python3 scripts/test_trace_runs_check.py`.

Python 3 standard library only, like the checker. Each test builds a small
repository in a temporary folder: a TRACE file and one test crate.
"""

import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True  # no __pycache__ left in scripts/
_spec = importlib.util.spec_from_file_location("trace_runs_check", HERE / "trace-runs-check.py")
trc = importlib.util.module_from_spec(_spec)
sys.modules["trace_runs_check"] = trc
_spec.loader.exec_module(trc)

# A test crate: `mr` starts the binary, `printed` takes a backticked command
# out of printed text, `words` splits a command into arguments.
TESTS_RS = r'''
use std::process::{Command, Output};

/// Runs `mr` with `args`.
fn mr(args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mr")).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The first backticked span of `t` that starts with `head`.
fn printed(t: &str, head: &str) -> String {
    t.split('`').skip(1).step_by(2).find(|s| s.starts_with(head)).unwrap().to_owned()
}

/// `cmd`'s words, without its leading `mr`.
fn words(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().skip(1).map(str::to_owned).collect()
}

fn create() -> Output {
    mr(&["create".to_owned()])
}

/// Follows the printed check: the helper runs what it finds.
fn follow(t: &str) -> Output {
    let cmd = printed(t, "mr verify");
    mr(&words(&cmd))
}

/// An in-process model of `md encode`.
fn md_encode_in_process(cmd: &str) -> Vec<String> {
    cmd.split(' ').map(str::to_owned).collect()
}

#[test]
fn row_runs() {
    let o = create();
    let cmd = printed(&out(&o), "mr verify");
    let again = mr(&words(&cmd));
    assert!(again.status.success());
}

#[test]
fn row_pins() {
    let o = create();
    let cmd = printed(&out(&o), "mr verify");
    assert_eq!(cmd, "mr verify CARD --digest D");
    // `mr` runs, but with arguments the test typed.
    let again = mr(&["verify".to_owned(), "CARD".to_owned()]);
    assert!(again.status.success());
}

#[test]
fn row_retyped() {
    let o = create();
    assert!(out(&o).contains("`mr verify CARD`"));
    let again = mr(&["verify".to_owned(), "CARD".to_owned()]);
    assert!(again.status.success());
}

#[test]
fn row_helper_runs() {
    let o = create();
    assert!(follow(&out(&o)).status.success());
}

#[test]
fn row_closure_runs() {
    let o = create();
    let run = |w: &[String]| -> Output { mr(w) };
    let cmd = printed(&out(&o), "mr verify");
    assert!(run(&words(&cmd)).status.success());
}

#[test]
fn row_line_runs() {
    let o = create();
    let t = out(&o);
    let line = t.lines().find(|l| l.starts_with("mr verify ")).unwrap().to_owned();
    assert!(mr(&words(&line)).status.success());
}

#[test]
fn row_in_process_runs() {
    let o = create();
    let cmd = printed(&out(&o), "md encode");
    assert!(!md_encode_in_process(&cmd).is_empty());
}

#[test]
#[ignore = "needs a node"]
fn row_ignored_runs() {
    let o = create();
    let mut w = words(&printed(&out(&o), "mr verify"));
    w.push("--network".to_owned());
    assert!(mr(&w).status.success());
}

const FEED: &str = "printf '%s\\n' '";

/// Runs `script` under `sh`.
fn sh(script: &str) -> Output {
    Command::new("sh").arg("-c").arg(script).output().unwrap()
}

#[test]
fn row_const_runs() {
    let t = out(&create());
    for l in t.lines() {
        let Some(rest) = l.strip_prefix(FEED) else {
            continue;
        };
        assert!(sh(&format!("{FEED}{rest}")).status.success());
    }
}

#[test]
fn row_plain() {
    assert!(out(&create()).contains("set id"));
}

/// Not a test: a TRACE row naming it names no test.
fn row_helper_only() {}

// House phrasing (review r1 C1): pin tests of rows that name a verb bare.
#[test]
fn row_house_rule() {
    assert!(out(&create()).contains("member --for-spend"));
}

#[test]
fn row_house_quote() {
    assert!(out(&create()).contains("member --for-spend"));
}

#[test]
fn row_house_command() {
    assert!(out(&create()).contains("--seeds"));
}

// A printed value in a command the test typed (review r1 C2, probe a2).
#[test]
fn row_typed_verb_printed_value() {
    let o = create();
    assert!(mr(&["verify".to_owned(), printed(&out(&o), "mr verify")]).status.success());
}

#[test]
fn row_typed_verb_in_a_variable() {
    let o = create();
    let mut a = vec!["verify".to_owned()];
    a.push(printed(&out(&o), "mr verify"));
    assert!(mr(&a).status.success());
}

/// `mr verify CARD`, the verb typed here.
fn verify_card(card: &str) -> Output {
    mr(&["verify".to_owned(), card.to_owned()])
}

/// The same, one level further down.
fn verify_again(card: &str) -> Output {
    verify_card(card)
}

#[test]
fn row_typed_verb_in_a_closure() {
    let o = create();
    let go = |c: String| mr(&["verify".to_owned(), c]);
    assert!(go(printed(&out(&o), "mr verify")).status.success());
}

#[test]
fn row_typed_verb_in_a_helper() {
    let o = create();
    assert!(verify_card(&printed(&out(&o), "mr verify")).status.success());
}

#[test]
fn row_typed_verb_two_levels_down() {
    let o = create();
    assert!(verify_again(&printed(&out(&o), "mr verify")).status.success());
}

/// The same, generic in its argument.
fn verify_any<S: AsRef<str>>(card: S) -> Output {
    mr(&["verify".to_owned(), card.as_ref().to_owned()])
}

#[test]
fn row_typed_verb_in_a_generic_helper() {
    let o = create();
    assert!(verify_any(printed(&out(&o), "mr verify")).status.success());
}

const VERIFY: &str = "verify";

#[test]
fn row_typed_verb_in_a_constant() {
    let o = create();
    assert!(mr(&[VERIFY.to_owned(), printed(&out(&o), "mr verify")]).status.success());
}

#[test]
fn row_typed_verb_format() {
    let o = create();
    let cmd = format!("mr verify {}", printed(&out(&o), "mr verify"));
    assert!(mr(&words(&cmd)).status.success());
}

// Typed verbs that are not the run's argv: these still run what is printed.
#[test]
fn row_runs_after_a_typed_create() {
    let o = mr(&["create".to_owned()]);
    let cmd = printed(&out(&o), "mr verify");
    assert!(mr(&words(&cmd)).status.success());
}

/// Makes a card (its verb typed), then runs `cmd`.
fn create_then_run(cmd: &str) -> Output {
    let _ = mr(&["create".to_owned()]);
    mr(&words(cmd))
}

#[test]
fn row_helper_runs_despite_a_typed_create() {
    let o = create();
    assert!(create_then_run(&printed(&out(&o), "mr verify")).status.success());
}

#[test]
fn row_closure_name_is_not_an_argv() {
    let export = |k: &str| mr(&["export".to_owned(), k.to_owned()]);
    let o = export("K");
    let cmd = printed(&out(&o), "mr verify");
    assert!(mr(&words(&cmd)).status.success());
}

#[test]
fn row_verb_in_a_message() {
    let o = create();
    let cmd = out(&o).split('`').nth(1).map(str::to_owned).expect("verify");
    assert!(mr(&words(&cmd)).status.success());
}

// Text the test wrote, searched as if printed (review r1 I1, probe a3).
#[test]
fn row_written_receiver() {
    let _o = create();
    let typed = format!("`mr verify {} --digest D`", "CARD");
    let cmd = typed.split('`').nth(1).unwrap().to_owned();
    assert!(mr(&words(&cmd)).status.success());
}

const NOTE: &str = "run `mr verify CARD` now";

#[test]
fn row_const_receiver() {
    let _o = create();
    let cmd = NOTE.split('`').nth(1).unwrap().to_owned();
    assert!(mr(&words(&cmd)).status.success());
}

#[test]
fn row_literal_receiver() {
    let _o = create();
    let cmd = "run `mr verify CARD` now".split('`').nth(1).unwrap().to_owned();
    assert!(mr(&words(&cmd)).status.success());
}

#[test]
fn row_helper_given_text() {
    let _o = create();
    assert!(follow("run `mr verify CARD --digest D` now").status.success());
}

#[test]
fn row_helper_given_a_constant() {
    let _o = create();
    assert!(follow(NOTE).status.success());
}

#[test]
fn row_helper_given_a_bound_constant() {
    let _o = create();
    let t = NOTE;
    let again = t;
    assert!(follow(again).status.success());
}

#[test]
fn row_source_given_text() {
    let _o = create();
    let cmd = printed("run `mr verify CARD` now", "mr verify");
    assert!(mr(&words(&cmd)).status.success());
}

// An `if let` binds only its own expression, not its block.
#[test]
fn row_if_let_block() {
    let o = create();
    if let Some(c) = Some(String::new()) {
        let _seen = printed(&out(&o), "mr verify");
        assert!(mr(&words(&c)).status.success());
    }
}
'''

HEAD = "| Spec § | Line | Quote | Rule (short) | Kind | Phase | Test-row prefix | Gate |\n|---|---|---|---|---|---|---|---|\n"


def row(quote, rule, kind, test):
    return f"| §7 | L1 | {quote} | {rule} | {kind} | M1 | {test} |  |\n"


CMD_QUOTE = '"check it with `mr verify <mr1> --digest D`"'

TRACE = (
    "# TRACE\n\nProse with a | bar, not a table.\n\n"
    + HEAD
    + row(CMD_QUOTE, "the check", "O", "row_runs")
    + row(CMD_QUOTE, "the check", "O", "row_pins")
    + row(CMD_QUOTE, "the check", "O", "row_retyped")
    + row(CMD_QUOTE, "the check", "O", "row_helper_runs")
    + row(CMD_QUOTE, "the check", "O", "row_closure_runs")
    + row(CMD_QUOTE, "the check", "O", "row_line_runs")
    + row('"the `md encode` line"', "the md line", "W", "row_in_process_runs")
    + row(CMD_QUOTE, "the check", "P", "row_ignored_runs")
    + row('"each call line, `printf \'%s\' … | bitcoin-cli -stdin`"', "the calls", "O", "row_const_runs")
    + row('"the card holds a set id"', "set id", "A", "row_plain")
    + row('"`mr verify <mr1>` [--digest D]"', "verify --digest", "F", "row_plain")
    + row("—", "(run what you print) the lead followed", "P", "row_rwp")
    + row("(same)", "the hint names `mr units <mr1>`", "P", "row_hint")
    + row(CMD_QUOTE, "**RETIRED at `abc1234`** (was: the check)", "O", "row_retired")
    + row(CMD_QUOTE, "the check", "O", "row_missing")
    + row(CMD_QUOTE, "the check", "O", "row_helper_only")
    + row(CMD_QUOTE, "the check", "O", "row_pins, row_runs")
    # House phrasing (r1 C1): a bare verb and "stem"/"command", in the Rule
    # or the Quote.
    + row('"each label is the binding list"', "`export` prints the ready command stem", "O", "row_house_rule")
    + row('"the ready command stem for `member --for-spend`"', "seating labels", "O", "row_house_quote")
    + row('"by heir kits, the command"', "a letter names `mr verify --network <net> --seeds S`", "O", "row_house_command")
    + "".join(
        row(CMD_QUOTE, "the check", "O", t)
        for t in (
            "row_typed_verb_printed_value",
            "row_typed_verb_in_a_variable",
            "row_typed_verb_in_a_closure",
            "row_typed_verb_in_a_helper",
            "row_typed_verb_two_levels_down",
            "row_typed_verb_in_a_generic_helper",
            "row_typed_verb_in_a_constant",
            "row_typed_verb_format",
            "row_runs_after_a_typed_create",
            "row_helper_runs_despite_a_typed_create",
            "row_closure_name_is_not_an_argv",
            "row_verb_in_a_message",
            "row_written_receiver",
            "row_const_receiver",
            "row_literal_receiver",
            "row_helper_given_text",
            "row_helper_given_a_constant",
            "row_helper_given_a_bound_constant",
            "row_source_given_text",
            "row_if_let_block",
        )
    )
    + "\n| § | Line | Quote | Rule | Test | Status |\n|---|---|---|---|---|---|\n"
    + "| §5 | L2 | \"run `mr child --letters <L>`\" | the child line | row_kindless |  |\n"
    + "\n| § | Line | Errata | Rule | Kind | Phase | Test | Status |\n|---|---|---|---|---|---|---|---|\n"
    + "| §7 | L3 | \"run `mr verify`\" | r | O | M1 | row_other_table |  |\n"
)


def repo(trace=TRACE, tests=TESTS_RS):
    """A temporary repository: (its folder, the TRACE path)."""
    d = tempfile.TemporaryDirectory()
    root = Path(d.name)
    (root / "design").mkdir()
    t = root / "design" / "TRACE.md"
    t.write_text(trace, encoding="utf-8")
    td = root / "crates" / "c" / "tests"
    td.mkdir(parents=True)
    (td / "items.rs").write_text(tests, encoding="utf-8")
    return d, root, t


def seed_rows(path, res):
    """Write a rows list holding every row `res` judged as "printed" (the
    seed rule: what `trc.check` with no list judges)."""
    path.write_text("".join(json.dumps([r.test, "printed"]) + "\n" for r in res.rows), encoding="utf-8")


def run(argv):
    buf, ebuf = io.StringIO(), io.StringIO()
    with redirect_stdout(buf), redirect_stderr(ebuf):
        code = trc.main(argv)
    return code, buf.getvalue() + ebuf.getvalue()


class Fixture(unittest.TestCase):
    def setUp(self):
        self._d, self.root, self.trace = repo()
        self.allow = self.root / "allow.txt"
        self.res = trc.check(self.trace.read_text(encoding="utf-8"), self.root)
        self.verdict = {r.test: r for r in self.res.rows}
        self.rows = self.root / "rows.txt"
        seed_rows(self.rows, self.res)

    def tearDown(self):
        self._d.cleanup()

    def args(self, *more):
        return [
            "--trace", str(self.trace), "--tests-root", str(self.root),
            "--allowlist", str(self.allow), "--rows", str(self.rows), *more,
        ]

    def misses(self):
        return {(r.test, why) for r, why in self.res.misses}


class SelectionTests(Fixture):
    def test_command_quote_selects_the_row(self):
        for t in ("row_runs", "row_pins", "row_retyped", "row_in_process_runs", "row_kindless"):
            self.assertIn(t, self.verdict, t)
            self.assertIn("quote", self.verdict[t].why, t)

    def test_non_command_row_is_ignored(self):
        # `row_plain` quotes no command (Kind A) and its other row is a
        # flag row (Kind F): neither is a printed-command row.
        self.assertNotIn("row_plain", self.verdict)

    def test_run_note_and_hint_select_the_row(self):
        self.assertEqual(self.verdict["row_rwp"].why, ["run note"])
        self.assertEqual(self.verdict["row_hint"].why, ["hint"])

    def test_retired_row_is_ignored(self):
        self.assertNotIn("row_retired", self.verdict)

    def test_only_quote_tables_are_read(self):
        self.assertNotIn("row_other_table", self.verdict)

    def test_house_phrasing_selects_the_row(self):
        # Review r1 C1 (probe d4): a verb named bare in backticks, and
        # "stem" or "command", in the Rule or in the Quote.
        for t in ("row_house_rule", "row_house_quote", "row_house_command"):
            self.assertIn(t, self.verdict, t)
            self.assertEqual(self.verdict[t].why, ["hint"], t)
            self.assertIn((t, trc.PIN), self.misses())


# House phrasings for a printed command line (review r2 C-1): each Rule
# names a printed command with none of HINT's words, and each test only pins
# text. (test, Quote, Rule, the signal that selects the row)
PRINTED_LINE_ROWS = (
    ("row_phr_reruns", '"Sweep on stock Core"', "the printed `mr member` reruns carry `--open-slot`", "hint"),
    ("row_phr_offered", "(R8-8)", "the offered `mk encode` ends `--privacy-preserving`", "hint"),
    ("row_phr_ready", "records are not keys", "a record given where a key is needed gets the ready `mk encode`", "hint"),
    ("row_phr_runnable", "(E52)", "`member --as md1` prints a runnable `md descriptor <md1> --network N`", "hint"),
    ("row_phr_span_then_line", '"a rehearsal of the recovery"', "one `mr verify <mr1> --seeds S` line per seed", "hint"),
    ("row_phr_run_span", "(E54)", '"to mint it, run `ms encode --phrase -`"', "hint"),
    ("row_phr_with_span", "—", "the re-mint note: check the card with `mr verify MR1_CARD --digest D`", "hint"),
    ("row_phr_from_span", "—", "a deadline refusal: take its epoch from `mr current CARD --lead L --slot S`", "hint"),
    ("row_phr_colon_in_span", "(E54)", "`spend from [card D8]: mr member CARD --for-spend` on stdout", "hint"),
    ("row_phr_followed_so", "the holder of that seed must run", "the one line prints `--keys`; followed so at each kit, both pass", "run note"),
    ("row_phr_followed_with", "the holder of that seed must run", "the one line, followed with the kit's seeds, passes", "run note"),
    ("row_phr_followed_at", "the holder of that seed must run", "the one line, followed at each kit, passes", "run note"),
    # Review r3 C-1: "runs `mr …`", "names `mr …`", a printed placeholder.
    ("row_phr_runs_span", "(E54)", "its holder runs `mr verify <mr1> --keys K` at their kit", "hint"),
    ("row_phr_names_span", "(E54)", "the refusal names `mr member <mr1> --for-spend`", "hint"),
    ("row_phr_placeholder_span", "(E54)", "the bag label prints `mr verify MR1_CARD --digest D` for the heir", "hint"),
    # A known limit: a printed command in none of definition 1's phrasings.
    ("row_limit_unphrased_printed_line", '"a rehearsal of the recovery"', "names one `mr verify <mr1> --seeds S` per seed", None),
)

PRINTED_LINE_RS = "".join(
    f"\n#[test]\nfn {t}() {{\n    assert!(out(&create()).contains(\"set id\"));\n}}\n" for t, *_ in PRINTED_LINE_ROWS
)


class PrintedLineTests(unittest.TestCase):
    """Review r2 C-1: the advisory check flags a row in another house
    phrasing (with no list, `check` judges what it flags: the seed rule),
    and its pin-only test fails."""

    def setUp(self):
        trace = HEAD + "".join(row(q, r, "O", t) for t, q, r, _ in PRINTED_LINE_ROWS)
        self._d, root, t = repo(trace, TESTS_RS + PRINTED_LINE_RS)
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}
        self.misses = {(r.test, why) for r, why in res.misses}

    def tearDown(self):
        self._d.cleanup()

    def test_each_house_phrasing_selects_the_row(self):
        for t, _, _, signal in PRINTED_LINE_ROWS:
            if signal is None:
                continue
            with self.subTest(t=t):
                self.assertIn(t, self.verdict, t)
                self.assertEqual(self.verdict[t].why, [signal], t)
                self.assertIn((t, trc.PIN), self.misses, t)

    def test_known_limit_a_row_in_none_of_the_phrasings_is_not_selected(self):
        """Pins a known limit of the advisory check: it flags by word lists,
        so a row naming a printed command in none of them, whose test pins
        the command in nothing the test signal reads, is not flagged; the
        rows list judges it only when listed (claim N1). Closing the limit
        flips this test."""
        t = "row_limit_unphrased_printed_line"
        self.assertNotIn(t, self.verdict)
        self.assertNotIn((t, trc.PIN), self.misses)


# Definition 1's test signal (fold r5, review r3 L1053): rows in none of the
# phrasings, whose tests pin, run, or only mention a printed command.
PIN_RS = r'''
#[test]
fn row_pin_literal() {
    assert!(out(&create()).contains("check it with `mr verify MR1_CARD --digest D`"));
}

/// The kit's plate line as the test expects it.
fn plate_line(xpub: &str) -> String {
    format!("`mk encode --xpub {xpub}`")
}

#[test]
fn row_pin_callee() {
    assert!(out(&create()).contains(&plate_line("X")));
}

const SCAN: &str = "scan it: `mr export MR1_CARD --next 0`";

#[test]
fn row_pin_constant() {
    assert!(out(&create()).contains(SCAN));
}

#[test]
fn row_pin_line_start() {
    assert!(out(&create()).contains("mr export SAME_ARGUMENTS --next 2"));
}

#[test]
fn row_pin_after_a_newline() {
    assert!(out(&create()).contains("next:\n  mk encode --xpub {x}"));
}

/// The first output line that starts with `head`.
fn line_starting(o: &Output, head: &str) -> String {
    out(o).lines().find(|l| l.starts_with(head)).unwrap().to_owned()
}

#[test]
fn row_pin_prefix() {
    let o = create();
    assert!(line_starting(&o, "mr member ").ends_with(" --for-spend"));
}

#[test]
fn row_pin_heading() {
    assert!(out(&create()).starts_with("mr export heir file: a fallback"));
}

#[test]
fn row_pin_and_run() {
    let o = create();
    assert!(out(&o).contains("`mr verify MR1_CARD --digest D`"));
    assert!(follow(&out(&o)).status.success());
}

#[test]
fn row_pin_in_a_message() {
    let o = create();
    assert!(out(&o).contains("set id"), "drifted; rerun `mr vectors --out`");
    assert_eq!(out(&o), "set id", "rerun `mr vectors --out`");
    let _ = out(&o).find("set").unwrap_or_else(|| panic!("`mr procedure {}` is missing", "x"));
    let _ = out(&o).find("set").expect("rerun `mr vectors --out`");
}

#[test]
fn row_pin_negated() {
    assert!(!out(&create()).contains("`mr verify MR1_CARD --digest D`"));
}

#[test]
fn row_pin_bare_verb() {
    assert!(out(&create()).contains("until `mr export` on it finds nothing"));
}

fn want_inner() -> String {
    "`mr verify MR1_CARD --seeds S`".to_owned()
}

fn want_outer() -> String {
    want_inner()
}

#[test]
fn row_pin_two_calls_down() {
    assert!(out(&create()).contains(&want_outer()));
}

/// Starts a node tool: its name is a program path, not printed text.
fn node_tool() -> Output {
    let _ = Command::new("bitcoin-cli").output();
    Command::new(std::path::Path::new("/opt").join("bitcoin-cli")).output().unwrap()
}

#[test]
fn row_pin_program_name() {
    let _ = node_tool();
    assert!(out(&create()).contains("set id"));
}

#[test]
fn row_limit_pin_golden_file() {
    assert_eq!(out(&create()), include_str!("want.txt"));
}

#[test]
fn row_limit_pin_built_text() {
    assert!(out(&create()).contains(&format!("`mr {} MR1_CARD`", "verify")));
}

#[test]
fn row_limit_pin_mid_line() {
    assert!(out(&create()).contains("then see \
        mr member CARD --for-spend"));
}

#[test]
fn row_limit_pin_unticked_lowercase_argument() {
    assert!(out(&create()).contains("tip:\nbitcoin-cli getblockchaininfo"));
}

#[test]
fn row_limit_pin_absent_by_find() {
    assert!(out(&create()).find("`mr verify MR1_CARD --digest D`").is_none());
}

/// `o` prints nothing that holds `s`.
fn lacks(o: &Output, s: &str) {
    assert!(!out(o).contains(s), "{s}");
}

#[test]
fn row_limit_pin_absent_by_helper() {
    lacks(&create(), "md encode");
}

#[test]
fn row_limit_pin_typed_text() {
    let _o = create();
    let cmd = format!("md encode --key {}", "X");
    assert!(!md_encode_in_process(&cmd).is_empty());
}
'''

PIN_ROWS = (
    "row_pin_literal",
    "row_pin_callee",
    "row_pin_constant",
    "row_pin_line_start",
    "row_pin_after_a_newline",
    "row_pin_prefix",
    "row_pin_two_calls_down",
    "row_pin_heading",
    "row_pin_program_name",
    "row_pin_and_run",
    "row_pin_in_a_message",
    "row_pin_negated",
    "row_pin_bare_verb",
    "row_limit_pin_golden_file",
    "row_limit_pin_built_text",
    "row_limit_pin_mid_line",
    "row_limit_pin_unticked_lowercase_argument",
    "row_limit_pin_absent_by_find",
    "row_limit_pin_absent_by_helper",
    "row_limit_pin_typed_text",
)


class PinTests(unittest.TestCase):
    """The advisory check's test signal: a row in none of the phrasings is
    flagged (with no list, judged: the seed rule) when its test, or a function the test reaches through calls, pins a
    printed command in a literal or a constant (backticked with an argument;
    or starting the text or a line, alone or before an argument that is not
    a lowercase word); never by a message, a negated `contains`, a program
    path, a heading, or a verb named bare."""

    def setUp(self):
        trace = HEAD + "".join(row('"the closing checklist"', "the checklist's lines", "O", t) for t in PIN_ROWS)
        self._d, root, t = repo(trace, TESTS_RS + PIN_RS)
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}
        self.misses = {(r.test, why) for r, why in res.misses}

    def tearDown(self):
        self._d.cleanup()

    def test_a_test_that_pins_a_printed_command_selects_its_row(self):
        # In a literal of the test, of a function it reaches (one or two
        # calls down), or in a constant; backticked, or starting the literal
        # or a line.
        for t in (
            "row_pin_literal",
            "row_pin_callee",
            "row_pin_two_calls_down",
            "row_pin_constant",
            "row_pin_line_start",
            "row_pin_after_a_newline",
            "row_pin_prefix",
        ):
            with self.subTest(t=t):
                self.assertIn(t, self.verdict, t)
                self.assertEqual(self.verdict[t].why, ["test"], t)
                self.assertIn((t, trc.PIN), self.misses, t)

    def test_a_test_that_pins_and_runs_the_command_passes(self):
        t = "row_pin_and_run"
        self.assertEqual(self.verdict[t].why, ["test"])
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

    def test_a_message_a_negation_a_program_a_heading_or_a_bare_verb_selects_nothing(self):
        for t in (
            "row_pin_in_a_message",
            "row_pin_negated",
            "row_pin_program_name",
            "row_pin_heading",
            "row_pin_bare_verb",
        ):
            with self.subTest(t=t):
                self.assertNotIn(t, self.verdict, t)

    def test_known_limit_a_command_pinned_where_the_test_signal_does_not_read(self):
        """Pins a known limit of the advisory check: a command pinned in a
        golden file, in text built from parts, or unticked in mid-line (after
        a line continuation too) or with a lowercase first argument flags
        nothing, so a row in none of the phrasings is judged only when
        listed (claim N1). Closing the limit flips this test."""
        for t in (
            "row_limit_pin_golden_file",
            "row_limit_pin_built_text",
            "row_limit_pin_mid_line",
            "row_limit_pin_unticked_lowercase_argument",
        ):
            with self.subTest(t=t):
                self.assertNotIn(t, self.verdict, t)
                self.assertNotIn((t, trc.PIN), self.misses, t)

    def test_known_limit_a_negation_other_than_contains_selects_the_row(self):
        """Pins a known limit of the advisory check (fails closed): a test
        that says a command is not printed other than by a negated
        `contains`, `starts_with` or `ends_with` in its own text
        (`.find(…).is_none()`, a helper such as `lacks`), or that types a
        command as text and runs it, flags its row, which then needs a
        "not printed" line in the rows list (see `ListTests`). Closing the
        limit flips this test."""
        for t in ("row_limit_pin_absent_by_find", "row_limit_pin_absent_by_helper", "row_limit_pin_typed_text"):
            with self.subTest(t=t):
                self.assertEqual(self.verdict[t].why, ["test"], t)
                self.assertIn((t, trc.PIN), self.misses, t)


class RunTests(Fixture):
    def test_a_test_that_runs_the_printed_command_passes(self):
        self.assertTrue(self.verdict["row_runs"].runs)
        self.assertNotIn("row_runs", {t for t, _ in self.misses()})

    def test_a_test_that_only_pins_text_fails(self):
        self.assertFalse(self.verdict["row_pins"].runs)
        self.assertIn(("row_pins", trc.PIN), self.misses())
        code, text = run(self.args())
        self.assertEqual(code, 1)
        self.assertIn("NEW: TRACE L", text)
        self.assertIn("row_pins: runs nothing printed", text)

    def test_a_retyped_command_is_not_a_run(self):
        self.assertIn(("row_retyped", trc.PIN), self.misses())

    def test_runs_through_a_helper_a_closure_a_line_and_in_process(self):
        for t in (
            "row_helper_runs",
            "row_closure_runs",
            "row_line_runs",
            "row_in_process_runs",
            "row_ignored_runs",
            "row_const_runs",
        ):
            self.assertTrue(self.verdict[t].runs, t)

    def test_a_printed_value_in_a_typed_command_is_not_a_run(self):
        # Review r1 C2 (probe a2): the verb typed in the run's arguments, in a
        # variable, in a closure, in a helper (one or two levels down) or in
        # a `format!`, whatever printed value the command carries.
        for t in (
            "row_typed_verb_printed_value",
            "row_typed_verb_in_a_variable",
            "row_typed_verb_in_a_closure",
            "row_typed_verb_in_a_helper",
            "row_typed_verb_two_levels_down",
            "row_typed_verb_in_a_generic_helper",
            "row_typed_verb_in_a_constant",
            "row_typed_verb_format",
        ):
            self.assertFalse(self.verdict[t].runs, t)
            self.assertIn((t, trc.PIN), self.misses())

    def test_a_typed_verb_that_is_not_the_argv_does_not_stop_a_run(self):
        # The output of a typed run, a helper's own typed run beside the one
        # it is given, a closure's name, a message.
        for t in (
            "row_runs_after_a_typed_create",
            "row_helper_runs_despite_a_typed_create",
            "row_closure_name_is_not_an_argv",
            "row_verb_in_a_message",
        ):
            self.assertTrue(self.verdict[t].runs, t)

    def test_text_the_test_wrote_is_not_printed_text(self):
        # Review r1 I1 (probe a3): a search of a variable bound to a
        # `format!`, of a constant, of a literal; a helper given a
        # backticked span the test wrote.
        for t in (
            "row_written_receiver",
            "row_const_receiver",
            "row_literal_receiver",
            "row_helper_given_text",
            "row_helper_given_a_constant",
            "row_helper_given_a_bound_constant",
            "row_source_given_text",
        ):
            self.assertFalse(self.verdict[t].runs, t)
            self.assertIn((t, trc.PIN), self.misses())

    def test_an_if_let_binds_its_expression_not_its_block(self):
        self.assertFalse(self.verdict["row_if_let_block"].runs)

    def test_one_running_test_of_several_is_enough(self):
        self.assertTrue(self.verdict["row_pins, row_runs"].runs)

    def test_a_test_name_not_found_fails(self):
        self.assertIn(("row_missing", trc.NOT_FOUND + "row_missing"), self.misses())
        # A function that is not a #[test] is not the row's test.
        self.assertIn(("row_helper_only", trc.NOT_FOUND + "row_helper_only"), self.misses())
        code, text = run(self.args())
        self.assertEqual(code, 1)
        self.assertIn("row_missing: test not found: row_missing", text)

    def test_the_counts(self):
        self.assertEqual(len(self.res.rows), 38)
        self.assertEqual(sum(r.runs for r in self.res.rows), 12)


class AllowlistTests(Fixture):
    def test_allowlisted_misses_pass(self):
        code, text = run(self.args("--write-allowlist"))
        self.assertEqual(code, 0, text)
        code, text = run(self.args())
        self.assertEqual(code, 0, text)
        self.assertIn("0 new", text)

    def test_a_stale_entry_fails(self):
        run(self.args("--write-allowlist"))
        with self.allow.open("a", encoding="utf-8") as f:
            f.write('["row_runs", "runs nothing printed"]\n')
        code, text = run(self.args())
        self.assertEqual(code, 1)
        self.assertIn('stale allowlist entry', text)
        self.assertIn('["row_runs", "runs nothing printed"]', text)

    def test_an_entry_for_a_row_no_longer_selected_is_stale(self):
        run(self.args("--write-allowlist"))
        with self.allow.open("a", encoding="utf-8") as f:
            f.write('["row_plain", "runs nothing printed"]\n')
        code, text = run(self.args())
        self.assertEqual(code, 1)
        self.assertIn('["row_plain", "runs nothing printed"]', text)

    def test_report_only_exits_0(self):
        code, _ = run(self.args("--report-only"))
        self.assertEqual(code, 0)

    def test_a_bad_allowlist_line_exits_2(self):
        self.allow.write_text("# comment\nnot json\n", encoding="utf-8")
        code, text = run(self.args())
        self.assertEqual(code, 2)
        self.assertIn("allow.txt:2", text)

    def test_written_allowlist_is_sorted_with_a_header(self):
        run(self.args("--write-allowlist"))
        lines = self.allow.read_text(encoding="utf-8").splitlines()
        body = [l for l in lines if not l.startswith("#")]
        self.assertTrue(lines[0].startswith("#"))
        self.assertEqual(body, sorted(body))
        self.assertIn('["row_pins", "runs nothing printed"]', body)


# Definition 1 is the rows list (architect end-state decision 2026-10-27).
# `row_runs` runs the printed command; `row_pins` is flagged by the advisory
# check (its quote and its test) and runs nothing printed; `row_plain` is
# not flagged and runs nothing printed; `row_helper_runs` is retired.
LIST_TRACE = (
    HEAD
    + row(CMD_QUOTE, "the check", "O", "row_runs")
    + row(CMD_QUOTE, "the check", "O", "row_pins")
    + row('"the card holds a set id"', "set id", "O", "row_plain")
    + row(CMD_QUOTE, "**RETIRED at `abc1234`** (was: the check)", "O", "row_helper_runs")
)


class ListTests(unittest.TestCase):
    """A row is judged only when `--rows` lists its Test cell as "printed";
    the advisory check fails on a flagged row the list does not hold; a
    stale, shared or malformed list entry fails."""

    def setUp(self):
        self._d, self.root, self.trace = repo(LIST_TRACE)
        self.allow = self.root / "allow.txt"
        self.rows = self.root / "rows.txt"

    def tearDown(self):
        self._d.cleanup()

    def listed(self, *pairs):
        self.rows.write_text("# the rows list\n" + "".join(json.dumps(list(p)) + "\n" for p in pairs), encoding="utf-8")

    def go(self, *more):
        return run(
            ["--trace", str(self.trace), "--tests-root", str(self.root), "--allowlist", str(self.allow),
             "--rows", str(self.rows), *more]
        )

    def res(self):
        return trc.check(self.trace.read_text(encoding="utf-8"), self.root, trc.read_rows(self.rows))

    def test_an_unlisted_or_not_printed_row_is_not_judged(self):
        self.listed(["row_runs", "printed"], ["row_pins", "not printed"])
        res = self.res()
        self.assertEqual([r.test for r in res.rows], ["row_runs"])
        self.assertEqual(res.misses, [])
        self.assertEqual(res.unlisted, [])
        code, text = self.go()
        self.assertEqual(code, 0, text)
        self.assertNotIn("row_plain", text)  # not flagged, not listed: not judged

    def test_a_flagged_row_the_list_does_not_hold_fails_naming_the_line_to_add(self):
        self.listed(["row_runs", "printed"])
        res = self.res()
        self.assertNotIn("row_pins", [r.test for r in res.rows])
        self.assertEqual([(r.line, r.test, r.why) for r in res.unlisted], [(4, "row_pins", ["quote", "hint", "test"])])
        code, text = self.go()
        self.assertEqual(code, 1, text)
        self.assertIn(
            'UNLISTED: TRACE L4 row_pins [quote, hint, test]: looks printed and the rows list does not hold it: '
            'add ["row_pins", "printed"] to',
            text,
        )
        self.assertIn('or ["row_pins", "not printed"] if the row is about no command mr prints', text)
        code, _ = self.go("--report-only")
        self.assertEqual(code, 0)

    def test_a_listed_row_is_judged_whatever_the_advisory_check_says(self):
        self.listed(["row_runs", "printed"], ["row_pins", "not printed"], ["row_plain", "printed"])
        self.assertIn("row_plain", [r.test for r in self.res().rows])
        code, text = self.go()
        self.assertEqual(code, 1, text)
        self.assertIn("NEW: TRACE L5 row_plain: runs nothing printed", text)

    def test_a_listed_row_whose_test_runs_nothing_fails_unless_allowlisted(self):
        self.listed(["row_runs", "printed"], ["row_pins", "printed"])
        code, text = self.go()
        self.assertEqual(code, 1, text)
        self.assertIn("NEW: TRACE L4 row_pins: runs nothing printed", text)
        self.allow.write_text('["row_pins", "runs nothing printed"]\n', encoding="utf-8")
        code, text = self.go()
        self.assertEqual(code, 0, text)
        self.assertIn("1 misses: 0 new, 1 allowlisted", text)

    def test_an_allowlist_entry_for_a_not_printed_row_is_stale(self):
        self.listed(["row_runs", "printed"], ["row_pins", "not printed"])
        self.allow.write_text('["row_pins", "runs nothing printed"]\n', encoding="utf-8")
        code, text = self.go()
        self.assertEqual(code, 1, text)
        self.assertIn(
            'stale allowlist entry (the test now runs a printed command, or the row is gone or not listed "printed"): '
            '["row_pins"',
            text,
        )

    def test_a_stale_rows_entry_fails(self):
        # No such row; a retired row; either class.
        for gone in (["row_gone", "printed"], ["row_helper_runs", "printed"], ["row_gone", "not printed"]):
            with self.subTest(gone=gone):
                self.listed(["row_runs", "printed"], ["row_pins", "not printed"], gone)
                self.assertEqual(self.res().stale_rows, [tuple(gone)])
                code, text = self.go()
                self.assertEqual(code, 1, text)
                self.assertIn("stale rows entry (no live TRACE row has this Test cell: if the row's Test cell "
                              "changed, re-key the line to the new cell; if the row is gone or retired, drop the "
                              "line): " + json.dumps(gone), text)
                code, _ = self.go("--report-only")
                self.assertEqual(code, 0)

    def test_a_listed_test_cell_two_live_rows_hold_is_unparsed(self):
        # Review r1 I2's rule, for either class: an entry cannot cover a
        # second row.
        self.trace.write_text(LIST_TRACE + row('"run `mr verify <mr1>`"', "the hint", "O", "row_pins"), encoding="utf-8")
        for cls in ("printed", "not printed"):
            with self.subTest(cls=cls):
                self.listed(["row_runs", "printed"], ["row_pins", cls])
                code, text = self.go()
                self.assertEqual(code, 1, text)
                for n in (4, 7):
                    self.assertIn(f"UNPARSED: TRACE L{n} row_pins: its Test cell is another listed row's too", text)

    def test_a_missing_or_malformed_rows_list_exits_2(self):
        code, text = self.go()
        self.assertEqual(code, 2, text)
        self.assertIn("rows.txt", text)
        for body in (
            "not json\n",
            '["row_runs"]\n',
            '["row_runs", "maybe"]\n',
            '["row_runs", "printed"]\n["row_runs", "not printed"]\n',
        ):
            with self.subTest(body=body):
                self.rows.write_text("# c\n" + body, encoding="utf-8")
                code, text = self.go()
                self.assertEqual(code, 2, text)
                self.assertIn("rows.txt:", text)


class UnreadableTests(unittest.TestCase):
    def test_a_row_with_the_wrong_cell_count_fails_and_is_not_listable(self):
        trace = HEAD + "| §7 | L1 | \"`mr verify`\" | r | O | M1 |\n"
        d, root, t = repo(trace)
        with d:
            allow = root / "allow.txt"
            rows = root / "rows.txt"
            rows.write_text("", encoding="utf-8")
            args = ["--trace", str(t), "--tests-root", str(root), "--allowlist", str(allow), "--rows", str(rows)]
            code, text = run(args + ["--write-allowlist"])
            self.assertIn("UNPARSED", text)
            code, text = run(args)
            self.assertEqual(code, 1)
            self.assertIn("UNPARSED: TRACE L3", text)

    def test_a_printed_command_row_with_no_test_name_is_unparsed(self):
        trace = HEAD + row(CMD_QUOTE, "r", "O", "—")
        d, root, t = repo(trace)
        with d:
            res = trc.check(t.read_text(encoding="utf-8"), root)
            self.assertEqual([r.line for r in res.unparsed], [3])

    def test_two_rows_with_one_test_cell_are_unparsed_even_when_listed(self):
        # Review r1 I2 (probe d1'): a new printed-command row naming an
        # allowlisted test is not hidden by that test's entry.
        trace = HEAD + row(CMD_QUOTE, "the check", "O", "row_pins") + row(
            '"run `mr verify <mr1>`"', "the hint", "O", "row_pins"
        )
        d, root, t = repo(trace)
        with d:
            allow = root / "allow.txt"
            allow.write_text('["row_pins", "runs nothing printed"]\n', encoding="utf-8")
            rows = root / "rows.txt"
            rows.write_text('["row_pins", "printed"]\n', encoding="utf-8")
            args = ["--trace", str(t), "--tests-root", str(root), "--allowlist", str(allow), "--rows", str(rows)]
            code, text = run(args)
            self.assertEqual(code, 1, text)
            for n in (3, 4):
                self.assertIn(f"UNPARSED: TRACE L{n} row_pins: its Test cell is another listed row's too", text)
            code, text = run(args + ["--write-allowlist"])
            self.assertNotIn("row_pins", allow.read_text(encoding="utf-8"))

    def test_a_missing_trace_exits_2(self):
        d, root, t = repo()
        with d:
            code, text = run(["--trace", str(root / "nope.md"), "--tests-root", str(root)])
            self.assertEqual(code, 2)


# Name resolution across modules (review r1 choice 16, probe f2): `a` and
# `b` both have a `line` method, one a SOURCE and one not; `x` has a SOURCE
# that `t` does not import; `common` re-exports `y`'s SOURCE.
RESOLVE = {
    "a.rs": "pub struct A { pub text: String }\nimpl A {\n    pub fn line(&self) -> String {\n"
    "        self.text.split('`').nth(1).unwrap().to_owned()\n    }\n}\n",
    "b.rs": "pub struct B { pub made: String }\nimpl B {\n    pub fn line(&self) -> String {\n"
    "        self.made.clone()\n    }\n}\n",
    "x.rs": "pub fn grab(t: &str) -> String {\n    t.split('`').nth(1).unwrap().to_owned()\n}\n",
    "y.rs": "pub fn grab2(t: &str) -> String {\n    t.split('`').nth(1).unwrap().to_owned()\n}\n",
    "common.rs": "pub use crate::y::grab2;\n",
    "t.rs": r'''
use crate::a::A;
use crate::b::B;
use crate::common::*;
use std::process::{Command, Output};

fn mr(args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mr")).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn words(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().skip(1).map(str::to_owned).collect()
}

#[test]
fn row_ambiguous_method() {
    let o = mr(&[]);
    let kit = B { made: out(&o) };
    let l = kit.line();
    assert!(mr(&words(&l)).status.success());
}

#[test]
fn row_unimported_fn() {
    let o = mr(&[]);
    let l = grab(&out(&o));
    assert!(mr(&words(&l)).status.success());
}

#[test]
fn row_reexported_fn() {
    let o = mr(&[]);
    let l = grab2(&out(&o));
    assert!(mr(&words(&l)).status.success());
}
''',
}


class ResolutionTests(unittest.TestCase):
    def setUp(self):
        trace = HEAD + "".join(
            row(CMD_QUOTE, "the check", "O", t)
            for t in ("row_ambiguous_method", "row_unimported_fn", "row_reexported_fn")
        )
        self._d, root, t = repo(trace, "")
        for name, text in RESOLVE.items():
            (root / "crates" / "c" / "tests" / name).write_text(text, encoding="utf-8")
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}

    def tearDown(self):
        self._d.cleanup()

    def test_a_name_with_candidates_of_different_kinds_counts_as_none(self):
        self.assertFalse(self.verdict["row_ambiguous_method"].runs)

    def test_a_call_resolves_only_to_a_module_in_scope(self):
        self.assertFalse(self.verdict["row_unimported_fn"].runs)

    def test_a_re_exported_function_resolves(self):
        self.assertTrue(self.verdict["row_reexported_fn"].runs)


# A `let` closure named like a function (review r3 I-1, probe sh1): after its
# `let`, to the end of its block, a call of its name is the closure's.
SHADOW = {
    "common.rs": "use std::process::{Command, Output};\n"
    "pub fn mr(args: &[String]) -> Output {\n"
    '    Command::new(env!("CARGO_BIN_EXE_mr")).args(args).output().unwrap()\n}\n'
    "pub fn out(o: &Output) -> String {\n    String::from_utf8_lossy(&o.stdout).into_owned()\n}\n",
    "t.rs": r'''
use crate::common;
use std::process::{Command, Output};

fn words(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().skip(1).map(str::to_owned).collect()
}

fn run(args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mr")).args(args).output().unwrap()
}

#[test]
fn row_closure_named_like_an_imported_runner() {
    let o = common::mr(&["create".to_owned()]);
    let card = common::out(&o).split('`').nth(1).unwrap().to_owned();
    let mr = |rest: &[String]| {
        let mut a = vec!["current".to_owned()];
        a.extend(rest.iter().cloned());
        common::mr(&a)
    };
    assert!(mr(&[card]).status.success());
}

#[test]
fn row_closure_calls_the_function_it_shadows() {
    let o = run(&["create".to_owned()]);
    let run = |w: &[String]| run(w);
    let cmd = common::out(&o).split('`').nth(1).unwrap().to_owned();
    assert!(run(&words(&cmd)).status.success());
}

#[test]
fn row_closure_ends_with_its_block() {
    let o = run(&["create".to_owned()]);
    {
        let run = |c: String| run(&["current".to_owned(), c]);
        let _ = run("X".to_owned());
    }
    let cmd = common::out(&o).split('`').nth(1).unwrap().to_owned();
    assert!(run(&words(&cmd)).status.success());
}
''',
}


class ShadowTests(unittest.TestCase):
    def setUp(self):
        names = (
            "row_closure_named_like_an_imported_runner",
            "row_closure_calls_the_function_it_shadows",
            "row_closure_ends_with_its_block",
        )
        trace = HEAD + "".join(row(CMD_QUOTE, "the check", "O", t) for t in names)
        self._d, root, t = repo(trace, "")
        for name, text in SHADOW.items():
            (root / "crates" / "c" / "tests" / name).write_text(text, encoding="utf-8")
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}

    def tearDown(self):
        self._d.cleanup()

    def test_a_closure_call_is_never_taken_for_a_function_of_its_name(self):
        # Probe sh1: the verb typed in the closure retypes the call.
        self.assertFalse(self.verdict["row_closure_named_like_an_imported_runner"].runs)

    def test_a_call_in_the_closures_own_body_is_the_function(self):
        self.assertTrue(self.verdict["row_closure_calls_the_function_it_shadows"].runs)

    def test_after_its_block_the_name_is_the_function_again(self):
        self.assertTrue(self.verdict["row_closure_ends_with_its_block"].runs)


# Known limits the lint passes (owner ruling 2026-10-27, fold r1 STOP 2).
KNOWN_LIMITS_RS = r'''
#[test]
fn row_limit_helper_given_unticked_text() {
    let _o = create();
    assert!(follow("mr verify X").status.success());
}

#[test]
fn row_limit_concatenated_verb() {
    let o = create();
    let cmd = "verify ".to_owned() + &printed(&out(&o), "mr verify");
    assert!(mr(&cmd.split(' ').map(str::to_owned).collect::<Vec<_>>()).status.success());
}
'''


class KnownLimitTests(unittest.TestCase):
    """Each test pins a known limit of the header's "Known limits": the
    lint passes a row whose test runs only text it typed. Closing the
    limit flips the test (FOLLOWUP `trace-runs-lint-known-limit-shapes`)."""

    def setUp(self):
        trace = HEAD + "".join(
            row(CMD_QUOTE, "the check", "O", t)
            for t in ("row_limit_helper_given_unticked_text", "row_limit_concatenated_verb")
        )
        self._d, root, t = repo(trace, TESTS_RS + KNOWN_LIMITS_RS)
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}
        self.misses = {(r.test, why) for r, why in res.misses}

    def tearDown(self):
        self._d.cleanup()

    def test_known_limit_a_helper_given_text_with_no_backticked_span(self):
        """Pins a known limit: `follow("mr verify X")` hands a helper text
        the test wrote, with no whole backticked span, so the lint passes
        it. Closing the limit flips this test."""
        t = "row_limit_helper_given_unticked_text"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

    def test_known_limit_a_verb_typed_by_concatenation(self):
        """Pins a known limit: `"verify ".to_owned() + …` types the verb
        by concatenation, so the lint passes the run. Closing the limit
        flips this test."""
        t = "row_limit_concatenated_verb"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)



# Partial-command advice (owner ruling 3, 2026-10-27; S3 decision): a row
# whose advice is "rerun with `--network signet`".
PARTIAL_ADVICE_RS = r"""
#[test]
fn row_rerun_named_flag() {
    let o = create();
    let mut w = words(&printed(&out(&o), "mr verify"));
    w.extend(["--network".to_owned(), "signet".to_owned()]);
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_other_flag() {
    let o = create();
    let mut w = words(&printed(&out(&o), "mr verify"));
    w.extend(["--network".to_owned(), "regtest".to_owned()]);
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_named_flag_and_more() {
    let o = create();
    let mut w = words(&printed(&out(&o), "mr verify"));
    w.extend(["--network".to_owned(), "signet".to_owned(), "--json".to_owned()]);
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_typed_with_named_flag() {
    let _o = create();
    let w = vec!["verify".to_owned(), "CARD".to_owned(), "--network".to_owned(), "signet".to_owned()];
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_typed_base_printed_flag() {
    let o = create();
    let mut w = vec!["verify".to_owned(), "CARD".to_owned()];
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

/// The base command, its verb typed here; returned, not run.
fn base_args(card: &str) -> Vec<String> {
    vec!["verify".to_owned(), card.to_owned()]
}

/// The same, one level further down.
fn base_args_again(card: &str) -> Vec<String> {
    base_args(card)
}

struct Cr {
    card: String,
}

impl Cr {
    fn new(card: &str) -> Cr {
        Cr { card: card.to_owned() }
    }

    fn with(self, _extra: &str) -> Cr {
        self
    }

    fn args(&self) -> Vec<String> {
        vec!["verify".to_owned(), self.card.clone()]
    }
}

use crate::items as c13;

#[test]
fn row_rerun_returned_base_printed_flag() {
    let o = create();
    let mut w = base_args("CARD");
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_returned_base_two_levels_down() {
    let o = create();
    let mut w = base_args_again("CARD");
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_method_base_printed_flag() {
    let o = create();
    let c = Cr { card: "CARD".to_owned() };
    let mut w = c.args();
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

// Calls the resolver leaves out (review r2 I-1): a method on a call's
// result, and `Type::f(…)`.
#[test]
fn row_rerun_chained_base_printed_flag() {
    let o = create();
    let mut w = Cr::new("CARD").with("--json").args();
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

#[test]
fn row_rerun_path_called_base_printed_flag() {
    let o = create();
    let c = Cr::new("CARD");
    let mut w = c13::Cr::args(&c);
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}

/// L5299's test with its `c.args()` rebuilt in place (review r2 probe a4):
/// the printed record put into the typed command by index.
#[test]
fn row_remint_rebuilt_base_printed_record() {
    let c = Cr::new("CARD").with("--keys");
    let o = mr(&c.args());
    let rec = printed(&out(&o), "@0=");
    let mut remint = c13::Cr::new("CARD").with("--keys").args();
    remint[1] = format!("@0={rec}");
    assert!(mr(&remint).status.success());
}

fn make_cr(card: &str) -> Result<Cr, String> {
    Ok(Cr::new(card))
}

#[test]
fn row_limit_base_through_try() -> Result<(), String> {
    let o = create();
    let mut w = make_cr("CARD")?.args();
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
    Ok(())
}

#[test]
fn row_runs_beside_a_returned_base() {
    let o = create();
    let _unused = base_args("CARD");
    let cmd = printed(&out(&o), "mr verify");
    assert!(mr(&words(&cmd)).status.success());
}

/// Makes a card (its verb typed and run), then returns a typed command.
fn create_then_base(card: &str) -> Vec<String> {
    let _ = mr(&["create".to_owned()]);
    vec!["verify".to_owned(), card.to_owned()]
}

#[test]
fn row_limit_base_from_a_running_fn() {
    let o = create();
    let mut w = create_then_base("CARD");
    w.extend(printed(&out(&o), "--network").split_whitespace().map(str::to_owned));
    assert!(mr(&w).status.success());
}
"""

PARTIAL_ADVICE_QUOTE = '"`verify` says: rerun with `--network signet`"'


class PartialAdviceTests(unittest.TestCase):
    """Partial-command advice ("rerun with `--flag`"): a printed command
    with words appended counts; a typed command, or one built by a function
    that returns it, does not, whatever printed words it carries."""

    def setUp(self):
        names = (
            "row_rerun_named_flag",
            "row_rerun_other_flag",
            "row_rerun_named_flag_and_more",
            "row_rerun_typed_with_named_flag",
            "row_rerun_typed_base_printed_flag",
            "row_rerun_returned_base_printed_flag",
            "row_rerun_returned_base_two_levels_down",
            "row_rerun_method_base_printed_flag",
            "row_rerun_chained_base_printed_flag",
            "row_rerun_path_called_base_printed_flag",
            "row_remint_rebuilt_base_printed_record",
            "row_limit_base_through_try",
            "row_runs_beside_a_returned_base",
            "row_limit_base_from_a_running_fn",
        )
        trace = HEAD + "".join(row(PARTIAL_ADVICE_QUOTE, "the rerun", "O", t) for t in names)
        self._d, root, t = repo(trace, TESTS_RS + PARTIAL_ADVICE_RS)
        res = trc.check(t.read_text(encoding="utf-8"), root)
        self.verdict = {r.test: r for r in res.rows}
        self.misses = {(r.test, why) for r, why in res.misses}

    def tearDown(self):
        self._d.cleanup()

    def test_a_printed_command_with_the_advised_flag_runs(self):
        self.assertTrue(self.verdict["row_rerun_named_flag"].runs)

    def test_known_limit_a_printed_command_with_another_flag_runs(self):
        """Pins a known limit: the advice names `--network signet` and the
        test adds `--network regtest`; the lint passes it. Closing the
        limit flips this test (FOLLOWUP `trace-runs-lint-partial-advice-exact`)."""
        t = "row_rerun_other_flag"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

    def test_known_limit_a_printed_command_with_the_flag_and_more_runs(self):
        """Pins a known limit: the advised flag and an extra typed word
        (`--json`); the lint passes it. Closing the limit flips this test
        (FOLLOWUP `trace-runs-lint-partial-advice-exact`)."""
        t = "row_rerun_named_flag_and_more"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

    def test_a_typed_command_runs_nothing_printed(self):
        # Typed whole, or typed with the advised words taken from the
        # output: a printed value inside a typed command is not a run.
        for t in ("row_rerun_typed_with_named_flag", "row_rerun_typed_base_printed_flag"):
            self.assertFalse(self.verdict[t].runs, t)
            self.assertIn((t, trc.PIN), self.misses, t)

    def test_a_command_a_function_returns_with_its_verb_typed_is_typed(self):
        # RETTYPED: the verb typed in a function that runs nothing and
        # returns the command (one or two levels down, or a method).
        for t in (
            "row_rerun_returned_base_printed_flag",
            "row_rerun_returned_base_two_levels_down",
            "row_rerun_method_base_printed_flag",
        ):
            self.assertFalse(self.verdict[t].runs, t)
            self.assertIn((t, trc.PIN), self.misses, t)

    def test_a_typed_command_from_a_call_the_resolver_leaves_out_is_typed(self):
        # Review r2 I-1: `Cr::new(…).with(…).args()`, `c13::Cr::args(&c)`,
        # and L5299's no-op refactor (probe a4), the record put by index.
        for t in (
            "row_rerun_chained_base_printed_flag",
            "row_rerun_path_called_base_printed_flag",
            "row_remint_rebuilt_base_printed_record",
        ):
            with self.subTest(t=t):
                self.assertFalse(self.verdict[t].runs, t)
                self.assertIn((t, trc.PIN), self.misses, t)

    def test_known_limit_a_typed_command_from_a_method_on_a_try_result(self):
        """Pins a known limit: `make_cr("CARD")?.args()`, a method on a `?`
        result, is neither resolved nor matched as an unresolved call, so
        the command it returns is not seen as typed; the lint passes the
        row. Closing the limit flips this test."""
        t = "row_limit_base_through_try"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

    def test_a_returned_command_that_is_not_the_argv_does_not_stop_a_run(self):
        self.assertTrue(self.verdict["row_runs_beside_a_returned_base"].runs)

    def test_known_limit_a_verb_typed_by_a_function_that_also_runs(self):
        """Pins a known limit: `create_then_base` runs `mr create`, so it
        is EXEC, not RETTYPED, and the command it returns is not seen as
        typed; the lint passes the row. Closing the limit flips this test
        (FOLLOWUP `trace-runs-lint-partial-advice-exact`)."""
        t = "row_limit_base_from_a_running_fn"
        self.assertTrue(self.verdict[t].runs)
        self.assertNotIn((t, trc.PIN), self.misses)

MAIN_RS = """
#[derive(Subcommand)]
enum Command {
    /// Issue a card.
    Create(Box<create::CreateArgs>),
    Upgrade(Box<upgrade::UpgradeArgs>),
    Verify(Box<verify::VerifyArgs>),
    Decode(DecodeArgs),
    Repair(RepairArgs),
    Member(member::MemberArgs),
    #[command(after_help = MOVES)]
    Address(address::AddressArgs),
    Current(current::CurrentArgs),
    Units(UnitsArgs),
    Export(export::ExportArgs),
    Root(root::RootArgs),
    Child(child::ChildArgs),
    LostOrStolen(lost_or_stolen::LostOrStolenArgs),
    Procedure(procedure::ProcedureArgs),
    #[command(hide = true, name = "gui-schema")]
    GuiSchema,
    #[command(hide = true)]
    Vectors {
        #[arg(long)]
        out: PathBuf,
    },
}
"""


class VerbsTests(unittest.TestCase):
    """VERBS is checked against mr's `enum Command` when lib.rs exists."""

    def main_rs(self, text):
        d, root, t = repo()
        src = root / "crates" / "mr-cli" / "src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(text, encoding="utf-8")
        return d, root, t

    def test_the_verbs_match(self):
        d, root, t = self.main_rs(MAIN_RS)
        with d:
            trc.check_verbs(root)

    def test_a_new_verb_exits_2(self):
        d, root, t = self.main_rs(MAIN_RS.replace("    Units(", "    Rotate(RotateArgs),\n    Units("))
        with d:
            with self.assertRaises(trc.VerbsError):
                trc.check_verbs(root)
            code, text = run(["--trace", str(t), "--tests-root", str(root), "--allowlist", str(root / "a.txt")])
            self.assertEqual(code, 2)
            self.assertIn("rotate", text)


class RustTests(unittest.TestCase):
    """The Rust reader: literals and comments do not count as code."""

    def test_a_call_in_a_string_or_comment_is_not_a_call(self):
        src = 'fn a() { let s = "mr(&x)"; // mr(&y)\n /* mr(&z) */ }\n'
        fns = trc.rust_fns(src, Path("x.rs"))
        self.assertEqual([f.name for f in fns], ["a"])
        self.assertNotIn("mr(", fns[0].body)

    def test_a_backtick_and_a_command_word_survive_the_mask(self):
        m = trc.mask('x.split(\'`\'); y.find("`mr verify"); z.starts_with("mr verify --digest")')
        self.assertIn("'`'", m)
        self.assertIn('"`', m)
        self.assertIn('"mr ', m)
        self.assertNotIn("verify", m)

    def test_inline_format_arguments_stay(self):
        m = trc.mask('format!("{FEED}{rest} {x:?} {{lit}} {0}")')
        for name in ("FEED", "rest", "x"):
            self.assertIn(name, m)
        self.assertNotIn("lit", m)

    def test_raw_strings_and_lifetimes(self):
        src = "fn a<'x>(s: &'x str) -> &'x str { let r = r#\"}\"#; s }\nfn b() {}\n"
        self.assertEqual([f.name for f in trc.rust_fns(src, Path("x.rs"))], ["a", "b"])


if __name__ == "__main__":
    unittest.main()
