#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Read the generated corpus and the headers it includes by the C++ rule set
(docs/adr/0236, D6 with its amendment of 2026-12-26).

    corpus.py read --build-dir DIR --outputs FILE --work DIR --out FILE
                   --clang COMMAND --compiler COMMAND ... [--jobs N]
    corpus.py judge --found FILE --allocations FILE [--made FILE] [--write-baseline]

`read` reads the headers the generator wrote for the scenario suite of the build
tree DIR. The build graph names them (`--outputs`), since a tree that is kept
also holds those of a document that is gone. A line directive in one of them says
which line of its document an action is, and every program below would tell what it
finds there by the document: each reads a copy with those lines empty, so a finding
stands at its line of the generated file. It writes what it found and what it could
not read to the file `--out` names:

* the headers of SCE each generated file includes, as the compiler says them
  (`-M`), which are the headers the rule set holds (D2);
* the warnings of every compiler, on each generated file and each of those
  headers compiled alone. A warning is a finding of the class it is of, and one
  of no class is refused, as `-Werror` would;
* the second definition of an entity, in the one unit that includes every
  generated file;
* what clang-tidy and clang-query find, by the checks and the queries of the
  class table, in every one of those files. They read the widest units, the
  generated files no other generated file includes: each header stands in one
  of them, with what the machine makes of its templates;
* the text classes in the text of each generated file, which no tracked file
  holds (`text_classes.py` reads those).

`judge` holds that, and the count of each scenario's allocations, to
`baseline.tsv` both ways. The findings of a class in a file are the lines it is
found on, since three compilers name one construct by columns of their own, and
those of a scenario are its steps that allocate. A generated file stands in the
baseline by its path below `generated/`.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from functools import lru_cache
from pathlib import Path
from typing import Dict, Iterable, List, Mapping, Sequence, Set, Tuple

import cpp_rule_set as readers
import rule_set_classes as classes
import text_classes

ROOT = Path(__file__).resolve().parents[2]
# Where a generated file includes SCE's headers from (docs/adr/0233, D1). The
# rule set holds those of the first two, `text_classes.INCLUDE_ROOTS`.
INCLUDE_DIRS = ("sce/include", "backends/cpp/forge-runtime/include",
                "backends/c/runtime/include", "backends/c/forge-runtime/include")
WARNINGS = ("-Wall", "-Wextra", "-Wpedantic", "-Wconversion", "-Wsign-conversion",
            "-Wold-style-cast", "-Wshadow", "-Wcast-qual", "-Wundef")
STANDARD = "-std=c++17"
SCENARIOS = "sce-build/tests/fixtures/static_datamodel/scenarios/"
GENERATED = "generated/"
# Where the machines the C++ lane replays are generated, below its build tree
# (`sce_add_state_machine`, cmake/SCECodegen.cmake).
CORPUS = "tests/generated"
# Where the copy of them every program reads stands, below `--work`.
COPY = "generated"
# A file is compiled or read in seconds. One still at it after this is hung.
SUBJECT_TIMEOUT_S = 900
# The step a scenario's machine starts in, before its first event.
START = "start"

_PREREQUISITE = re.compile(r"(?:\\ |[^\s\\])+")
_LINE_DIRECTIVE = re.compile(r"^[ \t]*#[ \t]*(?:line\b|\d).*$", re.MULTILINE)
_REDEFINED = re.compile(r"\bredefinition\b")
_NOT_A_WORD = re.compile(r"[^\w/]")

# Where each class is found: by the file and the class, what stands on each
# line, or in each step of a scenario.
Found = Dict[Tuple[str, str], Dict[str, str]]


@dataclass
class Reading:
    """What was found, and what kept a file from being read."""

    found: Found = field(default_factory=dict)
    problems: List[str] = field(default_factory=list)

    def add(self, path: str, name: str, where: str, text: str) -> None:
        self.found.setdefault((path, name), {}).setdefault(where, text)


@dataclass(frozen=True)
class Tree:
    """The files read, by the paths they are told by."""

    root: Path
    generated: Path

    def told(self, path: str) -> str | None:
        """How `path` stands in the baseline, or `None` for a file the rule set
        does not hold."""
        whole = os.path.normpath(path)
        below = _below(whole, self.generated)
        if below is not None:
            return GENERATED + below
        below = _below(whole, self.root)
        return below if below and below.startswith(text_classes.INCLUDE_ROOTS) else None

    def scope(self) -> str:
        """The paths of the files the rule set holds, as clang's readers match
        them. A character that is no word is any one, so nothing is escaped."""
        roots = [str(self.root / root) for root in text_classes.INCLUDE_ROOTS]
        return "(" + "|".join(_NOT_A_WORD.sub(".", f"{path.rstrip('/')}/")
                              for path in (*roots, str(self.generated))) + ")"


def _below(path: str, directory: Path) -> str | None:
    prefix = f"{directory}/"
    return path[len(prefix):] if path.startswith(prefix) else None


@lru_cache(maxsize=None)
def lines_of_file(path: str) -> Tuple[str, ...]:
    """The lines of the file `path`."""
    return tuple(Path(path).read_text(encoding="utf-8", errors="replace").splitlines())


def copy_without_directives(written: Path, copy: Path) -> None:
    """Copy the headers below `written` to `copy`, each line directive an empty
    line, so that every line of the copy is told by its own file and number."""
    shutil.rmtree(copy, ignore_errors=True)
    for header in sorted(written.rglob("*.h")):
        text = header.read_text(encoding="utf-8", errors="replace")
        there = copy / header.relative_to(written)
        there.parent.mkdir(parents=True, exist_ok=True)
        there.write_text(_LINE_DIRECTIVE.sub("", text), encoding="utf-8")


def nowhere(one: readers.Diagnostic, reader: str) -> str:
    """What is wrong with a finding told at a file that is not there, which no
    line of the baseline could hold."""
    return (f"{one.place.path}:{one.place.line}: {reader}: {one.text} [{one.name}], told at a "
            f"file that is not there")


def prerequisites_in(rule: str) -> List[str]:
    """The files a compiler's `-M` rule names after its target."""
    _, _, named = rule.replace("\\\n", " ").partition(": ")
    return [name.replace("\\ ", " ") for name in _PREREQUISITE.findall(named)]


def widest(includes: Mapping[str, Set[str]]) -> List[str]:
    """The files of `includes` that none of the others includes."""
    included = {name for path, names in includes.items() for name in names if name != path}
    return sorted(path for path in includes if path not in included)


def attempted(run: readers.Runner, argv: Sequence[str]) -> Tuple[int, str]:
    """What `argv` answers, and for a run that hangs that it did."""
    try:
        return run(argv, SUBJECT_TIMEOUT_S)
    except subprocess.TimeoutExpired:
        return 1, f"it took more than {SUBJECT_TIMEOUT_S} s"


def warnings_in(output: str, compiler: str, tree: Tree, reading: Reading) -> bool:
    """Put what `compiler` printed into `reading`, and say whether it printed an
    error."""
    failed = False
    for one in readers.diagnostics_in(output):
        path = tree.told(one.place.path)
        name = classes.class_of_warning(one.name[2:]) if one.name.startswith("-W") else None
        if one.kind == "warning" and path is None:
            # A header the rule set does not hold is a file all the same.
            if not os.path.isfile(one.place.path):
                reading.problems.append(nowhere(one, compiler))
            continue
        if one.kind == "warning" and name is not None:
            reading.add(path, name, str(one.place.line), f"{one.text} [{one.name}] ({compiler})")
            continue
        failed = failed or one.kind != "warning"
        reading.problems.append(f"{path or one.place.path}:{one.place.line}: {compiler}: "
                                f"{one.kind}: {one.text}"
                                + (f" [{one.name}], which no class holds" if one.name else ""))
    return failed


def compiled(command: Sequence[str], unit: Path, tree: Tree, run: readers.Runner) -> Reading:
    """What `command` says of `unit`, compiled alone."""
    reading = Reading()
    compiler = " ".join(command)
    code, output = attempted(run, [*command, STANDARD, *WARNINGS, "-fsyntax-only",
                                   *include_flags(tree), str(unit)])
    failed = warnings_in(output, compiler, tree, reading)
    if code != 0 and not failed:
        reading.problems.append(f"{unit}: {compiler} ended {code}: {output.strip()[:600]}")
    return reading


def defined_once(clang: Sequence[str], unit: Path, tree: Tree, run: readers.Runner) -> Reading:
    """The entities the generated files define twice between them, which the
    unit `unit` includes all of."""
    reading = Reading()
    code, output = attempted(run, [*clang, STANDARD, "-w", "-ferror-limit=0", "-fsyntax-only",
                                   *include_flags(tree), str(unit)])
    errors = [one for one in readers.diagnostics_in(output) if one.kind != "warning"]
    for one in errors:
        path = tree.told(one.place.path)
        if path is not None and _REDEFINED.search(one.text):
            reading.add(path, "duplicate-definition", str(one.place.line), one.text)
        else:
            reading.problems.append(f"the unit of every generated file: {path or one.place.path}:"
                                    f"{one.place.line}: {one.text}")
    if code != 0 and not errors:
        reading.problems.append(f"the unit of every generated file ended {code}: "
                                f"{output.strip()[:600]}")
    return reading


def checked(program: str, unit: Path, flags: Sequence[str], tree: Tree, run: readers.Runner
            ) -> Reading:
    """What the checks of the class table find from `unit`."""
    reading = Reading()
    found, problems = readers.tidy([check.name for check in classes.checks()], program, unit,
                                   flags, run, tree.scope(), SUBJECT_TIMEOUT_S)
    reading.problems += [f"{unit}: {problem}" for problem in problems]
    for one in found:
        path = tree.told(one.place.path)
        name = classes.class_of_check(one.name, one.text)
        if path is not None and name is not None:
            reading.add(path, name, str(one.place.line), f"{one.text} [{one.name}]")
        elif path is None and not os.path.isfile(one.place.path):
            reading.problems.append(nowhere(one, program))
    return reading


def queried(queries: Sequence[readers.Query], program: str, unit: Path, flags: Sequence[str],
            tree: Tree, run: readers.Runner, lines: readers.Lines = lines_of_file) -> Reading:
    """What the construct queries find from `unit`."""
    reading = Reading()
    scope = f'isExpansionInFileMatching("{tree.scope()}")'
    answered, problems = readers.ask(queries, program, unit, flags, run, scope,
                                     SUBJECT_TIMEOUT_S)
    reading.problems += [f"{unit}: {problem}" for problem in problems]
    for query, bound in zip(queries, answered):
        for place in readers.findings_of(query, bound, lines):
            path = tree.told(place.path)
            if path is not None:
                reading.add(path, query.name, str(place.line),
                            lines(place.path)[place.line - 1].strip())
    return reading


def include_flags(tree: Tree) -> List[str]:
    """The include directories a unit is compiled with."""
    directories = [str(tree.root / name) for name in INCLUDE_DIRS] + [str(tree.generated)]
    return [flag for directory in directories for flag in ("-I", directory)]


def write_unit(directory: Path, name: str, headers: Iterable[str]) -> Path:
    """A unit `name` that includes `headers` and nothing else."""
    unit = directory / f"{name}.cpp"
    unit.write_text("".join(f'#include "{header}"\n' for header in headers), encoding="utf-8")
    return unit


def unit_name(told: str) -> str:
    """The name of the unit of the file told as `told`."""
    return re.sub(r"\W", "_", told)


def merged(readings: Iterable[Reading]) -> Reading:
    """What `readings` hold between them, each finding and each problem once."""
    whole = Reading()
    for reading in readings:
        for (path, name), places in reading.found.items():
            for where, text in places.items():
                whole.add(path, name, where, text)
        whole.problems += [problem for problem in reading.problems
                           if problem not in whole.problems]
    return whole


def read_corpus(args: argparse.Namespace, run: readers.Runner = readers.run_command
                ) -> Tuple[Reading, List[str], List[str]]:
    """What the corpus holds, the generated files and SCE's headers it includes."""
    written = args.build_dir.resolve() / CORPUS
    units = args.work.resolve()
    units.mkdir(parents=True, exist_ok=True)
    tree = Tree(args.root.resolve(), units / COPY)
    copy_without_directives(written, tree.generated)
    clang = shlex.split(args.clang)
    outputs = args.outputs.read_text(encoding="utf-8").splitlines()
    # Each file the generator wrote, by how it is told: the path below `generated/`
    # that its copy has too.
    source = {GENERATED + str(path.relative_to(written)): path
              for path in sorted(args.build_dir.resolve() / output for output in outputs)
              if path.suffix == ".h" and written in path.parents}
    generated = {told: str(tree.generated / path.relative_to(written))
                 for told, path in source.items()}
    unit_of = {told: write_unit(units, unit_name(told), [path])
               for told, path in generated.items()}

    whole = Reading()
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        def closure(told: str) -> Tuple[str, Set[str], str]:
            code, output = attempted(run, [*clang, STANDARD, "-w", "-M", *include_flags(tree),
                                           str(unit_of[told])])
            if code != 0:
                return told, set(), f"{told}: its includes are not read: {output.strip()[:600]}"
            names = {tree.told(name) for name in prerequisites_in(output)}
            return told, {name for name in names if name is not None}, ""

        includes: Dict[str, Set[str]] = {}
        for told, names, problem in pool.map(closure, generated):
            includes[told] = names
            if problem:
                whole.problems.append(problem)
        headers = sorted({name for names in includes.values() for name in names
                          if not name.startswith(GENERATED)})
        unit_of.update({told: write_unit(units, unit_name(told), [str(tree.root / told)])
                        for told in headers})
        everything = write_unit(units, "every_generated_file", generated.values())
        flags = [STANDARD, *clang[1:], *include_flags(tree)]
        queries = readers.read_queries()

        waiting = [pool.submit(defined_once, clang, everything, tree, run)]
        for command in (shlex.split(compiler) for compiler in (args.clang, *args.compiler)):
            waiting += [pool.submit(compiled, command, unit, tree, run)
                        for _, unit in sorted(unit_of.items())]
        for told in widest(includes):
            waiting.append(pool.submit(checked, args.clang_tidy, unit_of[told], flags, tree, run))
            waiting.append(pool.submit(queried, queries, args.clang_query, unit_of[told], flags,
                                       tree, run))
        readings = [one.result() for one in waiting]

    whole = merged([whole, *readings])
    for told, path in source.items():
        text = path.read_text(encoding="utf-8", errors="replace")
        whole.problems += [f"{told}:{one.line}: {one.name}: {one.text}"
                           for one in text_classes.findings_in(text)]
    return whole, sorted(generated), headers


def text_gate_misses(root: Path, headers: Iterable[str]) -> List[str]:
    """The headers a compiler reaches that the text gate does not read."""
    def read(path: str) -> str:
        return (root / path).read_text(encoding="utf-8", errors="replace")
    held = set(text_classes.held_headers(text_classes.tracked_files(root), read))
    return [f"{path}: a generated file includes it, and the text gate does not read it"
            for path in headers if path not in held]


def cmd_read(args: argparse.Namespace) -> int:
    whole, generated, headers = read_corpus(args)
    whole.problems += text_gate_misses(args.root, headers)
    args.out.write_text(json.dumps({
        "generated": generated, "headers": headers, "problems": whole.problems,
        "found": [[path, name, places] for (path, name), places in sorted(whole.found.items())],
    }, indent=1), encoding="utf-8")
    print(f"cpp-rule-set: {len(generated)} generated file(s) and {len(headers)} header(s) of SCE "
          f"read, {sum(map(len, whole.found.values()))} finding(s), "
          f"{len(whole.problems)} problem(s)")
    return 0


def allocations_in(report: str) -> Dict[str, Dict[str, int]]:
    """How many allocations each step of each scenario made, of the lines the
    replay wrote. `ValueError` for a line that is none of its."""
    counts: Dict[str, Dict[str, int]] = {}
    for number, line in enumerate(report.splitlines(), start=1):
        fields = line.split("\t")
        if len(fields) != 3 or not fields[2].isdecimal():
            raise ValueError(f"line {number} is no scenario, step and count: {line}")
        steps = counts.setdefault(fields[0], {})
        if fields[1] in steps:
            raise ValueError(f"line {number} counts step {fields[1]} of {fields[0]} again")
        steps[fields[1]] = int(fields[2])
    return counts


def scenarios_of(root: Path, generated: Iterable[str]) -> List[str]:
    """The scenarios whose machine is among `generated`."""
    files = {Path(told).name for told in generated}
    replayed = []
    for path in sorted((root / SCENARIOS).glob("*.json")):
        machine = json.loads(path.read_text(encoding="utf-8"))["machine"]
        # A machine of the library is named by its path there, and its files by
        # the last part of it.
        if f"{machine.rpartition('/')[2]}_sm.h" in files:
            replayed.append(path.stem)
    return replayed


def allocated(counts: Mapping[str, Mapping[str, int]], replayed: Sequence[str]) -> Reading:
    """The steps that allocate, and the scenarios of the corpus not counted."""
    reading = Reading()
    for scenario, steps in counts.items():
        for step, count in steps.items():
            if count:
                reading.add(f"{SCENARIOS}{scenario}.json", "dynamic-allocation", step,
                            f"{count} allocation(s)")
    reading.problems += [f"{SCENARIOS}{scenario}.json: its machine is generated, and no count of "
                         f"its allocations was made" for scenario in replayed
                         if START not in counts.get(scenario, {})]
    if not replayed:
        reading.problems.append("no scenario's machine is among the generated files")
    return reading


def _in_order(where: str) -> Tuple[int, str]:
    return (int(where), "") if where.isdecimal() else (-1, where)


def judged(whole: Reading, owed: classes.Owed) -> List[str]:
    """What is wrong with the corpus: what was not read, and how the findings
    differ from the lines of `owed` the gate holds."""
    counts = {key: len(places) for key, places in whole.found.items()}
    places = {key: [f"  {key[0]}:{where}: {at[where][:200]}" for where in sorted(at, key=_in_order)]
              for key, at in whole.found.items()}
    return whole.problems + classes.judge(counts, classes.held_by(classes.CORPUS_GATE, owed),
                                          places)


# What a reader of the lane is told where every finding is one too many: the
# first run after the gate lands is so, since a run alone can write the baseline
# and the gate first runs once it has landed (docs/adr/0236, amendment of
# 2026-12-28 to D6).
NOTHING_COMPARED = (
    "cpp-rule-set: NOT COMPARED: tools/cpp-rule-set/baseline.tsv has no line of a class this "
    "gate holds, so every finding above fails. If no run has written its lines yet, that is what "
    "is owed: commit the baseline.tsv this run made (the lane keeps it in its artifact "
    "`cpp-rule-set`). A line above that is no finding of a class is a defect of its own, and no "
    "baseline takes it away.")


def cmd_judge(args: argparse.Namespace) -> int:
    said = json.loads(args.found.read_text(encoding="utf-8"))
    read = Reading({(path, name): places for path, name, places in said["found"]},
                   said["problems"])
    try:
        counts = allocations_in(args.allocations.read_text(encoding="utf-8"))
        owed = classes.read_baseline()
    except (ValueError, OSError) as error:
        print(f"cpp-rule-set: {error}", file=sys.stderr)
        return 1
    whole = merged([read, allocated(counts, scenarios_of(args.root, said["generated"]))])
    by_class = Counter()
    for (_, name), places in whole.found.items():
        by_class[name] += len(places)
    for name in sorted(name for name, gate in classes.GATE_OF.items()
                       if gate == classes.CORPUS_GATE):
        files = sum(1 for _, found in whole.found if found == name)
        print(f"cpp-rule-set: {name}: {by_class[name]} in {files} file(s)")
    rest = classes.held_by(classes.TEXT_GATE, owed)
    found = {key: len(places) for key, places in whole.found.items()}
    made = classes.render_baseline({**rest, **found})
    if args.made is not None:
        args.made.write_text(made, encoding="utf-8")
    if args.write_baseline:
        for problem in whole.problems:
            print(f"cpp-rule-set: {problem}", file=sys.stderr)
        classes.BASELINE.write_text(made, encoding="utf-8")
        print(f"cpp-rule-set: {len(found)} line(s) of the corpus classes written, "
              f"{len(whole.problems)} problem(s) no baseline holds")
        return 1 if whole.problems else 0
    wrong = judged(whole, owed)
    for line in wrong:
        print(f"cpp-rule-set: {line}", file=sys.stderr)
    held = classes.held_by(classes.CORPUS_GATE, owed)
    print(f"cpp-rule-set: {sum(by_class.values())} finding(s), {sum(held.values())} owed")
    if found and not held:
        print(NOTHING_COMPARED, file=sys.stderr)
    return 1 if wrong else 0


def main(argv: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    commands = parser.add_subparsers(dest="command", required=True)
    read = commands.add_parser("read", help="find each class in the corpus")
    read.add_argument("--build-dir", type=Path, required=True)
    read.add_argument("--outputs", type=Path, required=True,
                      help="the files the generation rules of the build tree write, by the paths "
                           "the tree names them by")
    read.add_argument("--work", type=Path, required=True)
    read.add_argument("--out", type=Path, required=True)
    read.add_argument("--clang", required=True,
                      help="the clang the corpus is compiled and read with, and its flags")
    read.add_argument("--compiler", action="append", default=[],
                      help="another compiler the corpus is compiled with, and its flags")
    read.add_argument("--clang-query", default=readers.CLANG_QUERY)
    read.add_argument("--clang-tidy", default=readers.CLANG_TIDY)
    read.add_argument("--jobs", type=int, default=1)
    read.set_defaults(run=cmd_read)
    judge = commands.add_parser("judge", help="hold what was found to the baseline")
    judge.add_argument("--found", type=Path, required=True)
    judge.add_argument("--allocations", type=Path, required=True)
    judge.add_argument("--write-baseline", action="store_true")
    judge.add_argument("--made", type=Path,
                       help="where the baseline this run makes is written, whatever the verdict")
    judge.set_defaults(run=cmd_judge)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
