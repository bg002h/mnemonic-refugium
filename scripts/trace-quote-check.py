#!/usr/bin/env python3
"""Check that every TRACE row's spec quote is still in the spec.

Process audit 2026-10-06, Part 2 item B. Reads `design/TRACE_mr_v0_1.md`
and, for every row of a table whose third column is "Quote", checks that
each quoted phrase in that cell occurs in `design/SPEC_refugium_mr1.md`.
Line numbers are ignored: a quote is looked for anywhere in the spec.

Both texts are normalised the same way before the search: Markdown
backslash escapes (`\\|`, `\\<`) read as the character, backticks, `**` and
`*` dropped, curly quotes made straight, a
leading `>` (block quote) dropped from each spec line, and every run of
white space made one space. A quote is the text between "..." (or
“...”) in the cell; `…` (or `...`) inside it marks an elision, and each
piece between elisions is looked for on its own, without the `,.;:`
at its two ends. The spec is searched
twice, as is and with table cell bars read as spaces, so a quote that
runs across two cells of a spec table is found too.

A Quote cell that opens with a quote mark quotes the text up to its last
quote mark, inner quote marks and all (a quote left open runs to the
cell's end; a doubled `""…""` is one quote; see `cell_quotes`). A cell of quote
marks alone, or a row whose cells match the header's count under
neither reading of its bars, is UNPARSED and fails the check. Any other
cell is itself one bare quote (later rows quote that way), unless it is
empty, a dash, or a note in brackets ("(same)", "(E54) spend line", an
errata or plan reference): such a row cites no spec text. It is
counted, and listed with `--list-uncited`, but never fails the check. A
`|` inside a `code span` of a row stays in its cell, as the rows mean it.

A quote is looked for whole first (an ellipsis may be the spec's own
text); only when the whole is not found is it split at its elisions.

A quote piece the spec does not hold is a miss. Misses already known
are listed in the allowlist (`scripts/trace-quote-allowlist.txt`, one
JSON pair per line: the row's test name and the normalised piece; `#`
starts a comment line), so only a NEW miss fails the run, including a
new row that copies a stale quote of an old one. An allowlisted pair
that is no longer a miss (the spec holds it, or that row no longer
quotes it) is STALE and fails too: drop its line. Entries are added only
by a PR that changes spec text a row quotes, for the rows it strands
(the list is then the record of TRACE rows owed an update); a PR that
writes or changes TRACE rows fixes their quotes instead.
`--write-allowlist` rewrites the list with the current misses.

Exit status: 0 when nothing new, stale or unparsed is found (always 0
with `--report-only`), 1 when something is, 2 when a file cannot be read
or an allowlist line is not a JSON pair. Python 3 standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TRACE = ROOT / "design" / "TRACE_mr_v0_1.md"
SPEC = ROOT / "design" / "SPEC_refugium_mr1.md"
ALLOWLIST = ROOT / "scripts" / "trace-quote-allowlist.txt"

# A table cell boundary: a `|` not escaped as `\|`.
CELL_BAR = re.compile(r"(?<!\\)\|")
# A quoted phrase: "..." (with `\"` inside read as a quote mark) or “...”.
QUOTED = re.compile(r'"((?:[^"\\]|\\.)*)"|“([^”]*)”')
ELISION = re.compile(r"…|\.\.\.")
# A Markdown backslash escape (`\|`, `\<`, `\"`): read as the character.
MD_ESCAPE = re.compile(r"\\([\\`*_{}\[\]()#+\-.!|<>\"'])")


def norm(s: str) -> str:
    """The form both texts are compared in (see the module text)."""
    s = MD_ESCAPE.sub(r"\1", s)
    s = s.replace("`", "").replace("*", "")
    s = s.replace("“", '"').replace("”", '"').replace("‘", "'").replace("’", "'")
    return re.sub(r"\s+", " ", s).strip()


def piece(s: str) -> str:
    """A quote piece in normal form, without punctuation at its ends.

    A quote cut mid-sentence often keeps the comma or full stop where it
    was cut; the spec's own punctuation there may since have moved, which
    does not make the quoted words stale.
    """
    return norm(s).strip(" ,.;:")


def spec_texts(spec: str) -> tuple[str, str]:
    """The spec normalised, and the same with table cell bars as spaces."""
    lines = [re.sub(r"^\s*>\s?", "", line) for line in spec.split("\n")]
    plain = "\n".join(lines)
    unbarred = CELL_BAR.sub(" ", plain)
    return norm(plain), norm(unbarred)


@dataclass
class Row:
    """One TRACE row of a table with a Quote column."""

    line: int
    test: str
    quotes: list[str]
    # The Quote cell opens with a quote mark: it means to quote spec text.
    # `quotes` holds that one quote, or nothing (see `cell_quotes`).
    opens_quote: bool = False


def split_cells(text: str) -> list[str]:
    """A table line's cells, a `|` inside a `code span` kept in its cell.

    Rows write `<template|mr1>` inside backticks without escaping the bar.
    """
    cells, cur, code = [], [], False
    i = 0
    while i < len(text):
        ch = text[i]
        if ch == "\\" and i + 1 < len(text):
            cur.append(text[i : i + 2])
            i += 2
            continue
        if ch == "`":
            code = not code
        if ch == "|" and not code:
            cells.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
        i += 1
    cells.append("".join(cur))
    return [c.strip() for c in cells[1:-1]]


def cell_quotes(cell: str) -> list[str]:
    """A Quote cell's one quote, as a list (empty when it cites none).

    A cell that is empty, a dash, or a note in brackets ("(same)", "(E54)
    spend line", "(build reading, E57 "Nits")") cites no spec text. A cell
    that opens with a quote mark quotes the text from it to the cell's last
    unescaped quote mark, inner quote marks and all (spec text quotes
    texts); a quote left open runs to the cell's end, and a doubled `""…""`
    is read as one. Any other cell is one bare quote, quote marks and all
    (later rows quote that way).
    """
    if cell in ("", "—", "–", "-") or cell.startswith("("):
        return []
    if not cell.startswith(('"', "“")):
        return [cell]
    # The last quote mark not escaped as `\"`.
    last = max(
        (k for k, ch in enumerate(cell) if ch in '"”' and (k == 0 or cell[k - 1] != "\\")),
        default=0,
    )
    span = cell[1:last] if last > 0 else cell[1:]
    if span.startswith(('"', "“")):  # a doubled `""…""`
        span = span[1:]
        if span.endswith(('"', "”")) and not span.endswith('\\"'):
            span = span[:-1]
    if not span.strip():
        return []  # quote marks alone: `check` reports the row unparsed
    return [span]


def trace_rows(trace: str) -> list[Row]:
    """Every data row of every TRACE table whose third column is "Quote"."""
    rows: list[Row] = []
    header: list[str] | None = None
    for n, text in enumerate(trace.split("\n"), 1):
        if not text.startswith("|"):
            header = None
            continue
        cells = [c.strip() for c in CELL_BAR.split(text)[1:-1]]
        if header is None:
            header = cells
            continue
        # Bars in code spans stay in their cell, unless that breaks the
        # column count (an unbalanced backtick): then every bar splits.
        coded = split_cells(text)
        if len(coded) == len(header):
            cells = coded
        if set(text.replace("|", "").strip()) <= set("-: "):
            continue  # the |---| line under the header
        if len(header) >= 3 and header[2] == "Quote" and len(cells) != len(header):
            # Neither reading of the bars gives the header's columns: which
            # cell is the quote cannot be known.
            rows.append(Row(n, "", [], True))
            continue
        if len(header) < 3 or header[2] != "Quote":
            continue
        quote = cells[2] if len(cells) > 2 else ""
        test = ""
        for name, cell in zip(header, cells):
            if name.startswith("Test"):
                test = cell.replace("`", "").strip()
                break
        rows.append(Row(n, test, cell_quotes(quote), quote.startswith(('"', "“"))))
    return rows


@dataclass
class Result:
    """What one check found."""

    rows: int = 0
    quoted: int = 0
    uncited: list[Row] = field(default_factory=list)
    # (row, missing piece) for every piece the spec does not hold.
    misses: list[tuple[Row, str]] = field(default_factory=list)
    # Rows whose Quote cell opens a quote the checker cannot read.
    unparsed: list[Row] = field(default_factory=list)


def _found(quote: str, texts: tuple[str, str]) -> bool:
    """The quote is in the spec: whole (an ellipsis may be the spec's own
    text), or else each piece between its elisions."""
    whole = piece(quote)
    if any(whole in t for t in texts):
        return True
    pieces = [piece(x) for x in ELISION.split(quote)]
    return all(any(p in t for t in texts) for p in pieces if p)


def check(trace: str, spec: str) -> Result:
    """Look for every quote piece of every row in the spec."""
    texts = spec_texts(spec)
    res = Result()
    for row in trace_rows(trace):
        res.rows += 1
        if not any(piece(q) for q in row.quotes):
            (res.unparsed if row.opens_quote else res.uncited).append(row)
            continue
        res.quoted += 1
        quote = row.quotes[0]
        if _found(quote, texts):
            continue
        for p in (piece(x) for x in ELISION.split(quote)):
            if p and not any(p in t for t in texts):
                res.misses.append((row, p))
    return res


class AllowlistError(Exception):
    """An allowlist line that is not a JSON [test, piece] pair."""


def read_allowlist(path: Path) -> list[tuple[str, str]]:
    """The allowlisted (test, piece) pairs, in file order (none if no file)."""
    if not path.exists():
        return []
    out = []
    for n, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        try:
            pair = json.loads(line)
        except json.JSONDecodeError as e:
            raise AllowlistError(f"{path}:{n}: not a JSON [test, piece] pair: {e}") from e
        if not (
            isinstance(pair, list) and len(pair) == 2 and all(isinstance(x, str) for x in pair)
        ):
            raise AllowlistError(f"{path}:{n}: not a JSON [test, piece] pair")
        out.append((pair[0], pair[1]))
    return out


def write_allowlist(path: Path, pairs: list[tuple[str, str]]) -> None:
    """Rewrite the allowlist with these (test, piece) pairs, sorted and unique."""
    head = (
        "# Known TRACE quote misses for scripts/trace-quote-check.py: each line\n"
        "# is [the row's test name, a normalised quote piece] (JSON) that\n"
        "# design/SPEC_refugium_mr1.md does not hold. Only a PR that changes\n"
        "# quoted spec text adds lines, for the rows it strands; a PR that\n"
        "# writes or changes TRACE rows fixes their quotes and drops lines.\n"
    )
    body = "".join(
        json.dumps(list(p), ensure_ascii=False) + "\n" for p in sorted(set(pairs))
    )
    path.write_text(head + body, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--trace", type=Path, default=TRACE)
    ap.add_argument("--spec", type=Path, default=SPEC)
    ap.add_argument("--allowlist", type=Path, default=ALLOWLIST)
    ap.add_argument(
        "--report-only", action="store_true", help="always exit 0 (report only)"
    )
    ap.add_argument(
        "--write-allowlist",
        action="store_true",
        help="rewrite the allowlist with the current misses",
    )
    ap.add_argument(
        "--list-uncited", action="store_true", help="list the rows that cite no spec text"
    )
    ap.add_argument(
        "--list-known", action="store_true", help="list the allowlisted misses too"
    )
    a = ap.parse_args(argv)

    try:
        trace = a.trace.read_text(encoding="utf-8")
        spec = a.spec.read_text(encoding="utf-8")
    except OSError as e:
        print(f"trace-quote-check: {e}", file=sys.stderr)
        return 2

    res = check(trace, spec)
    if a.write_allowlist:
        pairs = [(r.test, p) for r, p in res.misses]
        write_allowlist(a.allowlist, pairs)
        print(f"wrote {a.allowlist} ({len(set(pairs))} entries)")
        for r in res.unparsed:
            print(f"UNPARSED (not listable; fix the row): TRACE L{r.line}")
        return 0

    try:
        known = set(read_allowlist(a.allowlist))
    except AllowlistError as e:
        print(f"trace-quote-check: {e}", file=sys.stderr)
        return 2
    new = [(r, p) for r, p in res.misses if (r.test, p) not in known]
    old = [(r, p) for r, p in res.misses if (r.test, p) in known]
    stale = sorted(known - {(r.test, p) for r, p in res.misses})

    def show(r: Row, p: str, tag: str) -> None:
        print(f"{tag}: TRACE L{r.line} {r.test or '(no test)'}: not in the spec: {json.dumps(p, ensure_ascii=False)}")

    for r, p in new:
        show(r, p, "NEW")
    if a.list_known:
        for r, p in old:
            show(r, p, "known")
    for p in stale:
        print(
            "stale allowlist entry (the spec holds it, or that row no longer "
            f"quotes it): {json.dumps(list(p), ensure_ascii=False)}"
        )
    for r in res.unparsed:
        print(f"UNPARSED: TRACE L{r.line} {r.test or '(no test)'}: its Quote cell opens a quote that cannot be read")
    if a.list_uncited:
        for r in res.uncited:
            print(f"uncited: TRACE L{r.line} {r.test or '(no test)'}")

    missed_rows = len({r.line for r, _ in res.misses})
    print(
        f"{res.rows} rows with a Quote column: {res.quoted} quote spec text, "
        f"{len(res.uncited)} cite none; {missed_rows} rows with a quote the spec "
        f"does not hold ({len(res.misses)} pieces: {len(new)} new, {len(old)} "
        f"allowlisted); {len(stale)} stale allowlist entries; "
        f"{len(res.unparsed)} unparsed"
    )
    if (new or stale or res.unparsed) and not a.report_only:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
