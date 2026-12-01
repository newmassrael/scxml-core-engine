# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A byte string a codec's encode reads off a source is a value of the class of
its bound (docs/adr/0081 §2): made only within the bound, and unchanged after,
so the encode over it has nothing of the bound to refuse."""

import pytest

from sce_forge_runtime.bounded import (
    Aligned,
    BoundedBytes,
    BoundedText,
    BoundedTuple,
    DefaultPair,
    UnknownTag,
)
from sce_forge_runtime.codec import (
    InconsistentSource,
    InvalidUtf8,
    LengthOutOfRange,
    TooManyElements,
)


class _AtMostThree(BoundedBytes):
    LEAST = 0
    MOST = 3


class _OneOrMore(BoundedBytes):
    LEAST = 1
    MOST = None


@pytest.mark.parametrize("data", [b"", b"a", b"abc", bytearray(b"ab"), [1, 2, 3]])
def test_bytes_within_the_bound_are_made_and_equal_what_they_were_made_of(data):
    held = _AtMostThree(data)
    assert isinstance(held, bytes)
    assert held == bytes(data)
    assert len(held) == len(bytes(data))


def test_bytes_past_the_most_are_no_value_of_the_class():
    with pytest.raises(LengthOutOfRange) as refused:
        _AtMostThree(b"abcd")
    assert str(refused.value) == "_AtMostThree"


def test_bytes_short_of_the_least_are_no_value_of_the_class():
    with pytest.raises(LengthOutOfRange):
        _OneOrMore(b"")
    assert _OneOrMore(bytes(1)) == b"\x00"


def test_a_class_with_no_most_holds_any_length_past_its_least():
    assert len(_OneOrMore(bytes(100_000))) == 100_000


def test_the_default_is_no_bytes():
    assert _AtMostThree() == b""


def test_a_count_is_not_read_as_bytes():
    with pytest.raises(TypeError):
        _AtMostThree(2)


def test_a_value_made_again_of_a_value_of_its_class_is_equal_to_it():
    held = _AtMostThree(b"ab")
    assert _AtMostThree(held) == held
    assert type(_AtMostThree(held)) is _AtMostThree


class _TextOfFour(BoundedText):
    LEAST = 0
    MOST = 4


def test_a_text_is_counted_in_the_utf8_bytes_it_encodes_to():
    assert _TextOfFour("abcd") == "abcd"
    assert _TextOfFour("éé") == "éé"
    with pytest.raises(LengthOutOfRange):
        _TextOfFour("é€")
    with pytest.raises(LengthOutOfRange):
        _TextOfFour("abcde")


def test_a_text_no_utf8_holds_is_refused_as_invalid():
    with pytest.raises(InvalidUtf8):
        _TextOfFour("\ud800")


def test_a_text_is_made_of_a_text_alone():
    with pytest.raises(TypeError):
        _TextOfFour(b"ab")


class _TwoEntries(BoundedTuple):
    LEAST = 0
    MOST = 2


class _OneEntryOrMore(BoundedTuple):
    LEAST = 1
    MOST = None


def test_a_list_within_its_bound_is_made_of_any_iterable_and_cannot_grow():
    held = _TwoEntries([1, 2])
    assert held == (1, 2)
    assert not hasattr(held, "append")
    assert _TwoEntries() == ()


def test_a_list_past_its_most_is_refused_as_too_many():
    with pytest.raises(TooManyElements) as refused:
        _TwoEntries([1, 2, 3])
    assert str(refused.value) == "_TwoEntries"


def test_a_list_short_of_its_least_is_refused():
    with pytest.raises(LengthOutOfRange):
        _OneEntryOrMore([])
    assert len(_OneEntryOrMore(range(50))) == 50


class _TagOfTwoBits(UnknownTag):
    MOST = 3
    KNOWN = frozenset({0, 2})


def test_an_unknown_tag_is_a_tag_no_arm_names_within_the_bits():
    assert _TagOfTwoBits(1) == 1
    assert _TagOfTwoBits(3) == 3
    assert isinstance(_TagOfTwoBits(1), int)
    for refused in (0, 2, 4, -1):
        with pytest.raises(ValueError):
            _TagOfTwoBits(refused)
    with pytest.raises(TypeError):
        _TagOfTwoBits(True)


class _TagWithoutZ(UnknownTag):
    """A tag that leaves bit 7 out of its field (docs/adr/0100 §1.1)."""

    MOST = 0xFF
    KNOWN = frozenset({0x21})
    EXCEPT = 0x80


def test_an_unknown_tag_sets_no_bit_its_tag_leaves_out():
    assert _TagWithoutZ(0x25) == 0x25
    assert _TagWithoutZ(0x7F) == 0x7F
    for refused in (0xA5, 0x80, 0x21):
        with pytest.raises(ValueError):
            _TagWithoutZ(refused)


class _Body:
    """A body whose arm is the one it was made with, as the module of a codec
    whose tag its caller supplies answers it."""

    def __init__(self, arm):
        self.arm = arm

    def __eq__(self, other):
        return isinstance(other, _Body) and other.arm == self.arm


class _PairByEncoding(DefaultPair):
    """The default arm of a tag whose bits 5 and 6 choose the body's arm."""

    TAG = _TagWithoutZ
    BIT = 5
    MASK = 0x3

    @staticmethod
    def arm_of(body):
        return body.arm


def test_a_default_pair_holds_only_a_body_whose_arm_its_tag_names():
    # 0x25: encoding 1, the arm the body holds.
    pair = _PairByEncoding(0x25, _Body(1))
    assert pair.tag == 0x25
    assert isinstance(pair.tag, _TagWithoutZ)
    assert pair.body == _Body(1)
    assert pair == _PairByEncoding(tag=0x25, body=_Body(1))
    assert pair != _PairByEncoding(0x26, _Body(1))
    # 0x45: encoding 2, which names another arm than the one the body holds.
    with pytest.raises(ValueError):
        _PairByEncoding(0x45, _Body(1))
    # The tag is held as the default arm holds it: no bit the tag leaves out.
    with pytest.raises(ValueError):
        _PairByEncoding(0xA5, _Body(1))


def test_a_default_pair_cannot_change_after_it_is_made():
    pair = _PairByEncoding(0x25, _Body(1))
    with pytest.raises(AttributeError):
        pair.tag = 0x45
    with pytest.raises(AttributeError):
        pair.body = _Body(2)
    assert pair.tag == 0x25 and pair.body == _Body(1)


def test_two_lists_of_one_count_are_made_and_hold_both():
    pair = Aligned(_TwoEntries([1, 2]), _TwoEntries([3, 4]))
    assert pair.first == (1, 2)
    assert pair.second == (3, 4)
    assert len(pair) == 2
    assert pair == Aligned((1, 2), (3, 4))
    assert pair != Aligned((1, 2), (4, 3))
    assert Aligned((), ()) == Aligned(_TwoEntries(), _TwoEntries())


def test_two_lists_of_two_counts_are_refused_as_inconsistent():
    with pytest.raises(InconsistentSource) as refused:
        Aligned([1, 2], [3])
    assert str(refused.value) == "Aligned"


def test_two_lists_of_one_count_cannot_change_after_they_are_made():
    pair = Aligned((1,), (2,))
    with pytest.raises(AttributeError):
        pair.first = (1, 2)  # type: ignore[misc]
    with pytest.raises(AttributeError):
        pair._second = (2, 3)  # type: ignore[misc]
    assert hash(pair) == hash(Aligned((1,), (2,)))
