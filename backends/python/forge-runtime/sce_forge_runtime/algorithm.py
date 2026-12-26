# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The integer arithmetic contract's runtime half — SCE_FORGE.md §3.4.1.

An algorithm that declares ``<sce:return may-fail="true">`` raises
:class:`AlgorithmFailure` in place of a value, and the generator lowers each
of its integer ``+ - * / %`` and unary ``-`` to a method of the declared
width (``I32.add(a, b)``). Python's integers do not overflow, so without this
an ``int32`` sum past 2**31 - 1 would simply be a larger number — the one
backend that agrees with no other. A method computes the operation exactly,
then holds the result to its width: an overflow (a signed ``MIN / -1`` or
``MIN % -1`` included, which is one) and a division by zero raise.

The exception is Python's failure channel: it leaves the algorithm and reaches
the caller by itself, so the generated body needs nothing after a statement.

The same widths carry the operations that do not fail (docs/adr/0063), which
an author names where they are written (``wrappingSub(now, start)``) and the
generator lowers to ``U32.wrapping_sub(a, b)`` in any forge expression, of an
algorithm (``may-fail`` or not), another kind or a ``sce-static`` machine.
Each computes the exact result and brings it into the
width by its rule: the value congruent to it modulo ``2**W`` (two's complement
for a signed width), or the nearer bound when it lies past one. Neither raises.
"""

from __future__ import annotations

import copy
import dataclasses
import enum
import math
import struct


class AlgorithmError(enum.Enum):
    """Why a may-fail algorithm has no value to return."""

    OVERFLOW = "overflow"
    DIVIDE_BY_ZERO = "divide-by-zero"
    # An append past the declared bound of a list or of the byte string or the
    # text an algorithm builds (``append``, ``append_bytes``, ``append_text``,
    # ``append_code_point``), or a string past the bound of the variable it is
    # put in or of the return it is handed back by (``bounded``). The failure
    # has one name on every backend (SCE_FORGE.md §4.12).
    CAPACITY_EXCEEDED = "capacity-exceeded"
    # A `<sce:require>` precondition that does not hold: an input outside the
    # algorithm's domain.
    PRECONDITION = "precondition"
    # An index below 0 or not below its collection's length, or a code point
    # appended to a text that is no Unicode scalar value (docs/adr/0184, D3).
    OUT_OF_RANGE = "out-of-range"
    # A text made a regular expression (``regexp(t)``, docs/adr/0149, D3) that
    # is no I-Regexp: RFC 9485's grammar stops in it.
    INVALID_REGEXP = "invalid-regexp"
    # A text made a regular expression that is an I-Regexp whose Thompson
    # automaton has more states than the build's ``regexp_nfa_states``.
    REGEXP_TOO_LARGE = "regexp-too-large"

    @property
    def contract_name(self) -> str:
        """The failure's name in the contract — the spelling every backend shares."""
        return self.value


class AlgorithmFailure(Exception):
    """Raised by a may-fail algorithm in place of a value."""

    def __init__(self, error: AlgorithmError) -> None:
        super().__init__(error.contract_name)
        self.error = error


class _Width:
    """The checked, wrapping and saturating operations of one SCE integer
    width, the type that holds ``[lo, hi]``."""

    def __init__(self, lo: int, hi: int) -> None:
        self.lo = lo
        self.hi = hi
        self.bits = (hi - lo).bit_length()

    def _fit(self, v: int) -> int:
        if v < self.lo or v > self.hi:
            raise AlgorithmFailure(AlgorithmError.OVERFLOW)
        return v

    def _wrap(self, e: int) -> int:
        """The value of the width congruent to ``e`` modulo ``2**W``. Python's
        ``%`` by a positive modulus is never negative, so the offset from
        ``lo`` lands in ``[0, 2**W)`` whatever the sign of ``e``."""
        return (e - self.lo) % (self.hi - self.lo + 1) + self.lo

    def _saturate(self, e: int) -> int:
        """``e``, or the bound of the width it lies past."""
        return max(self.lo, min(self.hi, e))

    def add(self, a: int, b: int) -> int:
        return self._fit(a + b)

    def sub(self, a: int, b: int) -> int:
        return self._fit(a - b)

    def mul(self, a: int, b: int) -> int:
        return self._fit(a * b)

    def div(self, a: int, b: int) -> int:
        """Truncated toward zero, as every backend divides — Python's ``//``
        rounds toward -inf, so the quotient is taken from the magnitudes."""
        if b == 0:
            raise AlgorithmFailure(AlgorithmError.DIVIDE_BY_ZERO)
        q = abs(a) // abs(b)
        return self._fit(q if (a < 0) == (b < 0) else -q)

    def rem(self, a: int, b: int) -> int:
        """The sign of the dividend. A remainder whose quotient overflows has
        no value either: ``MIN % -1`` fails as ``MIN / -1`` does."""
        q = self.div(a, b)
        return a - q * b

    def neg(self, a: int) -> int:
        return self._fit(-a)

    def wrapping_add(self, a: int, b: int) -> int:
        return self._wrap(a + b)

    def wrapping_sub(self, a: int, b: int) -> int:
        return self._wrap(a - b)

    def wrapping_mul(self, a: int, b: int) -> int:
        return self._wrap(a * b)

    def wrapping_neg(self, a: int) -> int:
        """``MIN`` for a signed ``MIN``, and ``2**W - a`` for an unsigned
        ``a`` other than 0."""
        return self._wrap(-a)

    def saturating_add(self, a: int, b: int) -> int:
        return self._saturate(a + b)

    def saturating_sub(self, a: int, b: int) -> int:
        return self._saturate(a - b)

    def saturating_mul(self, a: int, b: int) -> int:
        return self._saturate(a * b)

    def saturating_neg(self, a: int) -> int:
        """``MAX`` for a signed ``MIN``. Of an unsigned width it is 0 for every
        input, which the build refuses where it is written (docs/adr/0063,
        section 2); the method follows the definition there all the same."""
        return self._saturate(-a)

    def narrow(self, v: int) -> int:
        """A value stored where this width is declared: the same value, or an
        overflow when the width cannot hold it — never a wrapped one."""
        return self._fit(v)

    # A shift (SCE_FORGE.md §3.4.1, "The width of a shift"): for a count ``n``
    # at least 0, the exact result reduced to the width. Python's own ``>>`` is
    # that already for a value of the width (the floor of ``a / 2**n``), and
    # the generator writes it; a left shift is made here, where a count at or
    # past the width is 0 without first making ``a * 2**n`` whole, and so is a
    # logical shift, of the width's unsigned bits. A count below 0 raises
    # ``ValueError`` in the operator; the checked shifts raise out of range.

    def wrapping_shl(self, a: int, n: int) -> int:
        """``a * 2**n`` reduced to the width, 0 from a count at the width."""
        if n >= self.bits:
            return 0
        return self._wrap(a << n)

    def wrapping_ushr(self, a: int, n: int) -> int:
        """The floor of ``u / 2**n``, ``u`` the width's unsigned bits of
        ``a``, read back at the width: 0 from a count at the width."""
        if n >= self.bits:
            return 0
        return self._wrap((a % (1 << self.bits)) >> n)

    def _places(self, n: int) -> int:
        if n < 0:
            raise AlgorithmFailure(AlgorithmError.OUT_OF_RANGE)
        return n

    def shl(self, a: int, n: int) -> int:
        """``a << n`` of a ``may-fail`` body: out of range for a count below 0."""
        return self.wrapping_shl(a, self._places(n))

    def shr(self, a: int, n: int) -> int:
        """``a >> n`` of a ``may-fail`` body: out of range for a count below 0."""
        return a >> self._places(n)

    def ushr(self, a: int, n: int) -> int:
        """``a >>> n`` of a ``may-fail`` body: out of range for a count below 0."""
        return self.wrapping_ushr(a, self._places(n))


I8 = _Width(-(2**7), 2**7 - 1)
I16 = _Width(-(2**15), 2**15 - 1)
I32 = _Width(-(2**31), 2**31 - 1)
I64 = _Width(-(2**63), 2**63 - 1)
U8 = _Width(0, 2**8 - 1)
U16 = _Width(0, 2**16 - 1)
U32 = _Width(0, 2**32 - 1)
U64 = _Width(0, 2**64 - 1)


def at(xs, i: int):
    """The element of ``xs`` at ``i``, or an out-of-range failure when ``i``
    is below 0 or not below ``len(xs)``. Python reads a negative index from
    the end, which no other backend does, so it is refused before it reaches
    the subscript."""
    if i < 0 or i >= len(xs):
        raise AlgorithmFailure(AlgorithmError.OUT_OF_RANGE)
    return xs[i]


def is_scalar(code_point: int) -> bool:
    """Whether ``code_point`` is a Unicode scalar value: no surrogate
    (U+D800..U+DFFF) and not past U+10FFFF (The Unicode Standard, chapter 3,
    D76)."""
    return 0 <= code_point < 0xD800 or 0xDFFF < code_point <= 0x10FFFF


def append_bytes(buffer: bytearray, capacity: int, data: bytes) -> None:
    """``data`` appended to ``buffer``, the byte string or the text an algorithm
    builds of at most ``capacity`` bytes, where it has room for all of it; a
    capacity failure raised with nothing appended where it has not
    (SCE_FORGE.md §4.12). The bound is part of the type of what is built, so the
    append fails here where a bounded backend's would, though a ``bytearray``
    could grow."""
    if len(data) > capacity - len(buffer):
        raise AlgorithmFailure(AlgorithmError.CAPACITY_EXCEEDED)
    buffer.extend(data)


def append_text(buffer: bytearray, capacity: int, text: str) -> None:
    """The UTF-8 bytes of ``text`` appended to ``buffer`` as
    :func:`append_bytes` appends a byte string's."""
    append_bytes(buffer, capacity, text.encode("utf-8"))


def append_code_point(text: bytearray, capacity: int, code_point: int) -> None:
    """The UTF-8 bytes of ``code_point``, one to four, appended to ``text`` as
    :func:`append_bytes` appends a byte string's: what an append of a code point
    to a text buffer writes (docs/adr/0184, D3). A code point that is no scalar
    value raises an out-of-range failure with nothing appended; a body that does
    not declare may-fail appends only one the build proved a scalar value, so
    there the capacity failure is the only one."""
    if not is_scalar(code_point):
        raise AlgorithmFailure(AlgorithmError.OUT_OF_RANGE)
    append_text(text, capacity, chr(code_point))


def append(items: list | bytearray, capacity: int, value) -> None:
    """``value`` appended to ``items``, an algorithm's list, or the byte string
    it builds, of at most ``capacity`` elements, where it has room for it; a
    capacity failure raised with nothing appended where it holds ``capacity``
    already (SCE_FORGE.md §4.12). The list's bound is part of its type, so the
    append fails here where a bounded backend's would, though a Python list
    could grow. The element is computed before it is handed here, so an element
    that fails is the failure the append reports."""
    if len(items) >= capacity:
        raise AlgorithmFailure(AlgorithmError.CAPACITY_EXCEEDED)
    items.append(value)


def holds_at_least(held: int, least: int, written):
    """What ``written()`` writes, once a list of ``held`` elements is seen to
    hold ``least``, the lower count of the field a ``<send>`` writes it into
    (docs/adr/0086, section 15.6), and a precondition failure otherwise. A
    variable states no lower count, so the send holds it here, before the list
    is written, and the event is refused whole. ``written`` is a ``lambda`` so
    that nothing is written of a list that is short."""
    if held < least:
        raise AlgorithmFailure(AlgorithmError.PRECONDITION)
    return written()


def found(value):
    """The value a reading found, or an out-of-range failure when it found none
    (``None``): the variant an enum's ``from_underlying`` found for a number,
    which is what ``<alias>.fromNumber(n)`` answers (SCE_FORGE.md §4.12), and
    the value a lookup whose miss is an error found for a key. A number outside
    the enum and a key outside the table fail as an index outside a collection
    does."""
    if value is None:
        raise AlgorithmFailure(AlgorithmError.OUT_OF_RANGE)
    return value


def regexp(text, why):
    """``regexp(t)`` (docs/adr/0149, D3): ``text`` made a regular expression,
    or the failure that says why it is none. ``why(text)`` is the check a
    decode of a field of the type runs (``sce_runtime.iregexp.regexp_why`` at
    the build's ``regexp_nfa_states``), handed by the machine, which reads
    the checker this runtime does not: ``None`` for a text that is one, or
    its refusal and whether it is past the states. A text that is no I-Regexp
    fails ``invalid-regexp``, and one past the states ``regexp-too-large``."""
    refused = why(text)
    if refused is None:
        return text
    _, past_states = refused
    raise AlgorithmFailure(
        AlgorithmError.REGEXP_TOO_LARGE if past_states else AlgorithmError.INVALID_REGEXP
    )


def otherwise(value, default):
    """``value`` when it is present, and what ``default()`` computes when it is
    absent (``None``): ``x ?? d`` of a value that may be absent
    (docs/adr/0055). The generator hands ``d`` as a ``lambda``, so it is
    computed only when ``value`` is absent and a failure of it (an
    :class:`AlgorithmFailure`) is raised only then; ``value`` is read once,
    as the argument it is. Presence is ``is not None`` and never a truth
    test: a present ``0``, ``''`` or ``False`` is the value."""
    if value is not None:
        return value
    return default()


def copied(record):
    """``record``, a payload of an event schema (a dataclass of fixed-width,
    text and enum fields), as a copy of its own, and an absent value (``None``)
    as it is: what a record put into an optional record is, so that a field
    written through the one is not written through the other
    (docs/adr/0055). A record is a value in every language of this contract, and
    Python's payload class is a mutable object a name would otherwise share."""
    if record is None:
        return None
    return dataclasses.replace(record)


def whole_copy(value):
    """``value`` copied whole, sharing no list with it: what a place of a
    ``sce-static`` machine takes when it takes a composed value whole, a list a
    payload holds taken into a list variable among them (docs/adr/0086,
    section 6.1). A list is the one value a machine writes into in place (an
    append, a clear), so the list taken, and each list it holds at any depth,
    is a new one, and nothing written into the place reaches the value it was
    taken from, which may be a host's. A number, a text, a byte string and an
    enum member are values nothing writes into, and come back as they are; a
    record is copied with its fields."""
    return copy.deepcopy(value)


def to_f32(value: float) -> float:
    """``value`` rounded to the nearest binary32, as the double that holds it
    exactly — what a 32-bit real is on the backends that have one. Python's
    ``float`` is a binary64, so an operation on 32-bit reals is rounded to a
    single where it is made (the generator writes the call), and a value past
    the single's range is the infinity it is there, where ``struct`` refuses it.
    A NaN stays one, an infinity stays infinite."""
    try:
        return struct.unpack("<f", struct.pack("<f", value))[0]
    except OverflowError:
        return math.inf if value > 0 else -math.inf


def bounded(value, capacity: int):
    """``value`` when it holds no more than ``capacity`` bytes — the bound a
    string variable of a ``sce-static`` machine or the text an algorithm returns
    declares, counted in UTF-8 bytes, and the bound a byte string declares,
    counted in bytes — and a capacity
    failure otherwise. A Python string is counted in characters, which no other
    backend counts, so it is encoded to be counted in bytes as they count it."""
    size = len(value.encode("utf-8")) if isinstance(value, str) else len(value)
    if size > capacity:
        raise AlgorithmFailure(AlgorithmError.CAPACITY_EXCEEDED)
    return value
