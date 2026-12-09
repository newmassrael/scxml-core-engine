# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Where a ``<send target>`` that names a session by its id goes, on the Python
runtime.

The cases live in ``tests/send_target/session_target_cases.json``, the table
every lane's classifier reads (docs/adr/0214, the amendment of 2026-12-09).
Red if a location is decoded other than as RFC 3986's octets read as UTF-8,
if a location naming no session is taken for some session, or if a written id
is decoded.
"""

from __future__ import annotations

import json
from pathlib import Path

from sce_runtime.send import (
    TARGET_SELF,
    TARGET_SESSION,
    TARGET_UNREACHABLE,
    classify_target,
)

_REPO_ROOT = Path(__file__).resolve().parents[4]
_TABLE = _REPO_ROOT / "tests" / "send_target" / "session_target_cases.json"
_KINDS = {"self": TARGET_SELF, "session": TARGET_SESSION, "unreachable": TARGET_UNREACHABLE}


def test_a_session_target_is_read_as_every_lane_reads_it() -> None:
    assert _TABLE.is_file(), f"cannot read the shared table at {_TABLE}"
    cases = json.loads(_TABLE.read_text(encoding="utf-8"))["cases"]
    # A floor: an empty table would pass every assertion below.
    assert len(cases) >= 20, f"the table lost cases: {len(cases)}"
    for case in cases:
        want = (_KINDS[case["kind"]], case.get("id", ""))
        got = classify_target(case["target"], case["own"])
        assert got == want, f"{case['name']}: {case['target']!r} from {case['own']!r}"
