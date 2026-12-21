# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The standard host features (docs/SCE_HOST_FEATURES.md) as a generated Python
machine sees them through the reference host: every scenario of
``tests/host_features/scenarios`` replayed against the machine it names, with
``sce_host_features.ReferenceHost`` registered as the invoker of every standard
type.

A scenario's ``host`` directives set what the host is like before a step; its
``expect.host_invokes`` and ``expect.host_state`` are what the host was asked and
what it holds afterwards. The expected values are derived from the specification,
not observed from the host.

The machines are the ones ``scripts/materialize.sh python-static-datamodel`` generates
into ``generated/`` beside this file.
"""
from __future__ import annotations

import dataclasses
import importlib
import itertools
import json
import re
import sys
from pathlib import Path
from typing import Dict, List, Optional, Sequence

import pytest

_HERE = Path(__file__).resolve().parent
# The tests directory, so this package is importable by the name it has there.
sys.path.insert(0, str(_HERE.parents[1]))
sys.path.insert(0, str(_HERE.parents[2] / "runtime"))
sys.path.insert(0, str(_HERE.parents[2] / "forge-runtime"))
sys.path.insert(0, str(_HERE.parents[2] / "host-features"))

from sce_host_features import (  # noqa: E402 -- paths inserted above
    ANSWERED,
    FAILED,
    HELD,
    REFUSED,
    ExhaustiveProvider,
    HttpRequest,
    HttpResponse,
    Invocation,
    NamedBounds,
    OutcomeClass,
    Reading,
    ReferenceHost,
    ScriptedAnswer,
    ScriptedClock,
    ScriptedProvider,
    TransportFailure,
    Zone,
    serve,
)
from sce_runtime import AnswerSchema, EventMetadata, saved_state_from_json  # noqa: E402

from integration.scenario_bytes import read_scenario, step_wait_us  # noqa: E402 -- paths inserted above

_SCENARIOS = _HERE.parents[4] / "tests" / "host_features" / "scenarios"
_CLASSES = _HERE.parents[4] / "tests" / "host_features" / "model_outcome_classes.json"

#: The request fields a scenario writes as numbers; every other is text.
_INTEGER_FIELDS = ("at_ms", "max_tokens", "temperature_milli")


def _answer_text(answer: dict) -> str:
    """The text a ``model`` answer gives: ``text``, or ``text_repeat`` as a text
    and a count."""
    if "text" in answer:
        return answer["text"]
    text, count = answer["text_repeat"]
    return text * count


def _script_model(provider: ScriptedProvider, d: dict) -> None:
    """Apply a ``model`` directive to the scripted provider: each member it
    names."""
    if "answers" in d:
        provider.answers.clear()
        provider.answers.extend(
            ScriptedAnswer(_answer_text(a), a.get("finish", "stop")) for a in d["answers"]
        )
    if "constrained" in d:
        provider.constrained = d["constrained"]
    if "name" in d:
        provider.name = d["name"]
    if "context" in d:
        provider.context = d["context"]
    if "hold" in d:
        provider.hold = d["hold"]


class _ScriptTransport:
    """Answers what a scenario says and keeps what it was given."""

    def __init__(self) -> None:
        self.answer: Optional[object] = None
        self.set = False
        self.log: List[HttpRequest] = []

    def directive(self, d: dict) -> None:
        self.set = True
        if d.get("hold"):
            self.answer = "hold"
            return
        if "fail" in d:
            self.answer = "fail"
            return
        if "body" in d:
            body = d["body"].encode("utf-8")
        elif "body_hex" in d:
            body = bytes.fromhex(d["body_hex"])
        elif "body_repeat" in d:
            text, count = d["body_repeat"]
            body = (text * count).encode("utf-8")
        else:
            body = b""
        headers = [(name, value) for name, value in d["headers"]]
        self.answer = HttpResponse(d["status"], headers, body)

    def exchange(self, request: HttpRequest):
        self.log.append(request)
        if self.answer == "hold":
            return None
        if self.answer == "fail" or not self.set:
            raise TransportFailure("the transport has no response")
        return self.answer


def _atomic_state(engine) -> str:
    leaves = engine.active_leaves
    if len(leaves) != 1:
        return f"<{len(leaves)} active atomic states>"
    return str(leaves[0])


def _read(policy, readers: Dict[str, str], variable: str):
    if variable in readers:
        return getattr(policy, readers[variable])()
    attribute = "v_" + re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", variable).lower()
    assert hasattr(policy, attribute), f"the machine holds no variable {variable!r}"
    return getattr(policy, attribute)


def _plain(value):
    """``value`` as a scenario writes it: an enum member by its declared name, a
    byte string as its Latin-1 text, a record by the schema's field ids."""
    if hasattr(value, "sce_name"):
        return value.sce_name
    if isinstance(value, bytes):
        return value.decode("latin-1")
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return {f.name: _plain(getattr(value, f.name)) for f in dataclasses.fields(value)}
    return value


def _same(got, want) -> bool:
    """Python says ``True == 1``, which JSON does not; a 64-bit integer is
    written as the text of its digits; a record is held field by field."""
    if isinstance(got, bool) or isinstance(want, bool):
        return isinstance(got, bool) and isinstance(want, bool) and got == want
    if isinstance(got, dict) and isinstance(want, dict):
        return got.keys() == want.keys() and all(_same(got[key], want[key]) for key in want)
    if isinstance(got, int) and isinstance(want, str):
        return str(got) == want
    return got == want


class _Rig:
    def __init__(self) -> None:
        self.clock = ScriptedClock()
        self.transport = _ScriptTransport()
        self.host = ReferenceHost(self.clock, self.transport)
        self.model = ScriptedProvider()
        self.host.set_model_provider(self.model)

    def directives(self, directives: dict) -> None:
        for name, value in directives.items():
            if name == "clock":
                reading, zone = self.clock.reading, self.clock.zone_now
                assert reading is not None and zone is not None
                self.clock.reading = Reading(
                    value.get("utc_ms", reading.utc_ms),
                    value.get("monotonic_ms", reading.monotonic_ms),
                )
                self.clock.zone_now = Zone(
                    value.get("zone_id", zone.id), value.get("utc_offset_s", zone.utc_offset_s)
                )
            elif name == "permission":
                self.host.set_permission(value)
            elif name == "user_decision":
                self.host.set_user_decision(value)
            elif name == "quota":
                self.host.set_quota(value)
            elif name == "fail":
                self.host.set_faults(value)
            elif name == "http":
                self.transport.directive(value)
            elif name == "model":
                _script_model(self.model, value)
            else:
                raise AssertionError(f"`{name}` is not a host directive")

    def starts(self) -> list:
        """What the host was started with since the last step, as a scenario writes
        it: the request as its record, the integer fields as numbers."""
        out = []
        for start in self.host.take_starts():
            request = {
                name: (int(text) if name in _INTEGER_FIELDS else text)
                for name, text in start.params.items()
            }
            out.append({"type": start.operation, "id": start.id, "request": request})
        return out

    def host_state(self, wanted: dict) -> dict:
        state = {}
        for name in wanted:
            if name == "store":
                state[name] = dict(self.host.store_entries())
            elif name == "waiting":
                state[name] = self.host.waiting()
            elif name == "shown":
                state[name] = self.host.shown()
            elif name == "cancelled":
                state[name] = list(self.host.cancelled)
            elif name == "http":
                state[name] = [
                    {
                        "method": r.method,
                        "url": r.url,
                        "headers": [{"name": n, "value": v} for n, v in r.headers],
                        "body": r.body,
                    }
                    for r in self.transport.log
                ]
            else:
                raise AssertionError(f"`{name}` is not host state")
        return state


def replay(machine: str, stem: Optional[str] = None, saved: bool = False) -> None:
    """Replay the scenario ``stem`` (``machine``'s own name when none) against
    ``machine``, the machine the scenario names: a machine whose run ends has one
    scenario a run (the reference harness's cases). With ``saved``, each variable
    is read from the machine's saved state, the text every backend saves alike.

    A step that restores (``restore``) saves the machine, and drives on the one
    restored from the text, served by the same host, after the step's directives
    and before its time and event: the host stands for what a process that stops
    finds again when it starts (its server, its store, its clock), and the restore
    starts each invocation that was running again with ``restarted`` set (SCE
    Accepted Subset §2.15)."""
    stem = stem or machine
    scenario = read_scenario(_SCENARIOS / f"{stem}.json")
    assert scenario["machine"] == machine, f"the scenario {stem} names its machine"
    steps = scenario["steps"]
    assert steps, f"scenario {stem} has no steps, which judges nothing"
    module = importlib.import_module(f"integration.static_datamodel.generated.{machine}_sm")
    engine = module.create_engine()
    rig = _Rig()
    rig.host.set_answer_schemas(getattr(module, "ANSWER_SCHEMAS", ()))
    serve(engine, rig.host)
    engine.initialize()
    policy = engine.policy
    readers = module.SCE_HOST_NAMES["readers"]

    def read(variable: str):
        if saved:
            return json.loads(module.save_at(engine, 0).to_json())["variables"][variable]
        return _plain(_read(policy, readers, variable))

    for n, step in enumerate(steps):
        where = f"{stem} step {n}: {step.get('note', '')}"
        if "host" in step:
            rig.directives(step["host"])
        if step.get("restore") is True:
            text = module.save_at(engine, 0).to_json()
            engine = module.restore(saved_state_from_json(text), wall_now_ms=0)
            serve(engine, rig.host)
            engine.advance_time(0)
            policy = engine.policy
        wait_us = step_wait_us(step)
        if wait_us is not None:
            engine.advance_time_us(wait_us)
        event_name = step.get("event")
        if event_name is not None:
            event = policy.resolve_event_by_name(event_name)
            assert event is not None, f"{where}: the machine's events do not match {event_name!r}"
            data = json.dumps(step["data"]) if "data" in step else ""
            engine.send_event(event, EventMetadata(data=data))
        expect = step["expect"]
        started = rig.starts()
        if "host_invokes" in expect:
            assert started == expect["host_invokes"], f"{where}: what the host was asked: {started!r}"
        if "host_state" in expect:
            got = rig.host_state(expect["host_state"])
            assert got == expect["host_state"], f"{where}: what the host holds: {got!r}"
        if "state" in expect:
            assert _atomic_state(engine) == expect["state"], where
        for variable, want in expect.get("variables", {}).items():
            got = read(variable)
            assert _same(got, want), f"{where}: variable {variable!r} is {got!r}, not {want!r}"


def test_a_machine_asks_the_key_value_store_of_its_host() -> None:
    replay("static_host_kv")


#: Numbers the starts `_invocation` gives, so no two of them are one invocation
#: asked twice.
_starts_given = itertools.count(1)


def _invocation(invoke_id: str) -> Invocation:
    """A start of the ``<invoke>`` `invoke_id` of one session, numbered apart from
    every other start a test makes."""
    return Invocation("session", invoke_id, next(_starts_given))


def test_a_restored_put_if_is_answered_with_the_first_result_of_its_invocation() -> None:
    """docs/adr/0107, D4: a put-if the host carried out, saved before its answer
    was taken, is started again by the restore under the identity it had, and the
    host answers it with the first result rather than judging the store a second
    time; a start the document makes afterwards takes the next number and is an
    operation of its own."""
    module = importlib.import_module("integration.static_datamodel.generated.static_host_kv_sm")
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())

    def published(engine) -> dict:
        return json.loads(module.save_at(engine, 0).to_json())["variables"]

    # The first process: the host writes, and its answer is lost with the process
    # before the machine takes it.
    first = module.create_engine()
    serve(first, host)

    def carried_out(event):
        if event.start is not None:
            params = {name: values[0] for name, values in event.start.params.items() if values}
            invocation = Invocation(
                event.start.session_id, event.start.invoke_id, event.start.start, event.start.incarnation
            )
            host.start("sce-host-kv-put-if", invocation, params)
        return None

    first.register_invoker("sce-host-kv-put-if", carried_out)
    first.initialize()
    put_if = first.policy.resolve_event_by_name("host.kv.put_if.request")
    first.send_event(put_if, EventMetadata(data='{"key":"k","value":"a","expected_version":"0"}'))
    saved = module.save_at(first, 0)
    assert [(h.invoke_id, h.start) for h in saved.host_invokes] == [("putif", 1)]
    assert host.store_entries() == [("k", "a")], "the host wrote once"

    # The second process: the restore starts it again, and the host answers it as
    # it answered the first time, where the store alone would now answer `written`
    # false at version 1.
    second = module.restore(saved_state_from_json(saved.to_json()), wall_now_ms=0)
    serve(second, host)
    second.advance_time(0)
    variables = published(second)
    assert (variables["outcome"], variables["written"], variables["put_version"]) == ("done", True, "1")
    assert host.store_entries() == [("k", "a")], "nothing written twice"

    # A start the document makes now is the second start of `putif`.
    second.send_event(put_if, EventMetadata(data='{"key":"k","value":"b","expected_version":"0"}'))
    variables = published(second)
    assert (variables["written"], variables["put_version"]) == (False, "1")
    starts = host.take_starts()
    assert [(start.id, start.number) for start in starts] == [("putif", 1), ("putif", 1), ("putif", 2)]
    assert {start.session_id for start in starts} == {saved.session_id}


def test_a_put_if_of_another_incarnation_is_an_operation_of_its_own() -> None:
    """docs/adr/0150, D6: a session made again under the id an earlier one had
    holds another incarnation, so its first start of an ``<invoke>`` is not the
    earlier session's repeated and the host judges the store for it; the same
    incarnation, held in another object, is the same identity."""
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    params = {"key": "k", "value": "a", "expected_version": "0"}
    wrote = host.start("sce-host-kv-put-if", Invocation("session", "putif", 1, bytes(range(16))), params)
    assert wrote is not None and json.loads(wrote.data)["written"] is True
    again = host.start("sce-host-kv-put-if", Invocation("session", "putif", 1, bytes(bytearray(range(16)))), params)
    assert again == wrote, "the repeat is answered with the first result"
    for incarnation in (bytes([0xEE] * 16), None):
        other = host.start("sce-host-kv-put-if", Invocation("session", "putif", 1, incarnation), params)
        assert other is not None and json.loads(other.data)["written"] is False, incarnation
    assert host.store_entries() == [("k", "a")]


def test_a_machine_reads_the_clock_of_its_host() -> None:
    replay("static_host_clock")


def test_a_machine_posts_notifications_through_its_host() -> None:
    replay("static_host_notify")


def test_a_machine_makes_an_http_exchange_through_its_host() -> None:
    replay("static_host_http")


def test_a_machine_asks_its_host_for_a_text_under_an_answer_schema() -> None:
    replay("static_host_model")


#: The cases of the reference harness's scenario (docs/adr/0087, section 9.1 item
#: 8), one scenario each: a run of the harness ends at one of its finals, so each
#: case is a run of its own.
_HARNESS_SCENARIOS = (
    "static_model_harness_accepted",
    "static_model_harness_exhausted",
    "static_model_harness_not_offered",
    "static_model_harness_repaired",
    "static_model_harness_timeout",
)

# The scenarios of operations this lane's reference host does not serve: the build
# refuses their machines for Python (docs/adr/0107, D8), so they are not replayed here.
# Signing and sealing (docs/SCE_HOST_FEATURES.md, section 10) is served by Rust and C++.
_NOT_SERVED_HERE = ("static_host_cose",)


def test_the_reference_harness_runs_each_case_of_its_scenario() -> None:
    for stem in _HARNESS_SCENARIOS:
        replay("static_model_harness", stem=stem, saved=True)


def _outcome_class(cls: dict) -> OutcomeClass:
    """What the exhaustive provider answers for a class of the table."""
    end = cls["end"]
    if end == "answer":
        return OutcomeClass(ANSWERED, text=cls["text"], finish=cls["finish"])
    if end == "failure":
        return OutcomeClass(FAILED, code=cls["error"])
    if end == "refusal":
        return OutcomeClass(REFUSED)
    assert end == "hold", f"`{end}` is not an end"
    return OutcomeClass(HELD)


def _run_sequence(table: dict, sequence: Sequence[int]) -> None:
    """Run ``static_host_model`` against the exhaustive provider answering the
    classes ``sequence`` names, one call a class, and hold what the machine
    publishes after each call to what its class says."""
    classes = table["classes"]
    named = [classes[i]["class"] for i in sequence]
    module = importlib.import_module("integration.static_datamodel.generated.static_host_model_sm")
    engine = module.create_engine()
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    host.set_answer_schemas(module.ANSWER_SCHEMAS)
    host.set_model_provider(ExhaustiveProvider([_outcome_class(classes[i]) for i in sequence]))
    serve(engine, host)
    engine.initialize()
    policy = engine.policy
    readers = module.SCE_HOST_NAMES["readers"]
    ask = table["ask"]
    event = policy.resolve_event_by_name(ask["event"])
    leave = policy.resolve_event_by_name(table["leave"])
    assert event is not None and leave is not None, "the machine's events do not match the table's"
    answer = None
    for n, i in enumerate(sequence):
        cls = classes[i]
        engine.send_event(event, EventMetadata(data=json.dumps(ask["data"])))
        then = cls.get("then")
        if then == "advance":
            engine.advance_time(table["deadline_ms"])
        elif then == "leave":
            engine.send_event(leave, EventMetadata(data=""))
        expect = cls["expect"]
        if "answer" in expect:
            answer = expect["answer"]
        at = f"{named}, call {n + 1}"
        assert _atomic_state(engine) == "idle", f"{at}: the machine is not idle"
        for variable in ("outcome", "why", "finish"):
            got = _plain(_read(policy, readers, variable))
            assert _same(got, expect[variable]), f"{at}: {variable!r} is {got!r}"
        got = _plain(_read(policy, readers, "answer"))
        assert _same(got, answer), f"{at}: 'answer' is {got!r}, not {answer!r}"
        assert _read(policy, readers, "calls") == n + 1, f"{at}: 'calls'"


def test_every_sequence_of_outcome_classes_is_read_as_its_classes_say() -> None:
    """The machine around a model is tested exhaustively (docs/adr/0087, section
    9.4): every sequence of outcome classes up to the table's bound, each call
    read as its class says, and every refusal code of the library either reached
    by a class or named as deferred with its reason."""
    table = json.loads(_CLASSES.read_text())
    module = importlib.import_module("integration.static_datamodel.generated.static_host_model_sm")
    assert table["machine"] == "static_host_model"
    assert [s.id for s in module.ANSWER_SCHEMAS][:1] == [table["answer_schema"]]
    count = len(table["classes"])
    bound = table["bound"]
    assert count and bound, "a table that names nothing judges nothing"
    runs = 0
    for length in range(1, bound + 1):
        for sequence in itertools.product(range(count), repeat=length):
            _run_sequence(table, sequence)
            runs += 1
    assert runs == sum(count**k for k in range(1, bound + 1))
    codes = {c["expect"]["why"]["code"] for c in table["classes"] if c["expect"]["why"]}
    codes |= {d["code"] for d in table["deferred"]}
    # The eighteen codes, regexpTooLarge the last (docs/adr/0149, D3).
    assert len(codes) == 18, f"every refusal code is reached or deferred: {sorted(codes)}"


#: The codes of the application's own checks, after the eighteen of the lift its
#: enum repeats (enum_harness_code.scxml), each named for the class that reaches it.
_APPLICATION_CODES = ("notOffered",)


def _host_outcome(cls: dict) -> str:
    """The end of the host operation a class gives a call (docs/adr/0087, section
    9.4): an answer by its ``finish``, a failure by its code, the refusal, and a held
    call, whichever way it is left."""
    end = cls["end"]
    if end == "answer":
        return "answer:" + cls["finish"]
    if end == "failure":
        return cls["error"]
    if end == "refusal":
        return "invalid_argument"
    assert end == "hold", f"`{end}` is not an end"
    return "hold"


def _run_harness(table: dict, sequence: Sequence[int]):
    """Run the reference harness against the exhaustive provider answering the
    classes ``sequence`` names, one call a class: offer it the table's ids, start
    it, and leave each call it holds as the table's harness section says, until it
    ends. Answers the rows the transition observer was told, in order, the calls
    the host was asked to start, the state the run ended in, and the code of each
    refusal the harness kept."""
    classes = table["classes"]
    harness = table["harness"]
    assert harness["then"] == "advance", "a held call of the harness is left by its own deadline"
    module = importlib.import_module("integration.static_datamodel.generated.static_model_harness_sm")
    engine = module.create_engine()
    rows: List[tuple] = []

    def observer(kind, fields) -> None:
        if kind == "transition":
            rows.append((fields["source"], fields["index"]))

    engine.set_observer(observer)
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    host.set_answer_schemas(module.ANSWER_SCHEMAS)
    host.set_model_provider(ExhaustiveProvider([_outcome_class(classes[i]) for i in sequence]))
    serve(engine, host)
    engine.initialize()
    policy = engine.policy
    offer = policy.resolve_event_by_name(harness["offer"])
    start = policy.resolve_event_by_name(harness["start"])
    assert offer is not None and start is not None, "the machine's events do not match the table's"
    for offered in harness["offered"]:
        engine.send_event(offer, EventMetadata(data=json.dumps({"id": offered})))
    engine.send_event(start, EventMetadata(data=json.dumps(harness["data"])))
    waits = 0
    while _atomic_state(engine) not in ("accepted", "gave_up"):
        assert waits <= harness["bound"], f"{sequence}: the run neither ended nor held a call"
        engine.advance_time(harness["deadline_ms"])
        waits += 1
    saved = json.loads(module.save_at(engine, 0).to_json())
    codes = [refusal["code"] for refusal in saved["variables"]["refusals"]]
    return rows, len(host.take_starts()), _atomic_state(engine), codes


def test_every_sequence_of_outcome_classes_takes_every_row_of_the_reference_harness() -> None:
    """The reference harness is tested exhaustively, and its coverage is measured
    (docs/adr/0087, section 9.4 item 1, Landing order item 7): every sequence of
    ``bound`` outcome classes is a run, the transition observer of docs/adr/0089
    tells each row of the emitted transition table the run takes, and the runs
    together take every row of the table, reach every refusal code, and reach every
    host outcome at every call site (a row that enters the state whose invoke is the
    call).

    The harness makes at most ``bound`` calls and the provider answers a call by its
    position alone, so every sequence of fewer classes the harness can consume is a
    prefix of a sequence run here, and none is asked past."""
    table = json.loads(_CLASSES.read_text(encoding="utf-8"))
    harness = table["harness"]
    module = importlib.import_module("integration.static_datamodel.generated.static_model_harness_sm")
    assert harness["machine"] == "static_model_harness"
    assert [s.id for s in module.ANSWER_SCHEMAS][:1] == [table["answer_schema"]]
    classes = table["classes"]
    bound = harness["bound"]
    call = harness["call"]
    assert classes and bound, "a table that names nothing judges nothing"
    rows = {(str(row.from_state), row.index) for row in module.TRANSITIONS}
    sites = {(str(row.from_state), row.index) for row in module.TRANSITIONS if row.targets == call}
    assert sites, f"no row of the table enters `{call}`"
    outcomes = {_host_outcome(cls) for cls in classes}

    taken: set = set()
    codes: set = set()
    reached: set = set()
    runs = 0
    for sequence in itertools.product(range(len(classes)), repeat=bound):
        named = [classes[i]["class"] for i in sequence]
        seen, calls, ended, kept = _run_harness(table, sequence)
        assert ended in ("accepted", "gave_up"), f"{named}: the run ended in {ended!r}, not a final"
        called = [row for row in seen if row in sites]
        assert len(called) == calls <= bound, f"{named}: {calls} calls, {len(called)} by a row that enters {call!r}"
        for site, i in zip(called, sequence):
            reached.add((site, _host_outcome(classes[i])))
        taken.update(seen)
        codes.update(kept)
        runs += 1
    assert runs == len(classes) ** bound, "every sequence was run"

    told_no_row = sorted(f"{s}[{i}]" for s, i in taken - rows)
    assert not told_no_row, f"the observer was told pairs that are no row of the table: {told_no_row}"
    never_taken = sorted(f"{s}[{i}]" for s, i in rows - taken)
    assert not never_taken, f"every row of the harness's transition table is taken; never taken: {never_taken}"

    deferred = {entry["code"] for entry in table["deferred"]}
    expected = {cls["expect"]["why"]["code"] for cls in classes if cls["expect"]["why"]}
    expected |= set(_APPLICATION_CODES) | deferred
    assert len(expected) == 19, f"the eighteen lift codes and the application's own: {sorted(expected)}"
    never_reached = sorted(expected - codes - deferred)
    assert not never_reached, f"every refusal code is reached; never reached: {never_reached}"
    unknown = sorted(codes - expected)
    assert not unknown, f"the harness kept codes no class reaches: {unknown}"

    not_at_every_site = sorted(
        f"{s}[{i}] {outcome}" for (s, i) in sites for outcome in outcomes if ((s, i), outcome) not in reached
    )
    assert not not_at_every_site, (
        f"every host outcome is reached at every call site; never reached: {not_at_every_site}"
    )


def _ask(prompt: str, schema: str = "", max_tokens: str = "8", temperature: str = "0") -> dict:
    return {
        "prompt": prompt,
        "answer_schema": schema,
        "max_tokens": max_tokens,
        "temperature_milli": temperature,
    }


def _model_host(provider) -> ReferenceHost:
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    host.set_answer_schemas([AnswerSchema("urn:sce:schema:answer:1", "{}", 'root ::= "{}"')])
    host.set_model_provider(provider)
    return host


def _fields(outcome) -> dict:
    assert outcome is not None and outcome.kind == "done", outcome
    return json.loads(outcome.data)


def test_a_generation_the_operation_does_not_accept_is_refused_before_the_provider() -> None:
    provider = ScriptedProvider(constrained=True)
    provider.answers.append(ScriptedAnswer("kept"))
    host = _model_host(provider)
    for params in (
        _ask(""),
        _ask("p", max_tokens="0"),
        _ask("p", temperature="2001"),
        _ask("p", schema="urn:sce:schema:other:1"),
    ):
        outcome = host.start("sce-host-model-generate", _invocation("gen"), params)
        assert outcome is not None and outcome.kind == "refuse", params
    kept = _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("abc", "urn:sce:schema:answer:1")))
    assert (kept["text"], kept["constrained"], kept["prompt_tokens"]) == ("kept", True, 3)
    none = _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("p")))
    assert none["error"] == "unavailable"


def test_an_answer_past_its_bound_or_its_context_fails_whole() -> None:
    provider = ScriptedProvider(context=10)
    provider.answers.extend([ScriptedAnswer("a" * 4097), ScriptedAnswer("kept")])
    host = _model_host(provider)
    assert _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("p")))["error"] == "answer_too_large"
    past = _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("abc", max_tokens="8")))
    assert past["error"] == "context_exceeded"
    assert _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("abc", max_tokens="7")))["text"] == "kept"


def test_the_exhaustive_provider_answers_each_class_in_turn() -> None:
    host = _model_host(
        ExhaustiveProvider(
            [
                OutcomeClass(ANSWERED, text="t", finish="length"),
                OutcomeClass(FAILED, code="busy"),
                OutcomeClass(REFUSED),
                OutcomeClass(HELD),
            ]
        )
    )
    answer = _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("p")))
    assert (answer["text"], answer["finish"], answer["model"]) == ("t", "length", "exhaustive")
    assert _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("p")))["error"] == "busy"
    assert host.start("sce-host-model-generate", _invocation("gen"), _ask("p")).kind == "refuse"
    assert host.start("sce-host-model-generate", _invocation("gen"), _ask("p")).kind == "hold"
    assert _fields(host.start("sce-host-model-generate", _invocation("gen"), _ask("p")))["error"] == "unavailable"


def test_every_scenario_of_the_directory_is_replayed_here() -> None:
    names = sorted(p.stem for p in _SCENARIOS.glob("*.json"))
    assert names == sorted(
        [
            "static_host_clock",
            "static_host_http",
            "static_host_kv",
            "static_host_model",
            "static_host_notify",
            *_HARNESS_SCENARIOS,
            *_NOT_SERVED_HERE,
        ]
    )


def test_the_system_clock_answers_a_monotonic_reading_that_does_not_decrease() -> None:
    from sce_host_features import SystemClock

    host = ReferenceHost(SystemClock(), _ScriptTransport())
    last = -1
    for _ in range(50):
        outcome = host.start("sce-host-clock-now", _invocation("now"), {})
        assert outcome is not None
        fields = json.loads(outcome.data)
        assert fields["error"] == ""
        assert int(fields["monotonic_ms"]) >= last
        last = int(fields["monotonic_ms"])
    zone = host.start("sce-host-clock-zone", _invocation("zone"), {})
    assert zone is not None and json.loads(zone.data)["error"] == ""


def test_an_operation_outside_the_standard_set_is_not_served_and_a_nul_key_is_refused() -> None:
    from sce_host_features import REFUSE

    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    assert host.start("x-app-host", _invocation("id"), {}) is None
    refused = host.start("sce-host-kv-get", _invocation("id"), {"key": "a\x00b"})
    assert refused is not None and refused.kind == REFUSE


def test_a_put_if_is_refused_for_a_nul_key_and_for_a_digit_of_another_script() -> None:
    from sce_host_features import REFUSE

    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    nul = host.start("sce-host-kv-put-if", _invocation("putif"), {"key": "a\x00b", "value": "v", "expected_version": "0"})
    assert nul is not None and nul.kind == REFUSE
    # U+0661, ARABIC-INDIC DIGIT ONE, is a digit to `str.isdigit` and to `int`, and
    # not one of the digits 0 to 9 an expected version is written in.
    other = host.start("sce-host-kv-put-if", _invocation("putif"), {"key": "k", "value": "v", "expected_version": "١"})
    assert other is not None and other.kind == REFUSE
    assert host.store_entries() == []


class _Kept:
    """Answers every exchange ``200`` and keeps the method of each request it was
    given, in order."""

    def __init__(self) -> None:
        self.sent: List[str] = []

    def exchange(self, request: HttpRequest):
        self.sent.append(request.method)
        return HttpResponse(200, [], b"done")


def _exchange(method: str, url: str = "https://api.example.com/items") -> Dict[str, str]:
    return {"method": method, "url": url, "headers": "Content-Type: text/plain", "body": "one"}


def test_a_post_or_a_patch_started_again_by_a_restore_is_not_sent_again() -> None:
    """docs/adr/0150, D6: a ``POST`` or a ``PATCH`` started again by a restore may
    follow one the server applied, so it is not sent a second time and completes
    ``outcome_unknown`` with every other field at its zero; a refusal is judged
    first, as for any start."""
    from sce_host_features import DONE, REFUSE

    transport = _Kept()
    host = ReferenceHost(ScriptedClock(), transport)
    for method in ("POST", "PATCH"):
        started = _invocation("fetch")
        sent = host.start("sce-host-http-fetch", started, _exchange(method))
        assert sent is not None and sent.kind == DONE
        assert (json.loads(sent.data)["status"], json.loads(sent.data)["error"]) == (200, "")
        again = host.restart("sce-host-http-fetch", started, _exchange(method))
        assert again is not None and again.kind == DONE
        assert json.loads(again.data) == {"status": 0, "headers": "", "body": "", "error": "outcome_unknown"}
    refused = host.restart("sce-host-http-fetch", _invocation("fetch"), _exchange("POST", "ftp://api.example.com/items"))
    assert refused is not None and refused.kind == REFUSE
    assert transport.sent == ["POST", "PATCH"], "each sent once, by its first start"
    assert len(host.take_starts()) == 5, "every start is recorded"


def test_a_request_of_an_idempotent_method_started_again_by_a_restore_is_sent_again() -> None:
    """docs/adr/0150, D6: a request of an idempotent method (RFC 9110 section
    9.2.2) started again by a restore is sent again, as its first start sent it."""
    for method in ("GET", "HEAD", "PUT", "DELETE", "OPTIONS"):
        transport = _Kept()
        host = ReferenceHost(ScriptedClock(), transport)
        again = host.restart("sce-host-http-fetch", _invocation("fetch"), _exchange(method))
        assert again is not None
        assert (json.loads(again.data)["status"], json.loads(again.data)["error"]) == (200, ""), method
        assert transport.sent == [method]


class _Answering:
    """Answers every exchange ``200`` with the header lines and the body it holds,
    and counts the exchanges it was asked."""

    def __init__(self, headers: List, body: bytes) -> None:
        self.headers = headers
        self.body = body
        self.asked = 0

    def exchange(self, request: HttpRequest):
        self.asked += 1
        return HttpResponse(200, list(self.headers), self.body)


def _get(url: str, headers: str = "", body: str = "") -> Dict[str, str]:
    return {"method": "GET", "url": url, "headers": headers, "body": body}


def test_a_build_moves_the_http_bounds_and_the_host_judges_by_them() -> None:
    """docs/adr/0150, D1: a host judges an exchange by the named bounds of its
    records as the build of its machine resolved them, given as ``NamedBounds``,
    in place of numbers of its own. A body of 20000 bytes, past the library's
    ``http_response_body`` of 16384, fails ``response_too_large`` at the library's
    numbers and is answered whole by a host given 65536; so are header lines past
    ``http_response_headers``; and a request past ``http_url``,
    ``http_request_headers`` or ``http_request_body`` is refused at the library's
    numbers and sent at the moved ones."""
    from sce_host_features import REFUSE

    url = "https://api.example.com/items"
    body = b"b" * 20000
    body_moved = NamedBounds(http_response_body=65536)

    library = ReferenceHost(ScriptedClock(), _Answering([], body))
    assert _fields(library.start("sce-host-http-fetch", _invocation("fetch"), _get(url)))["error"] == "response_too_large"
    moved = ReferenceHost(ScriptedClock(), _Answering([], body))
    moved.set_named_bounds(body_moved)
    answered = _fields(moved.start("sce-host-http-fetch", _invocation("fetch"), _get(url)))
    assert (answered["error"], answered["status"], answered["body"]) == ("", 200, body.decode())

    # Header lines of 5008 bytes, past the library's 4096.
    line = [("X-Long", "v" * 5000)]
    library = ReferenceHost(ScriptedClock(), _Answering(line, body))
    library.set_named_bounds(body_moved)
    assert _fields(library.start("sce-host-http-fetch", _invocation("fetch"), _get(url)))["error"] == "response_too_large"
    moved = ReferenceHost(ScriptedClock(), _Answering(line, body))
    moved.set_named_bounds(dataclasses.replace(body_moved, http_response_headers=8192))
    answered = _fields(moved.start("sce-host-http-fetch", _invocation("fetch"), _get(url)))
    assert answered["error"] == ""
    assert len(answered["headers"]) == len("x-long: ") + 5000

    # A request one byte past each of its three bounds.
    requests = [
        (_get(url + "?q=" + "u" * (2049 - len(url) - 3)), NamedBounds(http_url=4096)),
        (_get(url, headers="X-Long: " + "h" * (2049 - len("X-Long: "))), NamedBounds(http_request_headers=4096)),
        (_get(url, body="r" * 16385), NamedBounds(http_request_body=32768)),
    ]
    for request, bounds in requests:
        refusing = _Answering([], b"done")
        library = ReferenceHost(ScriptedClock(), refusing)
        refused = library.start("sce-host-http-fetch", _invocation("fetch"), request)
        assert refused is not None and refused.kind == REFUSE, bounds
        assert refusing.asked == 0, bounds
        sending = _Answering([], b"done")
        moved = ReferenceHost(ScriptedClock(), sending)
        moved.set_named_bounds(bounds)
        assert _fields(moved.start("sce-host-http-fetch", _invocation("fetch"), request))["error"] == "", bounds
        assert sending.asked == 1, bounds


def test_keys_are_ordered_by_their_utf8_bytes() -> None:
    host = ReferenceHost(ScriptedClock(), _ScriptTransport())
    for key in ("～", "\U0001f600"):
        host.start("sce-host-kv-put", _invocation("put"), {"key": key, "value": "v"})
    walk = host.start("sce-host-kv-next-key", _invocation("walk"), {"after": "", "prefix": ""})
    assert walk is not None and json.loads(walk.data)["key"] == "～"


def test_the_http_transport_carries_an_exchange_to_a_local_server() -> None:
    """The transport over the standard library's client: a local server answers,
    the host carries the request's headers and body to it, follows no redirect,
    and gives the response's fields in the order they were received."""
    import threading
    from http.server import BaseHTTPRequestHandler, HTTPServer

    from sce_host_features import HttpTransport, SystemClock

    seen: dict = {}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args) -> None:  # noqa: D401 -- silence
            pass

        def _answer(self) -> None:
            length = int(self.headers.get("Content-Length", "0") or "0")
            seen["body"] = self.rfile.read(length).decode("utf-8") if length else ""
            seen["trace"] = self.headers.get("X-Trace")
            seen["method"] = self.command
            if self.path == "/moved":
                self.send_response(301)
                self.send_header("Location", "/elsewhere")
                self.send_header("Content-Length", "0")
                self.end_headers()
            elif self.path == "/missing":
                self.send_response(404)
                self.send_header("Content-Length", "0")
                self.end_headers()
            else:
                self.send_response(201)
                self.send_header("X-Second", "2")
                self.send_header("X-First", "1")
                self.send_header("Content-Length", "4")
                self.end_headers()
                self.wfile.write(b"made")

        do_GET = do_POST = _answer

    server = HTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        base = f"http://127.0.0.1:{server.server_address[1]}"
        host = ReferenceHost(SystemClock(), HttpTransport())

        def fetch(method: str, path: str, headers: str = "", body: str = "") -> dict:
            outcome = host.start(
                "sce-host-http-fetch",
                _invocation("fetch"),
                {"method": method, "url": base + path, "headers": headers, "body": body},
            )
            assert outcome is not None
            return json.loads(outcome.data)

        made = fetch("POST", "/items", "X-Trace: 7\nContent-Type: text/plain", "payload")
        assert (made["error"], made["status"], made["body"]) == ("", 201, "made")
        names = [line.split(":")[0] for line in made["headers"].split("\n")]
        assert names.index("x-second") < names.index("x-first"), made["headers"]
        assert seen == {"body": "payload", "trace": "7", "method": "POST"}

        moved = fetch("GET", "/moved")
        assert moved["status"] == 301 and "location: /elsewhere" in moved["headers"]
        assert fetch("GET", "/missing")["status"] == 404
    finally:
        server.shutdown()
        server.server_close()
    assert fetch("GET", "/items")["error"] == "network"
