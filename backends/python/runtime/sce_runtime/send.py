# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

"""The run-time judgements a ``<send>`` makes about the values its own
arguments evaluated to.

Port of the C++ ``SendHelper`` (``sce/include/common/SendHelper.h``), whose
Rust and Go ports are ``helpers::send`` and ``runtime/send.go``. A generated
send reads these rather than spelling the rules inline, so a ``typeexpr`` or a
``targetexpr`` is judged by the same rule on every backend.
"""

from __future__ import annotations

from typing import Optional

from .io_processors import (
    BASIC_HTTP_EVENT_PROCESSOR_URI,
    SCXML_EVENT_PROCESSOR_URI,
    SCXML_LOCATION_PREFIX,
    session_id_from_scxml_location,
)

MAX_DELAY_US = (1 << 63) - 1
"""The largest delay any engine can hold, in microseconds: the positive range
of a signed 64-bit count, because Kotlin's ``Long`` is signed and every engine
answers the same text the same way."""

_ASCII_WHITESPACE = " \t\n\r\f\v"
_DIGITS = frozenset("0123456789")


def is_supported_send_type(send_type: str) -> bool:
    """Whether this platform delivers through ``send_type``: the SCXML Event
    I/O Processor, named or defaulted, and the Basic HTTP one."""
    # §scxml-6.2 — a type outside this set is the same error as a type that
    # could not be evaluated: error.execution, and the message is discarded.
    return send_type in ("", SCXML_EVENT_PROCESSOR_URI, BASIC_HTTP_EVENT_PROCESSOR_URI)


def is_invalid_target(target: str) -> bool:
    """Whether ``target`` is one this processor cannot address (W3C test194):
    a target that opens with ``!``."""
    # §scxml-6.2 — a target the processor cannot address is refused with
    # error.execution before anything is delivered.
    return target.startswith("!")


def is_unreachable_target(target: str) -> bool:
    """Whether a target a ``<send targetexpr>`` evaluated to names nothing:
    empty, or the text ``undefined``. Such a send raises error.communication
    and delivers nothing.

    The Python copy of C++ ``SendHelper::isUnreachableTarget``."""
    # §scxml-C-1: the event is placed on the queue of the session the target
    # names, and an empty one names no session.
    return target == "" or target == "undefined"


def mesh_peer(target: str) -> Optional[str]:
    """The peer a ``<send target>`` names, when it names one: ``#`` followed
    by at least one character, where ``#_`` stays reserved for the targets
    W3C SCXML defines (``#_internal``, ``#_parent``, ...).

    The Python copy of C++ ``SendHelper::isMeshTarget``; every copy reads
    ``tests/mesh/mesh_target_cases.json``, so a target one of them routes over
    Mesh is one they all do."""
    if not target.startswith("#"):
        return None
    peer = target[1:]
    # §scxml-6.2.4: `#_` names the targets the processor itself defines, so a
    # name that starts with `_` is never a peer.
    return peer if peer and not peer.startswith("_") else None


def is_mesh_target(target: str) -> bool:
    """Whether a ``<send target>`` names a Mesh peer (see `mesh_peer`)."""
    return mesh_peer(target) is not None


TARGET_SELF = "self"
"""The sending session's own external queue."""
TARGET_INTERNAL = "internal"
"""``#_internal``: the sending session's internal queue."""
TARGET_PARENT = "parent"
"""``#_parent``: the session that invoked this one."""
TARGET_SESSION = "session"
"""A session named by ``#_scxml_<id>`` or by its published location."""
TARGET_INVOCATION = "invocation"
"""``#_<invokeid>``: an invocation of the sending session."""
TARGET_MESH = "mesh"
"""``#<name>``: a machine an SCE Mesh deployment binds."""
TARGET_UNREACHABLE = "unreachable"
"""A value naming no session: error.communication (§scxml-C-1)."""
TARGET_UNSUPPORTED = "unsupported"
"""A value this processor cannot address — ``bogus``, ``!invalid``, or a URI
of any scheme but its own locations, an http(s) URL included, which only a
BasicHTTP send reaches: error.execution (§scxml-6.2.4)."""


def classify_session_target(target: str, own_session_id: str) -> Optional[tuple[str, str]]:
    """Where a target that names a session by its id goes, for
    classify_target, or ``None`` for a value that is neither spelling of one.

    A session has two spellings of its address: ``#_scxml_<id>``, the id as
    written, and the location it publishes, ``sce://scxml/<id>``, the id
    percent-encoded (:func:`scxml_location`), whose escapes are read as the
    octets RFC 3986 makes them; those octets are an id only when they are
    UTF-8. The sender's own id, and the empty id of ``#_scxml_``, is
    ``TARGET_SELF``; a location whose id is empty or is not UTF-8 names no
    session and is ``TARGET_UNREACHABLE``; any other id is ``TARGET_SESSION``,
    which the engine reaches only when it is the sender's parent or a running
    child. The one reading of a session address on this runtime:
    :func:`classify_target` takes it for every target value, written or
    computed. ``tests/send_target/session_target_cases.json`` holds the cases
    every lane's reader is held to."""
    if target.startswith("#_scxml_"):
        session_id = target[len("#_scxml_"):]
        if not session_id or session_id == own_session_id:
            return TARGET_SELF, ""
        return TARGET_SESSION, session_id
    if not target.startswith(SCXML_LOCATION_PREFIX):
        return None
    located = session_id_from_scxml_location(target)
    if not located:
        return TARGET_UNREACHABLE, ""
    if located == own_session_id:
        return TARGET_SELF, ""
    return TARGET_SESSION, located


def classify_target(target: str, own_session_id: str) -> tuple[str, str]:
    """Where a ``<send>`` to the SCXML Event I/O Processor goes, read from its
    target value: a ``TARGET_*`` kind, and the session id (``TARGET_SESSION``)
    or invoke id (``TARGET_INVOCATION``) it names.

    The table C++ ``SendHelper::classifyTarget`` holds, and every channel's
    (§scxml-6.2.4, §scxml-C-1): a ``target`` written in the document and a
    ``targetexpr`` evaluated at run time are the same value and go to the same
    place, sent at once or after a delay. A URI of another scheme — C++'s
    ``Uri`` and ``Http``, which its Interpreter's target factory may serve — is
    ``TARGET_UNSUPPORTED`` here, as it is for every generated machine."""
    if is_unreachable_target(target):
        return TARGET_UNREACHABLE, ""
    if is_invalid_target(target):
        return TARGET_UNSUPPORTED, ""
    if target == "#_internal":
        return TARGET_INTERNAL, ""
    if target == "#_parent":
        return TARGET_PARENT, ""
    session = classify_session_target(target, own_session_id)
    if session is not None:
        return session
    if target.startswith("#_"):
        return TARGET_INVOCATION, target[2:]
    if is_mesh_target(target):
        return TARGET_MESH, ""
    return TARGET_UNSUPPORTED, ""


def parse_delay_us(text: str) -> Optional[int]:
    """A ``<send>`` delay in microseconds, or ``None`` when the text is not a
    time — a bare number included — so the caller raises the argument error
    rather than choosing a wait.

    The grammar is ARCHITECTURE.md's "Durations (Single Source of Truth)":
    surrounding ASCII whitespace aside, a non-negative number (digits with an
    optional fraction of at least one digit, or a leading ``.`` and digits; no
    sign, no exponent) followed directly by ``ms`` or ``s``, either case. The
    microseconds are computed in exact decimal, never through a float: a delay
    is held at the precision its text states, and a digit past the microsecond
    that is not zero rounds it up to the next one, since a delayed event is
    delivered no earlier than its delay. ``tests/durations/css2_time.json``
    holds the cases every engine is measured against."""
    # §scxml-6.2 — 'delay' and the value of 'delayexpr' must be a valid CSS2
    # time; anything else is not one.
    s = text.strip(_ASCII_WHITESPACE)
    lowered = s.lower()
    if lowered.endswith("ms"):
        number, scale = s[:-2], 1_000
    elif lowered.endswith("s"):
        number, scale = s[:-1], 1_000_000
    else:
        return None
    whole, point, fraction = number.partition(".")
    if not set(whole) <= _DIGITS or (point and (not fraction or not set(fraction) <= _DIGITS)):
        return None
    if not whole and not point:
        return None
    us = int(whole or "0") * scale
    # The fraction digits that name whole microseconds count; any other that
    # is not zero leaves a part of one, which rounds the delay up.
    place = scale // 10
    part = False
    for digit in fraction:
        if place == 0:
            part = part or digit != "0"
        else:
            us += int(digit) * place
            place //= 10
    if part:
        us += 1
    return us if us <= MAX_DELAY_US else None
