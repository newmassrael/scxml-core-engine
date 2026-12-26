#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The rule set generated C++ and the headers it includes hold (docs/adr/0236).

    cpp_rule_set.py cases [--clang-query PROGRAM] [--parse-flag FLAG ...]

`cases` holds each construct query of `queries/` to its cases. A query is a
directory named by its finding class, and holds two files:

* `query`, a line for each matcher as clang-query reads it, which binds what it
  finds to "finding". A line that starts with `#` says what the query holds. A
  line `unless-text REGEX` leaves out a finding whose declaration, from its line
  to the first `{` or `;` with the comments taken away, REGEX is found in: it
  stands where no matcher reads what the rule asks for.
* `cases.cpp`, whose lines that end in `// finds` are the ones the query finds
  something on.

The findings are held to the marks line by line, both ways, and every matcher to
finding something, so a matcher that never matches cannot end in a quiet green,
and neither can one that matches too much. clang-query goes on after a file it
could not parse and answers of what it did, so an error it prints fails the case.

The queries were written with clang-query 19.1.7 and libstdc++. What judges them
is the clang-query of the gate's image (tools/ci-images/cpp-rule-set), 19.1.1,
which parses with libc++ as the corpus is compiled there.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Dict, List, Sequence, Set, Tuple

QUERIES = Path(__file__).resolve().parent / "queries"
CLANG_QUERY = "clang-query-19"
PARSE_FLAGS = ("-std=c++17", "-stdlib=libc++")
QUERY_TIMEOUT_S = 60

# What each query is asked under: the findings by the name they are bound to
# alone, each printed with the file and the line it is on.
SETTINGS = ("set bind-root false", "set output diag")

MARK = re.compile(r"//\s*finds\s*$")
UNLESS_TEXT = "unless-text "
_FINDING = re.compile(r'^(?P<file>.+):(?P<line>\d+):\d+: note: "finding" binds here$', re.M)
_SUMMARY = re.compile(r"^(\d+) match(?:es)?\.$", re.M)
_ERROR = re.compile(r"(?:^|\s)(?:fatal )?error: |^\d+:\d+: ", re.M)
_LINE_COMMENT = re.compile(r"//.*$")

# Runs a command and answers its exit code and what it printed.
Runner = Callable[[Sequence[str]], Tuple[int, str]]


@dataclass(frozen=True)
class Query:
    """One class's query: its matchers in order, and the texts that leave a
    finding out."""

    name: str
    matchers: Tuple[str, ...]
    unless_text: Tuple["re.Pattern[str]", ...]


def read_query(name: str, text: str) -> Query:
    """The query `name` written as `text`. `ValueError` where it asks nothing,
    or holds a line that is none of the three it may."""
    matchers: List[str] = []
    unless: List["re.Pattern[str]"] = []
    for number, line in enumerate(text.splitlines(), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith(UNLESS_TEXT):
            unless.append(re.compile(line[len(UNLESS_TEXT):], re.M))
        elif line.startswith("match ") and '.bind("finding")' in line:
            matchers.append(line)
        else:
            raise ValueError(f"{name}: line {number} of its query is no matcher that binds "
                             f'"finding": {line}')
    if not matchers:
        raise ValueError(f"{name}: its query holds no matcher")
    return Query(name, tuple(matchers), tuple(unless))


def declaration_at(lines: Sequence[str], line: int) -> str:
    """The text from `line` (from 1) to the first `{` or `;`, that line whole,
    without its line comments."""
    taken: List[str] = []
    for text in lines[line - 1:]:
        text = _LINE_COMMENT.sub("", text)
        taken.append(text)
        if "{" in text or ";" in text:
            break
    return "\n".join(taken)


def command(query: Query, program: str, source: Path, flags: Sequence[str]) -> List[str]:
    """The clang-query run that asks `query` of `source`: each command by a
    `-c` of its own, since a file of them (`-f`) admits none beside it."""
    argv = [program]
    for line in (*SETTINGS, *query.matchers):
        argv += ["-c", line]
    return [*argv, str(source), "--", *flags]


def run_command(argv: Sequence[str]) -> Tuple[int, str]:
    """Run `argv` and answer its exit code and its output, both streams."""
    done = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          errors="replace", timeout=QUERY_TIMEOUT_S, check=False)
    return done.returncode, done.stdout


def ask(query: Query, program: str, source: Path, flags: Sequence[str],
        run: Runner = run_command) -> Tuple[Set[int], List[str]]:
    """The lines of `source` that `query` finds something on, and what keeps the
    answer from being read: a run that failed, a file that did not parse, a
    matcher that gave no count."""
    try:
        code, output = run(command(query, program, source, flags))
    except subprocess.TimeoutExpired:
        return set(), [f"clang-query took more than {QUERY_TIMEOUT_S} s"]
    problems: List[str] = []
    if code != 0:
        problems.append(f"clang-query ended {code}: {output.strip()[:600]}")
    elif _ERROR.search(output):
        problems.append(f"clang-query did not read the file whole: {output.strip()[:600]}")
    counts = [int(count) for count in _SUMMARY.findall(output)]
    if not problems and len(counts) != len(query.matchers):
        problems.append(f"clang-query answered {len(counts)} of {len(query.matchers)} matcher(s)")
    if not problems:
        problems += [f"it finds nothing with: {matcher}"
                     for matcher, count in zip(query.matchers, counts) if count == 0]
    lines = source.read_text(encoding="utf-8").splitlines()
    found = {int(match["line"]) for match in _FINDING.finditer(output)
             if Path(match["file"]).name == source.name}
    return {line for line in found
            if not any(text.search(declaration_at(lines, line)) for text in query.unless_text)
            }, problems


def judge(query: Query, program: str, source: Path, flags: Sequence[str],
          run: Runner = run_command) -> List[str]:
    """What is wrong with `query` as its cases in `source` read it, a line each;
    nothing where it finds the marked lines and no other."""
    lines = source.read_text(encoding="utf-8").splitlines()
    marked = {number for number, line in enumerate(lines, start=1) if MARK.search(line)}
    if not marked:
        return ["no line of its cases is marked `// finds`"]
    if len(marked) == len([line for line in lines if line.strip()]):
        return ["every line of its cases is marked, so none shows what the query leaves alone"]
    found, problems = ask(query, program, source, flags, run)
    if problems:
        return problems
    return ([f"line {line} is marked and not found: {lines[line - 1].strip()}"
             for line in sorted(marked - found)]
            + [f"line {line} is found and not marked: {lines[line - 1].strip()}"
               for line in sorted(found - marked)])


def judge_all(queries: Path, program: str, flags: Sequence[str],
              run: Runner = run_command) -> Tuple[int, Dict[str, List[str]]]:
    """How many queries `queries` holds, and what is wrong with each that is."""
    wrong: Dict[str, List[str]] = {}
    names = sorted(path.name for path in queries.iterdir() if path.is_dir())
    for name in names:
        try:
            query = read_query(name, (queries / name / "query").read_text(encoding="utf-8"))
            problems = judge(query, program, queries / name / "cases.cpp", flags, run)
        except (OSError, ValueError, re.error) as error:
            problems = [str(error)]
        if problems:
            wrong[name] = problems
    return len(names), wrong


def cmd_cases(args: argparse.Namespace) -> int:
    count, wrong = judge_all(args.queries, args.clang_query, args.parse_flag or PARSE_FLAGS)
    for name, problems in wrong.items():
        for problem in problems:
            print(f"cpp-rule-set: {name}: {problem}", file=sys.stderr)
    if count == 0:
        print(f"cpp-rule-set: {args.queries} holds no query", file=sys.stderr)
        return 1
    print(f"cpp-rule-set: {count - len(wrong)} of {count} queries find what their cases mark "
          f"and nothing else")
    return 1 if wrong else 0


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    cases = commands.add_parser("cases", help="hold each query to its cases")
    cases.add_argument("--queries", type=Path, default=QUERIES)
    cases.add_argument("--clang-query", default=CLANG_QUERY)
    cases.add_argument("--parse-flag", action="append",
                       help=f"a flag to parse with, in place of {' '.join(PARSE_FLAGS)}")
    cases.set_defaults(run=cmd_cases)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
