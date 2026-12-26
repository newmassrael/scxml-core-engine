# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The finding classes of the C++ rule set, the gate that holds each and what
finds it, and the findings still owed (docs/adr/0236, D1 and D6 with its
amendment of 2026-12-26).

One table says which gate holds a class, and both gates read it, so no line of
`baseline.tsv` stands that nobody reads: a line of a class no gate holds is
refused by whichever gate opens the file. The table is D1's, a row of which
holds one class or several: each is named here once, with every reader that
finds it. One class of D1 is not among them, commented-out code, since no reader
tells it from a comment that quotes code (the amendment says how it is held).
"""

from __future__ import annotations

import fnmatch
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Iterable, List, Mapping, Tuple

# The gate that reads the text of the tracked headers, and the one that
# compiles the corpus and asks the readers of its syntax tree.
TEXT_GATE = "cpp-rule-set-text"
CORPUS_GATE = "cpp-rule-set"


@dataclass(frozen=True)
class Check:
    """A clang-tidy check. One that says more than the class asks finds it with
    the messages `says` is found in alone."""

    name: str
    says: str = ""

    def finds(self, message: str) -> bool:
        """Whether a finding of the check that says `message` is the class's."""
        return re.search(self.says, message) is not None


@dataclass(frozen=True)
class Class:
    """What finds a class: the warnings of a compiler, by the name a compiler
    prints or a pattern of such names; the checks of clang-tidy; the query of
    its name in `queries/`; and `run`, what finds it where no reader of one
    file can."""

    gate: str = CORPUS_GATE
    warnings: Tuple[str, ...] = ()
    checks: Tuple[Check, ...] = ()
    query: bool = False
    run: str = ""


TEXT = Class(gate=TEXT_GATE, run="text_classes.py")
QUERY = Class(query=True)

CLASSES: Mapping[str, Class] = {
    "array-to-pointer-decay": Class(
        checks=(Check("cppcoreguidelines-pro-bounds-array-to-pointer-decay"),)),
    "assignment-result-used": Class(
        checks=(Check("bugprone-assignment-in-if-condition"),), query=True),
    "base-not-initialized": QUERY,
    "block-scope-declaration": QUERY,
    "body-not-compound": Class(checks=(Check("readability-braces-around-statements"),)),
    "bool-conversion": Class(checks=(Check("readability-implicit-bool-conversion"),)),
    "c-array": Class(checks=(Check("cppcoreguidelines-avoid-c-arrays"),)),
    "c-library-functions": Class(
        checks=(Check("portability-restrict-system-includes"),), query=True),
    "c-style-cast": Class(
        warnings=("old-style-cast",),
        checks=(Check("cppcoreguidelines-pro-type-cstyle-cast"),), query=True),
    "char-used-as-number": QUERY,
    "comma-operator": QUERY,
    "dead-store": Class(checks=(Check("clang-analyzer-deadcode.DeadStores"),)),
    "discarded-return-value": Class(
        warnings=("unused-result", "unused-value"),
        checks=(Check("bugprone-unused-return-value"),), query=True),
    "duplicate-definition": Class(run="the unit that includes every generated file"),
    "dynamic-allocation": Class(run="the count of each scenario's allocations"),
    "floating-point-equality": QUERY,
    "forwarding-without-std-forward": Class(
        checks=(Check("cppcoreguidelines-missing-std-forward"),)),
    # An object-like macro is a build switch, which D1 allows: the check asks
    # for a constexpr in its place, and that finding is of no class.
    "function-like-macro": Class(
        checks=(Check("cppcoreguidelines-macro-usage", r"^(?:function-like|variadic) macro "),)),
    "global-namespace-declaration": QUERY,
    "global-variable": Class(
        checks=(Check("cppcoreguidelines-avoid-non-const-global-variables"),)),
    # The check also judges a switch, of which D1 asks nothing.
    "if-chain-without-else": Class(
        checks=(Check("hicpp-multiway-paths-covered", r"add an ending else statement"),)),
    "implicit-conversion": Class(
        warnings=("*conversion", "shorten-64-to-32"),
        checks=(Check("cppcoreguidelines-narrowing-conversions"),)),
    "implicit-conversion-member": Class(checks=(Check("google-explicit-constructor"),)),
    "implicit-lambda-capture": QUERY,
    "include-after-code": TEXT,
    "initializer-list-constructor": QUERY,
    "invariant-condition": Class(
        warnings=("tautological-*",),
        checks=(Check("bugprone-branch-clone"),)),
    "irregular-for-loop": QUERY,
    "lambda-without-parameter-list": QUERY,
    "linkage-specification": QUERY,
    "literal-without-u-suffix": QUERY,
    "manual-memory-management": Class(checks=(Check("cppcoreguidelines-owning-memory"),)),
    "member-binary-operator": QUERY,
    "missing-const": Class(checks=(Check("readability-make-member-function-const"),)),
    "missing-parentheses": Class(
        warnings=("parentheses", "*-op-parentheses"),
        checks=(Check("readability-math-missing-parentheses"),), query=True),
    "mixed-member-access": QUERY,
    "name-hiding": Class(warnings=("shadow", "shadow-*", "shadow=*"), query=True),
    "no-include-guard": TEXT,
    "non-fixed-width-integer": Class(checks=(Check("google-runtime-int"),), query=True),
    "pragma": TEXT,
    "range-for-temporary": QUERY,
    "raw-new-delete": QUERY,
    "recursion": Class(checks=(Check("misc-no-recursion"),)),
    "reference-return-not-ref-qualified": QUERY,
    "signed-bitwise-operand": Class(checks=(Check("hicpp-signed-bitwise"),)),
    "smart-pointer-from-raw": QUERY,
    "special-member-functions": Class(
        checks=(Check("cppcoreguidelines-special-member-functions"),)),
    "static-local": QUERY,
    "union": Class(checks=(Check("cppcoreguidelines-pro-type-union-access"),), query=True),
    "unused-declaration": Class(
        warnings=("unused", "unused-but-set-*", "unused-const-variable*", "unused-function",
                  "unused-label", "unused-lambda-capture", "unused-local-typedef*",
                  "unused-parameter", "unused-private-field", "unused-variable"),
        checks=(Check("misc-unused-parameters"),)),
    "use-after-move": Class(checks=(Check("bugprone-use-after-move"),)),
    "variable-not-initialized": Class(
        warnings=("uninitialized*", "maybe-uninitialized", "sometimes-uninitialized"),
        checks=(Check("cppcoreguidelines-init-variables"),)),
}

# What the checks are asked with where D1 asks what is not their default.
CHECK_OPTIONS: Mapping[str, str] = {
    # A value cast to void is said to be of no use, with the reason beside it.
    "bugprone-unused-return-value.AllowCastToVoid": "true",
    "hicpp-multiway-paths-covered.WarnOnMissingElse": "true",
    "portability-restrict-system-includes.Includes":
        "*,-cctype,-cstdio,-cstring,-ctype.h,-stdio.h,-string.h",
}

TEXT_CLASSES = tuple(name for name, held in CLASSES.items() if held.gate == TEXT_GATE)
QUERY_CLASSES = tuple(name for name, held in CLASSES.items() if held.query)

# The one gate of each class.
GATE_OF: Mapping[str, str] = {name: held.gate for name, held in CLASSES.items()}


def class_of_warning(name: str) -> str | None:
    """The class that the warning a compiler prints as `-Wname` finds, or
    `None` where it finds one of no class."""
    for held, reader in CLASSES.items():
        if any(fnmatch.fnmatchcase(name, pattern) for pattern in reader.warnings):
            return held
    return None


def class_of_check(name: str, message: str) -> str | None:
    """The class that the clang-tidy check `name` finds where it says
    `message`, or `None` where that is of no class."""
    for held, reader in CLASSES.items():
        if any(check.name == name and check.finds(message) for check in reader.checks):
            return held
    return None


def checks() -> List[Check]:
    """Every clang-tidy check of the table, in the order of its names."""
    return sorted((check for reader in CLASSES.values() for check in reader.checks),
                  key=lambda check: check.name)


BASELINE = Path(__file__).resolve().parent / "baseline.tsv"
BASELINE_HEADER = (
    "# The findings of the C++ rule set still owed, by file and class, with how many\n"
    "# (docs/adr/0236, D6). A gate writes it and nobody by hand: a finding past a\n"
    "# count fails, and so does a count past the findings, so it only shrinks.\n"
    "# file\tclass\tfindings\n")

# How many findings of a class a file still holds, by (file, class).
Owed = Dict[Tuple[str, str], int]


class BaselineError(ValueError):
    """The baseline is not what a gate writes."""


def parse_baseline(text: str) -> Owed:
    """What `text` says is owed. `BaselineError` names each line that is no
    file, class and count, is of a class no gate holds, or stands twice."""
    owed: Owed = {}
    wrong: List[str] = []
    for number, line in enumerate(text.splitlines(), start=1):
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) != 3 or not fields[0] or not fields[2].isdecimal() or int(fields[2]) == 0:
            wrong.append(f"line {number} is no file, class and count: {line}")
        elif fields[1] not in GATE_OF:
            wrong.append(f"line {number} is of a class no gate holds: {fields[1]}")
        elif (fields[0], fields[1]) in owed:
            wrong.append(f"line {number} says again what {fields[0]} owes of {fields[1]}")
        else:
            owed[fields[0], fields[1]] = int(fields[2])
    if wrong:
        raise BaselineError("; ".join(wrong))
    return owed


def read_baseline(path: Path = BASELINE) -> Owed:
    """What the file `path` says is owed: nothing where there is no file, which
    is how the rule set stands once the last step has deleted it."""
    return parse_baseline(path.read_text(encoding="utf-8")) if path.exists() else {}


def held_by(gate: str, owed: Owed) -> Owed:
    """The lines of `owed` whose class `gate` holds."""
    return {key: count for key, count in owed.items() if GATE_OF[key[1]] == gate}


def render_baseline(owed: Owed) -> str:
    """The text of the baseline that says `owed`."""
    return BASELINE_HEADER + "".join(
        f"{path}\t{name}\t{count}\n" for (path, name), count in sorted(owed.items()) if count)


def judge(found: Owed, owed: Owed, places: Mapping[Tuple[str, str], Iterable[str]]) -> List[str]:
    """What sets `found` apart from `owed`, a line each. A finding past what is
    owed is told with every place its class has in the file, since which of them
    is the new one no count says."""
    wrong: List[str] = []
    for key in sorted({*found, *owed}):
        path, name = key
        now, before = found.get(key, 0), owed.get(key, 0)
        if now > before:
            wrong += [f"{path}: {name}: {now} found and {before} owed", *places[key]]
        elif now < before:
            wrong.append(f"{path}: {name}: {now} found and {before} owed: the baseline shrinks "
                         f"in the commit that cleared them")
    return wrong
