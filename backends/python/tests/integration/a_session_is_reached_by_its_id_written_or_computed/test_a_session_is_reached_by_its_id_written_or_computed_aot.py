# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""W3C SCXML C.1: a session is reached by its id, written or computed — Python AOT.

A target that names a session by its id, `#_scxml_<id>` or a published
`sce://scxml/<id>`, reaches the sender, its parent or a running child, read
by one function whether it is written in `target` or computed by
`targetexpr`; any other session, a location naming no session and an invoke
id are error.communication (docs/adr/0214, the amendment of 2026-12-09).

Fixture: ``integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml``.

Regeneration (after fixture or template edit):
  ``scripts/materialize.sh python-integration``
"""
from __future__ import annotations

import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(_HERE))
sys.path.insert(0, str(_HERE.parents[2] / "runtime"))

import a_session_is_reached_by_its_id_written_or_computed_sm as _sm  # noqa: E402 — path inserted above

_State = _sm.ASessionIsReachedByItsIdWrittenOrComputedState


def test_a_session_is_reached_by_its_id_written_or_computed() -> None:
    engine = _sm.create_engine()
    engine.initialize()
    elapsed = 0
    while not engine.reached_final and elapsed < 1000:
        engine.advance_time(10)
        elapsed += 10

    p = engine.policy
    assert engine.terminal_state == _State.DONE, "the run must end in `done`"
    observed = {
        "selfBare": (p.self_bare(), 1),
        "selfNamed": (p.self_named(), 1),
        "selfLocated": (p.self_located(), 1),
        "parentNamed": (p.parent_named(), 1),
        "parentLocated": (p.parent_located(), 1),
        "childLocated": (p.child_located(), 1),
        "siblingRefused": (p.sibling_refused(), 1),
        "siblingReached": (p.sibling_reached(), 0),
        "commErrors": (p.comm_errors(), 6),
        "afterMissing": (p.after_missing(), 0),
        "afterMissingLocated": (p.after_missing_located(), 0),
        "afterNonAscii": (p.after_non_ascii(), 0),
        "afterNotText": (p.after_not_text(), 0),
        "afterBarePrefix": (p.after_bare_prefix(), 0),
        "afterInvokeName": (p.after_invoke_name(), 0),
    }
    wrong = {name: got for name, (got, want) in observed.items() if got != want}
    assert not wrong, f"observed {wrong}, want { {n: w for n, (_, w) in observed.items()} }"
