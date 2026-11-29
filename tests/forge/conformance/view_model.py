# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An independent model of two views, and the cases it writes (docs/adr/0151, D11).

A view's value is the plan of its document over its tables, and the reference
evaluator (`backends/rust/view-reference`) is the specification every lane's
maintained value is held to. This file is a second reading of what two of the
fixture views of `sce-build/tests/fixtures/view/` mean, written from the record
and not from the evaluator:

* `top_tasks.scxml`: every task, by when it is due and then by its key, cut at
  three, with the count of them all (D2);
* `floating_hours.scxml`: the tasks of each project, their hours summed exactly
  and rounded once into a `float64` (D1, a long accumulator; here a
  `fractions.Fraction`, which Python rounds once to the nearest double, ties to
  even), the fewest and the most hours by IEEE 754-2019 totalOrder, the projects
  with the most hours first.

It writes `view_cases.json`: from a recorded seed, a sequence of puts and
removes of the tasks, and after each the value the model gives, in the
language-neutral value form. `sce-build/tests/a_view_is_answered_by_its_plan.rs`
replays each case on the reference evaluator and holds it to the model's value,
and a lane replays the same cases against its maintained value. A case the two
disagree on is a reading of the record one of them gets wrong.
"""

from __future__ import annotations

import json
import math
import struct
from fractions import Fraction
from pathlib import Path

CASES = Path("tests/forge/conformance/view_cases.json")

#: The views the model reads, each with its seeds.
SEEDS = {
    "top_tasks.scxml": (151_301, 151_302, 151_303),
    "floating_hours.scxml": (151_311, 151_312, 151_313, 151_314),
}

#: How many changes a case makes.
STEPS = 24


def f32(x: float) -> float:
    """The float32 nearest x, as a double."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


#: The hours a task may have: signed zeros, a subnormal, values whose sum rounded
#: at each addition is not their sum, the infinities and the NaN.
HOURS = (
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    f32(0.1),
    f32(1e30),
    f32(-1e30),
    f32(1.4e-45),
    16777216.0,
    math.inf,
    -math.inf,
    math.nan,
)

#: The titles a task may have, one of them not ASCII.
TITLES = ("plan", "Build", "test", "ship", "\N{LATIN SMALL LETTER E WITH ACUTE}crire")


def total_order(x: float) -> int:
    """The integer whose order is IEEE 754-2019 totalOrder's of x, every NaN the
    one NaN with no sign."""
    if math.isnan(x):
        bits = 0x7FF8_0000_0000_0000
    else:
        bits = struct.unpack("<Q", struct.pack("<d", x))[0]
    signed = bits - (1 << 64) if bits >> 63 else bits
    return signed ^ 0x7FFF_FFFF_FFFF_FFFF if signed < 0 else signed


def real(x: float):
    """A floating number in the value form."""
    if math.isnan(x):
        return "nan"
    if x == math.inf:
        return "inf"
    if x == -math.inf:
        return "-inf"
    if x == 0.0 and math.copysign(1.0, x) < 0:
        return "-0"
    return x


def exact_sum(values: list[float]) -> float:
    """The sum of values kept exactly and rounded once: the NaN where a NaN or
    both infinities are among them, an infinity where one is, and an exact zero
    as +0."""
    if any(math.isnan(v) for v in values):
        return math.nan
    if math.inf in values and -math.inf in values:
        return math.nan
    if math.inf in values:
        return math.inf
    if -math.inf in values:
        return -math.inf
    return float(sum((Fraction(v) for v in values), Fraction(0)))


def top_tasks(tasks: dict) -> dict:
    ordered = sorted(tasks.items(), key=lambda item: (item[1]["due"], item[0]))
    rows = [{"task": key, "title": row["title"], "due": row["due"]} for key, row in ordered]
    return {"rows": rows[:3], "total": len(rows)}


def floating_hours(tasks: dict) -> dict:
    projects: dict[int, list[float]] = {}
    for row in tasks.values():
        projects.setdefault(row["project"], []).append(row["hours"])
    rows = []
    for project, hours in projects.items():
        rows.append(
            {
                "project": project,
                "hours": exact_sum(hours),
                "fewest": min(hours, key=total_order),
                "most": max(hours, key=total_order),
            }
        )
    # The most hours first, by totalOrder, then the key; at most 100 rows.
    rows.sort(key=lambda r: (-total_order(r["hours"]), r["project"]))
    shown = [
        {
            "project": r["project"],
            "hours": real(r["hours"]),
            "fewest": real(r["fewest"]),
            "most": real(r["most"]),
        }
        for r in rows[:100]
    ]
    return {"rows": shown, "total": len(rows)}


MODELS = {"top_tasks.scxml": top_tasks, "floating_hours.scxml": floating_hours}


def task(rng, view: str) -> dict:
    """A task, its fields drawn to reach what the view reads."""
    return {
        "project": rng.between(1, 4),
        "assignee": rng.between(1, 3),
        "open": rng.below(2) == 1,
        "due": rng.between(0, 6) if view == "top_tasks.scxml" else rng.between(0, 100),
        "title": rng.pick(TITLES),
        "points": rng.between(0, 13),
        "hours": rng.pick(HOURS),
        "relations_at": 0,
    }


def form(row: dict) -> dict:
    """A task in the value form."""
    return {**row, "hours": real(row["hours"])}


def case(view: str, seed: int, split_mix) -> dict:
    rng = split_mix(seed)
    tasks: dict[int, dict] = {}
    steps = []
    values = []
    for _ in range(STEPS):
        if tasks and rng.below(4) == 0:
            key = rng.pick(sorted(tasks))
            del tasks[key]
            steps.append({"remove": key})
        else:
            key = rng.between(1, 9)
            tasks[key] = task(rng, view)
            steps.append({"put": {"key": key, "row": form(tasks[key])}})
        values.append(MODELS[view](tasks))
    return {"view": view, "seed": seed, "steps": steps, "values": values}


def validate() -> None:
    """The model's own laws, before it writes anything: a sum rounded once is
    not the sum rounded at each addition, and totalOrder puts -0 before +0 and
    the NaN last."""
    terms = [f32(1e30), 1.0, f32(-1e30)]
    if exact_sum(terms) != 1.0 or (terms[0] + terms[1]) + terms[2] != 0.0:
        raise SystemExit("view_model: the exact sum is not the sum rounded once")
    order = [-math.inf, -1.0, -0.0, 0.0, 1.0, math.inf, math.nan]
    keys = [total_order(x) for x in order]
    if keys != sorted(keys) or len(set(keys)) != len(keys):
        raise SystemExit("view_model: totalOrder is not the order of the record")


def regenerate(split_mix) -> tuple[str, str]:
    """The text of view_cases.json and a report, the seeds drawn by split_mix,
    the generator gen_cases.py draws every case by."""
    validate()
    cases = [case(view, seed, split_mix) for view, seeds in SEEDS.items() for seed in seeds]
    text = json.dumps(
        {
            "about": (
                "Cases of the views of sce-build/tests/fixtures/view/, written by an "
                "independent model (tests/forge/conformance/view_model.py) from a recorded "
                "seed: the steps put and remove tasks, and values[i] is the view's value "
                "after steps[i], in the language-neutral value form (docs/adr/0151, D11)."
            ),
            "cases": cases,
        },
        indent=1,
        ensure_ascii=False,
    )
    return text + "\n", f"view_cases.json: {len(cases)} cases of {STEPS} changes each"
