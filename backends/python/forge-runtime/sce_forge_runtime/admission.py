# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""Admission of a chain's entries (docs/adr/0229).

A chain that states which entries it admits (docs/adr/0173 decision 5,
docs/adr/0199) is judged by a participant's read, entry by entry as the read
reaches it, by the admission set the read names; an observer's read judges
nothing. The read is a participant's where its cursor holds a set
(:attr:`sce_forge_runtime.codec.SceCursor.admission`), which a codec's
``decode_admitting`` sets for the one read. Each chain's rules are a constant
of its codec's module (:class:`ChainRules`), each set a constant of the module
of the codec whose document names it (:class:`AdmissionSet`), and one function
judges every entry (:func:`chain_admit`), as the C runtime's
``sce_forge_chain_admit`` and the Rust runtime's ``ChainAdmit::admit`` do. The
entry a read refuses ends it as the :class:`ChainEntryRefused` that carries it.
A Python codec keeps every identity a chain knows under a build feature in
every build, as it keeps every arm (docs/adr/0072).
"""

from __future__ import annotations

import enum
from dataclasses import dataclass
from typing import Callable, Optional, Tuple

from .codec import CapacityExceeded, ChainEntryRefused, CodecError, SceCursor


class Refusal(enum.Enum):
    """Why an entry is refused (docs/adr/0199, D5), by the word the document
    names it with. Mirrors ``sce_forge_refusal_t`` of C."""

    #: An identity the chain does not know, marked mandatory, where the set
    #: refuses such an entry.
    UNKNOWN_MANDATORY = "unknown-mandatory"
    #: The value the chain reserves of its carrier, where the set refuses it,
    #: or leaves it to the chain and the chain does (D2).
    RESERVED = "reserved"
    #: A second entry of a known identity whose repeat the chain refuses.
    REPEATED = "repeated"
    #: A known identity's body its codec refuses (D4); the error its codec
    #: raised is the refused entry's ``body_error``.
    MALFORMED_BODY = "malformed-body"
    #: The bytes a known identity's body leaves unread, where the set refuses
    #: them.
    UNREAD_BODY = "unread-body"


class ReservedRule(enum.Enum):
    """What a set says of an entry whose carrier holds the value its chain
    reserves (docs/adr/0199, D2). Mirrors ``sce_forge_reserved_rule_t`` of
    C."""

    #: The entry is judged as if its chain reserved nothing.
    READ = "read"
    #: The entry refuses the frame.
    REFUSE = "refuse"
    #: The entry does what the chain's own document says of it: it refuses the
    #: frame where the chain states ``reserved="refuse"``, and is judged as if
    #: nothing were reserved where it does not. The rule of the set of the
    #: document's own rules, and of no set a document names.
    AS_STATED = "as-stated"


#: The read of a known identity's body from a cursor over the bytes of its
#: entry after the identifier carrier (D4): it raises the ``CodecError`` its
#: codec refused the body with, and leaves the cursor where it stopped.
BodyRead = Callable[[SceCursor], object]


@dataclass(frozen=True)
class ChainSite:
    """The chain of a codec, by the codec's name and the chain's field (D6)."""

    codec: str
    field: str


@dataclass(frozen=True)
class KnownIdentity:
    """One identity a chain knows, whole, its mark among its bits
    (docs/adr/0199, amendment of 2026-12-10): whether a second entry of it
    refuses the frame, and the read of its body where a codec of the document
    reads it (``None`` where none does)."""

    id: int
    refuse_repeat: bool
    body: Optional[BodyRead]


@dataclass(frozen=True)
class ChainRules:
    """The rules of one chain: the identities it knows, ascending; the range
    of the carrier an identity is read off, the bit that marks an entry
    mandatory, the reserved value where the chain reserves one
    (``reserved_mask`` zero where it does not) and whether the chain's own
    document refuses it (``refuse_reserved``), and the byte a body starts
    at."""

    site: ChainSite
    known: Tuple[KnownIdentity, ...]
    id_shift: int
    id_mask: int
    mandatory_mask: int
    reserved_mask: int
    reserved_bits: int
    body_at: int
    refuse_reserved: bool = False


@dataclass(frozen=True)
class SetBody:
    """A known identity whose body an admission set reads by a codec of its
    own (docs/adr/0199, amendment of 2026-12-10)."""

    site: ChainSite
    id: int
    codec: str
    read: BodyRead


@dataclass(frozen=True)
class AdmissionSet:
    """A set of rules a read judges the chains it reads by (D1)."""

    refuse_unknown_mandatory: bool
    reserved: ReservedRule
    refuse_unread_body: bool
    bodies: Tuple[SetBody, ...] = ()


#: The rules every document states where it names no set: an unknown
#: mandatory entry refused, the reserved value as each chain states it, a body's
#: unread bytes read past.
DOCUMENT = AdmissionSet(
    refuse_unknown_mandatory=True,
    reserved=ReservedRule.AS_STATED,
    refuse_unread_body=False,
)


@dataclass(frozen=True)
class RefusedEntry:
    """The entry an admission refused: its chain, its place among the chain's
    entries, counted from zero, its identity, whole, whether it was marked
    mandatory, why, and the error its body's codec raised where that is
    why."""

    site: ChainSite
    entry: int
    identity: int
    mandatory: bool
    why: Refusal
    body_error: Optional[CodecError] = None


class ChainWalk:
    """The walk of one chain as its admission judges it: the place of the
    entry it reads next, counted from zero, and the known identities it has
    read, a bit for each place of :attr:`ChainRules.known`."""

    __slots__ = ("place", "seen")

    def __init__(self) -> None:
        self.place = 0
        self.seen = 0


def chain_identity(rules: ChainRules, carrier: int) -> int:
    """The identity, whole, of the entry whose identifier carrier is
    ``carrier``."""
    if rules.id_shift >= 64:
        return 0
    return (carrier >> rules.id_shift) & rules.id_mask


def chain_knows(rules: ChainRules, identity: int) -> bool:
    """Whether the chain knows the identity ``identity`` (D3)."""
    return any(known.id == identity for known in rules.known)


def chain_refuses_reserved(admission: AdmissionSet, rules: ChainRules, carrier: int) -> bool:
    """Whether ``admission`` refuses the entry whose identifier carrier is
    ``carrier`` for the value the chain ``rules`` states reserves
    (docs/adr/0199, D2)."""
    if admission.reserved is ReservedRule.AS_STATED:
        refuses = rules.refuse_reserved
    else:
        refuses = admission.reserved is ReservedRule.REFUSE
    return refuses and rules.reserved_mask != 0 and (carrier & rules.reserved_mask) == rules.reserved_bits


def chain_admit(admission: AdmissionSet, rules: ChainRules, carrier: int, entry: bytes, walk: ChainWalk) -> None:
    """Judge the entry of the chain ``rules`` states whose identifier carrier
    is ``carrier``, whose bytes are ``entry`` and which is the entry the walk
    ``walk`` reads next, by the set ``admission``, the walk holding the known
    identities the chain has read before it, which this notes, and moving to
    the next place.

    The order is fixed (docs/adr/0199, D5): the reserved value, where the set
    refuses it or leaves it to the chain and the chain does, whatever the
    entry's mark; then the identity, whole, a known
    one by its repeat and then its body, read by the codec the set names for
    it, else the document's, an unknown one by its mark where the set refuses
    such an entry. A body's codec that refuses for the capacity a deployment
    gives its value (docs/adr/0077 §7) refuses no entry. Raises
    :class:`ChainEntryRefused` with the refused entry; returns where it admits
    the entry."""
    place = walk.place
    walk.place = place + 1
    identity = chain_identity(rules, carrier)
    at = next((i for i, known in enumerate(rules.known) if known.id == identity), None)
    why: Optional[Refusal] = None
    body_error: Optional[CodecError] = None
    if chain_refuses_reserved(admission, rules, carrier):
        why = Refusal.RESERVED
    elif at is None:
        if (carrier & rules.mandatory_mask) != 0 and admission.refuse_unknown_mandatory:
            why = Refusal.UNKNOWN_MANDATORY
    else:
        bit = 1 << at
        again = (walk.seen & bit) != 0
        walk.seen |= bit
        known = rules.known[at]
        if again and known.refuse_repeat:
            why = Refusal.REPEATED
        else:
            read = next(
                (body.read for body in admission.bodies if body.id == identity and body.site == rules.site),
                known.body,
            )
            if read is not None:
                cursor = SceCursor(bytes(entry[min(rules.body_at, len(entry)) :]))
                try:
                    read(cursor)
                except CapacityExceeded:
                    pass
                except CodecError as refused:
                    why = Refusal.MALFORMED_BODY
                    body_error = refused
                if why is None and admission.refuse_unread_body and cursor.remaining() != 0:
                    why = Refusal.UNREAD_BODY
    if why is None:
        return
    raise ChainEntryRefused(
        RefusedEntry(
            site=rules.site,
            entry=place,
            identity=identity,
            mandatory=(carrier & rules.mandatory_mask) != 0,
            why=why,
            body_error=body_error,
        )
    )


def cursor_admit(cursor: SceCursor, rules: ChainRules, carrier: int, start: int, walk: ChainWalk) -> None:
    """Judge the entry of the chain ``rules`` states that the read of
    ``cursor`` has just read, from the position ``start`` of the cursor's frame
    to where it stands, whose identifier carrier is ``carrier`` and which is
    the entry ``walk`` reads next (:func:`chain_admit`), where the read is a
    participant's. An observer's read, whose cursor holds no set, judges
    nothing. Each chain that states which entries it admits calls it after
    each entry its walk reads (docs/adr/0229)."""
    if cursor.admission is None:
        return
    chain_admit(cursor.admission, rules, carrier, cursor.since(start), walk)
