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
language-neutral value form. And it writes `view_page_cases.json` of the two
views read by pages (docs/adr/0194, D4):

* `resource_events.scxml`: the events of one resource up to a time, newest
  first and then by their key;
* `resource_names.scxml`: the events of one resource counted by their name,
  most first and then by the name;

each case a sequence of puts and removes of events, each followed by a read of
a page, a walk that reads after the last page's `next` while it goes on, and
the page the model gives. A page is the rows whose seek key is after the key
read, at most the limit and the bound of them, the count of the binding's rows,
and the seek key of the last row read where a row follows it. `sce-build/tests/a_view_is_answered_by_its_plan.rs`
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


PAGE_CASES = Path("tests/forge/conformance/view_page_cases.json")

#: The views read by pages the model reads (docs/adr/0194, D4), each with its
#: seeds.
PAGE_SEEDS = {
    "resource_events.scxml": (194_401, 194_402, 194_403, 194_404),
    "resource_names.scxml": (194_411, 194_412, 194_413),
}

#: The most rows a page of each view holds: its result's bound.
PAGE_BOUNDS = {"resource_events.scxml": 100, "resource_names.scxml": 50}

#: The limits a read asks for: none, a few, and more than the bound.
LIMITS = (0, 1, 1, 2, 2, 3, 200)

RESOURCES = ("r1", "r2")
NAMES = ("open", "read", "write", "close")


def resource_events(events: dict, params: dict) -> list:
    """The events of one resource up to a time, newest first and then by their
    key: the rows of the query with the values in place, in the order, each
    with its seek key."""
    rows = [
        {"id": key, "at": row["at"], "name": row["name"]}
        for key, row in events.items()
        if row["resource"] == params["resource"] and row["at"] <= params["until"]
    ]
    rows.sort(key=lambda r: (-r["at"], r["id"]))
    return [(row, {"at": row["at"], "id": row["id"]}) for row in rows]


def resource_names(events: dict, params: dict) -> list:
    """The events of one resource counted by their name, most first and then by
    the name, each with its seek key."""
    seen: dict[str, int] = {}
    for row in events.values():
        if row["resource"] == params["resource"]:
            seen[row["name"]] = seen.get(row["name"], 0) + 1
    rows = [{"name": name, "seen": count} for name, count in seen.items()]
    rows.sort(key=lambda r: (-r["seen"], r["name"]))
    return [(row, {"seen": row["seen"], "name": row["name"]}) for row in rows]


#: For each view, its rows in the order, and how a seek key is placed in that
#: order: a tuple that sorts as the order does.
PAGE_MODELS = {
    "resource_events.scxml": (resource_events, lambda key: (-key["at"], key["id"])),
    "resource_names.scxml": (resource_names, lambda key: (-key["seen"], key["name"])),
}


def page(view: str, events: dict, read: dict) -> dict:
    """The page `read` of `view` (docs/adr/0194, D4): the rows whose seek key is
    after `after`, the first min(limit, bound) of them; the count of every row
    of the binding; and the seek key of the last row read where a row follows
    it, left out where none does."""
    rows_of, place = PAGE_MODELS[view]
    rows = rows_of(events, read["params"])
    after = read["after"]
    start = 0
    if after is not None:
        start = sum(1 for _, key in rows if place(key) <= place(after))
    shown = rows[start : start + min(read["limit"], PAGE_BOUNDS[view])]
    value = {"rows": [row for row, _ in shown], "total": len(rows)}
    if shown and start + len(shown) < len(rows):
        value["next"] = shown[-1][1]
    return value


def page_case(view: str, seed: int, split_mix) -> dict:
    """A walk of pages over changes: each step puts or removes an event and then
    reads a page, after the last page's `next` while one is and the walk goes
    on, and otherwise the first page of a binding drawn afresh."""
    rng = split_mix(seed)
    events: dict[str, dict] = {}
    steps = []
    values = []
    params = None
    after = None
    for _ in range(STEPS):
        if events and rng.below(5) == 0:
            key = rng.pick(sorted(events))
            del events[key]
            step = {"remove": key}
        else:
            key = f"e{rng.between(1, 12):02d}"
            events[key] = {
                "resource": rng.pick(RESOURCES),
                "at": rng.between(0, 4),
                "name": rng.pick(NAMES),
            }
            step = {"put": {"key": key, "row": dict(events[key])}}
        if after is None or rng.below(6) == 0:
            params = {"resource": rng.pick(RESOURCES)}
            if view == "resource_events.scxml":
                params["until"] = rng.between(2, 4)
            after = None
        read = {"params": dict(params), "after": after, "limit": rng.pick(LIMITS)}
        value = page(view, events, read)
        after = value.get("next")
        steps.append({**step, "read": read})
        values.append(value)
    return {"view": view, "seed": seed, "steps": steps, "values": values}


def validate_pages() -> None:
    """The model's own law of a page, before it writes anything: a walk over
    rows that do not change reads each of them once, in the order, whatever
    the limit."""
    events = {
        f"e{n:02d}": {"resource": "r1", "at": n % 3, "name": NAMES[n % 4]} for n in range(1, 10)
    }
    params = {"resource": "r1", "until": 6}
    whole = [row for row, _ in resource_events(events, params)]
    for limit in (1, 2, 3, 200):
        read_rows = []
        after = None
        while True:
            value = page(
                "resource_events.scxml",
                events,
                {"params": params, "after": after, "limit": limit},
            )
            read_rows.extend(value["rows"])
            after = value.get("next")
            if after is None:
                break
        if read_rows != whole:
            raise SystemExit("view_model: a walk does not read each row once, in the order")


def regenerate_pages(split_mix) -> tuple[str, str]:
    """The text of view_page_cases.json and a report, the seeds drawn by
    split_mix."""
    validate_pages()
    cases = [
        page_case(view, seed, split_mix) for view, seeds in PAGE_SEEDS.items() for seed in seeds
    ]
    text = json.dumps(
        {
            "about": (
                "Cases of the views read by pages of sce-build/tests/fixtures/view/, written "
                "by an independent model (tests/forge/conformance/view_model.py) from a "
                "recorded seed: each step puts or removes an event and then reads a page, "
                "params, after and limit, and values[i] is the page that read answers after "
                "steps[i], in the language-neutral value form (docs/adr/0194, D4)."
            ),
            "cases": cases,
        },
        indent=1,
        ensure_ascii=False,
    )
    return text + "\n", f"view_page_cases.json: {len(cases)} cases of {STEPS} reads each"
