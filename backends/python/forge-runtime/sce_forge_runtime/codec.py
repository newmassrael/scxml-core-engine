# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

"""Codec cursor + typed error contract for sce:kind="codec" decode bodies.

Mirrors ``backends/rust/forge-runtime/src/codec.rs``. RFC §synth-5-B pins a
per-language cursor + ``NeedMoreBytes`` contract on decode so a truncated
input never aborts.

The cursor ships peek_slice / advance / remaining plus the read_vle_*
readers. Other streaming readers (e.g. a dedicated read_u8 / read_tag)
are not provided until a consumer needs them.
"""

from __future__ import annotations

from typing import TYPE_CHECKING as _TYPE_CHECKING
from typing import Optional as _Optional

if _TYPE_CHECKING:
    from .admission import AdmissionSet, RefusedEntry


class CodecError(Exception):
    """Base class for typed codec decode errors.

    The variant primitive intentionally does NOT need a typed
    ``UnknownVariantTag`` — RFC §5.B requires ``<sce:default>`` when
    arms don't exhaust the tag domain (build-time
    ``codec/variant-arm-unreachable`` otherwise), so the default arm
    catches every unmatched tag at runtime.

    """


class NeedMoreBytes(CodecError):
    """Raised when the cursor's remaining buffer is shorter than the
    codec's declared minimum frame. Caller should resume after
    appending more bytes."""


class VleWidthOverflow(CodecError):
    """Raised when a vle_u<N> field's continuation chain implies a value
    wider than the declared type. RFC §5.B
    ``codec/vle-width-overflow``."""


class InvalidUtf8(CodecError):
    """Raised when a ``sce:type="string"`` field's length-prefixed
    payload is not well-formed UTF-8 (RFC §5.B). Forge-
    fail-fast contract — zenoh-pico itself aliases the bytes without
    validating, but SCE-side codecs reject malformed text early so
    downstream procedures never see a malformed ``str``."""


class BufferOverflow(CodecError):
    """RFC §5.B encode-side counterpart to :class:`NeedMoreBytes`:
    raised when an encode write would exceed the destination sink's
    remaining capacity. Only the bounded :class:`MemoryviewSink`
    (caller-owned ``memoryview`` + ``cap``) can raise this; the
    growable :class:`BytearraySink` is effectively infallible."""


class LengthOutOfRange(CodecError):
    """Raised when a length that was read, and not computed from a value, is
    outside the bound it must respect. A decode raises it for a byte string's
    or a text's length outside its field's bound, the declared
    ``sce:max-size`` intersected with what its length field can say after its
    ``sce:length-arith`` (docs/adr/0077 §1), judged before the frame's own
    length, so such a frame is refused and never waited on. The typed ``read`` of a generated ``sce:kind="broadcast-log"``
    module (ADR 0062) raises it for an entry whose length word is above the
    largest encoded size of the log's element: the module wrote no such length.
    Either way the bytes the length would cut are never taken. Mirrors the Rust
    runtime's ``CodecError::LengthOutOfRange``."""


class TooManyElements(CodecError):
    """Raised by a decode for a list whose count is past its declared
    ``max-count``, or whose entries, read to the end of the frame, pass it;
    the entry past the bound is refused before it is read
    (docs/adr/0077 §2). Mirrors the Rust runtime's
    ``CodecError::TooManyElements``."""


class PresentIfMismatch(CodecError):
    """Raised by an encode when a field gated by a ``sce:present-if`` the
    codec cannot derive (a chain-membership test, a flag input the caller
    gives, a disjunction, a flag wider than one bit) was given while the
    predicate says it does not belong on the wire, or left out while it
    does. The predicate and the field contradict each other; the encode
    refuses before writing the first byte, so the sink is untouched.
    The argument names the field."""


class InconsistentSource(CodecError):
    """Raised by an encode when two things a value says of one number
    disagree: two byte strings that share one length field and differ in
    length, or a length the value states beside the content it measures that
    is not that content's length (docs/adr/0065 §2). No frame says both, so
    the encode refuses before writing the first byte and the sink is
    untouched. The argument names the number. Mirrors the Rust runtime's
    ``CodecError::InconsistentSource``."""


class ReadToEndNotLast(CodecError):
    """Raised by an encode when a body or an entry it holds reads to the end
    of the frame where another read follows it in the value (docs/adr/0102,
    amendment of 2026-12-22): the decode of such a frame would read another
    value, or none, so the encode refuses before writing the first byte and
    the sink is untouched. The argument names the element. Mirrors the Rust
    runtime's ``CodecError::ReadToEndNotLast``."""


class ValueOutOfRange(CodecError):
    """Raised by an encode for a value of an open enum whose number the bits of
    its field do not hold, the field having fewer of them than the enum's
    carrier (docs/adr/0095, amendment of 2026-12-25): the low bits of it are
    another number, so the encode refuses before writing the first byte and the
    sink is untouched. The argument names the field. A decode reads exactly
    those bits, so none raises it, and an integer field raises none either: its
    value is a :class:`~sce_forge_runtime.bounded.BoundedInt`, which holds no
    such number and raises :class:`OverflowError` where it is made. Mirrors the
    Rust runtime's ``CodecError::ValueOutOfRange``."""


class UndeclaredEnumValue(CodecError):
    """Raised when an enum-typed field carried a value its declared set
    does not hold. ``sce:strict-variants="true"`` (the default) closes
    the set, so a carrier value outside it is not a value of that type
    and the frame does not decode. An open set carries every value of
    its carrier and never raises this."""


class CapacityExceeded(CodecError):
    """Names a value inside its field's bound and past the capacity a
    deployment gave the container that stores it (docs/adr/0077 §7). A
    Python list or ``bytes`` grows, so no decode of this runtime raises it:
    it is declared so that every runtime holds one vocabulary of the kinds a
    decode is refused with (docs/adr/0099, amendment of 2026-11-16), as the
    Rust ``CodecError::CapacityExceeded`` that does raise it."""


class VariantArmNotBuilt(CodecError):
    """Names a frame whose variant tag selects an arm the document declares
    under a build feature the build left out (docs/adr/0072). A Python codec
    keeps every arm, so no decode of this runtime raises it: it is declared
    for the one vocabulary, as :class:`CapacityExceeded` is."""


class FixedValueMismatch(CodecError):
    """Raised when a frame holds another value than the one its document
    fixes (``fixed`` on a flag, ``sce:fixed`` on a field; docs/adr/0100 §3).
    The decode raises it where it reads the element; no value holds the
    element, and the encode writes the fixed value whatever its source
    presents."""


class ChainEntryRefused(CodecError):
    """Raised where a participant's read refused an entry of a chain that
    states which entries it admits (docs/adr/0229): the first entry the set
    the read judges by refuses ends the read, and ``entry`` is that entry
    (:class:`sce_forge_runtime.admission.RefusedEntry`). An observer's read
    judges nothing, so it never raises it."""

    def __init__(self, entry: RefusedEntry) -> None:
        super().__init__(entry)
        self.entry = entry


# The bytes of a ZInt that carry a continuation flag: a chain of this many
# flagged bytes ends with a ninth that holds a full 8 data bits, so no ZInt is
# longer than nine bytes, whatever the width of the field that reads it (the
# protocol-synthesis RFC, Appendix B).
_ZINT_FLAGGED_BYTES = 8


class SceCursor:
    """Read-only cursor over a borrowed input ``bytes`` / ``memoryview``.

    Decode bodies use ``peek_slice`` to bounds-check + read fixed-offset
    bytes positionally, then ``advance`` after the construction succeeds.

    ``admission`` is the set a participant's read judges each chain that
    states which entries it admits by (docs/adr/0229), ``None`` for an
    observer's read, which judges nothing; a codec's ``decode_admitting``
    sets it for the one read.
    """

    __slots__ = ("_buf", "_pos", "admission")

    def __init__(self, buf: bytes) -> None:
        self._buf = buf
        self._pos = 0
        self.admission: _Optional[AdmissionSet] = None

    def part(self, buf: bytes) -> SceCursor:
        """A cursor over ``buf``, a part of the frame this cursor reads that
        a decode reads through a cursor of its own (a body a length bounds),
        holding this cursor's admission, so the part is read as the frame is."""
        part = SceCursor(buf)
        part.admission = self.admission
        return part

    def since(self, start: int) -> bytes:
        """The bytes from the position ``start`` (a :meth:`mark`) to where the
        cursor stands: the bytes an entry the read has just read occupies."""
        return bytes(self._buf[start : self._pos])

    def remaining(self) -> int:
        return len(self._buf) - self._pos

    def peek_slice(self, n: int) -> bytes:
        """Borrow the next ``n`` bytes without advancing.

        Raises ``NeedMoreBytes`` when the cursor's tail is shorter than
        ``n``.
        """
        if self.remaining() < n:
            raise NeedMoreBytes()
        return self._buf[self._pos : self._pos + n]

    def advance(self, n: int) -> None:
        """Advance the cursor by ``n`` bytes.

        Raises ``NeedMoreBytes`` if ``n`` would overrun the buffer.
        """
        if self.remaining() < n:
            raise NeedMoreBytes()
        self._pos += n

    def mark(self) -> int:
        """The cursor's position, for :meth:`reset` to return to — how a
        decode that reads item by item (an ``sce:encoding="cbor"`` map)
        leaves the cursor where it was when the whole value is refused."""
        return self._pos

    def reset(self, mark: int) -> None:
        """Return to a position :meth:`mark` answered."""
        self._pos = mark

    def _read_zint(self) -> int:
        """Read one ZInt, the canonical Zenoh variable-length integer
        (the protocol-synthesis RFC, Appendix B), as zenoh and zenoh-pico
        read every one of them: an unsigned 64-bit value, LSB-first, in at
        most nine bytes.
        Each of the first eight carries 7 data bits in its low 7 and a
        continuation flag in bit 7; a ninth carries a full 8 data bits and
        has no flag, so bit 63 rides in its high bit and no chain is
        longer. Raises :class:`NeedMoreBytes` when the buffer ends inside
        the chain.
        """
        value = 0
        for group in range(_ZINT_FLAGGED_BYTES):
            if self.remaining() < 1:
                raise NeedMoreBytes()
            b = self._buf[self._pos]
            self._pos += 1
            value |= (b & 0x7F) << (7 * group)
            if (b & 0x80) == 0:
                return value
        if self.remaining() < 1:
            raise NeedMoreBytes()
        last = self._buf[self._pos]
        self._pos += 1
        return value | (last << (7 * _ZINT_FLAGGED_BYTES))

    def _read_vle_inner(self, max_bits: int) -> int:
        """Read a ``vle_u<N>`` field of ``max_bits`` width: one ZInt
        (:meth:`_read_zint`), whatever the width, and then the value held
        to the width. The wire of every width is the same ZInt64, and the
        type bounds the value and not the encoding: a narrow field accepts
        every encoding of a value it holds, the padded ones included, as
        upstream Zenoh does, and refuses a value past ``2**max_bits - 1``
        with :class:`VleWidthOverflow`, never a longer encoding.
        """
        value = self._read_zint()
        if value >> max_bits != 0:
            raise VleWidthOverflow()
        return value

    def read_vle_u16(self) -> int:
        """Read a vle_u16 field: a ZInt of 1-9 wire bytes whose value is at
        most 0xFFFF."""
        return self._read_vle_inner(16)

    def read_vle_u32(self) -> int:
        """Read a vle_u32 field: a ZInt of 1-9 wire bytes whose value is at
        most 0xFFFFFFFF."""
        return self._read_vle_inner(32)

    def read_vle_u64(self) -> int:
        """Read a vle_u64 field: a ZInt of 1-9 wire bytes."""
        return self._read_vle_inner(64)

    def _read_quic_varint_inner(self, max_bits: int) -> int:
        """Read a ``quic_varint_u<N>`` field of ``max_bits`` width: one QUIC
        variable-length integer (RFC 9000 §16, docs/adr/0198), whose first
        byte's two highest bits name a length of 1, 2, 4 or 8 bytes and
        whose remaining bits hold the value, most significant first, and
        then the value held to the width. Every length is read, a longer one
        than the value needs included. Raises :class:`NeedMoreBytes` when
        the buffer ends inside the integer, the cursor where it was, and
        :class:`VleWidthOverflow` for a value past ``2**max_bits - 1``, the
        cursor past the integer.
        """
        if self.remaining() < 1:
            raise NeedMoreBytes()
        first = self._buf[self._pos]
        length = 1 << (first >> 6)
        if self.remaining() < length:
            raise NeedMoreBytes()
        value = first & 0x3F
        for i in range(1, length):
            value = (value << 8) | self._buf[self._pos + i]
        self._pos += length
        if value >> max_bits != 0:
            raise VleWidthOverflow()
        return value

    def read_quic_varint_u8(self) -> int:
        """Read a quic_varint_u8 field: a QUIC integer of 1-8 wire bytes
        whose value is at most 0xFF."""
        return self._read_quic_varint_inner(8)

    def read_quic_varint_u16(self) -> int:
        """Read a quic_varint_u16 field: a QUIC integer of 1-8 wire bytes
        whose value is at most 0xFFFF."""
        return self._read_quic_varint_inner(16)

    def read_quic_varint_u32(self) -> int:
        """Read a quic_varint_u32 field: a QUIC integer of 1-8 wire bytes
        whose value is at most 0xFFFFFFFF."""
        return self._read_quic_varint_inner(32)

    def read_quic_varint_u64(self) -> int:
        """Read a quic_varint_u64 field: a QUIC integer of 1-8 wire bytes,
        at most :data:`QUIC_VARINT_MAX`."""
        return self._read_quic_varint_inner(64)


QUIC_VARINT_MAX = (1 << 62) - 1
"""The largest value a QUIC variable-length integer holds, ``2**62 - 1``
(RFC 9000 §16, docs/adr/0198)."""


# ── Write-side sink ──────────────────────────────────────────────


import abc as _abc
from typing import Union as _Union


class SceSink(_abc.ABC):
    """RFC §5.B encode-side sink. Generated ``encode`` bodies
    append bytes through this surface.

    Concrete sinks own the destination storage (``bytearray`` or
    ``memoryview``); the sink only holds a reference. Failure mode:
    bounded sinks raise :class:`BufferOverflow`; growable sinks never
    raise. ``position()`` returns bytes written by this sink instance
    since construction (delta — not absolute destination length) so
    coalesced-send paths stay positionally consistent.

    Subclasses MUST implement ``write_bytes`` and ``position``; the
    per-width helpers (``write_u8`` / ``write_u16_le`` / …) are
    default-implemented in terms of ``write_bytes``.

    Defined as an :class:`abc.ABC` rather than a :class:`Protocol`
    so codegen can ``isinstance``-check at runtime without
    ``runtime_checkable`` ceremony, matching the cpp/kotlin/go
    interface conventions on the same boundary.
    """

    @_abc.abstractmethod
    def write_bytes(self, data: _Union[bytes, bytearray, memoryview]) -> None:
        """Append ``data`` to the underlying storage. Raises
        :class:`BufferOverflow` when a bounded destination has
        insufficient remaining capacity."""

    @_abc.abstractmethod
    def position(self) -> int:
        """Bytes written by this sink instance since construction."""

    def write_u8(self, v: int) -> None:
        """Append a single byte (``0 ≤ v < 256``)."""
        self.write_bytes(bytes((v & 0xFF,)))

    def _write_vle_inner(self, value: int, max_bits: int) -> None:
        """Append ``value`` as a base-128 VLE of ``max_bits`` payload
        width. The write-side counterpart of
        :meth:`SceCursor._read_vle_inner`: leading bytes carry 7 data
        bits + a continuation flag; the final byte (after at most
        VLE_LEN-1 continuation bytes) carries a full 8 data bits with no
        flag, so a u64 caps at 9 bytes — canonical Zenoh ZInt (RFC
        §synth-5-B Appendix B). VLE_LEN = ceil((max_bits-1)/7)."""
        cont_max = (max_bits - 1 + 6) // 7 - 1
        v = value
        n = 0
        while v >= 0x80 and n < cont_max:
            self.write_u8((v & 0x7F) | 0x80)
            v >>= 7
            n += 1
        self.write_u8(v)

    def write_vle_u16(self, v: int) -> None:
        """Append a vle_u16 field (1-3 wire bytes)."""
        self._write_vle_inner(v, 16)

    def write_vle_u32(self, v: int) -> None:
        """Append a vle_u32 field (1-5 wire bytes)."""
        self._write_vle_inner(v, 32)

    def write_vle_u64(self, v: int) -> None:
        """Append a vle_u64 field (1-9 wire bytes). Canonical Zenoh ZInt."""
        self._write_vle_inner(v, 64)

    def _write_quic_varint_inner(self, value: int) -> None:
        """Append ``value`` as a QUIC variable-length integer of the
        shortest length that holds it: one byte below 2**6, two below
        2**14, four below 2**30, eight from there (RFC 9000 §16,
        docs/adr/0198). The write-side counterpart of
        :meth:`SceCursor._read_quic_varint_inner`. A value past
        :data:`QUIC_VARINT_MAX` has no encoding and raises
        :class:`VleWidthOverflow`, writing nothing; the integer is handed
        to :meth:`write_bytes` whole."""
        if value > QUIC_VARINT_MAX:
            raise VleWidthOverflow()
        if value < 1 << 6:
            length, prefix = 1, 0x00
        elif value < 1 << 14:
            length, prefix = 2, 0x40
        elif value < 1 << 30:
            length, prefix = 4, 0x80
        else:
            length, prefix = 8, 0xC0
        encoded = bytearray(value.to_bytes(length, "big"))
        encoded[0] |= prefix
        self.write_bytes(encoded)

    def write_quic_varint_u8(self, v: int) -> None:
        """Append a quic_varint_u8 field (1-2 wire bytes)."""
        self._write_quic_varint_inner(v)

    def write_quic_varint_u16(self, v: int) -> None:
        """Append a quic_varint_u16 field (1-4 wire bytes)."""
        self._write_quic_varint_inner(v)

    def write_quic_varint_u32(self, v: int) -> None:
        """Append a quic_varint_u32 field (1-8 wire bytes)."""
        self._write_quic_varint_inner(v)

    def write_quic_varint_u64(self, v: int) -> None:
        """Append a quic_varint_u64 field (1-8 wire bytes); raises
        :class:`VleWidthOverflow` for a value past :data:`QUIC_VARINT_MAX`."""
        self._write_quic_varint_inner(v)

    def write_u16_le(self, v: int) -> None:
        self.write_bytes(bytes(((v & 0xFF), ((v >> 8) & 0xFF))))

    def write_u16_be(self, v: int) -> None:
        self.write_bytes(bytes((((v >> 8) & 0xFF), (v & 0xFF))))

    def write_u32_le(self, v: int) -> None:
        self.write_bytes(bytes((
            (v & 0xFF), ((v >> 8) & 0xFF), ((v >> 16) & 0xFF), ((v >> 24) & 0xFF),
        )))

    def write_u32_be(self, v: int) -> None:
        self.write_bytes(bytes((
            ((v >> 24) & 0xFF), ((v >> 16) & 0xFF), ((v >> 8) & 0xFF), (v & 0xFF),
        )))

    def write_u64_le(self, v: int) -> None:
        self.write_bytes(bytes((
            (v & 0xFF), ((v >> 8) & 0xFF), ((v >> 16) & 0xFF), ((v >> 24) & 0xFF),
            ((v >> 32) & 0xFF), ((v >> 40) & 0xFF), ((v >> 48) & 0xFF), ((v >> 56) & 0xFF),
        )))

    def write_u64_be(self, v: int) -> None:
        self.write_bytes(bytes((
            ((v >> 56) & 0xFF), ((v >> 48) & 0xFF), ((v >> 40) & 0xFF), ((v >> 32) & 0xFF),
            ((v >> 24) & 0xFF), ((v >> 16) & 0xFF), ((v >> 8) & 0xFF), (v & 0xFF),
        )))


class BytearraySink(SceSink):
    """Growable sink backed by a caller-owned :class:`bytearray`.
    Infallible (``write_bytes`` never raises :class:`BufferOverflow`).
    Natural sink behind ``encode_to_bytes()`` facades."""

    __slots__ = ("_dst", "_start_len")

    def __init__(self, dst: bytearray) -> None:
        self._dst = dst
        self._start_len = len(dst)

    def write_bytes(self, data: _Union[bytes, bytearray, memoryview]) -> None:
        if len(data) == 0:
            return
        self._dst.extend(data)

    def write_u8(self, v: int) -> None:
        self._dst.append(v & 0xFF)

    def position(self) -> int:
        return len(self._dst) - self._start_len


class MemoryviewSink(SceSink):
    """Bounded sink backed by a caller-owned :class:`memoryview` + write
    position. Raises :class:`BufferOverflow` when a write would exceed
    the view's length. Natural sink for fixed-frame / DMA-aligned
    call sites."""

    __slots__ = ("_buf", "_pos", "_start_pos")

    def __init__(self, buf: memoryview, pos: int = 0) -> None:
        if buf.format != "B" and buf.itemsize != 1:
            raise TypeError("MemoryviewSink requires a byte-wide memoryview")
        self._buf = buf
        self._pos = pos
        self._start_pos = pos

    def write_bytes(self, data: _Union[bytes, bytearray, memoryview]) -> None:
        n = len(data)
        if n == 0:
            return
        if len(self._buf) - self._pos < n:
            raise BufferOverflow()
        self._buf[self._pos : self._pos + n] = data
        self._pos += n

    def write_u8(self, v: int) -> None:
        if self._pos >= len(self._buf):
            raise BufferOverflow()
        self._buf[self._pos] = v & 0xFF
        self._pos += 1

    def position(self) -> int:
        return self._pos - self._start_pos

    def remaining(self) -> int:
        """Remaining capacity from current position to end of view."""
        return len(self._buf) - self._pos
