# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A regular expression supplied at run time, checked where it enters
(docs/adr/0149, D3).

A value of ``regexp[N]`` is a text of at most N UTF-8 bytes that is an I-Regexp
(RFC 9485) whose Thompson automaton has at most the build's
``regexp_nfa_states`` states. The automaton is counted from the text alone,
without being built: one state per character, dot or class, one split per
alternative, ``?``, ``*`` and ``+``, every counted repetition expanded, and one
accepting state. A class is one state whatever its ranges, so the check reads
no Unicode data, and a value made under one Unicode version is one under every
later one.

The reading and the count are sce-rust-regexp's ``check``
(``backends/rust/regexp``), the one every runtime's reader is held to by
tests/json_text/payload_refusal.json. Matching a text against a value is the
Rust lane's (docs/adr/0149, D6); this lane holds, receives, sends and saves one.
"""

from __future__ import annotations

from typing import List, Optional, Tuple

#: The General Category values and groups RFC 9485's IsCategory names: each
#: group's letter, and the second letters of its values.
_CATEGORIES = {"L": "lmotu", "M": "cen", "N": "dlo", "P": "cdefios", "Z": "lps",
               "S": "ckmo", "C": "cfno"}

#: Where the value of a range quantifier stops: past every bound a build names,
#: so a count that reaches it is past the bound whatever its exact value, and no
#: text of digits is read as a number of its own length.
_CEILING = 10**18

#: The characters a SingleCharEsc names after its backslash.
_SINGLE = {c: c for c in "()*+-.?[\\]^{|}"}
_SINGLE.update({"n": "\n", "r": "\r", "t": "\t"})


class _Stop(Exception):
    """RFC 9485's grammar stops at the code point ``at``."""

    def __init__(self, at: int) -> None:
        super().__init__(at)
        self.at = at


class _Group:
    """One group while it is open: the states of the alternatives read so far,
    with the splits between them, and of the branch being read."""

    __slots__ = ("alternatives", "branch")

    def __init__(self) -> None:
        self.alternatives: Optional[int] = None
        self.branch = 0

    def alternative(self) -> None:
        self.alternatives = self.close()
        self.branch = 0

    def close(self) -> int:
        if self.alternatives is None:
            return self.branch
        return self.alternatives + self.branch + 1


class _Reader:
    __slots__ = ("text", "at")

    def __init__(self, text: str) -> None:
        self.text = text
        self.at = 0

    def peek(self, ahead: int = 0) -> Optional[str]:
        at = self.at + ahead
        return self.text[at] if at < len(self.text) else None

    def bump(self) -> Optional[str]:
        c = self.peek()
        if c is not None:
            self.at += 1
        return c

    def expect(self, want: str) -> None:
        if self.peek() != want:
            raise _Stop(self.at)
        self.at += 1

    def single(self) -> str:
        at = self.at
        c = self.bump()
        if c is None or c not in _SINGLE:
            raise _Stop(at)
        return _SINGLE[c]

    def category(self) -> None:
        """A catEsc or complEsc, from its ``p`` or ``P``."""
        self.bump()
        self.expect("{")
        major = self.peek()
        if major is None or major not in _CATEGORIES:
            raise _Stop(self.at)
        self.at += 1
        if self.peek() != "}":
            minor = self.peek()
            if minor is None or minor not in _CATEGORIES[major]:
                raise _Stop(self.at)
            self.at += 1
        self.expect("}")

    def escape(self) -> None:
        """An escape outside a class, from its backslash."""
        self.bump()
        if self.peek() in ("p", "P"):
            self.category()
        else:
            self.single()

    def class_char(self) -> str:
        at = self.at
        c = self.bump()
        if c is None or c in "[]-":
            raise _Stop(at)
        return self.single() if c == "\\" else c

    def class_expr(self) -> None:
        """A charClassExpr, from its ``[`` to its ``]``."""
        self.bump()
        if self.peek() == "^":
            self.bump()
        items = 0
        if self.peek() == "-":
            self.bump()
            items += 1
        while True:
            at = self.at
            c = self.peek()
            if c == "]":
                if items == 0:
                    raise _Stop(at)
                self.bump()
                return
            if c == "-":
                # A hyphen that ends no range stands last.
                self.bump()
                if self.peek() != "]":
                    raise _Stop(self.at)
            elif c == "\\" and self.peek(1) in ("p", "P"):
                self.bump()
                self.category()
                items += 1
            else:
                first = self.class_char()
                second = self.peek(1)
                if self.peek() == "-" and second is not None and second != "]":
                    self.bump()
                    last = self.class_char()
                    if ord(last) < ord(first):
                        raise _Stop(at)
                items += 1

    def count(self) -> Tuple[int, str]:
        """A QuantExact: its value and its digits past any leading zero. A value
        past ``_CEILING`` is held there: any count that large is past every
        bound, and the digits still compare exactly."""
        start = self.at
        while (self.peek() or "x") in "0123456789":
            self.at += 1
        if self.at == start:
            raise _Stop(self.at)
        digits = self.text[start:self.at].lstrip("0")
        value = int(digits or "0") if len(digits) < len(str(_CEILING)) else _CEILING
        return min(value, _CEILING), digits

    def piece(self, atom: int) -> int:
        """The atom of ``atom`` states read, with the quantifier after it."""
        at = self.at
        c = self.peek()
        if c in ("*", "+", "?"):
            self.bump()
            return atom + 1 if atom else 0
        if c != "{":
            return atom
        self.bump()
        low, low_digits = self.count()
        high: Optional[int] = low
        high_digits = low_digits
        if self.peek() == ",":
            self.bump()
            if self.peek() == "}":
                high = None
            else:
                high, high_digits = self.count()
        self.expect("}")
        if high is not None and (len(high_digits), high_digits) < (len(low_digits), low_digits):
            raise _Stop(at)
        if atom == 0:
            return 0
        # Expanded: the least count of copies, then one optional copy for each
        # more up to the most, or one split that repeats the last copy when there
        # is no most.
        copies = max(low, 1) if high is None else high
        if copies == 0:
            return 0
        return copies * atom + (1 if high is None else high - low)


def iregexp_states(text: str) -> Tuple[Optional[int], Optional[int]]:
    """``text`` read by RFC 9485's grammar (section 3), and the states of its
    Thompson automaton, its accepting state among them: ``(states, None)``, or
    ``(None, at)`` where the grammar stops at the code point ``at``. No
    recursion: a group is a frame of an explicit stack."""
    reader = _Reader(text)
    frames: List[_Group] = []
    group = _Group()
    try:
        while reader.peek() is not None:
            c = reader.peek()
            at = reader.at
            if c == "|":
                reader.bump()
                group.alternative()
                continue
            if c == "(":
                reader.bump()
                frames.append(group)
                group = _Group()
                continue
            if c == ")":
                if not frames:
                    raise _Stop(at)
                reader.bump()
                atom = group.close()
                group = frames.pop()
            elif c in "*+?{]}":
                raise _Stop(at)
            elif c == "[":
                reader.class_expr()
                atom = 1
            elif c == "\\":
                reader.escape()
                atom = 1
            else:
                reader.bump()
                atom = 1
            group.branch += reader.piece(atom)
        if frames:
            raise _Stop(reader.at)
    except _Stop as stop:
        return None, stop.at
    return group.close() + 1, None


def regexp_refused(text: str, states: int) -> Optional[Tuple[str, Optional[int]]]:
    """Why ``text`` is no regular expression whose automaton has at most
    ``states`` states: ``("invalid", None)`` with the sentence's ending, or
    ``("tooLarge", count)``; ``None`` for a text that is one. The bound of
    bytes is the text's type's, held before this."""
    count, stop = iregexp_states(text)
    if count is None:
        return "invalid", stop
    if count > states:
        return "tooLarge", count
    return None


def regexp_why(text: str, states: int) -> Optional[Tuple[str, bool]]:
    """Why ``text`` is no value of a type whose automaton has at most ``states``
    states, as a refusal says it after the value's path, and whether it is past
    that bound; ``None`` for a value that is one. The stop is the byte the
    grammar stops at, as sce-rust-regexp names it."""
    refused = regexp_refused(text, states)
    if refused is None:
        return None
    why, at = refused
    if why == "invalid":
        stop = len(text[:at].encode("utf-8"))
        return f"is no I-Regexp (RFC 9485): its grammar stops at byte {stop}", False
    return f"is a regular expression of {at} states, past the {states} its type holds", True
