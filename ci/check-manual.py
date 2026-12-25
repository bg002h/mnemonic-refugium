"""Compare the two pinned manual chapters with the binaries built here."""
from pathlib import Path
import re
import subprocess
import sys


def help_text(binary, *args):
    return subprocess.check_output([str(binary), *args, "--help"], text=True)


def check(binary, chapter):
    name = binary.name
    text = chapter.read_text()
    commands = help_text(binary).split("Commands:\n", 1)[1].split("\n\n", 1)[0]
    verbs = set(re.findall(r"^  ([a-z][a-z0-9-]*)\s", commands, re.M)) - {"help"}
    headings = dict(re.findall(r"^## [`]" + re.escape(name) +
                               r" ([a-z][a-z0-9-]*)[`]\s*\n(.*?)(?=^## |\Z)", text, re.M | re.S))
    if not verbs or not headings:
        raise ValueError(f"{name}: no commands or manual headings")
    errors = [f"{name}: command differs: {v}" for v in sorted(verbs ^ headings.keys())]
    for verb in sorted(verbs & headings.keys()):
        usage = help_text(binary, verb)
        flags = set(re.findall(r"^ +(?:-., )?(--[a-z][a-z0-9-]*)\b", usage, re.M))
        if "--help" not in flags:
            raise ValueError(f"{name} {verb}: unrecognized help layout")
        documented = set(re.findall(r"--[a-z][a-z0-9-]*", headings[verb]))
        for flag in sorted(flags - documented - {"--help", "--version"}):
            errors.append(f"{name} {verb}: missing {flag}")
    return errors


if __name__ == "__main__":
    root, chapters = map(Path, sys.argv[1:])
    problems = []
    for tool, number in [("mr", 45), ("mr-sitting", 46)]:
        problems.extend(check(root / tool, chapters / f"{number}-{tool}.md"))
    if problems:
        sys.exit("\n".join(problems))
