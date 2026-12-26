#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The text classes of the C++ rule set, in every tracked header it holds
(docs/adr/0236, D1 and D6): a `#pragma`, a header that is not one include
guard, an `#include` after code.

    text_classes.py [--root DIR] [--write-baseline]

No compiler is needed to read them, so a landing judges them. The headers are:

* those of `sce/include/` and `backends/cpp/forge-runtime/include/` that a
  generated C++ file can include, directly or through another. No generated
  statechart is tracked, so they are read from what prints one: every header a
  template or a printer of the generator (`sce-build/src/forge/`) names in quotes
  or angle brackets, and what those include, whatever conditional the include
  stands under. That is at least what a compiler reaches in any one generated
  file.
* the C++ goldens of the forge kinds, `tests/forge/expected/*.h`.

Each class is held to `baseline.tsv` both ways (`rule_set_classes.judge`).
`--write-baseline` writes what this run found in place of the lines of the text
classes, and leaves the others as they are.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Dict, Iterable, Iterator, List, Sequence, Set, Tuple

import rule_set_classes as classes

ROOT = Path(__file__).resolve().parents[2]
INCLUDE_ROOTS = ("sce/include/", "backends/cpp/forge-runtime/include/")
PRINTERS = ("tools/codegen/templates/", "sce-build/src/forge/")
GOLDENS = "tests/forge/expected/"
HEADER_SUFFIXES = (".h", ".hpp")
# A header every generated statechart includes. Where the search does not come
# to it, it did not read this tree, and a clean answer would say nothing.
WITNESS = "sce/include/static/StaticExecutionEngine.h"

# What holds no directive and no declaration: a comment, and the inside of a raw
# string, which alone of the literals spans lines. The others are matched so
# that a quote or a slash inside one starts nothing, a number with its digit
# separators among them.
_LEXEME = re.compile(
    r"""(?P<comment>//(?:\\\n|[^\n])*|/\*.*?\*/)
      | (?P<raw>R"(?P<mark>[^()\\\s]{0,16})\(.*?\)(?P=mark)")
      | "(?:\\.|[^"\\\n])*"
      | (?<!\w)\d(?:'?\w)*
      | '(?:\\.|[^'\\\n])*'""", re.S | re.X)
_DIRECTIVE = re.compile(r"\s*#\s*(\w*)\s*(.*)", re.S)
_INCLUDED = re.compile(r'(["<])([^">]+)[">]')
_NAMED_HEADER = re.compile(r'\\?["<]([\w./+-]+\.(?:h|hpp))\\?[">]')
_PRAGMA_OPERATOR = re.compile(r"\b_Pragma\s*\(")


@dataclass(frozen=True)
class Line:
    """A line of a header that is not blank and no comment, with the lines a
    backslash joins to it. `directive` is its name, `None` where it is code."""

    number: int
    text: str
    directive: str | None
    rest: str


@dataclass(frozen=True)
class Finding:
    """One finding of the class `name`."""

    line: int
    name: str
    text: str


def without_comments(text: str) -> str:
    """`text` with each comment and raw string taken away, its lines kept."""
    def kept(match: "re.Match[str]") -> str:
        if match["comment"] is not None:
            return " " + "\n" * match[0].count("\n")
        return '""' + "\n" * match[0].count("\n") if match["raw"] is not None else match[0]
    return _LEXEME.sub(kept, text)


def lines_of(text: str) -> Iterator[Line]:
    """The lines of the header `text` that say something, in order."""
    lines = without_comments(text).split("\n")
    at = 0
    while at < len(lines):
        first = at
        while lines[at].endswith("\\") and at + 1 < len(lines):
            at += 1
        at += 1
        joined = " ".join(line.rstrip("\\") for line in lines[first:at]).strip()
        if joined:
            directive = _DIRECTIVE.fullmatch(joined)
            yield Line(first + 1, joined, directive[1] if directive else None,
                       directive[2].strip() if directive else "")


def is_one_guard(lines: Sequence[Line]) -> bool:
    """Whether `lines` are one include guard: the first is its `#ifndef`, the
    next defines the same name, and the last is the `#endif` that ends it."""
    if len(lines) < 3 or lines[0].directive != "ifndef" or lines[1].directive != "define":
        return False
    if not lines[0].rest.isidentifier() or lines[1].rest != lines[0].rest:
        return False
    depth = 0
    for at, line in enumerate(lines):
        if line.directive in ("if", "ifdef", "ifndef"):
            depth += 1
        elif line.directive == "endif":
            depth -= 1
        if depth == 0:
            return at == len(lines) - 1
    return False


def findings_in(text: str) -> List[Finding]:
    """The findings of the text classes in the header `text`."""
    lines = list(lines_of(text))
    found: List[Finding] = []
    if not is_one_guard(lines):
        first = lines[0] if lines else Line(1, "", None, "")
        found.append(Finding(first.number, "no-include-guard", first.text))
    code = False
    for line in lines:
        if line.directive == "pragma" or _PRAGMA_OPERATOR.search(line.text):
            found.append(Finding(line.number, "pragma", line.text))
        if line.directive == "include" and code:
            found.append(Finding(line.number, "include-after-code", line.text))
        code = code or line.directive is None
    return found


def held_headers(tracked: Sequence[str], read: Callable[[str], str]) -> List[str]:
    """The headers of `tracked` the rule set holds, each once."""
    by_name = {path[len(root):]: path for root in INCLUDE_ROOTS for path in tracked
               if path.startswith(root) and path.endswith(HEADER_SUFFIXES)}
    known = set(by_name.values())
    waiting = [by_name[name] for path in tracked if path.startswith(PRINTERS)
               for name in _NAMED_HEADER.findall(read(path)) if name in by_name]
    reached: Set[str] = set()
    while waiting:
        path = waiting.pop()
        if path in reached:
            continue
        reached.add(path)
        beside = path.rpartition("/")[0]
        for line in lines_of(read(path)):
            name = _INCLUDED.match(line.rest) if line.directive == "include" else None
            if name is None:
                continue
            local = f"{beside}/{name[2]}"
            target = local if name[1] == '"' and local in known else by_name.get(name[2])
            if target is not None:
                waiting.append(target)
    goldens = {path for path in tracked
               if path.startswith(GOLDENS) and "/" not in path[len(GOLDENS):]
               and path.endswith(".h") and not path.endswith(".c.h")}
    return sorted(reached | goldens)


def read_all(headers: Iterable[str], read: Callable[[str], str]
             ) -> Tuple[classes.Owed, Dict[Tuple[str, str], List[str]]]:
    """How many findings each of `headers` holds, by class, and where."""
    counts: Counter = Counter()
    places: Dict[Tuple[str, str], List[str]] = defaultdict(list)
    for path in headers:
        for finding in findings_in(read(path)):
            counts[path, finding.name] += 1
            places[path, finding.name].append(f"  {path}:{finding.line}: {finding.text[:120]}")
    return dict(counts), places


def tracked_files(root: Path) -> List[str]:
    """The files git tracks in `root` that are there to read."""
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=root, stdout=subprocess.PIPE,
                            check=True).stdout.decode("utf-8").split("\0")
    return [path for path in listed if path and (root / path).is_file()]


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--write-baseline", action="store_true")
    args = parser.parse_args(argv)

    def read(path: str) -> str:
        return (args.root / path).read_text(encoding="utf-8", errors="replace")

    headers = held_headers(tracked_files(args.root), read)
    if WITNESS not in headers:
        print(f"cpp-rule-set-text: the headers read do not hold {WITNESS}, which every generated "
              f"statechart includes, so the search did not read this tree", file=sys.stderr)
        return 1
    found, places = read_all(headers, read)
    try:
        owed = classes.read_baseline()
    except classes.BaselineError as error:
        print(f"cpp-rule-set-text: baseline.tsv: {error}", file=sys.stderr)
        return 1
    mine = classes.held_by(classes.TEXT_GATE, owed)
    if args.write_baseline:
        rest = {key: count for key, count in owed.items() if key not in mine}
        classes.BASELINE.write_text(classes.render_baseline({**rest, **found}), encoding="utf-8")
        print(f"cpp-rule-set-text: {len(found)} line(s) of the text classes written")
        return 0
    wrong = classes.judge(found, mine, places)
    for line in wrong:
        print(f"cpp-rule-set-text: {line}", file=sys.stderr)
    print(f"cpp-rule-set-text: {len(headers)} header(s) read, {sum(found.values())} finding(s) "
          f"of the text classes, {sum(mine.values())} owed")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
