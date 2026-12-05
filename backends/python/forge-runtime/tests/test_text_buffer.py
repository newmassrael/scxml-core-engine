# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An algorithm builds a text in a text buffer (docs/adr/0184, D3): a code point
is appended as its UTF-8 bytes, one to four; one that is no Unicode scalar value
is U+FFFD where nothing checks it, and an out-of-range failure with nothing
appended where a may-fail body checks it."""

import pytest

from sce_forge_runtime import algorithm

REPLACEMENT = bytes([0xEF, 0xBF, 0xBD])


@pytest.mark.parametrize(
    ("code_point", "encoded"),
    [
        (0x41, b"A"),
        (0xE9, bytes([0xC3, 0xA9])),
        (0x20AC, bytes([0xE2, 0x82, 0xAC])),
        (0xD7FF, bytes([0xED, 0x9F, 0xBF])),
        (0xE000, bytes([0xEE, 0x80, 0x80])),
        (0x10FFFF, bytes([0xF4, 0x8F, 0xBF, 0xBF])),
        (0xD800, REPLACEMENT),
        (0xDFFF, REPLACEMENT),
        (0x110000, REPLACEMENT),
        (2**32 - 1, REPLACEMENT),
    ],
)
def test_a_code_point_is_appended_as_its_utf8_bytes(code_point, encoded):
    text = bytearray(b"K-")
    algorithm.append_code_point(text, code_point)
    assert bytes(text) == b"K-" + encoded


@pytest.mark.parametrize("code_point", [0xD800, 0xDFFF, 0x110000, 2**32 - 1])
def test_a_checked_code_point_that_is_no_scalar_value_fails_and_appends_nothing(code_point):
    text = bytearray(b"K-")
    with pytest.raises(algorithm.AlgorithmFailure) as failure:
        algorithm.append_scalar(text, code_point)
    assert failure.value.error is algorithm.AlgorithmError.OUT_OF_RANGE
    assert bytes(text) == b"K-"


def test_a_checked_scalar_value_is_appended():
    text = bytearray()
    algorithm.append_scalar(text, 0x20AC)
    algorithm.append_scalar(text, 0x10FFFF)
    assert bytes(text) == bytes([0xE2, 0x82, 0xAC, 0xF4, 0x8F, 0xBF, 0xBF])
    assert len(text.decode("utf-8")) == 2
