# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Appendix D as docs/adr/0191 amends it: a parallel state of one region is
entered with its region when its own deep history is taken from inside it.
Python AOT.

The recommendation's computeEntrySet enters a state that is active and was not
exited, or computes the transition's domain again after exitStates recorded a
history; the amended one enters the ancestors of the targets that are not
active, up to the scxml element, and what a history stands for with its
ancestors that are not active. The fixture's header walks the step.

Fixture: ``integration_resources/single_region_deep_history/single_region_deep_history.scxml``.

Regeneration (after fixture or template edit):
  ``scripts/materialize.sh python-integration``
"""
from __future__ import annotations

import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(_HERE))
sys.path.insert(0, str(_HERE.parents[2] / "runtime"))

import single_region_deep_history_sm as _sm  # noqa: E402 — path inserted above
from sce_runtime.engine import _MicrostepHost  # noqa: E402 — path inserted above

_State = _sm.SingleRegionDeepHistoryState
_Event = _sm.SingleRegionDeepHistoryEvent


def test_single_region_deep_history_aot() -> None:
    engine = _sm.create_engine()
    engine.initialize()

    engine.send_event(_Event.E)

    active = engine.active_configuration()
    expected = {_State.P, _State.A, _State.A1}
    assert active == expected, (
        f"after e the configuration is {active}, and Appendix D as docs/adr/0191 "
        f"amends it gives {expected}"
    )
    for state in (_State.A2,):
        assert state not in active, f"{state} is active after e (active: {active})"

    engine.send_event(_Event.CHECK)

    ended = engine.terminal_state
    assert ended == _State.SETTLED, (
        f"`check` did not carry the machine to `settled` (ended in: {ended}). "
        "The document checks the count of each state's entries and lands each clause in a "
        "<final> of its own: failParent (p was not entered again: the recommendation's second "
        "domain, computed after h recorded a1, is a, so the region was entered below a "
        "parallel state left inactive), failRegion (a or a1 was not entered exactly once "
        "more)"
    )


def test_a_state_the_configuration_holds_is_not_added_to_it_again() -> None:
    # docs/adr/0191, D7: the configuration is an ordered set. Entering a state
    # it holds, which no entry set of the amended algorithm asks for, leaves it
    # there once.
    engine = _sm.create_engine()
    engine.initialize()
    _MicrostepHost(engine).enter_state(_State.P, False)
    held = list(engine._configuration)
    assert held.count(_State.P) == 1, f"p is held {held.count(_State.P)} times: {held}"
