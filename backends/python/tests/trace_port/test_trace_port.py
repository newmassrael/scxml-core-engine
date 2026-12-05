# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The trace port's writer and recorder (docs/adr/0115, D4 and D8), asked of
``sce_runtime.trace_port`` directly.

The twins of the cases of the Rust runtime's ``trace_port`` module and of the
C11 ``c11_unit_trace_port``, with the same steps and the same bytes but the
lane, so the three writers are held to the one run trace format
(``tests/forge/conformance/run_trace.schema.json``) that ``sce-codegen formal
traces`` reads.

This directory is deliberately NOT a fixture stem: these cases hold the writer
to hand-worked answers over no document, and the runs beside them drive
documents other directories generate. ``scripts/gates/w3c-python.sh`` names it
explicitly for that reason.
"""
from __future__ import annotations

import sys
from pathlib import Path
from typing import List

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "runtime"))

from sce_runtime.trace_port import (  # noqa: E402
    LANE,
    TRACE_FORMAT_VERSION,
    Fired,
    Recorder,
    RunTrace,
    StepKind,
    TraceCall,
    TraceStep,
    said_data,
)

# What the steps of `_step` say of their data, as the format writes it
# (docs/adr/0156, D17).
_SAID = (
    ', "datamodel": {"x":1}, "called": [{"name": "beep", "arguments": {"n":2}}, '
    '{"name": "reset", "arguments": null}]'
)


def _step(kind: StepKind) -> TraceStep:
    return TraceStep(
        kind=kind,
        event="go.on",
        data='{"n":1}',
        fired=[Fired("s0", 2)],
        exited=["s01", "s0"],
        entered=["s1"],
        configuration=["s1"],
        outcome="pass",
        datamodel='{"x":1}',
        called=[TraceCall("beep", '{"n":2}'), TraceCall("reset")],
    )


def _bare(kind: StepKind) -> TraceStep:
    """`_step` with nothing said of its data."""
    step = _step(kind)
    step.data = None
    step.datamodel = None
    step.called = []
    return step


def test_the_lane_and_the_version_are_the_formats() -> None:
    assert LANE == "python"
    assert TRACE_FORMAT_VERSION == 2


def test_each_kind_writes_the_fields_the_format_asks_of_it() -> None:
    """Each kind writes the fields the format asks of it, in its order, the data
    of each step among them (docs/adr/0156, D17). Turns red if a field is
    dropped, moved, or written for a kind that has none."""
    assert _step(StepKind.START).to_json() == (
        '{"kind": "start", "entered": ["s1"], "configuration": ["s1"]' + _SAID + "}"
    )
    assert _step(StepKind.EVENTLESS).to_json() == (
        '{"kind": "eventless", "fired": [{"source": "s0", "index": 2}], '
        '"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]' + _SAID + "}"
    )
    assert _step(StepKind.INTERNAL).to_json() == (
        '{"kind": "internal", "event": "go.on", "data": {"n":1}, '
        '"fired": [{"source": "s0", "index": 2}], '
        '"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]' + _SAID + "}"
    )
    assert _step(StepKind.EXTERNAL).to_json() == (
        '{"kind": "external", "event": "go.on", "data": {"n":1}, '
        '"fired": [{"source": "s0", "index": 2}], '
        '"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]' + _SAID + "}"
    )
    assert _step(StepKind.STOP).to_json() == (
        '{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass"' + _SAID + "}"
    )
    unended = _bare(StepKind.STOP)
    unended.outcome = None
    assert unended.to_json() == (
        '{"kind": "stop", "exited": ["s01", "s0"], "outcome": null, '
        '"datamodel": null, "called": []}'
    )
    assert _bare(StepKind.EXTERNAL).to_json() == (
        '{"kind": "external", "event": "go.on", "data": null, '
        '"fired": [{"source": "s0", "index": 2}], '
        '"exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"], '
        '"datamodel": null, "called": []}'
    )


def test_a_step_that_takes_nothing_writes_empty_lists() -> None:
    nothing = TraceStep(StepKind.INTERNAL, "e", configuration=["s0"])
    assert nothing.to_json() == (
        '{"kind": "internal", "event": "e", "data": null, "fired": [], "exited": [], '
        '"entered": [], "configuration": ["s0"], "datamodel": null, "called": []}'
    )


def test_a_trace_is_written_with_its_version_and_lane_one_step_to_a_line() -> None:
    trace = RunTrace()
    assert trace.to_json() == '{\n  "version": 2,\n  "lane": "python",\n  "steps": []\n}\n'
    trace.push(_bare(StepKind.START))
    trace.push(_bare(StepKind.STOP))
    assert trace.to_json() == (
        '{\n  "version": 2,\n  "lane": "python",\n  "steps": [\n    '
        '{"kind": "start", "entered": ["s1"], "configuration": ["s1"], '
        '"datamodel": null, "called": []},\n    '
        '{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass", '
        '"datamodel": null, "called": []}\n  ]\n}\n'
    )
    assert len(trace.steps) == 2


def test_a_name_is_written_as_a_json_string() -> None:
    quoted = TraceStep(StepKind.START, entered=['a"b\\c'])
    assert quoted.to_json() == (
        '{"kind": "start", "entered": ["a\\"b\\\\c"], "configuration": [], '
        '"datamodel": null, "called": []}'
    )


def test_a_recorder_tells_its_port_each_step_once_it_ends() -> None:
    """A recorder tells its port each step once the step ends, with what was
    added between, the calls the step made and the variables it left among
    them, and the configuration only of a step that leaves one."""
    told: List[TraceStep] = []
    recorder = Recorder(told.append)

    recorder.begin(StepKind.INTERNAL, "e", '{"n":3}')
    assert recorder.is_open
    recorder.fired("s0", 1)
    recorder.exited("s0")
    recorder.entered("s1")
    recorder.called("beep", '{"n":2}')
    recorder.called("reset", None)
    assert told == [], "told only once it ends"
    recorder.end(["s1"], "ignored", '{"x":1}')
    assert not recorder.is_open

    recorder.begin(StepKind.STOP)
    recorder.exited("s1")
    recorder.end(["ignored"], "pass")

    assert told == [
        TraceStep(
            kind=StepKind.INTERNAL,
            event="e",
            data='{"n":3}',
            fired=[Fired("s0", 1)],
            exited=["s0"],
            entered=["s1"],
            configuration=["s1"],
            outcome=None,
            datamodel='{"x":1}',
            called=[TraceCall("beep", '{"n":2}'), TraceCall("reset", None)],
        ),
        TraceStep(kind=StepKind.STOP, exited=["s1"], outcome="pass"),
    ]


def test_a_recorder_with_no_step_open_keeps_nothing() -> None:
    """What the engine adds while no step is open is kept nowhere, and an end
    with no step open tells the port nothing."""
    told: List[TraceStep] = []
    recorder = Recorder(told.append)
    recorder.fired("s0", 0)
    recorder.exited("s0")
    recorder.entered("s1")
    recorder.called("beep", None)
    recorder.end(["s1"], None)
    assert not recorder.is_open
    assert told == []

    recorder.begin(StepKind.START)
    recorder.entered("s1")
    recorder.end(["s1"], None)
    assert told == [TraceStep(StepKind.START, entered=["s1"], configuration=["s1"])]


def test_each_step_told_is_the_ports_to_keep() -> None:
    """The recorder opens a new step for each, so a step a port kept does not
    change as the run goes on."""
    told: List[TraceStep] = []
    recorder = Recorder(told.append)
    recorder.begin(StepKind.START)
    recorder.entered("s0")
    recorder.end(["s0"], None)
    recorder.begin(StepKind.EVENTLESS)
    recorder.fired("s0", 0)
    recorder.exited("s0")
    recorder.entered("s1")
    recorder.end(["s1"], None)
    assert told[0] == TraceStep(StepKind.START, entered=["s0"], configuration=["s0"])
    assert told[0] is not told[1]


def test_an_event_step_says_the_data_its_delivery_carried() -> None:
    """docs/adr/0156, D17: an event step says the data its delivery carried, the
    JSON written again as one compact value with each number in the spelling it
    came in, nothing for a delivery that carried nothing or data held as no
    text, and a text that is no JSON as the string it is. Turns red if the data
    are dropped, rewritten into another form, or guessed at."""
    carried = '{ "amount" : 200, "who": "a\\u0062", "total": "18446744073709551615" }'
    assert said_data(carried) == '{"amount":200,"who":"ab","total":"18446744073709551615"}'
    assert said_data("") is None
    assert said_data(None) is None
    assert said_data({"amount": 1}) is None
    assert said_data("not json") == '"not json"'
