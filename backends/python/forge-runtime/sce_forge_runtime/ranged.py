# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""An integer held to a range its type declares (docs/adr/0172, D1a): the type a
host answers an input in when the input declares ``sce:range-min`` or
``sce:range-max``, so a number past the range cannot reach the machine.

A subclass of :class:`Ranged` names the range of one input by its two class
attributes, as a subclass of ``BoundedInt`` names the width of one field. A
value of it is made only by its constructor, which checks the range and raises
``ValueError`` for a number outside it, or by :meth:`Ranged.new`, which answers
``None`` for one; an ``int`` cannot change after it is made, so a value of the
class is a number of its range for as long as it lives, and the machine that
reads it checks nothing. Python evaluates nothing before the program runs, so
there is no constructor that refuses a constant outside the range where the
program is written. Mirrors ``RangedU64`` and its siblings of the Rust runtime
and ``SCE::Forge::Ranged`` of the C++ runtime.
"""

from __future__ import annotations

from typing import ClassVar, Optional, Type, TypeVar

R = TypeVar("R", bound="Ranged")


class Ranged(int):
    """An integer within ``[LEAST, MOST]``, both included. This class itself
    holds any unsigned 64-bit number; a subclass names the range of one input.

    Made of an ``int`` alone (a ``bool`` is one); any other type raises
    :class:`TypeError`, as a number of another kind is no integer of the
    input."""

    LEAST: ClassVar[int] = 0
    MOST: ClassVar[int] = (1 << 64) - 1

    def __new__(cls: Type[R], value: int) -> R:
        if not isinstance(value, int):
            raise TypeError(f"{cls.__name__} is made of an int")
        if not cls.holds(value):
            raise ValueError(
                f"{cls.__name__}: {value} lies outside [{cls.LEAST}, {cls.MOST}]"
            )
        return super().__new__(cls, value)

    @classmethod
    def holds(cls, value: int) -> bool:
        """Whether ``value`` lies within the range."""
        return cls.LEAST <= value <= cls.MOST

    @classmethod
    def new(cls: Type[R], value: int) -> Optional[R]:
        """``value`` as a number of the range, or ``None`` for a number
        outside it. Raises :class:`TypeError` for a value that is no
        ``int``."""
        if not isinstance(value, int):
            raise TypeError(f"{cls.__name__} is made of an int")
        return cls(value) if cls.holds(value) else None

    def get(self) -> int:
        """The number, within the range, as a plain ``int``."""
        return int(self)
