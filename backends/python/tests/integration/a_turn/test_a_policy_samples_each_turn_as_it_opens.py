# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A policy is handed each turn's clock reading once, as the turn opens
(docs/adr/0172, D2 and D3).

The start, an event the host hands the machine and a move of the clock are a
turn each, and the policy's `open_turn` is called once for each, with the
reading every deadline of the turn is judged against, before anything of the
turn runs. A call made inside a turn that is open already takes no second
sample. The Python sibling of the Go runtime's
`a_policy_samples_each_turn_as_it_opens_test.go`. This directory is not a
fixture stem: the machine is written by hand, flat::

    idle (initial)  wait -> waiting
    waiting         its entry sends leftover a second ahead; leftover -> idle
"""

from __future__ import annotations

import sys
from enum import Enum
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple, Union

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "runtime"))

from sce_runtime import (  # noqa: E402
    EnabledTransition,
    Engine,
    EntryTarget,
    LuaScriptEngine,
    StatePolicy,
    StateTarget,
)


class _State(Enum):
    IDLE = "idle"
    WAITING = "waiting"


class _Event(Enum):
    NULL = ""
    WAIT = "wait"
    LEFTOVER = "leftover"


_STATE_BY_NAME: Dict[str, _State] = {state.value: state for state in _State}
_EVENT_BY_NAME: Dict[str, _Event] = {event.value: event for event in _Event if event.value}
_DOCUMENT_ORDER: Dict[_State, int] = {state: order for order, state in enumerate(_State)}

#: Each transition by its source and event: its target, and its index.
_TRANSITIONS: Dict[tuple, tuple] = {
    (_State.IDLE, _Event.WAIT): (_State.WAITING, 0),
    (_State.WAITING, _Event.LEFTOVER): (_State.IDLE, 1),
}

#: What the policy was handed, in order: a turn's reading, or the datamodel's
#: initialisation.
_Record = Union[Tuple[str, int], str]


class _TurnMachine(StatePolicy[_State, _Event]):
    """The machine the module docstring describes. `sampling` has it override
    `open_turn` and keep the reading of every turn it was handed."""

    def __init__(self, sampling: bool) -> None:
        self.records: List[_Record] = []
        self._sampling = sampling

    def readings(self) -> List[int]:
        """The reading of every turn the policy was handed, in order."""
        return [record[1] for record in self.records if isinstance(record, tuple)]

    def open_turn(self, now_ms: int) -> None:
        if self._sampling:
            self.records.append(("turn", now_ms))

    def initial_state(self) -> _State:
        return _State.IDLE

    def get_document_initial_targets(self) -> Sequence[EntryTarget]:
        return (StateTarget(_State.IDLE),)

    def is_final_state(self, state: _State) -> bool:
        return False

    def get_parent(self, state: _State) -> Optional[_State]:
        return None

    def get_state_name(self, state: _State) -> str:
        return state.value

    def get_state_from_name(self, name: str) -> Optional[_State]:
        return _STATE_BY_NAME.get(name)

    def get_event_name(self, event: _Event) -> str:
        return event.value

    def get_event_from_name(self, event_name: str) -> Optional[_Event]:
        return _EVENT_BY_NAME.get(event_name)

    def null_event(self) -> _Event:
        return _Event.NULL

    def first_enabled_transition(
        self, state: _State, event: _Event, engine: "Engine[_State, _Event]"
    ) -> Optional[EnabledTransition[_State]]:
        found = _TRANSITIONS.get((state, event))
        if found is None:
            return None
        target, index = found
        return EnabledTransition(
            source=state, targets=(StateTarget(target),), transition_index=index, event=event.value
        )

    def initialize_datamodel(self, engine: "Engine[_State, _Event]") -> None:
        self.records.append("datamodel")

    def execute_entry_actions(
        self, state: _State, engine: "Engine[_State, _Event]", is_default_entry: bool
    ) -> None:
        if state is _State.WAITING:
            engine.schedule_send(_Event.LEFTOVER, 1_000_000)

    def execute_exit_actions(self, state: _State, engine: "Engine[_State, _Event]") -> None:
        pass

    def execute_transition_content(
        self, state: _State, transition_index: int, engine: "Engine[_State, _Event]"
    ) -> None:
        pass

    def get_document_order(self, state: _State) -> int:
        return _DOCUMENT_ORDER[state]


def _started(sampling: bool = True) -> Tuple["Engine[_State, _Event]", _TurnMachine]:
    """The machine on a script engine of its own, started, and its policy."""
    script_engine = LuaScriptEngine()
    script_engine.initialize()
    policy = _TurnMachine(sampling)
    engine: "Engine[_State, _Event]" = Engine(policy, script_engine)
    engine.initialize()
    return engine, policy


def test_a_policy_is_handed_each_turns_reading_once() -> None:
    """The start, a move of the clock, an event and a move that delivers the
    send the event's turn armed are four turns, each sampled once at its own
    reading: the event is handed at the moment the clock was moved to."""
    engine, policy = _started()
    engine.advance_time(40)
    engine.send_event(_Event.WAIT)
    assert engine.current_state is _State.WAITING, "wait moves the machine to waiting"
    engine.advance_time(1000)
    assert engine.current_state is _State.IDLE, "the send waiting armed was delivered at 1040"

    assert policy.readings() == [0, 40, 40, 1040], (
        "one sample as each turn opens, at its reading"
    )


def test_the_start_samples_before_the_datamodel_is_initialised() -> None:
    """The start's turn opens before the datamodel's initialisation, so every
    `<data>` expression of it reads the start's sample."""
    _, policy = _started()
    assert policy.records[:2] == [("turn", 0), "datamodel"], (
        "the datamodel was initialised before the start's turn was sampled"
    )


def test_a_call_inside_an_open_turn_takes_no_second_sample() -> None:
    """An event handed while a turn is open is processed in that turn and reads
    its sample; once the turn is closed, the next event opens a turn of its
    own."""
    engine, policy = _started()
    opened = engine._begin_turn()
    assert opened, "no turn was open, so this call opened one"
    assert not engine._begin_turn(), "a call inside the open turn opened another"
    engine.send_event(_Event.WAIT)
    assert engine.current_state is _State.WAITING
    engine._end_turn(opened)
    assert policy.readings() == [0, 0], "the event inside the open turn took a sample of its own"

    engine.send_event(_Event.LEFTOVER)
    assert engine.current_state is _State.IDLE
    assert policy.readings() == [0, 0, 0], "the event after the turn closed took no sample"


def test_a_sample_that_raises_leaves_no_turn_open() -> None:
    """A policy whose sample raises fails the call that opened the turn, and
    the next call opens a turn of its own and is sampled."""
    engine, policy = _started()

    def refuse(now_ms: int) -> None:
        raise RuntimeError("the host could not answer")

    policy.open_turn = refuse  # type: ignore[method-assign]
    try:
        engine.send_event(_Event.WAIT)
    except RuntimeError:
        pass
    else:
        raise AssertionError("the sample's failure did not reach the call")
    del policy.open_turn
    engine.send_event(_Event.WAIT)
    assert engine.current_state is _State.WAITING, "the event after the failed sample was not taken"
    assert policy.readings() == [0, 0], "the call after the failed sample was not sampled"


def test_a_policy_that_samples_nothing_runs_as_one_that_does() -> None:
    """The default `open_turn` samples nothing, and the machine runs the
    same: the event is taken and the send it armed delivered."""
    engine, policy = _started(sampling=False)
    engine.send_event(_Event.WAIT)
    engine.advance_time(1000)
    assert engine.current_state is _State.IDLE
    assert policy.readings() == [], "a policy that does not sample kept a reading"
