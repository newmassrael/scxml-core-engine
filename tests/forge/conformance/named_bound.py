# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A bound attribute's value as a document writes it (docs/adr/0077, section 8).

A codec's bound attribute (`sce:max-size`, `max-count`, `max-depth`,
`sce:max-count`, `sce:max-values`) writes a number, or `name=N`: the limit
`name` a build may move the bound by, and the number `N` it is where the
build gives none. A type's bracket writes a named bound the same way
(`bytes[frame_max=64]`). The models read a document as written, with no
limit given, so a named bound is its `N`. Every model reads a bound through
[`bound_number`], so none of them reads one form and refuses the other.
"""

from __future__ import annotations

import re

#: `name=N`, the name held to the bracket's grammar: a letter or `_` first,
#: then letters, digits, `_`, `.` and `-`.
NAMED = re.compile(r"([A-Za-z_][A-Za-z0-9_.\-]*)=([0-9]+)")


def bound_number(text: str) -> int:
    """The number the bound `text` is when a build names no limit: `N` of
    `name=N`, held to at least one and to 32 bits as the parser holds it, or
    the bare number. Raises `ValueError` for any other text."""
    named = NAMED.fullmatch(text.strip())
    if named is None:
        return int(text, 0)
    number = int(named.group(2))
    if not 1 <= number < 1 << 32:
        raise ValueError(f"{text!r} names a bound of {number}, outside 1 to 2^32 - 1")
    return number


def bound_or_none(text: str | None) -> int | None:
    """[`bound_number`] of an attribute that may be absent."""
    return None if text is None else bound_number(text)
