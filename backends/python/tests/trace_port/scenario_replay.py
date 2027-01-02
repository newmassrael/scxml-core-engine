# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The replay of a scenario by the Python lane (docs/adr/0115, D15 and the
converse of D8): what the tests of the turnstile's scenarios and of the
placard's read a scenario with, give a machine its inputs with, and hold the
run to the recorded one with.

The harness gives an input once the machine has taken every step it can, which
is after the step the input names unless the model's environment put it on the
queue in the middle of a macrostep. A macrostep that also sends to its own
external queue after that point would take the two in another order here; the
judge then finds the runs part, which is a defect of this harness to settle, and
not a verdict about the document. A delayed send comes due by the clock moving
to the next deadline, which is the earliest: a scenario in which the model's
time makes a later one due first is one no clock replays, and the judge finds
that too.
That move makes every send of the deadline due at once, where the model may
make them due one at a time with steps between: a `due` input that finds no
send pending was given by the move before it, and gives nothing. Sends of one
deadline the model makes due around another event are a run no clock replays
either.

An input that names a child came to that child from outside the machine's tree
(docs/adr/0261, D5), and reaches it through the router the machine's host gave
it.
"""
from __future__ import annotations

import os
import sys
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType
from typing import Dict, List, Optional

_REPO_ROOT = Path(__file__).resolve().parents[4]
FIXTURES = _REPO_ROOT / "sce-build" / "tests" / "fixtures" / "formal_properties"
sys.path.insert(0, str(_REPO_ROOT / "backends" / "python" / "runtime"))

from sce_runtime import EventMetadata  # noqa: E402
from sce_runtime.child_mesh import MeshCall, MeshRaise  # noqa: E402
from sce_runtime.saved_json import JsonError, JsonNumber, parse_json, write_json  # noqa: E402
from sce_runtime.trace_port import RunTrace  # noqa: E402

# What a scenario's file is named by after its name
# (``sce_build::formal::replay::SCENARIO_SUFFIX``).
_SCENARIO_SUFFIX = ".scenario.json"

# The members of an input of the run trace form, each once, and the one an input
# that came to a child has beside them.
_INPUT_MEMBERS = {"kind", "after", "event", "data"}
_CHILD_MEMBER = "invoke"

# How many rounds a machine is given after an event, before its run is read: a
# child session takes what its parent sent it in one round and what it answers
# may reach the parent in the next. Five is what the scenario replays of every
# backend give a machine, and a round that finds nothing to do takes no step.
_SETTLE_ROUNDS = 5


@dataclass(frozen=True)
class Input:
    """One event the environment put on the external queue during a scenario:
    ``arrive``, from outside, or ``due``, a delayed send come due, ``after``
    the count of steps of the run that were over when it came, from 1, and
    ``data`` the JSON its event carries (docs/adr/0156, D17), one value in the
    saved form, or ``None`` for an event that carries none. ``child`` is the
    path of the child session it came to, the ids of the invokes that started it
    joined by ``/``, or ``None`` for an input that came to the machine."""

    kind: str
    after: int
    event: str
    data: Optional[str]
    child: Optional[str] = None


def _scenario_names(directory: Path, writer: str) -> List[str]:
    """Each scenario in ``directory``, by its name, in the order of the names;
    ``writer`` names the command that writes them."""
    assert directory.is_dir(), (
        f"{directory} is no directory: write the scenarios with `{writer}`"
    )
    return sorted(
        path.name[: -len(_SCENARIO_SUFFIX)]
        for path in directory.iterdir()
        if path.name.endswith(_SCENARIO_SUFFIX) and len(path.name) > len(_SCENARIO_SUFFIX)
    )


def read_inputs(name: str, text: str) -> List[Input]:
    """The inputs of the scenario ``text``, which ``sce_build::run_trace`` reads
    of reference: every other member of the document is read there and stepped
    over here. An input with a member the form does not have, or without one it
    has, is refused rather than replayed in part. The document is read keeping
    each number in the spelling it was written in, so the data an input gives
    its event are delivered as the scenario writes them."""
    try:
        document = parse_json(text)
    except JsonError as refusal:
        raise AssertionError(f"{name}: the scenario is no JSON ({refusal})") from refusal
    assert isinstance(document, dict), f"{name}: the scenario is no JSON object"
    listed = document.get("inputs", [])
    assert isinstance(listed, list), f"{name}: `inputs` is no array"
    inputs: List[Input] = []
    for at, read in enumerate(listed):
        assert isinstance(read, dict) and set(read) - {_CHILD_MEMBER} == _INPUT_MEMBERS, (
            f"{name}: inputs[{at}] is not an object of a `kind`, an `after`, an `event` "
            "and a `data`, and an `invoke` where it came to a child"
        )
        kind, spelled, event, data = read["kind"], read["after"], read["event"], read["data"]
        assert kind in ("arrive", "due"), (
            f"{name}: inputs[{at}] is of the kind {kind!r}, which the form does not have"
        )
        counted = isinstance(spelled, JsonNumber) and spelled.text.isdigit()
        after = int(spelled.text) if counted else 0
        assert after >= 1, (
            f"{name}: inputs[{at}] comes after {spelled!r}, which is no count of steps from 1"
        )
        assert isinstance(event, str) and event, f"{name}: inputs[{at}] names no event"
        child = read.get(_CHILD_MEMBER)
        if _CHILD_MEMBER in read:
            assert kind == "arrive" and isinstance(child, str) and all(child.split("/")), (
                f"{name}: inputs[{at}] is of the kind {kind!r} and names the child {child!r}, "
                "and an event from outside names one by the ids of its invokes"
            )
        inputs.append(Input(kind, after, event, None if data is None else write_json(data), child))
    return inputs


class _Children:
    """The router of each running child of a replayed machine, by the path of the
    ids of the invokes that started it, joined by ``/``."""

    def __init__(self) -> None:
        self._running: Dict[str, "_ChildRouter"] = {}

    def open(self, path: str) -> "_ChildRouter":
        """The router of the child of ``path``, which runs from here on."""
        router = _ChildRouter(self, path)
        self._running[path] = router
        return router

    def deliver(self, path: str, event: str, data: str) -> bool:
        """Hand ``event``, with ``data`` as its ``_event.data``, to the running
        child of ``path``; ``False`` when none runs."""
        router = self._running.get(path)
        if router is None:
            return False
        router.waiting.append(MeshRaise(event, EventMetadata(data=data)))
        return True

    def ended(self, router: "_ChildRouter") -> None:
        if self._running.get(router.path) is router:
            del self._running[router.path]


class _ChildRouter:
    """The router of one child: it hands over what waits for the child, and what
    the child sends reaches nobody, as the model's sends to a peer leave it."""

    def __init__(self, children: _Children, path: str) -> None:
        self._children = children
        self.path = path
        self.waiting: List[MeshCall] = []

    def send(self, _request) -> list:
        return []

    def invoke(self, _event) -> None:
        return None

    def take_calls(self) -> List[MeshCall]:
        taken, self.waiting = self.waiting, []
        return taken

    def detach(self) -> None:
        self._children.ended(self)

    def child_router(self, invoke_id: str, _document: str) -> "_ChildRouter":
        return self._children.open(f"{self.path}/{invoke_id}")


def replay(machine: ModuleType, name: str, inputs: List[Input]) -> RunTrace:
    """The run the trace port is told when ``machine``, a generated module, is
    given ``inputs``, each one that names a child by way of the child's router."""
    trace = RunTrace()
    engine = machine.create_engine()
    engine.set_trace_port(trace.push)
    children = _Children()
    engine.register_child_mesh_routers(lambda invoke_id, _document: children.open(invoke_id))
    engine.initialize()
    for given in inputs:
        told = len(trace.steps)
        assert told >= given.after, (
            f"{name}: the machine took {told} steps, and the model {given.after} "
            f"before `{given.event}` came"
        )
        if given.kind == "arrive":
            # docs/adr/0156, D17: the event carries the data the scenario gives
            # it, the JSON its delivery reads; one that carries none is given
            # none.
            data = "" if given.data is None else given.data
            if given.child is None:
                engine.send_external_by_name(given.event, data)
            else:
                assert children.deliver(given.child, given.event, data), (
                    f"{name}: no child of `{given.child}` is running to be sent `{given.event}`"
                )
            # The macrosteps the event starts, run to their end.
            for _ in range(_SETTLE_ROUNDS):
                engine.advance_time(0)
        else:
            # None pending: the send came due with an earlier one of its
            # deadline, and the steps compared say whether it did.
            wait = engine.time_until_next_scheduled_ms()
            if wait is not None:
                engine.advance_time(wait)
    return trace


def _holds_to_the_recorded_run(path: Path, trace: RunTrace) -> None:
    """Hold ``trace`` to the recorded run at ``path``, or record it again when
    ``UPDATE_EXPECT`` is set."""
    text = trace.to_json()
    if os.environ.get("UPDATE_EXPECT"):
        path.write_bytes(text.encode("utf-8"))
        return
    assert path.is_file(), (
        f"{path} cannot be read: record it with `UPDATE_EXPECT=1 python -m pytest "
        "backends/python/tests/trace_port -k scenario`"
    )
    recorded = path.read_bytes().decode("utf-8")
    assert text == recorded, f"the run of {path} is not the recorded one the replay judge reads"


def each_scenario_is_its_run(machine: ModuleType, directory: Path, writer: str) -> None:
    """Replay each scenario in ``directory`` on ``machine`` and hold its run to the
    recorded one; ``writer`` names how the scenarios are written."""
    names = _scenario_names(directory, writer)
    assert names, f"{directory} holds no scenario: write them with `{writer}`"
    for name in names:
        text = (directory / f"{name}{_SCENARIO_SUFFIX}").read_text(encoding="utf-8")
        trace = replay(machine, name, read_inputs(name, text))
        _holds_to_the_recorded_run(directory / f"{name}.python.json", trace)
