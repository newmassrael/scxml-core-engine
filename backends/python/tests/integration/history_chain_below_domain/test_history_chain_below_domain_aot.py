# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Appendix D as docs/adr/0191 amends it: a deep history standing for another
history enters none of the active ancestors of what it stands for. Python AOT.

The recommendation's computeEntrySet enters a state that is active and was not
exited, or computes the transition's domain again after exitStates recorded a
history; the amended one enters the ancestors of the targets that are not
active, up to the scxml element, and what a history stands for with its
ancestors that are not active. The fixture's header walks the step.

Fixture: ``integration_resources/history_chain_below_domain/history_chain_below_domain.scxml``.

Regeneration (after fixture or template edit):
  ``scripts/materialize.sh python-integration``
"""
from __future__ import annotations

import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(_HERE))
sys.path.insert(0, str(_HERE.parents[2] / "runtime"))

import history_chain_below_domain_sm as _sm  # noqa: E402 — path inserted above

_State = _sm.HistoryChainBelowDomainState
_Event = _sm.HistoryChainBelowDomainEvent


def test_history_chain_below_domain_aot() -> None:
    engine = _sm.create_engine()
    engine.initialize()

    engine.send_event(_Event.F)
    engine.send_event(_Event.G)
    engine.send_event(_Event.E)

    active = engine.active_configuration()
    expected = {_State.Z, _State.P, _State.A, _State.A1, _State.R, _State.B2}
    assert active == expected, (
        f"after f, g, e the configuration is {active}, and Appendix D as docs/adr/0191 "
        f"amends it gives {expected}"
    )
    for state in (_State.A2, _State.B1):
        assert state not in active, f"{state} is active after f, g, e (active: {active})"

    engine.send_event(_Event.CHECK)

    ended = engine.terminal_state
    assert ended == _State.SETTLED, (
        f"`check` did not carry the machine to `settled` (ended in: {ended}). "
        "The document checks the count of each state's entries and lands each clause in a "
        "<final> of its own: failEnteredAgain (a state was entered while it was active), "
        "failRefilled (B1 was entered again by the fill of a region that was active), "
        "failTarget (A1 was not entered exactly twice), failSteps (A2 or B2 was not entered "
        "exactly once)"
    )
