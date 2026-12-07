# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A saved due is a wall-clock millisecond while the engine's clock counts
microseconds (docs/adr/0134, "Amended 2026-12-08"): the wait left is rounded
up to the next whole millisecond when it is saved, so a restored machine
delivers no send before its delay, and a due is armed again as the
microseconds its milliseconds are.
"""

from __future__ import annotations

from sce_runtime.saved_engine import _due_on


def test_a_wait_below_a_millisecond_is_saved_as_the_next_whole_one() -> None:
    assert _due_on(1000, 3000, 5300) == 1003
    assert _due_on(1000, 3000, 5000) == 1002
    assert _due_on(1000, 3000, 2000) == 1000
