# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""What the trace port of a ``sce-static`` machine says of the data at each step
(docs/adr/0156, D17), on the Python lane. The twin of the Rust lane's
``the_trace_port_says_the_datamodel_and_the_calls_of_each_step``
(``backends/rust/tests/tests/static_datamodel.rs``), the C11 lane's
``c11_integration_traced_static_run`` and the Go lane's
``TestATracedStaticRunSaysItsData``, on the same document and the same events,
so the lanes are held to one text of each step. It holds:

- each step's variables, in the form a saved state writes them, an absent
  optional as ``null``;
- each step's calls, each act by its name with its arguments in that form, told
  once and of the step that made it;
- every call still reaches the host, with the arguments the machine computed,
  and a cleared port gives the machine its host back.

The machine is the one ``scripts/materialize.sh python-static-datamodel``
generates from ``sce-build/tests/fixtures/static_datamodel/static_host_call.scxml``.
"""
from __future__ import annotations

import importlib
import sys
from pathlib import Path
from typing import List, Optional

_HERE = Path(__file__).resolve().parent
# The tests directory, so this package is importable by the name it has there.
sys.path.insert(0, str(_HERE.parents[1]))
sys.path.insert(0, str(_HERE.parents[2] / "runtime"))
sys.path.insert(0, str(_HERE.parents[2] / "forge-runtime"))

from sce_runtime.trace_port import RunTrace  # noqa: E402


class _HandedHost:
    """What the machine handed its host, as ``(value...)`` text."""

    def __init__(self) -> None:
        self.calls: List[str] = []

    def show_attempts(self, count: int, exhausted: bool) -> None:
        self.calls.append(f"{count},{str(exhausted).lower()}")

    def show_due(self, day: Optional[int], urgent: Optional[bool]) -> None:
        shown = [
            "none" if value is None else str(value).lower() for value in (day, urgent)
        ]
        self.calls.append(",".join(shown))


def _raise_external(engine, name: str) -> None:
    engine.send_event(engine.policy.get_event_from_name(name))


_WANT = [
    '{"kind": "start", "entered": ["idle"], "configuration": ["idle"], '
    '"datamodel": {"attempts":0,"due":null,"urgent":null}, '
    '"called": [{"name": "showAttempts", "arguments": {"count":0,"exhausted":false}}]}',
    '{"kind": "external", "event": "plan", "data": null, '
    '"fired": [{"source": "idle", "index": 1}], '
    '"exited": [], "entered": [], "configuration": ["idle"], '
    '"datamodel": {"attempts":0,"due":7,"urgent":null}, '
    '"called": [{"name": "showDue", "arguments": {"day":7,"urgent":null}}]}',
    '{"kind": "external", "event": "retry", "data": null, '
    '"fired": [{"source": "idle", "index": 0}], '
    '"exited": ["idle"], "entered": ["idle"], "configuration": ["idle"], '
    '"datamodel": {"attempts":1,"due":7,"urgent":null}, '
    '"called": [{"name": "showAttempts", "arguments": {"count":1,"exhausted":false}}]}',
]


def test_a_traced_static_run_says_its_data() -> None:
    """Each step of a traced run of ``static_host_call`` says the variables it
    left and the calls of the host it made, and the host is handed every call.
    Turns red if a step says no datamodel or another form of it, a call is told
    twice, of another step or not at all, an argument is told in another form,
    or the host the machine calls in place of its own does not hand a call on."""
    host = _HandedHost()
    module = importlib.import_module("integration.static_datamodel.generated.static_host_call_sm")
    engine = module.create_engine(host)
    trace = RunTrace()
    engine.set_trace_port(trace.push)
    engine.initialize()
    for event in ("plan", "retry"):
        _raise_external(engine, event)

    told = [step.to_json() for step in trace.steps]
    assert told == _WANT, told
    handed = ["0,false", "7,none", "1,false"]
    assert host.calls == handed, host.calls

    # A cleared port gives the machine its host back: the host is still handed
    # each call, and no step is told.
    engine.clear_trace_port()
    _raise_external(engine, "escalate")
    assert len(trace.steps) == len(_WANT), "a cleared port was told a step"
    assert host.calls == handed + ["7,true"], host.calls
    assert engine.policy._actions is host, "a cleared port gives the machine its own host"
