#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The text classes of the C++ rule set, in every tracked header it holds
(docs/adr/0236, D1 and D6): a `#pragma`, a header that is not one include
guard, an `#include` after code.

    text_classes.py [--root DIR] [--write-guards] [--write-baseline]

No compiler is needed to read them, so a landing judges them. A run lists what
`reads()` names and nothing beside it, so it says of a copy of those files what
it says of the whole tree. What it could not say there, that a header stands
elsewhere which a printer names, `passed_over` says, and the self-test of the
gate registry asks it of the whole tree. The headers are:

* those of `sce/include/`, `backends/cpp/forge-runtime/include/` and
  `backends/c/runtime/include/` that a generated C++ file can include, directly
  or through another. No generated statechart is tracked, so they are read from
  what prints one: every header a template or a printer of the generator
  (`PRINTERS`) names in quotes or angle brackets, and what those include,
  whatever conditional the include stands under. That is at least what a
  compiler reaches in any one generated file. A header of the C11 runtime is
  seeded by the templates that print C++ alone, and then reached as the rest
  are, through any header the search holds.
* the C++ goldens of the forge kinds, `tests/forge/expected/*.h`.

The templates that print C++ are read for a `#pragma` alone: what else a template
prints is seen in the file it prints, and no tracked file is one of a statechart.

A header of the two directories is guarded by the name its path gives it
(`guard_of`). `--write-guards` writes that guard in each of them, in place of a
`#pragma once` or of a guard by another name.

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

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rule_set_classes as classes  # noqa: E402  (beside this file, whoever loads it)

ROOT = HERE.parents[1]
# The C11 runtime's headers. C++ includes some of them, and what it reaches
# there is held as the rest is (docs/adr/0236, the amendment of 2027-01-01).
C_RUNTIME = "backends/c/runtime/include/"
INCLUDE_ROOTS = ("sce/include/", "backends/cpp/forge-runtime/include/", C_RUNTIME)
TEMPLATES = "tools/codegen/templates/"
# The printers of the generator, and what of the core beside them names a header.
PRINTERS = (TEMPLATES, "sce-build/src/forge/", "sce-build/crates/emit/src/forge/")
GOLDENS = "tests/forge/expected/"
# Where a header stands that no generated C++ file includes, though a printer
# names one of its name: the C11 runtime's seams and sources, the sources of
# others, and what a test brings with it.
NOT_INCLUDED = ("backends/c/", "third_party/", "tests/", "sce-build/tests/")
# Its headers are written by the generator and guarded as it guards a unit.
GENERATED = "sce/include/generated/"
# How a guard made from a path begins. No guard the generator prints does:
# those begin SCE_FORGE_, SCE_GENERATED_ or SCE_C_, and go on with a name a
# document chose, so `sce/forge/queue.h` guarded by SCE_FORGE_QUEUE_H would be
# read as empty beside the header of a document named `queue`.
GUARD_PREFIX = "SCE_CPP_"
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
_WORD_START = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")
_NO_NAME = re.compile(r"[^A-Za-z0-9]+")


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


def guard_of(path: str) -> str | None:
    """The name `path` gives its include guard: the prefix and the words of the
    path below its include directory. `None` for a header the generator names
    the guard of, and for a header of the C11 runtime, which keeps the name C
    consumers know it by."""
    if path.startswith((GENERATED, C_RUNTIME)):
        return None
    for root in INCLUDE_ROOTS:
        if path.startswith(root):
            words = _NO_NAME.sub("_", _WORD_START.sub("_", path[len(root):].rpartition(".")[0]))
            return f"{GUARD_PREFIX}{words.upper()}_H"
    return None


def with_guard(text: str, guard: str) -> str:
    """The header `text` guarded by `guard`, in place of its `#pragma once` or of
    the name of the guard it has. `ValueError` where it is neither: what stands
    outside a guard is moved by who knows why it is there."""
    lines = list(lines_of(text))
    if is_one_guard(lines):
        return re.sub(rf"\b{re.escape(lines[0].rest)}\b", guard, text)
    if not lines or lines[0].directive != "pragma" or lines[0].rest != "once":
        raise ValueError("it begins with no guard and no #pragma once")
    physical = text.split("\n")
    physical[lines[0].number - 1] = f"#ifndef {guard}\n#define {guard}"
    return "\n".join(physical).rstrip("\n") + f"\n\n#endif  // {guard}\n"


def pragmas_in(lines: Iterable[Line]) -> Iterator[Finding]:
    """The `#pragma` directives and `_Pragma` operators among `lines`."""
    for line in lines:
        if line.directive == "pragma" or _PRAGMA_OPERATOR.search(line.text):
            yield Finding(line.number, "pragma", line.text)


def findings_in(text: str, guard: str | None = None) -> List[Finding]:
    """The findings of the text classes in the header `text`, whose guard is to
    be named `guard` where its path says one."""
    lines = list(lines_of(text))
    found: List[Finding] = []
    first = lines[0] if lines else Line(1, "", None, "")
    if not is_one_guard(lines):
        found.append(Finding(first.number, "no-include-guard", first.text))
    elif guard is not None and first.rest != guard:
        found.append(Finding(first.number, "no-include-guard",
                             f"{first.text}, and its path names it {guard}"))
    found += pragmas_in(lines)
    code = False
    for line in lines:
        if line.directive == "include" and code:
            found.append(Finding(line.number, "include-after-code", line.text))
        code = code or line.directive is None
    return found


def reads() -> List[str]:
    """What a run of this program and of its cases reads of the tree, as the
    directories it stands under. The gate registry keys the gate's kept verdict
    on these (`reads_declared_by` in the gate's entry), and `tracked_files`
    lists no other, so a directory this program starts to read joins them here."""
    return [*INCLUDE_ROOTS, *PRINTERS, GOLDENS, HERE.relative_to(ROOT).as_posix()]


def is_golden(path: str) -> bool:
    """Whether `path` is a C++ golden of a forge kind."""
    return (path.startswith(GOLDENS) and "/" not in path[len(GOLDENS):]
            and path.endswith(".h") and not path.endswith(".c.h"))


def is_read(path: str) -> bool:
    """Whether a run may open the tracked file `path` for what it says: a
    header of the two directories, a golden, or a file of the generator that
    may name a header."""
    return (path.startswith(INCLUDE_ROOTS) and path.endswith(HEADER_SUFFIXES)
            or path.startswith(PRINTERS) or is_golden(path))


def headers_by_name(tracked: Iterable[str]) -> Dict[str, str]:
    """The headers of the two directories, by the name each is included by."""
    return {path[len(root):]: path for root in INCLUDE_ROOTS for path in tracked
            if path.startswith(root) and path.endswith(HEADER_SUFFIXES)}


def passed_over(tracked: Sequence[str], read: Callable[[str], str]) -> List[Tuple[str, str]]:
    """The headers of the whole tree `tracked` that a printer or a header of the
    two directories names and that a run does not open, each with a file that
    names it. A header is named by the end of its path, since the directory a
    generated file would find it from is what nobody has said here. A name in a
    comment counts as well: a false one costs a look, and a missed one leaves a
    header nobody judges."""
    known = headers_by_name(tracked)
    held = set(known.values())
    elsewhere: Dict[str, List[str]] = defaultdict(list)
    for path in tracked:
        if path.endswith(HEADER_SUFFIXES) and not is_read(path) \
                and not path.startswith(NOT_INCLUDED):
            words = path.split("/")
            for at in range(len(words)):
                elsewhere["/".join(words[at:])].append(path)
    found: Dict[str, str] = {}
    for path in tracked:
        if path.startswith(GOLDENS) or not is_read(path):
            continue
        beside = path.rpartition("/")[0]
        for name in _NAMED_HEADER.findall(read(path)):
            if name in elsewhere and name not in known and f"{beside}/{name}" not in held:
                for header in elsewhere[name]:
                    found.setdefault(header, path)
    return sorted(found.items())


def held_headers(tracked: Sequence[str], read: Callable[[str], str]) -> List[str]:
    """The headers of `tracked` the rule set holds, each once. A header of the
    C11 runtime is reached by what C++ prints and includes alone: a printer of
    C names most of them, and no C++ file includes those."""
    by_name = headers_by_name(tracked)
    known = set(by_name.values())
    cpp_printers = set(cpp_templates(tracked))
    waiting = [by_name[name] for path in tracked if path.startswith(PRINTERS)
               for name in _NAMED_HEADER.findall(read(path))
               if name in by_name and (path in cpp_printers or not by_name[name].startswith(C_RUNTIME))]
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
    return sorted(reached | {path for path in tracked if is_golden(path)})


def cpp_templates(tracked: Sequence[str]) -> List[str]:
    """The templates of `tracked` that print C++: those of a statechart, which
    stand in no directory of a language, and those of a `cpp` directory."""
    names = {path: path[len(TEMPLATES):] for path in tracked if path.startswith(TEMPLATES)}
    return sorted(path for path, name in names.items()
                  if "/" not in name or "cpp" in name.split("/")[:-1])


def read_all(headers: Iterable[str], templates: Iterable[str], read: Callable[[str], str]
             ) -> Tuple[classes.Owed, Dict[Tuple[str, str], List[str]]]:
    """How many findings each of `headers` and `templates` holds, by class, and
    where."""
    counts: Counter = Counter()
    places: Dict[Tuple[str, str], List[str]] = defaultdict(list)
    held = [(path, findings_in(read(path), guard_of(path))) for path in headers]
    held += [(path, list(pragmas_in(lines_of(read(path))))) for path in templates]
    for path, found in held:
        for finding in found:
            counts[path, finding.name] += 1
            places[path, finding.name].append(f"  {path}:{finding.line}: {finding.text[:160]}")
    return dict(counts), places


def tracked_files(root: Path) -> List[str]:
    """The files of `reads()` git tracks in `root` that a run may open and that
    are there to read."""
    listed = subprocess.run(["git", "ls-files", "-z", "--", *reads()], cwd=root,
                            stdout=subprocess.PIPE, check=True).stdout.decode("utf-8").split("\0")
    return [path for path in listed if is_read(path) and (root / path).is_file()]


def write_guards(root: Path, headers: Iterable[str], read: Callable[[str], str]) -> int:
    """Write in each of `headers` the guard its path names."""
    written = 0
    refused = 0
    for path in headers:
        guard = guard_of(path)
        if guard is None:
            continue
        text = read(path)
        try:
            guarded = with_guard(text, guard)
        except ValueError as error:
            print(f"cpp-rule-set-text: {path}: {error}", file=sys.stderr)
            refused += 1
            continue
        if guarded != text:
            (root / path).write_text(guarded, encoding="utf-8")
            written += 1
    print(f"cpp-rule-set-text: {written} header(s) guarded by the name of their path")
    return 1 if refused else 0


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--write-guards", action="store_true")
    parser.add_argument("--write-baseline", action="store_true")
    args = parser.parse_args(argv)

    def read(path: str) -> str:
        return (args.root / path).read_text(encoding="utf-8", errors="replace")

    tracked = tracked_files(args.root)
    headers = held_headers(tracked, read)
    if WITNESS not in headers:
        print(f"cpp-rule-set-text: the headers read do not hold {WITNESS}, which every generated "
              f"statechart includes, so the search did not read this tree", file=sys.stderr)
        return 1
    if args.write_guards:
        return write_guards(args.root, headers, read)
    templates = cpp_templates(tracked)
    found, places = read_all(headers, templates, read)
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
    print(f"cpp-rule-set-text: {len(headers)} header(s) and {len(templates)} template(s) read, "
          f"{sum(found.values())} finding(s) of the text classes, {sum(mine.values())} owed")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
