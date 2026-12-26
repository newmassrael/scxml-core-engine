# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The finding classes of the C++ rule set, the gate that holds each, and the
findings still owed (docs/adr/0236, D1 and D6 with its amendment of 2026-12-26).

One table says which gate holds a class, and both gates read it, so no line of
`baseline.tsv` stands that nobody reads: a line of a class no gate holds is
refused by whichever gate opens the file.
"""

from __future__ import annotations

from pathlib import Path
from typing import Dict, Iterable, List, Mapping, Tuple

# The gate that reads the text of the tracked headers, and the one that
# compiles the corpus and asks the readers of its syntax tree.
TEXT_GATE = "cpp-rule-set-text"
CORPUS_GATE = "cpp-rule-set"

TEXT_CLASSES = ("include-after-code", "no-include-guard", "pragma")
# Each has a query of its name in `queries/`.
QUERY_CLASSES = (
    "assignment-result-used", "base-not-initialized", "block-scope-declaration",
    "c-library-functions", "char-used-as-number", "comma-operator",
    "discarded-return-value", "floating-point-equality",
    "global-namespace-declaration", "implicit-lambda-capture",
    "initializer-list-constructor", "irregular-for-loop", "linkage-specification",
    "literal-without-u-suffix", "member-binary-operator", "missing-parentheses",
    "non-fixed-width-integer", "range-for-temporary", "raw-new-delete",
    "reference-return-not-ref-qualified", "smart-pointer-from-raw", "static-local",
    "union")

# The one gate of each class.
GATE_OF: Mapping[str, str] = {
    **{name: TEXT_GATE for name in TEXT_CLASSES},
    **{name: CORPUS_GATE for name in QUERY_CLASSES},
}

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
