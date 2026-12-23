#!/usr/bin/env python3
"""Check that every printed-command TRACE row's test runs a printed command.

Owner ruling 2026-10-27 (architecture review, "run what you print"): a
TRACE row about a command `mr` prints is tested by running the command,
not only by comparing its text. This script reads `design/TRACE_mr_v0_1.md`,
the rows list `scripts/trace-runs-rows.txt` and the Rust sources under
`crates/*/tests`. The rows list names the printed-command rows (definition
1); the script finds each one's test by its exact name and decides, with
no judgement, whether that test runs a printed command (definition 2). An
advisory check flags rows that look printed and fails when the list does
not hold one. (Architect end-state decision of 2026-10-27, PR #110.)

What this check guarantees.
  (G1) The printed-command rows are the live rows of TRACE's Quote tables
       whose Test cell `scripts/trace-runs-rows.txt` lists as "printed"
       (definition 1). The list decides; no heuristic does.
  (G2) Each such row's tests are judged by definition 2. The check fails
       unless one of them runs a printed command or the row's miss is in
       `scripts/trace-runs-allowlist.txt`.
  (G3) It fails on a stale or malformed list or allowlist entry, on a
       listed Test cell that two live rows hold, on a listed "printed" row
       that names no test or cannot be read, and on a row the advisory
       check flags that the list does not hold.
What it does not guarantee.
  (N1) That the list holds every row about a command mr prints. A row the
       advisory check does not flag, and that nobody listed, is not judged.
  (N2) That every "printed" row owes a run. The seed is the rows the old
       heuristics selected, so some hold an entry they do not owe; this
       fails closed.
  (N3) That definition 2 is exact: see its Known limits, including that
       any printed command counts, not only the row's own.

Definition 1, a printed-command row. A data row of a TRACE table whose
third column is "Quote", read as `trace-quote-check.py` reads it, and not
retired (no `**RETIRED` mark in the row, no "(retired)" in its Test cell),
is live. A live row is a printed-command row when the rows list holds its
Test cell, backticks dropped, as "printed". The rows list
(`scripts/trace-runs-rows.txt`, one JSON pair per line: [the Test cell,
"printed" or "not printed"]; `#` starts a comment line) is kept by hand. A
PR that writes a row about a command mr prints lists it "printed". "not
printed" is for a row the advisory check flags that is about no command mr
prints; that row is not judged. An entry no live row holds is STALE and
fails the check: re-key it to the row's new Test cell, or drop it when the
row is gone or retired. A
listed Test cell that two live rows hold would cover both, so both rows
are UNPARSED (whichever the class): give each row its own test. A listed
"printed" row whose Test cell names no test is UNPARSED too. A missing
list, a line that is not such a pair, a third class or a Test cell listed
twice exits 2.

The advisory check. It flags a live row that looks printed, so that a row
missing from the list is caught; it never selects a row. A flagged row
that the list does not hold, in either class, is UNLISTED and fails the
check; the report gives the line to add. With no list (`check(trace,
root)`, the seed rule the unit tests use), every flagged row is taken as
listed "printed". A row is flagged when at least one of these holds:
  quote     its Quote cell, normalised as the quote checker does, names a
            command: `mr` and one of mr's verbs (`VERBS`, checked against
            `crates/mr-cli/src/lib.rs` when that file exists), `mk`, `md`
            or `ms` and a word, or `bitcoin-cli`; and its Kind (or Class)
            column is not F (a synopsis flag), A (an algorithm) or V (a
            vector), which quote a synopsis or a definition, not output;
  run note  any cell of the row says the printed text is run: "run what
            you print", "run-what-you-print", "as printed", "followed
            literally", "advice followed", "followed so", "followed with"
            or "followed at" (any case);
  hint      its Rule (or Behaviour) cell names a command (as above), or
            its Rule or Quote cell names a verb bare in backticks, as TRACE
            writes it (`` `member --for-spend` ``); and its Rule and Quote
            cells, their `--flags` left out, name a hint, advice, remedy,
            next step, way out, lead, command, stem, recipe, rerun or call,
            "printed command" or "prints the … command". Or: that command
            or bare verb, or a command in its Quote whatever its Kind; and
            its Rule and Quote cells, as written, name a printed line in a
            house phrasing (PRINTED_LINE): "reruns", "offer(s/ed)",
            "ready", "runnable", a backticked span then "line" within two
            words (`` `mk encode` line ``), "run `…", "with `mr …" or
            "from `mr …" (or `mk`, `md`, `ms`), a backticked span
            holding such a command after a colon
            (`` `spend from [card D8]: mr member …` ``), "runs `mr …" or
            "run this: `mr …", "names", "see" or "check its first" then
            `` `mr …` ``, or a backticked command holding MR1_CARD or a
            THEIR_ placeholder;
  test      a test its Test cell names (found as definition 2 finds it),
            or a test-crate function it reaches through calls (resolved as
            definition 2 resolves them), holds a printed command in a
            string literal, or in a `const`/`static` text it names (PINNED): a backticked command with an argument
            (`` `mr verify MR1_CARD …` ``, `` `mk encode --xpub {xpub}` ``);
            or a command that starts the text or a line (after `\\n` or a
            newline, not a line continuation) and is alone (`"mr member "`,
            a prefix that finds a printed line) or is followed by an
            argument that is not a lowercase word (`mr export
            SAME_ARGUMENTS --next 2`; a card string, `mr1…`, counts; "mr
            export heir file:" does not). A command here is `mr` and a verb,
            `mk`, `md` or `ms` and a word, or `bitcoin-cli`. Text in a
            message argument (an `assert!`'s after its first, an
            `assert_eq!`'s after its second, `panic!`'s, `expect`'s) does
            not count, nor text read by a negated `contains`, `starts_with`
            or `ends_with` (`!out.contains("…")`), which says the command is
            not printed, nor a program path (`Command::new("bitcoin-cli")`,
            `bin.join("bitcoin-cli")`). Any Kind counts.

Definition 2, the test runs a printed command. The row's Test cell names
its tests: every snake_case name with an underscore, outside brackets. A
name is found when a `#[test]` function of that exact name is defined in a
`.rs` file under `crates/*/tests` (unit tests under `src/` are not looked
at). Each file is read with comments and literal contents blanked, except
that a backtick, a command word (`mr`, `mk`, `md`, `ms`, `bitcoin-cli`,
`printf`) that starts a literal, and the names of inline format arguments
(`{rest}`) are kept. Then:
  - a SOURCE expression takes a command out of printed text: a string
    search or split whose pattern starts with a backtick (`.split('`')`,
    `.find("`mr verify")`), a search or prefix test whose pattern starts
    with a command word (`.starts_with("md descriptor ")`) or is a
    constant whose text starts with a backtick or a command word
    (`.strip_prefix(CALL_FEED)`, `CALL_FEED` being "printf …"), or a call
    of a SOURCE function; a SOURCE function is one whose tail or `return`
    expression holds a SOURCE expression or a tainted variable;
  - text the test wrote is not printed text: a search is no SOURCE when
    what it searches starts (through method calls, fields and indexes)
    from a literal, a `format!`, a `concat!`, an UPPER_CASE constant, or a
    variable the same function binds to one of these; and a call given a
    literal, constant or such variable that holds a whole backticked span
    is neither a SOURCE nor a run;
  - a variable is tainted when `let`, `for … in`, an assignment, or a
    `push`/`extend`/`insert`/`push_str`/`append`/`splice` gives it a value
    whose expression holds a SOURCE expression or a tainted variable (an
    `if let` or `while let` binds its expression, not its block);
  - an EXEC function starts a process (`Command::new`), is an in-process
    model of a tool (its name ends `_in_process`, as JF8's models of `mk`
    and `md` are), or calls an EXEC function; a closure bound by `let`
    whose body calls one is EXEC within its function;
  - a FLOW function calls an EXEC function, `Command::new` (its statement
    included) or such a closure with an argument, or on a receiver, that
    holds a SOURCE expression or a tainted variable, and the command that
    call runs is not retyped. It is retyped when its verb is typed: a
    literal that is exactly a verb (`"verify"`, not compared or matched),
    a constant whose text is one, or a `format!`/`concat!` whose text
    starts with one (`format!("mr verify {card}")`), in the call's
    arguments, in a variable they name (bound outside the arguments of
    other runs, searches and messages), in the closure it calls (a
    closure's call is never taken for a function of its name: from the
    end of its `let` statement to the end of its block, the name is the
    closure's; inside its own body, and after its block, it is the
    function's), or in the
    function it calls when that function runs one of its parameters under
    a typed verb, at any depth (TYPING). A call, in those places, of a
    function that runs nothing (not EXEC) and returns a command whose verb
    it typed types the verb too: its tail or a `return` holds a typed
    verb, a variable holding one, or a call of such a function, at any
    depth (RETTYPED; `let mut a = c.args();`, `Cr::args` building
    `create`'s arguments). A call the resolver leaves out (`Type::f(…)`,
    a method on a call's result or an index) counts when a RETTYPED
    function has its name and number of arguments (`Cr::new(…).args()`,
    `c13::Cr::args(&c)`). A printed value inside a typed command is not
    a run.
A test runs a printed command when it, or a test-crate function it reaches
through calls, is a FLOW function. Calls are matched by name: a path-
qualified call to that module's function; otherwise one in the same file,
else in the modules the file names (`use`, `crate::`) and the modules
those re-export (`pub use`), else none; a method call only on a named
receiver (`self`: the same file). A call whose name has candidates of
different kinds counts as none of them: it is a SOURCE, an EXEC or a run
only when every candidate is (and it retypes when any candidate does). A
command the test typed itself, equal to
the printed one or not, is not a run; any printed command counts, not
only the row's own (the script cannot tell which).

Known limits of definition 2. These fail closed (a row that runs is
judged to run nothing printed): a line found by a pattern held in a local
variable; printed text written to a child's stdin in the test's own body;
a closure's parameters are never tainted; a typed verb on any path
counts, so a helper that types the verb only in a branch the test does not
take still retypes; a typed word that spells a verb retypes even as a
flag's value (`--destroyed root`); partial-command advice ("rerun with
`--flag`") followed on a command the test typed, the advised words taken
from the output, is a printed value inside a typed command, so its row
stays allowlisted. These can pass a row wrongly, and are not seen: a run
of any printed command counts for the row, not only a run of the row's
own (owner ruling 2026-10-27; FOLLOWUP `trace-runs-lint-verb-match`); a
printed command with typed words appended or put in place of its own
counts, whatever the words, so advice to rerun with one flag passes with
another flag or an extra word (FOLLOWUP
`trace-runs-lint-partial-advice-exact`); a verb typed in a function that
also runs a command (RETTYPED takes only functions that run nothing, since
one that runs a command returns printed text); a helper given
test-written text that holds no whole backticked span (`"mr verify X"`,
or text built from parts); a verb typed by concatenation (`"verify
".to_owned() + …`); a command returned by a method on a `?` result
(`make()?.args()`), which is neither resolved nor matched as an
unresolved call (found in fold r4). Each of the last five is pinned by a
fixture the lint passes (FOLLOWUPs `trace-runs-lint-partial-advice-exact`
and `trace-runs-lint-known-limit-shapes`).

Known limits of the advisory check (claim N1: a row it misses is an
unlisted row, graded Minor; list it). It does not flag a row that names a
printed command in none of its phrasings ("names one `mr verify …` per
seed"; review r2 C-1) and whose test pins the command only where the test
signal does not read (in a golden file such as an insta snapshot, a `.txt`
or a JSON baseline, in text built from parts, unticked in mid-line, after
a line continuation included, or unticked before a lowercase word). It
flags, wrongly, a row whose test says a command is not printed other than
by a negated `contains`, `starts_with` or `ends_with` in its own text
(`.find(…).is_none()`, a helper such as `lacks`, a list of words it checks
are absent), or that types a command as text and runs it
(`format!("mk encode --xpub {}", …)`); such a row is listed "not printed"
when it is about no command mr prints. Both are pinned by fixtures
(FOLLOWUP `trace-runs-lint-known-limit-shapes`).

A printed-command row that misses has one entry per cause: "runs nothing
printed" (a test was found and none of its tests runs a printed command)
or "test not found: NAME" (one per name not found). Misses already known
are listed in the allowlist (`scripts/trace-runs-allowlist.txt`, one JSON
pair per line: the row's Test cell, backticks dropped, and the cause; `#`
starts a comment line), so only a NEW miss fails the run. An allowlisted
pair that is no longer a miss (the test now runs, or the row is gone,
retired or no longer listed "printed") is STALE and fails too: drop its
line. A row in a Quote table whose cells match the header's count under
neither reading of its bars is UNPARSED and fails the check; it cannot be
listed. The allowlist is the record of printed-command rows owed a run. It
was written from master when this check was added (2026-10-27) and only
shrinks: a PR that writes or changes a printed-command row, or its test,
makes the test run the printed command and drops the row's entry, never
adding one. `--write-allowlist` rewrites the allowlist with the current
misses.

Exit status: 0 when nothing new, stale, unparsed or unlisted is found
(always 0 with `--report-only`), 1 when something is, 2 when a file cannot
be read, the rows list is missing, a line of either list is not a JSON
pair, the rows list holds a third class or one Test cell twice, or `VERBS`
differs from mr's verbs. Python 3 standard library only.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TRACE = ROOT / "design" / "TRACE_mr_v0_1.md"
ALLOWLIST = ROOT / "scripts" / "trace-runs-allowlist.txt"
ROWS = ROOT / "scripts" / "trace-runs-rows.txt"
MAIN_RS = Path("crates") / "mr-cli" / "src" / "lib.rs"

sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location(
    "trace_quote_check", Path(__file__).resolve().parent / "trace-quote-check.py"
)
tqc = importlib.util.module_from_spec(_spec)
sys.modules.setdefault("trace_quote_check", tqc)  # its dataclasses need it
_spec.loader.exec_module(tqc)

PIN = "runs nothing printed"
UNREAD = "its cells cannot be read"
NO_TEST = "its Test cell names no test"
SHARED = "its Test cell is another listed row's too: give each row its own test"
PRINTED = "printed"
NOT_PRINTED = "not printed"
NOT_FOUND = "test not found: "

# ---------------------------------------------------------------- rows

# mr's verbs, the `enum Command` variants of crates/mr-cli/src/lib.rs.
VERBS = (
    "create upgrade verify decode repair member address current units export "
    "root child lost-or-stolen procedure gui-schema vectors"
).split()
COMMAND = re.compile(
    r"(?<![\w/.-])(?:mr (?:"
    + "|".join(VERBS)
    + r")|(?:mk|md|ms) [a-z][a-z0-9-]*|bitcoin-cli)(?![\w-])"
)
NOT_OUTPUT_KINDS = {"F", "A", "V"}
RUN_NOTE = re.compile(
    r"run what you print|run-what-you-print|as printed|followed literally|advice followed|followed (?:so|with|at)\b",
    re.I,
)
HINT = re.compile(
    r"\b(?:hints?|advice|remed(?:y|ies)|next step|way out|lead|commands?|stems?|recipe|re-?run|calls?)\b"
    r"|printed command|prints? (?:the|a|its|one) (?:[\w-]+ )?command",
    re.I,
)
# A verb named bare in backticks, as TRACE writes it: `member --for-spend`.
BARE_VERB = re.compile(r"`(?:" + "|".join(VERBS) + r")\b")
FLAG = re.compile(r"--[\w-]+")
# House phrasings for a printed command line (review r2).
PRINTED_LINE = re.compile(
    r"\bre-?runs\b|\boffer(?:s|ed)?\b|\bready\b|\brunnable\b|`\s+(?:[\w-]+\s+){0,2}lines?\b"
    r"|\brun\s+`|\b(?:with|from)\s+`(?:mr|mk|md|ms)\s"
    r"|`[^`]*?\S:\s+(?:mr|mk|md|ms) [a-z][^`]*`"
    r"|\bruns?\s+(?:this:?\s+)?`(?:mr|mk|md|ms)\s"
    r"|\b(?:names?|see|check\s+its\s+first)\s+`(?:mr|mk|md|ms)\s"
    r"|`(?:mr|mk|md|ms)\s[^`]*\b(?:MR1_CARD|THEIR_[A-Z0-9_]+)",
    re.I,
)
# The advisory check's test signal, in the text of a test's literal or
# constant: a backticked command with an argument (`mr verify MR1_CARD …`,
# `mk encode --xpub {xpub}`), or a command that starts the text or a line
# (after `\n` or a newline, not a line continuation) and is alone (`"mr
# member "`, a prefix that finds a printed line) or before an argument that
# is not a lowercase word (`mr export SAME_ARGUMENTS --next 2`; a card string
# such as `mr1…` counts; "mr export heir file:" does not).
_CMD = r"(?:mr (?:" + "|".join(VERBS) + r")|(?:mk|md|ms) [a-z][a-z0-9-]*|bitcoin-cli)"
PINNED = re.compile(
    r"`" + _CMD + r"(?:\s|\\\n)+[^`\s\\]"
    r"|(?:^|\\n|(?<!\\)\n)[ \t]*" + _CMD + r"(?: +(?:m[rkds]1|[^a-z`\s\\])| *$)"
)
# A literal or constant read by a negated `contains`, `starts_with` or
# `ends_with` (`!out.contains("…")`): the test says the command is not printed.
NEGATED = re.compile(r"(?<!\w)!\s*[\w.()&\[\]:]*\.\s*(?:contains|starts_with|ends_with)\s*\(\s*&?\s*(?:format!\s*\(\s*)?$")
# A literal that names a program to start (`Command::new("bitcoin-cli")`,
# `bin.join("bitcoin-cli")`): a path, not printed text.
PROGRAM = re.compile(r"(?:\bCommand\s*::\s*new|\.\s*join)\s*\(\s*&?\s*$")
RETIRED = re.compile(r"\*\*RETIRED\b")
TEST_NAME = re.compile(r"\b[a-z][a-z0-9]*(?:_[a-z0-9]+)+\b")


@dataclass
class Row:
    """One TRACE row and, when it is a printed-command row, its verdict."""

    line: int
    test: str  # the Test cell, backticks dropped: the rows list's and allowlist's key
    why: list[str]  # the advisory check's signals: quote, run note, hint, test
    names: list[str] = field(default_factory=list)
    missing: list[str] = field(default_factory=list)
    runs: bool = False
    via: list[str] = field(default_factory=list)  # the FLOW functions reached


@dataclass(frozen=True, order=True)
class Unparsed:
    """A row that cannot be judged, and why; it cannot be listed."""

    line: int
    test: str  # the Test cell, backticks dropped ("" when unread)
    what: str


def cell(cells: dict[str, str], *prefixes: str) -> str:
    for name, value in cells.items():
        if name.startswith(prefixes):
            return value
    return ""


def select(text: str, cells: dict[str, str]) -> list[str]:
    """The advisory check's TRACE signals a row carries (none: not flagged)."""
    why = []
    kind = (cells.get("Kind") or cells.get("Class") or "").strip()
    if COMMAND.search(tqc.norm(cells.get("Quote", ""))) and kind not in NOT_OUTPUT_KINDS:
        why.append("quote")
    if RUN_NOTE.search(text):
        why.append("run note")
    rule_raw = cell(cells, "Rule", "Behaviour")
    rule = tqc.norm(rule_raw)
    quote_raw = cells.get("Quote", "")
    named = COMMAND.search(rule) or BARE_VERB.search(rule_raw) or BARE_VERB.search(quote_raw)
    if named and HINT.search(FLAG.sub("", rule + " " + tqc.norm(quote_raw))):
        why.append("hint")
    elif (named or COMMAND.search(tqc.norm(quote_raw))) and PRINTED_LINE.search(rule_raw + " " + quote_raw):
        why.append("hint")
    return why


def trace_rows(trace: str, pins=None, listed: dict[str, str] | None = None):
    """Read TRACE's Quote tables. Returns (the printed-command rows, the rows
    that cannot be judged, the rows the advisory check flags that `listed`
    does not hold, every row it flags, the Test cells of every live row, the
    number of live rows listed "not printed").

    `listed` maps a Test cell to PRINTED or NOT_PRINTED: the rows list,
    definition 1. With no list, every row the advisory check flags is taken
    as listed "printed" (the seed rule; the unit tests use it). `pins(names)`,
    when given, is the advisory check's test signal for the tests a Test cell
    names."""
    unparsed: list[Unparsed] = []
    unlisted: list[Row] = []
    flagged: list[Row] = []
    cells: set[str] = set()
    held: list[tuple[Row, str]] = []  # live rows whose Test cell is listed, and the class
    header: list[str] | None = None
    for n, text in enumerate(trace.split("\n"), 1):
        if not text.startswith("|"):
            header = None
            continue
        row = [c.strip() for c in tqc.CELL_BAR.split(text)[1:-1]]
        if header is None:
            header = row
            continue
        coded = tqc.split_cells(text)
        if len(coded) == len(header):
            row = coded
        if set(text.replace("|", "").strip()) <= set("-: "):
            continue
        if len(header) < 3 or header[2] != "Quote":
            continue
        if len(row) != len(header):
            unparsed.append(Unparsed(n, "", UNREAD))
            continue
        named = dict(zip(header, row))
        test_cell = cell(named, "Test")
        if RETIRED.search(text) or "(retired)" in test_cell:
            continue
        why = select(text, named)
        test = test_cell.replace("`", "").strip()
        names = TEST_NAME.findall(re.sub(r"\([^)]*\)", " ", test))
        if pins is not None and names and pins(names):
            why.append("test")
        cells.add(test)
        r = Row(n, test, why, list(dict.fromkeys(names)))
        if why:
            flagged.append(r)
        kind = (PRINTED if why else None) if listed is None else listed.get(test)
        if kind is None:
            if why:
                unlisted.append(r)
            continue
        held.append((r, kind))
    # An entry is keyed by the Test cell, so two rows with one listed Test
    # cell would share it: neither can be judged (review r1 I2).
    count: dict[str, int] = {}
    for r, _ in held:
        count[r.test] = count.get(r.test, 0) + 1
    rows: list[Row] = []
    not_printed = 0
    for r, kind in held:
        if count[r.test] > 1:
            unparsed.append(Unparsed(r.line, r.test, SHARED))
        elif kind != PRINTED:
            not_printed += 1
        elif not r.names:
            unparsed.append(Unparsed(r.line, r.test, NO_TEST))
        else:
            rows.append(r)
    return rows, sorted(unparsed), unlisted, flagged, cells, not_printed


# ---------------------------------------------------------------- Rust

# A literal that starts with one of these words keeps the word in the mask.
CMD_WORD = re.compile(r"(?:mr|mk|md|ms|bitcoin-cli|printf)(?= )")
# An inline format argument, `{name}` or `{name:…}`, not an escaped `{{`.
FORMAT_ARG = re.compile(r"(?<!\{)\{([A-Za-z_]\w*)(?=[}:])")


def mask(src: str) -> str:
    """`src` with comments and literal contents blanked, its length and
    newlines kept; a backtick in a literal, a command word that starts a
    string literal, and the names of inline format arguments stay."""
    out = list(src)
    n = len(src)

    def blank(a: int, b: int, keep: bool = True) -> None:
        for k in range(a, b):
            if out[k] != "\n" and not (keep and src[k] == "`"):
                out[k] = " "

    def keep_args(a: int, b: int) -> None:
        """Keep the names of inline format arguments (`{rest}`, `{x:?}`)."""
        for m in FORMAT_ARG.finditer(src, a, b):
            out[m.start(1) : m.end(1)] = m.group(1)

    i = 0
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blank(i, j, False)
            i = j
            continue
        if src.startswith("/*", i):
            d, j = 0, i
            while j < n:
                if src.startswith("/*", j):
                    d, j = d + 1, j + 2
                elif src.startswith("*/", j):
                    d, j = d - 1, j + 2
                else:
                    j += 1
                if d == 0:
                    break
            blank(i, j, False)
            i = j
            continue
        after_ident = i > 0 and (src[i - 1].isalnum() or src[i - 1] == "_")
        raw = re.compile(r'b?r(#*)"').match(src, i) if c in "rb" and not after_ident else None
        if raw:
            end = '"' + raw.group(1)
            j = src.find(end, raw.end())
            j = n if j < 0 else j
            blank(raw.end(), j)
            keep_args(raw.end(), j)
            i = j + len(end)
            continue
        if c == '"' or (c == "b" and not after_ident and src[i + 1 : i + 2] == '"'):
            s0 = i + (2 if c == "b" else 1)
            j = s0
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            word = CMD_WORD.match(src, s0, j)
            blank(word.end() if word else s0, j)
            keep_args(s0, j)
            i = j + 1
            continue
        if c == "'":
            if src[i + 1 : i + 2] == "\\":  # an escaped char literal
                j = src.find("'", i + 2)
                j = n if j < 0 else j
                blank(i + 1, j)
                i = j + 1
                continue
            if src[i + 2 : i + 3] == "'":  # a char literal; else a lifetime
                blank(i + 1, i + 2)
                i += 3
                continue
        i += 1
    return "".join(out)


PAIR = {"(": ")", "[": "]", "{": "}"}


def close_of(m: str, j: int) -> int:
    """The index of the bracket that closes the one at `m[j]`."""
    o, c, d = m[j], PAIR[m[j]], 0
    for k in range(j, len(m)):
        if m[k] == o:
            d += 1
        elif m[k] == c:
            d -= 1
            if d == 0:
                return k
    return len(m) - 1


def expr_end(b: str, j: int, block: bool = False) -> int:
    """The end of the expression from `j`: its `;`, or an unmatched closer
    (with `block`, also a `{` outside brackets: the block of an `if let`)."""
    d = 0
    while j < len(b):
        ch = b[j]
        if block and ch == "{" and d == 0:
            break
        if ch in "([{":
            d += 1
        elif ch in ")]}":
            if d == 0:
                break
            d -= 1
        elif ch == ";" and d == 0:
            break
        j += 1
    return j


@dataclass(eq=False)
class Fn:
    """A Rust function with a body."""

    name: str
    path: Path
    mod: str
    body: str  # masked, from its `{` to its `}`
    raw: str  # the same span unmasked (`mask` keeps offsets): literals as written
    line: int
    test: bool
    method: bool
    aliases: dict[str, str]
    imports: set[str]
    params: set[str]  # its parameters' names (`self` for a method that takes it)


def split_top(s: str) -> list[str]:
    """`s` cut at its top-level commas."""
    out, d, last = [], 0, 0
    for k, ch in enumerate(s):
        if ch in "([{<":
            d += 1
        elif ch in ")]}>":
            d -= 1
        elif ch == "," and d == 0:
            out.append(s[last:k])
            last = k + 1
    out.append(s[last:])
    return [p for p in out if p.strip()]


def param_names(m: str, at: int, end: int) -> set[str]:
    """The parameter names of the `fn` whose name ends at `at` (its `{` at `end`)."""
    k = at
    while k < end and m[k].isspace():
        k += 1
    if k < end and m[k] == "<":  # generics: `fn f<F: Fn(&str)>(…)`
        d = 0
        while k < end:
            if m[k] == "<":
                d += 1
            elif m[k] == ">" and m[k - 1] != "-":
                d -= 1
                if d == 0:
                    break
            k += 1
    p = m.find("(", k, end)
    if p < 0:
        return set()
    names = set()
    for part in split_top(m[p + 1 : close_of(m, p)]):
        pat = part.split(":", 1)[0] if ":" in part else part
        if re.search(r"\bself\b", pat):
            names.add("self")
            continue
        names |= set(IDENT.findall(pat)) - KEYWORDS
    return names


def rust_fns(src: str, path: Path) -> list[Fn]:
    """Every function with a body in one source file."""
    m = mask(src)
    mod = path.parent.name if path.name == "mod.rs" else path.stem
    impls = [(j.end() - 1, close_of(m, j.end() - 1)) for j in re.finditer(r"\bimpl\b[^{;]*\{", m)]
    aliases = {
        u.group(2): u.group(1)
        for u in re.finditer(r"\buse\s+(?:crate::)?(\w+)\s+as\s+(\w+)\s*;", m)
    }
    imports = (
        set(re.findall(r"\bcrate\s*::\s*(\w+)", m))
        | set(re.findall(r"\buse\s+(\w+)\s*::", m))
        | set(aliases.values())
    )
    out = []
    for f in re.finditer(r"\bfn\s+([A-Za-z_]\w*)", m):
        j, par = f.end(), 0
        while j < len(m):
            ch = m[j]
            if ch in "([":
                par += 1
            elif ch in ")]":
                par -= 1
            elif ch == ";" and par == 0:
                j = -1  # a declaration with no body
                break
            elif ch == "{" and par == 0:
                break
            j += 1
        if j < 0 or j >= len(m):
            continue
        k = close_of(m, j)
        pre = m[max(0, f.start() - 400) : f.start()]
        test = bool(re.search(r"#\[test\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?$", pre))
        out.append(
            Fn(
                f.group(1),
                path,
                mod,
                m[j : k + 1],
                src[j : k + 1],
                src.count("\n", 0, f.start()) + 1,
                test,
                any(a < f.start() < b for a, b in impls),
                aliases,
                imports,
                param_names(m, f.end(), j),
            )
        )
    return out


KEYWORDS = set("if while for match loop return let fn in as move ref mut unsafe where impl dyn".split())
FREE_CALL = re.compile(r"(?<![\w.])((?:\w+\s*::\s*)*)([a-z_]\w*)\s*(?:::\s*<[^>()]*>\s*)?\(")
METHOD_CALL = re.compile(r"\.\s*([a-z_]\w*)\s*(?:::\s*<[^>()]*>\s*)?\(")
SEARCH = r"\.\s*(?:split|splitn|rsplit|rsplitn|split_once|rsplit_once|split_terminator|find|rfind|match_indices|matches)"
SRC_TICK = re.compile(SEARCH + r"\s*\(\s*(?:\d+\s*,\s*)?&?\s*(?:format!\s*\(\s*)?[\"']`")
SRC_WORD = re.compile(
    r"\.\s*(?:starts_with|strip_prefix|find|rfind|split_once|matches|match_indices|contains)"
    r"\s*\(\s*&?\s*(?:format!\s*\(\s*)?\"(?:mr|mk|md|ms|bitcoin-cli|printf) "
)
# A constant whose text starts with a backtick or a command word.
CONST = re.compile(
    r"\b(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:[^=;]*=\s*\"(?:`|(?:mr|mk|md|ms|bitcoin-cli|printf) )"
)
SPAWN = re.compile(r"\bCommand\s*::\s*new\s*\(")
IDENT = re.compile(r"\b[a-z_]\w*\b")
UPPER = re.compile(r"[A-Z][A-Z0-9_]*")
# In the unmasked text: a verb the test typed. A literal that is exactly a
# verb (`"verify"`), not compared or matched against (`== "verify"`,
# `"verify" =>`), or a `format!`/`concat!` whose text starts with a verb,
# `mr` before it or not (`format!("mr verify {card}")`).
_V = "(?:" + "|".join(map(re.escape, VERBS)) + ")"
TYPED_VERB = re.compile(
    r'(?<![\w"])(?<!==)(?<!!=)(?<!== )(?<!!= )(?:r#*)?"' + _V + r'"(?!\s*(?:=>|[=!]=|\|))'
    r'|\b(?:format|concat)\s*!\s*\(\s*(?:r#*)?"(?:mr )?' + _V + r'(?:"| |\{)'
)
# Text that is a message, never an argv.
MESSAGE = re.compile(
    r"\.\s*(?:expect|expect_err|unwrap_or_else)\s*\(|\b(?:assert|assert_eq|assert_ne|debug_assert|debug_assert_eq|"
    r"debug_assert_ne|panic|unreachable|todo|unimplemented|println|eprintln|print|eprint|write|writeln)\s*!\s*\("
)
# The same calls, named; NOT_MESSAGE gives how many of a call's first
# arguments are not its message (`assert!`'s condition, `assert_eq!`'s two
# values, `write!`'s destination).
MESSAGE_CALL = re.compile(
    r"\.\s*(?:expect|expect_err)\s*\(|\b(assert|debug_assert|assert_eq|assert_ne|debug_assert_eq|debug_assert_ne|"
    r"panic|unreachable|todo|unimplemented|println|eprintln|print|eprint|write|writeln)\s*!\s*\("
)
NOT_MESSAGE = {
    "assert": 1,
    "debug_assert": 1,
    "assert_eq": 2,
    "assert_ne": 2,
    "debug_assert_eq": 2,
    "debug_assert_ne": 2,
    "write": 1,
    "writeln": 1,
}
# A closure bound by `let`.
CLOSURE_LET = re.compile(r"\blet\s+(?:mut\s+)?([a-z_]\w*)\s*(?::[^=]*)?=\s*(?:move\s*)?\|")
# Calls `_calls` does not resolve: `Type::f(`, and a method on a call's
# result or an index (`).f(`, `].f(`).
UNRESOLVED = re.compile(r"\b[A-Z]\w*\s*::\s*([a-z_]\w*)\s*\(|[)\]]\s*\.\s*([a-z_]\w*)\s*\(")
# A `const`/`static` text: its name and its literal, unmasked.
CONST_TEXT = re.compile(r'\b(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:[^=;]*=\s*"((?:[^"\\]|\\.)*)"', re.S)
# Calls whose arguments are a search pattern, not an argv.
SEARCH_ARGS = re.compile(
    r"\.\s*(?:split\w*|rsplit\w*|find|rfind|match_indices|matches|rmatches|starts_with|ends_with|"
    r"strip_prefix|strip_suffix|contains|position|any|all|filter|find_map|filter_map|take_while|skip_while|"
    r"trim_start_matches|trim_end_matches)\s*\("
)


@dataclass(eq=False)
class Site:
    """A call site: every function the name could resolve to."""

    start: int  # of the name
    paren: int  # of its `(`
    receiver: str | None
    cands: list[Fn]


class Crate:
    """Every test-crate function, its calls, and the analysis."""

    def __init__(
        self,
        fns: list[Fn],
        consts: set[str] = frozenset(),
        ticked: set[str] = frozenset(),
        verbs: set[str] = frozenset(),
        pinned: set[str] = frozenset(),
    ):
        self.fns = fns
        self.ticked_consts = set(ticked)
        # Constants whose text holds a backticked command with an argument.
        self.pinned = re.compile(r"\b(?:" + "|".join(sorted(pinned)) + r")\b") if pinned else None
        self._pins_memo: dict[Fn, bool] = {}
        # Constants whose text is a verb: naming one types the verb.
        self.verb_consts = (
            re.compile(r"\b(?:" + "|".join(sorted(verbs)) + r")\b") if verbs else None
        )
        self.src_const = (
            re.compile(
                r"\.\s*(?:starts_with|strip_prefix|find|rfind|split_once|rsplit_once|split|"
                r"matches|match_indices|contains)\s*\(\s*&?\s*(?:\w+\s*::\s*)*(?:"
                + "|".join(sorted(consts))
                + r")\b"
            )
            if consts
            else None
        )
        self.free: dict[str, list[Fn]] = {}
        self.meth: dict[str, list[Fn]] = {}
        for f in fns:
            (self.meth if f.method else self.free).setdefault(f.name, []).append(f)
        self.sites = {f: self._calls(f) for f in fns}
        self.stmts = {f: self._stmts(f.body) for f in fns}
        self.written = {f: self._written(f) for f in fns}
        self.lits = {f: self._ticked_lits(f) for f in fns}
        self.ticked = {f: self._ticked(f) for f in fns}
        # EXEC: a function that starts a process, an `*_in_process` model, or
        # one with a call whose every candidate is EXEC.
        self.exec = self._fix(
            lambda f, s: bool(SPAWN.search(f.body))
            or f.name.endswith("_in_process")
            or any(self._all(c, s) for c in self.sites[f])
        )
        self.source = self._fix(
            lambda f, s: any(self._holds(f, self._taint(f, s), a, b, s) for a, b in self._tails(f.body))
        )
        self.sinks = {f: self._sinks(f) for f in fns}
        self._typed_memo: dict[Fn, re.Pattern | None] = {}
        self._own_memo: dict[Fn, re.Pattern | None] = {}
        self.rettyped: set[Fn] = set()
        self.rettyped = self._fix(self._returns_typed)
        self._typed_memo.clear()  # computed while RETTYPED grew
        self.typing = self._fix(self._types_param)
        self.flow = {f for f in fns if self._flows(f)}
        # A function runs a printed command when it is FLOW, or has a call
        # whose every candidate runs one.
        self.runs = self._fix(
            lambda f, s: f in self.flow or any(self._all(c, s) and not self._given_text(f, c) for c in self.sites[f])
        )

    def _fix(self, pred) -> set[Fn]:
        """The least set S with every f for which pred(f, S) holds."""
        s: set[Fn] = set()
        while True:
            more = {f for f in self.fns if f not in s and pred(f, s)}
            if not more:
                return s
            s |= more

    @staticmethod
    def _all(c: Site, s: set[Fn]) -> bool:
        """Every function the call could be is in s (a name shared by
        functions of different kinds counts as none of them)."""
        return all(g in s for g in c.cands)

    # Call resolution.
    def _scoped(self, f: Fn, cands: list[Fn]) -> list[Fn]:
        same = [g for g in cands if g.path == f.path]
        if same:
            return same
        return [g for g in cands if g.mod in f.imports]

    @staticmethod
    def _block_end(b: str, at: int) -> int:
        """The index of the `}` that closes the block holding b[at]."""
        d, k = 0, at
        while k > 0:
            k -= 1
            if b[k] == "}":
                d += 1
            elif b[k] == "{":
                if d == 0:
                    return close_of(b, k)
                d -= 1
        return len(b) - 1

    def _scope(self, b: str, c: re.Match) -> tuple[int, int]:
        """Where the `let` closure c shadows a function of its name: from
        the end of its `let` statement to the end of its block."""
        return expr_end(b, c.end()), self._block_end(b, c.start())

    def _calls(self, f: Fn) -> list[Site]:
        res = []
        shadow = [(c.group(1), *self._scope(f.body, c)) for c in CLOSURE_LET.finditer(f.body)]
        for m in FREE_CALL.finditer(f.body):
            qual, name = m.group(1), m.group(2)
            if name in KEYWORDS or name not in self.free:
                continue
            if not qual and any(n == name and lo < m.start() < hi for n, lo, hi in shadow):
                continue  # the closure's call, never the function's: `_sinks` takes it (review r3 I-1)
            cands = self.free[name]
            if qual:
                seg = re.sub(r"\s", "", qual).rstrip(":").split("::")[-1]
                seg = f.aliases.get(seg, seg)
                cands = [g for g in cands if g.mod == seg]
            else:
                cands = self._scoped(f, cands)
            if cands:
                res.append(Site(m.start(2), m.end() - 1, None, cands))
        for m in METHOD_CALL.finditer(f.body):
            recv = re.search(r"([a-z_]\w*)\s*$", f.body[max(0, m.start() - 80) : m.start()])
            if not recv or m.group(1) not in self.meth:
                continue  # a call on a call's result: its type is unknown
            cands = self.meth[m.group(1)]
            if recv.group(1) == "self":
                cands = [g for g in cands if g.path == f.path]
            else:
                cands = self._scoped(f, cands)
            if cands:
                res.append(Site(m.start(1), m.end() - 1, recv.group(1), cands))
        return res

    # Taint.
    @staticmethod
    def _stmts(b: str) -> list[tuple[str, set[str], int, int]]:
        """(kind, names given a value, start, end of the value's expression)."""
        st = []
        for m in re.finditer(r"\blet\s+([^=;]*?)(?<![=!<>])=(?![=>])", b):
            pat = re.sub(r":[^=]*$", "", m.group(1))
            cond = bool(re.search(r"\b(?:if|while)\s*$", b[max(0, m.start() - 12) : m.start()]))
            st.append(("let", set(IDENT.findall(pat)) - KEYWORDS, m.end(), expr_end(b, m.end(), cond)))
        for m in re.finditer(r"\bfor\s+(.*?)\s+in\s+", b):
            j = b.find("{", m.end())
            st.append(("for", set(IDENT.findall(m.group(1))) - KEYWORDS, m.end(), j if j > 0 else m.end()))
        for m in re.finditer(
            r"(?<![\w.])([a-z_]\w*)\s*\.\s*(?:push|extend|insert|push_str|append|splice)\s*\(", b
        ):
            st.append(("push", {m.group(1)}, m.end(), close_of(b, m.end() - 1)))
        for m in re.finditer(r"(?<![\w.])([a-z_]\w*)\s*(?:\[[^\]]*\]\s*)?(?<![=!<>])=(?![=>])", b):
            if not re.search(r"\blet\s+(?:mut\s+)?$", b[max(0, m.start() - 16) : m.start()]):
                st.append(("set", {m.group(1)}, m.end(), expr_end(b, m.end())))
        return st

    @staticmethod
    def _spread(b: str, stmts, seed: set[str], hit) -> re.Pattern | None:
        """A pattern of the names that `seed` reaches, or that a binding gives
        a value for which hit(lo, hi, pattern) holds (None: there are none)."""
        names = set(seed)
        pat = re.compile(r"\b(?:" + "|".join(map(re.escape, sorted(names))) + r")\b") if names else None
        while True:
            more = set()
            for _, ns, lo, hi in stmts:
                if ns - names and (hit(lo, hi, pat) or (pat and pat.search(b, lo, hi))):
                    more |= ns - names
            if not more:
                return pat
            names |= more
            pat = re.compile(r"\b(?:" + "|".join(map(re.escape, sorted(names))) + r")\b")

    def _taint(self, f: Fn, source: set[Fn]) -> re.Pattern | None:
        """A pattern of f's tainted variables (None: there are none)."""
        return self._spread(f.body, self.stmts[f], set(), lambda lo, hi, _: self._src(f, lo, hi, source))

    def _src(self, f: Fn, lo: int, hi: int, source: set[Fn]) -> bool:
        """A SOURCE expression lies in f's body between lo and hi."""
        for rx in (SRC_TICK, SRC_WORD, self.src_const):
            if rx is not None and any(not self._wrote(f, m.start()) for m in rx.finditer(f.body, lo, hi)):
                return True
        return any(lo <= c.start < hi and self._all(c, source) and not self._given_text(f, c) for c in self.sites[f])

    def _given_text(self, f: Fn, c: Site) -> bool:
        """The call is given, as an argument, a whole backticked span the test
        wrote: in a literal, a constant, or a variable bound to one."""
        lo, hi = c.paren, close_of(f.body, c.paren)
        if any(lo < a < hi for a, _ in self.lits[f]):
            return True
        named = set(re.findall(r"\b\w+\b", f.body[lo:hi]))
        return bool(named & (self.ticked[f] | self.ticked_consts))

    @staticmethod
    def _literals(b: str) -> list[tuple[int, int]]:
        """The (start, end) of each string literal in a masked body: its `"`s
        are exactly the literals' delimiters."""
        q = [k for k, ch in enumerate(b) if ch == '"']
        return list(zip(q[0::2], q[1::2]))

    def _ticked_lits(self, f: Fn) -> list[tuple[int, int]]:
        """f's literals whose text holds a whole backticked span."""
        return [(a, z) for a, z in self._literals(f.body) if f.raw.count("`", a, z) >= 2]

    def _holds(self, f: Fn, pat, lo: int, hi: int, source: set[Fn]) -> bool:
        return self._src(f, lo, hi, source) or bool(pat and pat.search(f.body, lo, hi))

    @staticmethod
    def _tails(b: str) -> list[tuple[int, int]]:
        """The tail expression's span and each `return` expression's."""
        last, d = 1, 0
        for k, ch in enumerate(b):
            if ch in "([{":
                d += 1
            elif ch in ")]}":
                d -= 1
            elif ch == ";" and d == 1:
                last = k + 1
        spans = [(last, len(b) - 1)]
        spans += [(m.end(), expr_end(b, m.end())) for m in re.finditer(r"\breturn\b", b)]
        return spans

    # Text the test wrote.
    @staticmethod
    def _root_fwd(b: str, lo: int, hi: int) -> tuple[str, str]:
        """The root of the expression at b[lo:hi]: ("text", "") for a literal,
        a `format!` or a `concat!`, ("const", NAME), ("var", name), ("call",
        name) or ("other", "")."""
        s0 = b[lo:hi]
        s = re.sub(r"^(?:\s|&|\*|\bmut\b)*", "", s0)
        off = lo + len(s0) - len(s)
        if re.match(r'(?:b?r#*)?"|b"|(?:format|concat)\s*!', s):
            return "text", ""
        m = re.match(r"((?:\w+\s*::\s*)*)([A-Za-z_]\w*)\s*(\(|!)?", s)
        if not m:
            return "other", ""
        if m.group(3) == "(":
            if re.sub(r"\s", "", m.group(1)) == "String::" and m.group(2) == "from":
                return Crate._root_fwd(b, off + m.end(), hi)
            return "call", m.group(2)
        if m.group(3) == "!":
            return "other", ""
        if UPPER.fullmatch(m.group(2)):
            return "const", m.group(2)
        return "var", m.group(2)

    @staticmethod
    def _root_back(b: str, dot: int) -> tuple[str, str]:
        """The root of the receiver of the method call whose `.` is at b[dot],
        classified as `_root_fwd` does: back through method calls, fields and
        indexes to the value they start from."""
        j = dot - 1
        while True:
            while j >= 0 and b[j].isspace():
                j -= 1
            if j < 0:
                return "other", ""
            ch = b[j]
            if ch == "?":
                j -= 1
                continue
            if ch == '"':
                return "text", ""
            if ch == "#":  # the end of a raw literal, `"#`
                k = j
                while k >= 0 and b[k] == "#":
                    k -= 1
                return ("text", "") if k >= 0 and b[k] == '"' else ("other", "")
            if ch in ")]":
                o, d = j, 0
                while o >= 0:
                    if b[o] in ")]}":
                        d += 1
                    elif b[o] in "([{":
                        d -= 1
                        if d == 0:
                            break
                    o -= 1
                if o < 0:
                    return "other", ""
                i = o - 1
                while i >= 0 and b[i].isspace():
                    i -= 1
                if b[o] == "[":
                    if i >= 0 and (b[i].isalnum() or b[i] in "_)]?"):
                        j = i  # an index: on to what it indexes
                        continue
                    return Crate._root_fwd(b, o + 1, j)  # an array
                if i >= 0 and b[i] == "!":
                    w = re.search(r"(\w+)\s*$", b[max(0, i - 40) : i])
                    return ("text", "") if w and w.group(1) in ("format", "concat") else ("other", "")
                w = re.search(r"((?:\w+\s*::\s*)*)([A-Za-z_]\w*)(?:\s*::\s*<[^>()]*>)?$", b[max(0, i - 160) : i + 1])
                if not w:
                    return Crate._root_fwd(b, o + 1, j)  # a parenthesised expression
                k = i - len(w.group(0))
                while k >= 0 and b[k].isspace():
                    k -= 1
                if k >= 0 and b[k] == "." and not (k >= 1 and b[k - 1] == "."):
                    j = k - 1  # a method in a chain: on to its receiver
                    continue
                if re.sub(r"\s", "", w.group(1)) == "String::" and w.group(2) == "from":
                    return Crate._root_fwd(b, o + 1, j)
                return "call", w.group(2)
            if ch.isalnum() or ch == "_":
                k = j
                while k >= 0 and (b[k].isalnum() or b[k] == "_"):
                    k -= 1
                name = b[k + 1 : j + 1]
                while k >= 0 and b[k].isspace():
                    k -= 1
                if k >= 0 and b[k] == "." and not (k >= 1 and b[k - 1] == "."):
                    j = k - 1  # a field: on to its owner
                    continue
                return ("const", name) if UPPER.fullmatch(name) else ("var", name)
            return "other", ""

    def _written(self, f: Fn) -> set[str]:
        """f's variables bound (`let` or `=`) to text the test wrote: a
        literal, a `format!`, a `concat!`, an UPPER_CASE constant, or another
        such variable."""
        w: set[str] = set()
        while True:
            more = set()
            for kind, ns, lo, hi in self.stmts[f]:
                if kind not in ("let", "set") or not (ns - w):
                    continue
                k, name = self._root_fwd(f.body, lo, hi)
                if k in ("text", "const") or (k == "var" and name in w):
                    more |= ns - w
            if not more:
                return w
            w |= more

    def _ticked(self, f: Fn) -> set[str]:
        """f's test-written variables whose text holds a whole backticked
        span: bound to such a literal or constant, or to another such
        variable."""
        out: set[str] = set()
        while True:
            more = set()
            for kind, ns, lo, hi in self.stmts[f]:
                new = (ns & self.written[f]) - out
                if kind not in ("let", "set") or not new:
                    continue
                named = set(re.findall(r"\b\w+\b", f.body[lo:hi]))
                if any(lo <= a < hi for a, _ in self.lits[f]) or named & (out | self.ticked_consts):
                    more |= new
            if not more:
                return out
            out |= more

    def _wrote(self, f: Fn, dot: int) -> bool:
        """The search at b[dot] reads text the test wrote, not printed text."""
        k, name = self._root_back(f.body, dot)
        return k in ("text", "const") or (k == "var" and name in self.written[f])

    # Runs.
    def _closures(self, f: Fn) -> list[tuple[str, int, int, int]]:
        """(name, body start, body end, end of its block) of each `let`
        closure that runs."""
        b = f.body
        runs = [c.start for c in self.sites[f] if self._all(c, self.exec)] + [
            m.start() for m in SPAWN.finditer(b)
        ]
        out = []
        for m in CLOSURE_LET.finditer(b):
            end, block = self._scope(b, m)
            if any(m.end() <= r < end for r in runs):
                out.append((m.group(1), m.end(), end, block))
        return out

    def _sinks(self, f: Fn) -> list[tuple[int, int, str | None, list[Fn], tuple[int, int] | None]]:
        """(start, end of the argument span, receiver, callees, closure body)
        of every place in f that runs what it is given."""
        b = f.body
        out = [
            (c.paren, close_of(b, c.paren), c.receiver, c.cands, None)
            for c in self.sites[f]
            if self._all(c, self.exec)
        ]
        # `Command::new(…)` with its builder chain, to the statement's end.
        out += [
            (m.end() - 1, expr_end(b, close_of(b, m.end() - 1) + 1), None, [], None)
            for m in SPAWN.finditer(b)
        ]
        for name, lo, hi, block in self._closures(f):
            for c in re.finditer(r"(?<![\w.])" + name + r"\s*\(", b[hi:block]):
                p = hi + c.end() - 1
                out.append((p, close_of(b, p), None, [], (lo, hi)))
        return out

    def _skip(self, f: Fn, lo: int, hi: int) -> list[tuple[int, int]]:
        """The spans inside b[lo:hi] that are not an argv: the arguments of a
        nested run (its result is output) or of a search."""
        b = f.body
        out = [
            (c.paren, close_of(b, c.paren))
            for c in self.sites[f]
            if lo < c.paren < hi and (self._all(c, self.exec) or self._all(c, self.source))
        ]
        out += [(m.end() - 1, close_of(b, m.end() - 1)) for m in SEARCH_ARGS.finditer(b, lo, hi) if m.end() - 1 > lo]
        out += [(m.end() - 1, close_of(b, m.end() - 1)) for m in MESSAGE.finditer(b, lo, hi) if m.end() - 1 > lo]
        out += [(s[0], s[1]) for s in self.sinks[f] if s[4] and lo < s[0] < hi]
        return out

    def _typed_at(self, f: Fn, lo: int, hi: int, typed) -> bool:
        """b[lo:hi] holds a verb the test typed, or a variable holding one,
        outside nested runs and searches."""
        skip = self._skip(f, lo, hi)
        for rx, text in ((TYPED_VERB, f.raw), (typed, f.body), (self.verb_consts, f.body)):
            if rx is None:
                continue
            for m in rx.finditer(text, lo, hi):
                if not any(a < m.start() < z for a, z in skip):
                    return True
        for c in self.sites[f]:
            if lo <= c.start < hi and any(g in self.rettyped for g in c.cands):
                if not any(a < c.start < z for a, z in skip):
                    return True  # a call that returns a typed command
        # A call the resolver leaves out (`Type::f(…)`, or a method on a
        # call's result, `oh().with(…).args()`) types the verb when a
        # RETTYPED function has its name and its number of arguments.
        b = f.body
        for m in UNRESOLVED.finditer(b, lo, hi):
            if any(a < m.start() < z for a, z in skip):
                continue
            p = m.end() - 1
            n = len(split_top(b[p + 1 : close_of(b, p)]))
            if m.group(1):  # `Type::f(`: every parameter, `self` included
                if any(g.name == m.group(1) and len(g.params) == n for g in self.rettyped):
                    return True
            elif any(g.method and g.name == m.group(2) and len(g.params - {"self"}) == n for g in self.rettyped):
                return True
        return False

    def _typed(self, f: Fn) -> re.Pattern | None:
        """A pattern of f's variables that hold an argv with a typed verb."""
        if f not in self._typed_memo:
            b = f.body
            stmts = [st for st in self.stmts[f] if not re.match(r"\s*(?:move\s*)?\|", b[st[2] : st[3]])]
            self._typed_memo[f] = self._spread(b, stmts, set(), lambda lo, hi, pat: self._typed_at(f, lo, hi, pat))
        return self._typed_memo[f]

    def _returns_typed(self, g: Fn, s: set[Fn]) -> bool:
        """RETTYPED: g runs nothing, and its tail or a `return` holds a typed
        verb, a variable holding one, or a call of a function in s."""
        if g in self.exec:
            return False  # what a run returns is printed text
        self.rettyped = s
        self._typed_memo.clear()
        typed = self._typed(g)
        return any(self._typed_at(g, a, z, typed) for a, z in self._tails(g.body))

    def _retype(self, f: Fn, sink, typed, typing: set[Fn]) -> bool:
        """The sink runs a command whose verb the test typed: in its span,
        in a variable its span names, in the closure it calls, or in the
        function it calls (TYPING)."""
        lo, hi, _, cands, clo = sink
        if self._typed_at(f, lo, hi, typed):
            return True
        if any(g in typing for g in cands):
            return True
        if clo and any(self._retype(f, s, typed, typing) for s in self.sinks[f] if clo[0] <= s[0] < clo[1]):
            return True
        return False

    def _types_param(self, g: Fn, typing: set[Fn]) -> bool:
        """TYPING: g runs, with a verb it typed, a command that holds one of
        its parameters."""
        if not g.params or g not in self.exec:
            return False
        if g not in self._own_memo:
            self._own_memo[g] = self._spread(g.body, self.stmts[g], g.params, lambda lo, hi, _: False)
        own = self._own_memo[g]
        typed = self._typed(g)
        for s in self.sinks[g]:
            lo, hi, recv, _, _ = s
            if (own.search(g.body, lo, hi) or (recv and own.fullmatch(recv))) and self._retype(g, s, typed, typing):
                return True
        return False

    def _flows(self, f: Fn) -> bool:
        pat, typed = self._taint(f, self.source), self._typed(f)
        for s in self.sinks[f]:
            lo, hi, recv, _, _ = s
            if not (self._holds(f, pat, lo, hi, self.source) or (recv and pat and pat.fullmatch(recv))):
                continue
            if self._retype(f, s, typed, self.typing):
                continue  # a retyped command, whatever printed values it carries
            return True
        return False

    # The advisory check's test signal.
    @staticmethod
    def _messages(b: str) -> list[tuple[int, int]]:
        """The spans of b's message arguments: `assert!`'s after its first,
        `assert_eq!`'s after its second, every argument of `panic!` or
        `expect`."""
        out = []
        for m in MESSAGE_CALL.finditer(b):
            p = m.end() - 1
            q = close_of(b, p)
            cuts, d = [p], 0
            for k in range(p + 1, q):
                if b[k] in "([{":
                    d += 1
                elif b[k] in ")]}":
                    d -= 1
                elif b[k] == "," and d == 0:
                    cuts.append(k)
            skip = NOT_MESSAGE.get(m.group(1) or "", 0)
            if len(cuts) > skip:
                out.append((cuts[skip], q))
        return out

    def _pins(self, f: Fn) -> bool:
        """A literal of f, or a constant it names, holds a printed command
        (PINNED), outside a message, a negated `contains` and a program
        path."""
        if f not in self._pins_memo:
            b = f.body
            at = [a for a, z in self._literals(b) if PINNED.search(f.raw[a + 1 : z])]
            if self.pinned:
                at += [m.start() for m in self.pinned.finditer(b)]
            msgs = self._messages(b)
            self._pins_memo[f] = any(
                not any(lo < a < hi for lo, hi in msgs)
                and not NEGATED.search(b, max(0, a - 160), a)
                and not PROGRAM.search(b, max(0, a - 80), a)
                for a in at
            )
        return self._pins_memo[f]

    def pins(self, fs: list[Fn]) -> bool:
        """One of fs, or a test-crate function they reach through calls,
        pins a printed command."""
        seen, todo = set(fs), list(fs)
        while todo:
            f = todo.pop()
            if self._pins(f):
                return True
            for c in self.sites[f]:
                for g in c.cands:
                    if g not in seen:
                        seen.add(g)
                        todo.append(g)
        return False

    def via(self, f: Fn) -> list[Fn]:
        """The FLOW functions f reaches through calls that surely run."""
        seen, todo = {f}, [f]
        while todo:
            for c in self.sites[todo.pop()]:
                if self._all(c, self.runs):
                    for g in c.cands:
                        if g not in seen:
                            seen.add(g)
                            todo.append(g)
        return sorted((g for g in seen if g in self.flow), key=lambda g: (g.path.name, g.line))


REEXPORT = re.compile(r"\bpub\s*(?:\([^)]*\)\s*)?use\s+(?:crate\s*::\s*)?(\w+)")


def test_crates(root: Path) -> Crate:
    fns: list[Fn] = []
    consts: set[str] = set()
    ticked: set[str] = set()
    verbs: set[str] = set()
    pinned: set[str] = set()
    reexports: dict[str, set[str]] = {}
    for p in sorted(root.glob("crates/*/tests/**/*.rs")):
        src = p.read_text(encoding="utf-8")
        fns += rust_fns(src, p)
        m = mask(src)
        consts |= set(CONST.findall(m))
        ticked |= {n for n, t in CONST_TEXT.findall(src) if t.count("`") >= 2}
        verbs |= {n for n, t in CONST_TEXT.findall(src) if t in VERBS}
        pinned |= {n for n, t in CONST_TEXT.findall(src) if PINNED.search(t)}
        mod = p.parent.name if p.name == "mod.rs" else p.stem
        reexports.setdefault(mod, set()).update(REEXPORT.findall(m))
    # A module a file imports brings the modules it re-exports (`pub use`).
    for f in fns:
        todo = list(f.imports)
        while todo:
            for r in reexports.get(todo.pop(), ()):
                if r not in f.imports:
                    f.imports.add(r)
                    todo.append(r)
    return Crate(fns, consts, ticked, verbs, pinned)


class VerbsError(Exception):
    """`VERBS` differs from mr's verbs."""


def check_verbs(root: Path) -> None:
    """Raise VerbsError when lib.rs's `enum Command` names other verbs."""
    p = root / MAIN_RS
    if not p.exists():
        return
    m = mask(p.read_text(encoding="utf-8"))
    at = re.search(r"\benum\s+Command\s*\{", m)
    if not at:
        raise VerbsError(f"{p}: no `enum Command`")
    j = at.end() - 1
    body = m[j : close_of(m, j) + 1]
    verbs, d = [], 0
    for k, ch in enumerate(body):
        if ch in "([{":
            d += 1
        elif ch in ")]}":
            d -= 1
        elif d == 1 and ch.isupper() and not (body[k - 1].isalnum() or body[k - 1] == "_"):
            name = re.match(r"[A-Z]\w*", body[k:]).group(0)
            verbs.append(re.sub(r"(?<!^)([A-Z])", r"-\1", name).lower())
    if sorted(verbs) != sorted(VERBS):
        raise VerbsError(f"{p}: mr's verbs are {verbs}; VERBS in this script is {VERBS}")


# ---------------------------------------------------------------- check


@dataclass
class Result:
    rows: list[Row] = field(default_factory=list)
    # (row, cause) for every miss.
    misses: list[tuple[Row, str]] = field(default_factory=list)
    # Rows that cannot be judged.
    unparsed: list[Unparsed] = field(default_factory=list)
    # Rows the advisory check flags that the rows list does not hold.
    unlisted: list[Row] = field(default_factory=list)
    # Every row the advisory check flags.
    flagged: list[Row] = field(default_factory=list)
    # Rows-list (Test cell, class) entries that no live row holds.
    stale_rows: list[tuple[str, str]] = field(default_factory=list)
    # Live rows listed "not printed".
    not_printed: int = 0


def check(trace: str, root: Path, listed: dict[str, str] | None = None) -> Result:
    """Judge the tests of the printed-command rows of `trace`: the rows
    `listed` (the rows list) holds as "printed"; with no list, the rows the
    advisory check flags (the seed rule)."""
    crate = test_crates(root)
    tests: dict[str, list[Fn]] = {}
    for f in crate.fns:
        if f.test:
            tests.setdefault(f.name, []).append(f)
    rows, bad, unlisted, flagged, cells, not_printed = trace_rows(
        trace, lambda names: crate.pins([f for n in names for f in tests.get(n, [])]), listed
    )
    res = Result(rows=rows, unparsed=bad, unlisted=unlisted, flagged=flagged, not_printed=not_printed)
    if listed is not None:
        res.stale_rows = sorted((t, k) for t, k in listed.items() if t not in cells)
    for r in rows:
        r.missing = [n for n in r.names if n not in tests]
        found = [f for n in r.names for f in tests.get(n, [])]
        for f in found:
            if f in crate.runs:
                r.runs = True
                r.via += [f"{g.path.name}:{g.line} {g.name}" for g in crate.via(f)]
        for n in r.missing:
            res.misses.append((r, NOT_FOUND + n))
        if found and not r.runs:
            res.misses.append((r, PIN))
    return res


class AllowlistError(Exception):
    """An allowlist or rows-list line that is not a JSON pair of strings, or
    a rows list that is missing or lists a Test cell twice or in no class."""


def json_pairs(path: Path, what: str) -> list[tuple[int, str, str]]:
    """The (line number, first, second) JSON string pairs of `path`."""
    out = []
    for n, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        try:
            pair = json.loads(line)
        except json.JSONDecodeError as e:
            raise AllowlistError(f"{path}:{n}: not a JSON {what} pair: {e}") from e
        if not (isinstance(pair, list) and len(pair) == 2 and all(isinstance(x, str) for x in pair)):
            raise AllowlistError(f"{path}:{n}: not a JSON {what} pair")
        out.append((n, pair[0], pair[1]))
    return out


def read_allowlist(path: Path) -> list[tuple[str, str]]:
    """The allowlisted (test, cause) pairs, in file order (none if no file)."""
    if not path.exists():
        return []
    return [(t, c) for _, t, c in json_pairs(path, "[test, cause]")]


def read_rows(path: Path) -> dict[str, str]:
    """The rows list: Test cell -> "printed" or "not printed" (definition 1).
    A missing file, a bad line, a third class or a Test cell listed twice
    raises AllowlistError."""
    if not path.exists():
        raise AllowlistError(f"{path}: no such file: it lists the printed-command rows (definition 1)")
    out: dict[str, str] = {}
    for n, test, kind in json_pairs(path, '[Test cell, "printed" or "not printed"]'):
        if kind not in (PRINTED, NOT_PRINTED):
            raise AllowlistError(f'{path}:{n}: the class is "printed" or "not printed", not {json.dumps(kind)}')
        if test in out:
            raise AllowlistError(f"{path}:{n}: {json.dumps(test)} is listed twice")
        out[test] = kind
    return out


def write_allowlist(path: Path, pairs: list[tuple[str, str]]) -> None:
    """Rewrite the allowlist with these (test, cause) pairs, sorted and unique."""
    head = (
        "# Known misses of scripts/trace-runs-check.py: each line is [a\n"
        "# printed-command TRACE row's Test cell, the cause] (JSON): its test\n"
        "# runs nothing printed, or a test it names is not found. The rows\n"
        "# owed a run of what they print, written from master when the check\n"
        "# was added; the list only shrinks. A PR that writes or changes such\n"
        "# a row, or its test, makes the test run it and drops the line.\n"
    )
    body = "".join(json.dumps(list(p), ensure_ascii=False) + "\n" for p in sorted(set(pairs)))
    path.write_text(head + body, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--trace", type=Path, default=TRACE)
    ap.add_argument(
        "--tests-root", type=Path, default=ROOT, help="the folder holding crates/*/tests"
    )
    ap.add_argument("--allowlist", type=Path, default=ALLOWLIST)
    ap.add_argument("--rows", type=Path, default=ROWS, help="the rows list (definition 1)")
    ap.add_argument("--report-only", action="store_true", help="always exit 0 (report only)")
    ap.add_argument(
        "--write-allowlist", action="store_true", help="rewrite the allowlist with the current misses"
    )
    ap.add_argument("--list-known", action="store_true", help="list the allowlisted misses too")
    ap.add_argument(
        "--list", action="store_true", help="list every printed-command row and its verdict"
    )
    a = ap.parse_args(argv)

    try:
        trace = a.trace.read_text(encoding="utf-8")
        check_verbs(a.tests_root)
        listed = read_rows(a.rows)
        res = check(trace, a.tests_root, listed)
    except (OSError, UnicodeDecodeError, VerbsError, AllowlistError) as e:
        print(f"trace-runs-check: {e}", file=sys.stderr)
        return 2

    if a.write_allowlist:
        pairs = [(r.test, why) for r, why in res.misses]
        write_allowlist(a.allowlist, pairs)
        print(f"wrote {a.allowlist} ({len(set(pairs))} entries)")
        for u in res.unparsed:
            print(f"UNPARSED (not listable; fix the row): TRACE L{u.line}: {u.what}")
        return 0

    try:
        known = set(read_allowlist(a.allowlist))
    except (OSError, UnicodeDecodeError, AllowlistError) as e:
        print(f"trace-runs-check: {e}", file=sys.stderr)
        return 2
    new = [(r, w) for r, w in res.misses if (r.test, w) not in known]
    old = [(r, w) for r, w in res.misses if (r.test, w) in known]
    stale = sorted(known - {(r.test, w) for r, w in res.misses})

    for r, w in new:
        print(f"NEW: TRACE L{r.line} {r.test}: {w}")
    if a.list_known:
        for r, w in old:
            print(f"known: TRACE L{r.line} {r.test}: {w}")
    for p in stale:
        print(
            "stale allowlist entry (the test now runs a printed command, or the "
            f'row is gone or not listed "printed"): {json.dumps(list(p), ensure_ascii=False)}'
        )
    for u in res.unparsed:
        print(f"UNPARSED: TRACE L{u.line} {u.test or '(no test)'}: {u.what}")
    rows_path = a.rows.resolve()
    rows_path = rows_path.relative_to(ROOT) if rows_path.is_relative_to(ROOT) else a.rows
    for r in res.unlisted:
        k = json.dumps(r.test, ensure_ascii=False)
        print(
            f"UNLISTED: TRACE L{r.line} {r.test} [{', '.join(r.why)}]: looks printed and the rows list does not "
            f'hold it: add [{k}, "printed"] to {rows_path} (then its test must run the printed command), '
            f'or [{k}, "not printed"] if the row is about no command mr prints'
        )
    for p in res.stale_rows:
        print(
            "stale rows entry (no live TRACE row has this Test cell: if the row's Test cell changed, re-key "
            "the line to the new cell; if the row is gone or retired, drop the line): "
            f"{json.dumps(list(p), ensure_ascii=False)}"
        )
    if a.list:
        for r in res.rows:
            verdict = "runs" if r.runs else ("NOT FOUND" if not r.names or len(r.missing) == len(r.names) else "PIN")
            print(f"L{r.line} {verdict} {r.test} [{', '.join(r.why)}]" + (f" via {r.via[0]}" if r.via else ""))

    by = {k: sum(k in r.why for r in res.flagged) for k in ("quote", "run note", "hint", "test")}
    pins = sum(1 for _, w in res.misses if w == PIN)
    lost = len({r.line for r, w in res.misses if w != PIN})
    print(
        f'{len(res.rows)} printed-command rows (listed "printed"): '
        f"{sum(r.runs for r in res.rows)} run a printed command, {pins} run nothing "
        f"printed, {lost} name a test not found; {len(res.misses)} misses: {len(new)} "
        f"new, {len(old)} allowlisted; {len(stale)} stale allowlist entries; "
        f'{res.not_printed} rows listed "not printed"; {len(res.stale_rows)} stale rows entries; '
        f"advisory check: {len(res.flagged)} rows flagged ({by['quote']} by their quote, "
        f"{by['run note']} by a run note, {by['hint']} by a hint, {by['test']} by their test), "
        f"{len(res.unlisted)} not listed; {len(res.unparsed)} unparsed"
    )
    if (new or stale or res.unparsed or res.unlisted or res.stale_rows) and not a.report_only:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
