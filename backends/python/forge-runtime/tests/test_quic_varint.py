# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A ``quic_varint_u<N>`` field is a QUIC variable-length integer (RFC 9000
§16, docs/adr/0198): a read takes every length and holds the value to its
width, and a write takes the shortest length and refuses a value past
``2**62 - 1``. The vectors are RFC 9000 Appendix A.1's."""

import pytest

from sce_forge_runtime.codec import (
    QUIC_VARINT_MAX,
    BufferOverflow,
    BytearraySink,
    MemoryviewSink,
    NeedMoreBytes,
    SceCursor,
    VleWidthOverflow,
)

_RFC_VECTORS = [
    (bytes([0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C]), 151288809941952652),
    (bytes([0x9D, 0x7F, 0x3E, 0x7D]), 494878333),
    (bytes([0x7B, 0xBD]), 15293),
    (bytes([0x25]), 37),
]


@pytest.mark.parametrize("wire, value", _RFC_VECTORS)
def test_a_u64_reads_each_rfc_vector(wire, value):
    cursor = SceCursor(wire)
    assert cursor.read_quic_varint_u64() == value
    assert cursor.remaining() == 0


def test_a_narrow_read_takes_a_value_it_holds_at_every_length():
    assert SceCursor(bytes([0x9D, 0x7F, 0x3E, 0x7D])).read_quic_varint_u32() == 494878333
    assert SceCursor(bytes([0x7B, 0xBD])).read_quic_varint_u16() == 15293
    # RFC 9000 A.1: 40 25 is 37 in two bytes, not the shortest, and read.
    padded = SceCursor(bytes([0x40, 0x25]))
    assert padded.read_quic_varint_u8() == 37
    assert padded.remaining() == 0
    assert SceCursor(bytes([0xC0, 0, 0, 0, 0, 0, 0, 0xFF])).read_quic_varint_u8() == 0xFF


@pytest.mark.parametrize(
    "wire, width",
    [
        (bytes([0x41, 0x00]), 8),
        (bytes([0x80, 0x01, 0x00, 0x00]), 16),
        (bytes([0xC0, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]), 32),
    ],
)
def test_a_narrow_read_refuses_the_first_value_past_its_width(wire, width):
    cursor = SceCursor(wire)
    read = {
        8: cursor.read_quic_varint_u8,
        16: cursor.read_quic_varint_u16,
        32: cursor.read_quic_varint_u32,
    }[width]
    with pytest.raises(VleWidthOverflow):
        read()


@pytest.mark.parametrize(
    "wire, cut",
    [(wire, cut) for wire, _ in _RFC_VECTORS for cut in range(len(wire))],
)
def test_every_prefix_of_an_integer_needs_more_bytes(wire, cut):
    cursor = SceCursor(wire[:cut])
    with pytest.raises(NeedMoreBytes):
        cursor.read_quic_varint_u64()
    assert cursor.remaining() == cut


@pytest.mark.parametrize("wire, value", _RFC_VECTORS)
def test_a_write_takes_the_shortest_length(wire, value):
    out = bytearray()
    BytearraySink(out).write_quic_varint_u64(value)
    assert bytes(out) == wire


@pytest.mark.parametrize(
    "value, length",
    [(63, 1), (64, 2), (16383, 2), (16384, 4), (1073741823, 4), (1073741824, 8)],
)
def test_each_length_holds_the_values_below_the_next(value, length):
    out = bytearray()
    BytearraySink(out).write_quic_varint_u64(value)
    assert len(out) == length


def test_a_narrow_write_takes_the_shortest_length():
    out = bytearray()
    sink = BytearraySink(out)
    sink.write_quic_varint_u8(37)
    sink.write_quic_varint_u16(15293)
    sink.write_quic_varint_u32(494878333)
    assert bytes(out) == bytes([0x25, 0x7B, 0xBD, 0x9D, 0x7F, 0x3E, 0x7D])


def test_a_u64_write_refuses_a_value_past_62_bits():
    out = bytearray()
    BytearraySink(out).write_quic_varint_u64(QUIC_VARINT_MAX)
    assert bytes(out) == bytes([0xFF] * 8)
    refused = bytearray()
    with pytest.raises(VleWidthOverflow):
        BytearraySink(refused).write_quic_varint_u64(QUIC_VARINT_MAX + 1)
    assert refused == bytearray()
    with pytest.raises(VleWidthOverflow):
        BytearraySink(refused).write_quic_varint_u64(0xFFFFFFFFFFFFFFFF)


def test_a_write_with_no_room_writes_nothing():
    sink = MemoryviewSink(memoryview(bytearray(3)))
    with pytest.raises(BufferOverflow):
        sink.write_quic_varint_u32(494878333)
    assert sink.position() == 0
