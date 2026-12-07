# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A run that ended leaves nothing for the next run its engine starts
(docs/adr/0132).

Appendix D's exitInterpreter ends a run, and what it left is its own: the
events its internal queue still held, the delayed sends it armed, and where it
ended. `Engine.initialize` empties both queues, forgets where the ended run
ended, and begins its macrostep with the whole budget, while the count of
macrosteps stopped at the budget is the engine's over its life. What the start
itself raises while it initialises the datamodel (a `<data>` that fails raises
`error.execution` there) is the new run's own, and the new run takes it.

The Python sibling of the Rust runtime's
`a_new_run_takes_nothing_an_ended_run_left.rs`. This directory is not a fixture
stem: the machine is written by hand, flat::

    boot (initial)  eventless -> idle
    idle            finish -> done, raising leftover on the way
                    leftover -> moved
                    arm -> armed; wait -> waiting; spin -> spin_a
    armed           its exit raises leftover
    waiting         its entry sends leftover a second ahead; finish -> done
    spin_a, spin_b  eventless into each other
    moved
    done (final)
"""

from __future__ import annotations

import sys
from enum import Enum
from pathlib import Path
from typing import Dict, Optional, Sequence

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
    BOOT = "boot"
    IDLE = "idle"
    ARMED = "armed"
    WAITING = "waiting"
    SPIN_A = "spin_a"
    SPIN_B = "spin_b"
    MOVED = "moved"
    DONE = "done"


class _Event(Enum):
    NULL = ""
    FINISH = "finish"
    LEFTOVER = "leftover"
    ARM = "arm"
    WAIT = "wait"
    SPIN = "spin"


_STATE_BY_NAME: Dict[str, _State] = {state.value: state for state in _State}
_EVENT_BY_NAME: Dict[str, _Event] = {event.value: event for event in _Event if event.value}
_DOCUMENT_ORDER: Dict[_State, int] = {state: order for order, state in enumerate(_State)}

#: Each transition by its source and event: its target, and its index.
_TRANSITIONS: Dict[tuple, tuple] = {
    (_State.BOOT, _Event.NULL): (_State.IDLE, 0),
    (_State.IDLE, _Event.FINISH): (_State.DONE, 1),
    (_State.IDLE, _Event.LEFTOVER): (_State.MOVED, 2),
    (_State.IDLE, _Event.ARM): (_State.ARMED, 3),
    (_State.IDLE, _Event.WAIT): (_State.WAITING, 4),
    (_State.IDLE, _Event.SPIN): (_State.SPIN_A, 5),
    (_State.WAITING, _Event.FINISH): (_State.DONE, 6),
    (_State.SPIN_A, _Event.NULL): (_State.SPIN_B, 7),
    (_State.SPIN_B, _Event.NULL): (_State.SPIN_A, 8),
}

#: The one transition whose content runs: idle's finish, which raises leftover.
_FINISH_RAISES = 1


class _NewRunMachine(StatePolicy[_State, _Event]):
    """The machine the module docstring describes. `raise_at_start` has the
    datamodel's initialisation raise leftover."""

    def __init__(self, raise_at_start: bool = False) -> None:
        self._raise_at_start = raise_at_start

    def initial_state(self) -> _State:
        return _State.BOOT

    def get_document_initial_targets(self) -> Sequence[EntryTarget]:
        return (StateTarget(_State.BOOT),)

    def is_final_state(self, state: _State) -> bool:
        return state is _State.DONE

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
        if self._raise_at_start:
            engine.raise_internal(_Event.LEFTOVER)

    def execute_entry_actions(
        self, state: _State, engine: "Engine[_State, _Event]", is_default_entry: bool
    ) -> None:
        if state is _State.WAITING:
            engine.schedule_send(_Event.LEFTOVER, 1_000_000)

    def execute_exit_actions(self, state: _State, engine: "Engine[_State, _Event]") -> None:
        if state is _State.ARMED:
            engine.raise_internal(_Event.LEFTOVER)

    def execute_transition_content(
        self, state: _State, transition_index: int, engine: "Engine[_State, _Event]"
    ) -> None:
        if transition_index == _FINISH_RAISES:
            engine.raise_internal(_Event.LEFTOVER)

    def get_document_order(self, state: _State) -> int:
        return _DOCUMENT_ORDER[state]


def _started(raise_at_start: bool = False) -> "Engine[_State, _Event]":
    """The machine on a script engine of its own, started."""
    script_engine = LuaScriptEngine()
    script_engine.initialize()
    engine: "Engine[_State, _Event]" = Engine(_NewRunMachine(raise_at_start), script_engine)
    engine.initialize()
    return engine


def test_a_new_run_is_delivered_none_of_the_events_an_ended_run_raised() -> None:
    """A run that ended in a top-level final with the event its last transition
    raised still queued leaves that event to no one: started again, the machine
    rests in idle, where leftover would have moved it."""
    engine = _started()
    assert engine.current_state is _State.IDLE, "the start's macrostep takes boot's eventless transition"
    engine.send_event(_Event.FINISH)
    assert engine.terminal_state is _State.DONE, "finish ends the run in the top-level final"

    engine.initialize()
    assert engine.terminal_state is None, "the new run has not ended"
    assert engine.current_state is _State.IDLE, "the new run took the event the ended run raised"

    # The event is one the new run takes when it is its own.
    engine.send_event(_Event.LEFTOVER)
    assert engine.current_state is _State.MOVED


def test_a_new_run_is_delivered_none_of_the_events_a_stopped_runs_exit_raised() -> None:
    """A run the host stops exits armed, whose exit raises leftover with no
    loop left to take it. The next run is delivered none of it."""
    engine = _started()
    engine.send_event(_Event.ARM)
    assert engine.current_state is _State.ARMED

    engine.stop()
    engine.initialize()
    assert engine.current_state is _State.IDLE, "the new run took the event the stopped run's exit raised"


def test_a_new_run_is_delivered_none_of_the_sends_an_ended_run_armed() -> None:
    """A run that ended with a delayed send still waiting leaves it to no one:
    the new run reaches the moment it was due and is not delivered it."""
    engine = _started()
    engine.send_event(_Event.WAIT)
    assert engine.current_state is _State.WAITING
    engine.send_event(_Event.FINISH)
    assert engine.terminal_state is _State.DONE, "finish ends the run with the send still waiting"

    engine.initialize()
    engine.advance_time(2000)
    assert engine.current_state is _State.IDLE, (
        "the new run was delivered the send the ended run armed a second before it ended"
    )


def test_a_new_run_begins_its_macrostep_with_the_whole_budget() -> None:
    """A run stopped inside a macrostep its budget cut short starts again with
    the budget whole: the start's own macrostep takes boot's eventless
    transition, and the count of macrosteps stopped at the budget is kept."""
    engine = _started()
    engine.send_event(_Event.SPIN)
    assert engine.truncated_macrosteps() == 1, "the eventless cycle is stopped at the budget"

    engine.stop()
    engine.initialize()
    assert engine.current_state is _State.IDLE, (
        "the start's macrostep was refused by the budget the stopped run spent"
    )
    assert engine.truncated_macrosteps() == 1, "the count is the engine's over its life"


def test_a_new_run_takes_what_its_own_start_raised() -> None:
    """What a start raises while it initialises the datamodel is that run's own:
    the start empties what an ended run left before the datamodel, so the event
    is taken, at the first start and at a start after a run. The macrostep the
    start begins takes boot's eventless transition and then leftover, which
    moves the machine from idle to moved."""
    engine = _started(raise_at_start=True)
    assert engine.current_state is _State.MOVED, "the first start dropped the event its datamodel raised"

    engine.stop()
    engine.initialize()
    assert engine.current_state is _State.MOVED, (
        "a start after a run dropped the event its own datamodel raised"
    )


def test_a_delay_below_a_millisecond_is_due_at_its_microsecond() -> None:
    """A delay is held to its microsecond from the send to the deadline
    (docs/adr/0134, "Amended 2026-12-08"): a send 300 microseconds ahead is
    not delivered a microsecond before then and is delivered at it, not at the
    next whole millisecond."""
    engine = _started()
    engine.schedule_send(_Event.LEFTOVER, 300)
    assert engine.time_until_next_scheduled_us() == 300
    assert engine.time_until_next_scheduled_ms() == 1, (
        "a wait of 0.3ms is a whole millisecond to a host that counts them"
    )
    engine.advance_time_us(299)
    assert engine.current_state is _State.IDLE, "leftover was delivered a microsecond before its delay"
    engine.advance_time_us(1)
    assert engine.current_state is _State.MOVED, "leftover was not delivered at its delay"
    assert (engine.now_us, engine.now_ms) == (300, 0)
