# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""What an algorithm appends to the text or the byte string it builds lies within
the bound of what it returns, whole or not at all (docs/adr/0184, D1 and D3): a
code point as its UTF-8 bytes, one to four, a text as its own, a byte string as it
is. A code point that is no Unicode scalar value fails out of range."""

import pytest

from sce_forge_runtime import algorithm


@pytest.mark.parametrize(
    ("code_point", "encoded"),
    [
        (0x41, b"A"),
        (0xE9, bytes([0xC3, 0xA9])),
        (0x20AC, bytes([0xE2, 0x82, 0xAC])),
        (0xD7FF, bytes([0xED, 0x9F, 0xBF])),
        (0xE000, bytes([0xEE, 0x80, 0x80])),
        (0x10FFFF, bytes([0xF4, 0x8F, 0xBF, 0xBF])),
    ],
)
def test_a_code_point_is_appended_whole_or_not_at_all(code_point, encoded):
    longest = 2 + len(encoded)
    text = bytearray(b"K-")
    algorithm.append_code_point(text, longest, code_point)
    assert bytes(text) == b"K-" + encoded

    text = bytearray(b"K-")
    with pytest.raises(algorithm.AlgorithmFailure) as failure:
        algorithm.append_code_point(text, longest - 1, code_point)
    assert failure.value.error is algorithm.AlgorithmError.CAPACITY_EXCEEDED
    assert bytes(text) == b"K-"


@pytest.mark.parametrize("code_point", [0xD800, 0xDFFF, 0x110000, 2**32 - 1])
def test_a_code_point_that_is_no_scalar_value_fails_and_appends_nothing(code_point):
    text = bytearray(b"K-")
    with pytest.raises(algorithm.AlgorithmFailure) as failure:
        algorithm.append_code_point(text, 16, code_point)
    assert failure.value.error is algorithm.AlgorithmError.OUT_OF_RANGE
    assert bytes(text) == b"K-"


def test_a_text_and_a_byte_string_are_appended_whole_or_not_at_all():
    # The euro sign is three bytes: it ends on the bound, and lies across one a
    # byte short.
    text = bytearray(b"K-")
    algorithm.append_text(text, 5, "\u20ac")
    algorithm.append_text(text, 5, "")
    assert text.decode("utf-8") == "K-\u20ac"
    with pytest.raises(algorithm.AlgorithmFailure) as failure:
        algorithm.append_text(text, 7, "\u20ac")
    assert failure.value.error is algorithm.AlgorithmError.CAPACITY_EXCEEDED
    assert len(text) == 5

    data = bytearray([1])
    algorithm.append_bytes(data, 3, bytes([2, 3]))
    for append, value in ((algorithm.append_bytes, bytes([4, 5])), (algorithm.append, 4)):
        with pytest.raises(algorithm.AlgorithmFailure) as failure:
            append(data, 3, value)
        assert failure.value.error is algorithm.AlgorithmError.CAPACITY_EXCEEDED
    assert bytes(data) == bytes([1, 2, 3])
