#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The rule set generated C++ and the headers it includes hold (docs/adr/0236).

    cpp_rule_set.py cases [--clang-query PROGRAM] [--clang-tidy PROGRAM]
                          [--parse-flag FLAG ...]

`cases` holds each reader of a syntax tree to its cases: a file whose lines that
end in `// finds` are the ones it finds something on. The findings are held to
the marks line by line, both ways, so a reader that never finds cannot end in a
quiet green, and neither can one that finds too much. clang-query and clang-tidy
go on after a file they could not parse and answer of what they did, so an error
either prints fails the case.

A construct query is a directory of `queries/` named by its finding class, with
its `cases.cpp` and the file `query`. A line of `query` is one of

* `# TEXT`, which says what the query holds;
* `match MATCHER`, a matcher as clang-query reads it, which binds what it finds
  to "finding" and asks of the file alone (`isExpansionInMainFile()`);
* `named-as MATCHER`, which binds "named" and "outer". Of the findings, those
  stay whose "outer" is one of its own and whose name is what it names there:
  no matcher compares the names of two declarations;
* `unless-text REGEX`, which leaves out a finding whose text, from its first
  character to the first `{` or `;` with the comments taken away, REGEX is found
  in. It stands where no matcher reads what the rule asks for.

A clang-tidy check of the class table (`rule_set_classes.py`) has its
`cases.cpp` in `checks/<check>/`, and is asked with the table's options.

The queries were written with clang-query 19.1.7 and the cases of the checks
with clang-tidy 22.1.8, both with libstdc++. What judges them is the clang of the
gate's image (tools/ci-images/cpp-rule-set), 19.1.1 with libc++, as the corpus is
compiled there. The release notes between the two name four changes in what a
check of the table finds. readability-math-missing-parentheses does not see an
expression that is assigned or compared before 21, nor one inside parentheses
before 22; bugprone-branch-clone does not see an `if` that repeats the one it
stands in before 20; and bugprone-use-after-move finds the `reset()` of an
optional that was moved from before 20. No case rests on any of the four.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Dict, Iterable, List, Sequence, Set, Tuple

import rule_set_classes as classes

QUERIES = Path(__file__).resolve().parent / "queries"
CHECKS = Path(__file__).resolve().parent / "checks"
CLANG_QUERY = "clang-query-19"
CLANG_TIDY = "clang-tidy-19"
PARSE_FLAGS = ("-std=c++17", "-stdlib=libc++")
READER_TIMEOUT_S = 60

# What each query is asked under: the findings by the names they are bound to
# alone, each printed with the file and the line it is on.
SETTINGS = ("set bind-root false", "set output diag")
# Where a matcher asks: the file it is given, which the corpus widens to every
# file the rule set holds.
SCOPE = "isExpansionInMainFile()"

MARK = re.compile(r"//\s*finds\s*$")
MATCH, NAMED_AS, UNLESS_TEXT = "match ", "named-as ", "unless-text "
_MATCH_HEAD = re.compile(r"^Match #\d+:$")
_BOUND = re.compile(r'^(?P<path>.+?):(?P<line>\d+):(?P<column>\d+): note: "(?P<name>\w+)" '
                    r"binds here$")
_SUMMARY = re.compile(r"^\d+ match(?:es)?\.$")
_QUERY_ERROR = re.compile(r"^(?:\S.*?:\d+:\d+: )?(?:fatal )?error: |^\d+:\d+: ", re.M)
# A path ends on its line: clang-tidy counts its warnings on the line above the
# first of them, and a path that ran over it would name no file.
_DIAGNOSTIC = re.compile(r"^(?P<path>[^\s:][^:\n]*):(?P<line>\d+):(?P<column>\d+): "
                         r"(?P<kind>warning|error|fatal error): (?P<text>.*?)"
                         r"(?: \[(?P<name>[^\[\]\n]+)\])?$", re.M)
_LINE_COMMENT = re.compile(r"//.*$")
_ATTRIBUTE = re.compile(r"\[\[.*?\]\]", re.S)
_ARGUMENTS = re.compile(r"<[^<>]*>")
_NAME_ENDS = re.compile(r"[(={\[;]")
_LAST_WORD = re.compile(r"(\w+)\s*$")

# Runs a command within some seconds and answers its exit code and what it
# printed.
Runner = Callable[[Sequence[str], int], Tuple[int, str]]
# The lines of the file of a path.
Lines = Callable[[str], Sequence[str]]


@dataclass(frozen=True, order=True)
class Place:
    """Where a reader found something, lines and columns from 1."""

    path: str
    line: int
    column: int


@dataclass(frozen=True)
class Diagnostic:
    """One warning or error a compiler or clang-tidy printed. `name` is the
    warning's or the check's, empty where it printed none."""

    place: Place
    kind: str
    text: str
    name: str


@dataclass(frozen=True)
class Query:
    """One class's query: the matchers of its findings, those of the names a
    finding must share, and the texts that leave a finding out."""

    name: str
    matchers: Tuple[str, ...]
    named_as: Tuple[str, ...]
    unless_text: Tuple["re.Pattern[str]", ...]


def read_query(name: str, text: str) -> Query:
    """The query `name` written as `text`. `ValueError` where it asks nothing,
    or holds a line that is none of those it may."""
    matchers: List[str] = []
    named_as: List[str] = []
    unless: List["re.Pattern[str]"] = []
    for number, line in enumerate(text.splitlines(), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith(UNLESS_TEXT):
            unless.append(re.compile(line[len(UNLESS_TEXT):], re.M))
        elif line.startswith(MATCH) and '.bind("finding")' in line and SCOPE in line:
            matchers.append(line)
        elif (line.startswith(NAMED_AS) and '.bind("named")' in line and '.bind("outer")' in line
              and SCOPE in line):
            named_as.append(MATCH + line[len(NAMED_AS):])
        else:
            raise ValueError(f"{name}: line {number} of its query is none that a query holds: "
                             f"{line}")
    if not matchers:
        raise ValueError(f"{name}: its query holds no matcher")
    if named_as and not all('.bind("outer")' in matcher for matcher in matchers):
        raise ValueError(f"{name}: its findings bind no \"outer\" to share a name in")
    return Query(name, tuple(matchers), tuple(named_as), tuple(unless))


def read_queries(queries: Path = QUERIES) -> List[Query]:
    """Every query of the directory `queries`, in the order of their names."""
    return [read_query(path.name, (path / "query").read_text(encoding="utf-8"))
            for path in sorted(queries.iterdir()) if path.is_dir()]


def declaration_at(lines: Sequence[str], place: Place) -> str:
    """The text from `place` to the end of the line that holds the first `{` or
    `;` after it, without its line comments."""
    taken: List[str] = []
    for number in range(place.line - 1, len(lines)):
        text = _LINE_COMMENT.sub("", lines[number])
        taken.append(text[place.column - 1:] if number == place.line - 1 else text)
        if "{" in taken[-1] or ";" in taken[-1]:
            break
    return "\n".join(taken)


def name_at(lines: Sequence[str], place: Place) -> str:
    """The name of the variable, the member or the alias declared at `place`,
    and nothing for an operator, whose name is no word."""
    text = _ATTRIBUTE.sub("", declaration_at(lines, place))
    while _ARGUMENTS.search(text):
        text = _ARGUMENTS.sub("", text)
    text = _NAME_ENDS.split(text, maxsplit=1)[0]
    word = _LAST_WORD.search(text)
    return word[1] if word and not re.search(r"\boperator\b", text) else ""


def run_command(argv: Sequence[str], seconds: int = READER_TIMEOUT_S) -> Tuple[int, str]:
    """Run `argv` and answer its exit code and its output, both streams."""
    done = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          errors="replace", timeout=seconds, check=False)
    return done.returncode, done.stdout


def query_command(queries: Iterable[Query], program: str, source: Path, flags: Sequence[str],
                  scope: str = SCOPE) -> List[str]:
    """The clang-query run that asks `queries` of the files of `scope` that
    `source` reaches: each command by a `-c` of its own, since a file of them
    (`-f`) admits none beside it."""
    asked = [matcher.replace(SCOPE, scope) for query in queries
             for matcher in (*query.matchers, *query.named_as)]
    argv = [program]
    for line in (*SETTINGS, *asked):
        argv += ["-c", line]
    return [*argv, str(source), "--", *flags]


def bound_in(output: str) -> List[List[Dict[str, Place]]]:
    """What each matcher of a clang-query run bound, in the order they were
    asked: the places of each match by the names it binds."""
    answered: List[List[Dict[str, Place]]] = []
    matches: List[Dict[str, Place]] = []
    for line in output.splitlines():
        if _MATCH_HEAD.match(line):
            matches.append({})
        elif _SUMMARY.match(line):
            answered.append(matches)
            matches = []
        else:
            bound = _BOUND.match(line)
            if bound and matches:
                matches[-1][bound["name"]] = Place(bound["path"], int(bound["line"]),
                                                   int(bound["column"]))
    return answered


def ask(queries: Sequence[Query], program: str, source: Path, flags: Sequence[str],
        run: Runner = run_command, scope: str = SCOPE, seconds: int = READER_TIMEOUT_S
        ) -> Tuple[List[List[List[Dict[str, Place]]]], List[str]]:
    """What the matchers of each of `queries` bound in `source`, and what keeps
    the answer from being read: a run that failed, a file that did not parse, a
    matcher that gave no count."""
    try:
        code, output = run(query_command(queries, program, source, flags, scope), seconds)
    except subprocess.TimeoutExpired:
        return [], [f"clang-query took more than {seconds} s"]
    if code != 0:
        return [], [f"clang-query ended {code}: {output.strip()[:600]}"]
    error = _QUERY_ERROR.search(output)
    if error:
        return [], [f"clang-query did not read the file whole: "
                    f"{output[error.start():].strip()[:600]}"]
    answered = bound_in(output)
    asked = sum(len(query.matchers) + len(query.named_as) for query in queries)
    if len(answered) != asked:
        return [], [f"clang-query answered {len(answered)} of {asked} matcher(s)"]
    of_each = []
    for query in queries:
        size = len(query.matchers) + len(query.named_as)
        of_each.append(answered[:size])
        answered = answered[size:]
    return of_each, []


def findings_of(query: Query, bound: Sequence[Sequence[Dict[str, Place]]], lines: Lines
                ) -> Set[Place]:
    """Where `query` finds its construct, of what its matchers bound."""
    split = len(query.matchers)
    found = [match for matches in bound[:split] for match in matches if "finding" in match]
    if query.named_as:
        names = {(match["outer"], name_at(lines(match["named"].path), match["named"]))
                 for matches in bound[split:] for match in matches}
        found = [match for match in found
                 if (match["outer"], name_at(lines(match["finding"].path), match["finding"]))
                 in names and name_at(lines(match["finding"].path), match["finding"])]
    return {match["finding"] for match in found
            if not any(text.search(declaration_at(lines(match["finding"].path), match["finding"]))
                       for text in query.unless_text)}


def tidy_command(names: Iterable[str], program: str, source: Path, flags: Sequence[str],
                 header_filter: str = "") -> List[str]:
    """The clang-tidy run that asks the checks `names` of `source`, and of each
    header it includes whose path `header_filter` is found in."""
    config = json.dumps({"Checks": ",".join(("-*", *names)),
                         "CheckOptions": dict(classes.CHECK_OPTIONS)})
    argv = [program, "--quiet", f"--config={config}"]
    if header_filter:
        argv.append(f"--header-filter={header_filter}")
    return [*argv, str(source), "--", *flags]


def diagnostics_in(output: str) -> List[Diagnostic]:
    """The warnings and errors a compiler or clang-tidy printed."""
    return [Diagnostic(Place(found["path"], int(found["line"]), int(found["column"])),
                       found["kind"], found["text"], found["name"] or "")
            for found in _DIAGNOSTIC.finditer(output)]


def tidy(names: Iterable[str], program: str, source: Path, flags: Sequence[str],
         run: Runner = run_command, header_filter: str = "", seconds: int = READER_TIMEOUT_S
         ) -> Tuple[List[Diagnostic], List[str]]:
    """What the checks `names` find in `source`, and what keeps the answer from
    being read: a run that failed or a file that did not parse."""
    try:
        code, output = run(tidy_command(names, program, source, flags, header_filter), seconds)
    except subprocess.TimeoutExpired:
        return [], [f"clang-tidy took more than {seconds} s"]
    found = diagnostics_in(output)
    errors = [f"{one.place.path}:{one.place.line}: {one.text}" for one in found
              if one.kind != "warning"]
    if errors:
        return [], [f"clang-tidy did not read the file whole: {errors[0]}"]
    if code != 0:
        return [], [f"clang-tidy ended {code}: {output.strip()[:600]}"]
    return found, []


def held_to_marks(source: Path, found: Set[int]) -> List[str]:
    """How the lines `found` in the cases `source` differ from the marked ones,
    a line each."""
    lines = source.read_text(encoding="utf-8").splitlines()
    marked = {number for number, line in enumerate(lines, start=1) if MARK.search(line)}
    if not marked:
        return ["no line of its cases is marked `// finds`"]
    if len(marked) == len([line for line in lines if line.strip()]):
        return ["every line of its cases is marked, so none shows what it leaves alone"]
    return ([f"line {line} is marked and not found: {lines[line - 1].strip()}"
             for line in sorted(marked - found)]
            + [f"line {line} is found and not marked: {lines[line - 1].strip()}"
               for line in sorted(found - marked)])


def judge_query(query: Query, program: str, source: Path, flags: Sequence[str],
                run: Runner = run_command) -> List[str]:
    """What is wrong with `query` as its cases in `source` read it, a line each;
    nothing where it finds the marked lines and no other."""
    answered, problems = ask([query], program, source, flags, run)
    if problems:
        return problems
    bound = answered[0]
    problems = [f"it finds nothing with: {matcher}" for matcher, matches
                in zip((*query.matchers, *query.named_as), bound) if not matches]
    if problems:
        return problems
    lines = source.read_text(encoding="utf-8").splitlines()
    return held_to_marks(source, {place.line
                                  for place in findings_of(query, bound, lambda path: lines)})


def judge_check(check: classes.Check, program: str, source: Path, flags: Sequence[str],
                run: Runner = run_command) -> List[str]:
    """What is wrong with `check` as its cases in `source` read it, a line each."""
    found, problems = tidy([check.name], program, source, flags, run)
    if problems:
        return problems
    return held_to_marks(source, {one.place.line for one in found
                                  if one.name == check.name and check.finds(one.text)})


def unpaired(kept: Path, asked: Iterable[str], what: str) -> List[Tuple[str, List[str]]]:
    """The directories of `kept` the class table asks for no `what` of, and what
    it asks for that has none."""
    there = {path.name for path in kept.iterdir() if path.is_dir()}
    asked = set(asked)
    return ([(name, [f"the class table asks for no such {what}"]) for name in sorted(there - asked)]
            + [(name, [f"the {what} the class table asks for has no cases"])
               for name in sorted(asked - there)])


def judge_all(queries: Path, checks: Path, query_program: str, tidy_program: str,
              flags: Sequence[str], run: Runner = run_command
              ) -> Tuple[int, List[Tuple[str, List[str]]]]:
    """How many readers were held to their cases, and what is wrong with each
    that is."""
    held: List[Tuple[str, List[str]]] = []
    for path in sorted(queries.iterdir()):
        if not path.is_dir():
            continue
        try:
            query = read_query(path.name, (path / "query").read_text(encoding="utf-8"))
            problems = judge_query(query, query_program, path / "cases.cpp", flags, run)
        except (OSError, ValueError, re.error) as error:
            problems = [str(error)]
        held.append((path.name, problems))
    for check in classes.checks():
        source = checks / check.name / "cases.cpp"
        if source.is_file():
            held.append((check.name, judge_check(check, tidy_program, source, flags, run)))
    wrong = [(name, problems) for name, problems in held if problems]
    wrong += unpaired(queries, classes.QUERY_CLASSES, "query")
    wrong += unpaired(checks, (check.name for check in classes.checks()), "check")
    return len(held), wrong


def cmd_cases(args: argparse.Namespace) -> int:
    count, wrong = judge_all(args.queries, args.checks, args.clang_query, args.clang_tidy,
                             args.parse_flag or PARSE_FLAGS)
    for name, problems in wrong:
        for problem in problems:
            print(f"cpp-rule-set: {name}: {problem}", file=sys.stderr)
    print(f"cpp-rule-set: {count} reader(s) held to their cases, {len(wrong)} wrong")
    return 1 if wrong or count == 0 else 0


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    cases = commands.add_parser("cases", help="hold each query and each check to its cases")
    cases.add_argument("--queries", type=Path, default=QUERIES)
    cases.add_argument("--checks", type=Path, default=CHECKS)
    cases.add_argument("--clang-query", default=CLANG_QUERY)
    cases.add_argument("--clang-tidy", default=CLANG_TIDY)
    cases.add_argument("--parse-flag", action="append",
                       help=f"a flag to parse with, in place of {' '.join(PARSE_FLAGS)}")
    cases.set_defaults(run=cmd_cases)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
