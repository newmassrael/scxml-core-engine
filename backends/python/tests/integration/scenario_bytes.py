# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A replay scenario as the Python replays read it (docs/SCE_ACCEPTED_SUBSET.md
§2.18, "A replay scenario"; sce-build/crates/emit/src/scenario_replay.rs).

A byte string is written ``{"hex": "<digits>"}``, two hexadecimal digits a
byte, either case, and a machine's wire writes one as the text of its bytes,
each byte the character of that code point: a scenario is read into that
spelling as it is read, every value but its ``deployment``, which is the text
of a configuration file and is handed to the machine's reader as it is. A
replay then hands a step's data to the machine, and compares what it holds, as
the wire writes them, with no type in hand. A step's wait is read as its
microseconds, whichever member states it (``step_wait_us``). Shared by the
replays of the static scenarios and of the host feature scenarios.
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Optional

_HEX_DIGITS = frozenset("0123456789abcdefABCDEF")


def wire_text(digits: str) -> str:
    """The wire's text of the bytes ``digits`` writes, two hexadecimal digits a
    byte. Digits that are not two a byte are refused: the vocabulary refuses
    the scenario (``bytes-hex``), and a replay that went on would hold the
    machine to a value nobody meant."""
    if len(digits) % 2 != 0:
        raise ValueError(f"a byte string's hex is two digits a byte, and {digits!r} is an odd number of digits")
    if not set(digits) <= _HEX_DIGITS:
        raise ValueError(f"{digits!r} holds a pair that is no hexadecimal byte")
    return bytes.fromhex(digits).decode("latin-1")


def bytes_as_wire(value):
    """``value`` with every byte string in it, an object whose one member is
    ``hex``, written as the machine's wire writes one (``wire_text``)."""
    if isinstance(value, dict):
        if len(value) == 1 and "hex" in value:
            digits = value["hex"]
            if not isinstance(digits, str):
                raise ValueError("a byte string's hex is a text of hexadecimal digits")
            return wire_text(digits)
        return {key: bytes_as_wire(member) for key, member in value.items()}
    if isinstance(value, list):
        return [bytes_as_wire(item) for item in value]
    return value


def as_replayed(scenario: dict) -> dict:
    """``scenario`` as a replay reads it: every byte string it states outside
    its ``deployment`` written as the machine's wire writes one."""
    return {key: member if key == "deployment" else bytes_as_wire(member) for key, member in scenario.items()}


def step_wait_us(step: dict) -> Optional[int]:
    """The microseconds ``step`` moves its machine's clock on by, or ``None``
    for a step that moves no time: its ``advance_us``, or its ``advance_ms`` a
    thousand to one (docs/adr/0134). A step states its wait once, so one that
    states both members is refused."""
    if "advance_ms" in step and "advance_us" in step:
        raise ValueError("the step states its wait twice, as advance_ms and as advance_us")
    if "advance_us" in step:
        return step["advance_us"]
    if "advance_ms" in step:
        return step["advance_ms"] * 1000
    return None


def read_scenario(path: Path) -> dict:
    """The scenario of the file ``path``, read as a replay reads it."""
    return as_replayed(json.loads(path.read_text(encoding="utf-8")))
