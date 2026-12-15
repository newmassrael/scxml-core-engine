# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The one judge of a chain's entries (docs/adr/0229) refuses in the order
docs/adr/0199, D5 fixes, and an observer's read judges nothing.

Each entry of the chain ``RULES`` states is one byte, its identity the low five
bits, bit 4 its mandatory mark and the value 0b11 of bits 5..6 reserved; 0x01
is known, 0x02 refuses its repeat and the body of 0x03 is read by
``_one_byte`` from the byte after the carrier."""

from typing import Optional

import pytest

from sce_forge_runtime.admission import (
    DOCUMENT,
    AdmissionSet,
    ChainRules,
    ChainSite,
    ChainWalk,
    KnownIdentity,
    Refusal,
    RefusedEntry,
    SetBody,
    chain_admit,
    cursor_admit,
)
from sce_forge_runtime.codec import CapacityExceeded, ChainEntryRefused, NeedMoreBytes, SceCursor

SITE = ChainSite("codec", "chain")


def _one_byte(cursor: SceCursor) -> None:
    """Reads one byte of a body, and refuses a body of none."""
    cursor.advance(1)


def _whole_capacity(cursor: SceCursor) -> None:
    """Refuses every body for the capacity of a deployment."""
    raise CapacityExceeded()


RULES = ChainRules(
    site=SITE,
    known=(
        KnownIdentity(0x01, refuse_repeat=False, body=None),
        KnownIdentity(0x02, refuse_repeat=True, body=None),
        KnownIdentity(0x03, refuse_repeat=False, body=_one_byte),
    ),
    id_shift=0,
    id_mask=0x1F,
    mandatory_mask=0x10,
    reserved_mask=0x60,
    reserved_bits=0x60,
    body_at=1,
)


def _set(unknown_mandatory=False, reserved=False, unread=False, bodies=()) -> AdmissionSet:
    return AdmissionSet(unknown_mandatory, reserved, unread, tuple(bodies))


def _admit(admission: Optional[AdmissionSet], carrier: int, entry: bytes, walk: ChainWalk) -> Optional[RefusedEntry]:
    """The entry the judge refuses of ``entry`` by ``admission``, the document's
    rules where it is ``None``; ``None`` where it admits it."""
    try:
        chain_admit(DOCUMENT if admission is None else admission, RULES, carrier, entry, walk)
    except ChainEntryRefused as refused:
        return refused.entry
    return None


def test_the_reserved_value_is_refused_first_where_the_set_refuses_it():
    walk = ChainWalk()
    walk.place = 2
    refused = _admit(_set(unknown_mandatory=True, reserved=True), 0x61, bytes([0x61]), walk)
    assert refused == RefusedEntry(SITE, 2, 0x01, False, Refusal.RESERVED, None)
    assert _admit(None, 0x61, bytes([0x61]), walk) is None, "the document's rules read the reserved value"
    assert walk.place == 4


def test_an_unknown_mandatory_entry_is_refused_only_where_the_set_refuses_it():
    walk = ChainWalk()
    refused = _admit(None, 0x14, bytes([0x14]), walk)
    assert refused == RefusedEntry(SITE, 0, 0x14, True, Refusal.UNKNOWN_MANDATORY, None)
    assert _admit(_set(), 0x14, bytes([0x14]), walk) is None, "a lenient set reads an unknown mandatory entry past"
    assert _admit(None, 0x04, bytes([0x04]), walk) is None, "an unknown entry not marked mandatory is read past"


def test_a_second_entry_of_an_identity_is_refused_where_the_chain_refuses_its_repeat():
    walk = ChainWalk()
    assert _admit(None, 0x01, bytes([0x01]), walk) is None, "the first 0x01 is admitted"
    assert _admit(None, 0x01, bytes([0x01]), walk) is None, "0x01 may repeat"
    assert _admit(None, 0x02, bytes([0x02]), walk) is None, "the first 0x02 is admitted"
    assert _admit(None, 0x02, bytes([0x02]), walk).why == Refusal.REPEATED
    assert walk.seen == 0x3


def test_a_known_body_is_read_by_the_sets_codec_else_the_documents():
    malformed = _admit(None, 0x03, bytes([0x03]), ChainWalk())
    assert malformed.why == Refusal.MALFORMED_BODY
    assert isinstance(malformed.body_error, NeedMoreBytes)
    assert _admit(None, 0x03, bytes([0x03, 0xAA, 0xBB]), ChainWalk()) is None, (
        "the document reads a body's unread bytes past"
    )
    assert _admit(_set(unread=True), 0x03, bytes([0x03, 0xAA, 0xBB]), ChainWalk()).why == Refusal.UNREAD_BODY
    capacity = _set(unread=True, bodies=[SetBody(SITE, 0x03, "other", _whole_capacity)])
    assert _admit(capacity, 0x03, bytes([0x03, 0xAA]), ChainWalk()).why == Refusal.UNREAD_BODY, (
        "the set's codec reads the body, its capacity no refusal of the entry"
    )
    other = _set(bodies=[SetBody(ChainSite("codec", "other"), 0x03, "other", _whole_capacity)])
    assert _admit(other, 0x03, bytes([0x03]), ChainWalk()).why == Refusal.MALFORMED_BODY, (
        "a set's body of another chain leaves the document's codec"
    )


def test_an_observers_read_judges_nothing_and_a_part_carries_the_admission():
    frame = bytes([0x14, 0x14])
    observer = SceCursor(frame)
    observer.advance(1)
    cursor_admit(observer, RULES, 0x14, 0, ChainWalk())
    participant = SceCursor(frame)
    participant.admission = DOCUMENT
    part = participant.part(bytes([0x14]))
    assert part.admission is DOCUMENT, "a part carries its parent's admission"
    part.advance(1)
    walk = ChainWalk()
    walk.place = 3
    with pytest.raises(ChainEntryRefused) as refused:
        cursor_admit(part, RULES, 0x14, 0, walk)
    assert refused.value.entry.entry == 3
    assert refused.value.entry.why == Refusal.UNKNOWN_MANDATORY
    assert part.mark() == 1
