# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An independent model of the content-line codec, and the cases it writes.

`SCE_FORGE.md` §4.6.4 writes the wire rules of a `sce:encoding="content-line"`
codec once, and six backends implement them. This file is a seventh reading of
the same page, written from the page alone and not from any backend: it never
looks at a runtime, a template or a generated file, and it takes the entries of
the codec from the fixture's own document (`codec_content_line_event.scxml`), so
a change to the document moves the model with it.

It does two things, and `gen_cases.py` runs both:

* It writes the fixture's `cases` and `rejects` into `numerical_reference.json`:
  a hand-chosen set that reaches every rule of the page, and a seeded spread
  around them (round trips of drawn values, inputs that decode but would not be
  written that way, and a single fault put into a valid component). Each case
  carries the component as `encoded` bytes, which the backends compare against,
  and as `text`, which is what a reader can check against the page.
* It holds itself to its own output: every case is decoded and encoded again by
  the model and must come back, and every reject is refused by the model with
  the failure the case names. A case the model disagrees with is a case that was
  not written by it.

The cases are a consequence of the model, so a backend that disagrees with one
is a backend that reads the page differently from this file; which of the two is
wrong is decided against the page.

Failure names are the page's (`SCE_FORGE.md` §4.6.4, the table of failures).
"""

from __future__ import annotations

import json
import re
import xml.etree.ElementTree as ET
from dataclasses import dataclass, replace
from pathlib import Path

from named_bound import bound_number

RESOURCE = Path("tests/forge/resources/codec_content_line_event.scxml")
FIXTURE = "codec_content_line_event"

SCE = "{http://sce.dev/ext}"
SCXML = "{http://www.w3.org/2005/07/scxml}"

FOLD_WIDTH = 75

INT_RANGE = {
    "uint8": (0, 2**8 - 1),
    "uint16": (0, 2**16 - 1),
    "uint32": (0, 2**32 - 1),
    "uint64": (0, 2**64 - 1),
    "int8": (-(2**7), 2**7 - 1),
    "int16": (-(2**15), 2**15 - 1),
    "int32": (-(2**31), 2**31 - 1),
    "int64": (-(2**63), 2**63 - 1),
}

NAME = re.compile(rb"[A-Za-z0-9-]+")


def fails(name: str):
    return ("fails", name)


def past(n: int, bound: int | None) -> bool:
    """Whether `n` is past `bound`; nothing is past a bound the document does
    not state."""
    return bound is not None and n > bound


def is_control(byte: int) -> bool:
    return (byte < 0x20 and byte != 0x09) or byte == 0x7F


@dataclass
class Vocabulary:
    """The enum an entry reads by text (docs/adr/0015): each variant's text and
    the carrier value it stands for, in declaration order. The text is the
    variant's `sce:text`, else its declared name."""

    rows: list[tuple[str, int]]

    def carrier_of(self, raw: bytes):
        """The carrier of the first variant whose text `raw` is, ASCII
        case-insensitively, or None. Only the 26 letters fold: a character
        that Unicode folds to one (U+017F, U+0131) is not that letter."""
        folded = raw.lower()
        for text, carrier in self.rows:
            if text.encode().lower() == folded:
                return carrier
        return None

    def text_of(self, carrier: int):
        """The text of the variant with that carrier, as the enum declares it,
        or None for a carrier of an open enum that no variant declares."""
        return next((t for t, c in self.rows if c == carrier), None)

    def recased(self, rng) -> "Vocabulary":
        """The same vocabulary with each text in other letter case, which a
        reader must take for the same variants."""
        def other(text: str) -> str:
            return "".join(c.lower() if rng.below(2) else c.upper() for c in text)

        return Vocabulary([(other(t), c) for t, c in self.rows])


@dataclass
class Entry:
    id: str
    prop: str
    param: str | None
    type: str
    text: bool
    required: bool
    #: Each bound is `None` where the document states none: the protocol bounds
    #: that by nothing (docs/adr/0077 §7), and no reader or writer judges it.
    max_size: int | None
    max_count: int | None
    #: `sce:repeated="true"`: the property occurs on several lines, a list of
    #: them, which `sce:max-count` bounds where it is written.
    repeated: bool = False
    #: `sce:separator` and `sce:max-values` (docs/adr/0014): the value of one line
    #: is a list cut at the separator.
    separator: str | None = None
    max_values: int | None = None
    #: An `enum:<alias>` entry (docs/adr/0015): the vocabulary it reads and writes.
    vocabulary: Vocabulary | None = None


def load_vocabulary(codec: Path, root, alias: str) -> Vocabulary:
    """The variants of the enum the codec imports as `alias`, from that enum's
    own document."""
    source = next(
        i.attrib["src"] for i in root.findall(SCE + "import") if i.attrib["as"] == alias
    )
    enum = ET.parse(codec.parent / source).getroot()
    rows = []
    for variant in enum.iter(SCE + "variant"):
        name = variant.attrib["name"]
        rows.append((variant.attrib.get(SCE + "text", name), int(variant.attrib["value"])))
    return Vocabulary(rows)


def load(path: Path = RESOURCE):
    """The component and the entries of the codec document."""
    root = ET.parse(path).getroot()
    component = root.attrib[SCE + "component"]
    entries = []
    for data in root.find(SCXML + "datamodel"):
        if data.attrib.get(SCE + "direction") == "in":
            continue
        size = data.attrib.get(SCE + "max-size")
        count = data.attrib.get(SCE + "max-count")
        values = data.attrib.get(SCE + "max-values")
        written = data.attrib[SCE + "type"]
        # An entry of a bare type must be present and `optional<T>` may be absent
        # (docs/adr/0055, section 8): the type says it, and no `sce:required` does.
        optional = written.startswith("optional<") and written.endswith(">")
        type_ = written[len("optional<") : -1] if optional else written
        entries.append(
            Entry(
                id=data.attrib["id"],
                prop=data.attrib[SCE + "property"],
                param=data.attrib.get(SCE + "param"),
                type=type_,
                text=data.attrib.get(SCE + "value") == "text",
                required=not optional,
                max_size=bound_number(size) if size else None,
                max_count=bound_number(count) if count else None,
                repeated=data.attrib.get(SCE + "repeated") == "true",
                separator=data.attrib.get(SCE + "separator"),
                max_values=bound_number(values) if values else None,
                vocabulary=(
                    load_vocabulary(path, root, type_.removeprefix("enum:"))
                    if type_.startswith("enum:")
                    else None
                ),
            )
        )
    return component, entries


# ── Reading ─────────────────────────────────────────────────────────────


def unfold(data: bytes):
    """The logical lines of `data` as (text, terminated). A line break is CRLF or
    LF; a physical line that starts with a space or a tab continues the one
    before it, the break and that one character gone."""
    parts = data.split(b"\n")
    tail = parts.pop()
    physical = [(p[:-1] if p.endswith(b"\r") else p, True) for p in parts]
    if tail:
        physical.append((tail, False))
    lines = []
    for body, terminated in physical:
        if lines and body[:1] in (b" ", b"\t"):
            lines[-1] = (lines[-1][0] + body[1:], terminated)
        else:
            lines.append((body, terminated))
    return lines


def split_head(body: bytes):
    """(name, separator, index after the separator), or None."""
    m = NAME.match(body)
    if not m:
        return None
    sep = body[m.end() : m.end() + 1]
    if sep not in (b";", b":"):
        return None
    return m.group(0), sep, m.end() + 1


def read_text(raw: bytes, text: bool, max_size: int | None):
    """A string value, byte by byte: the first failure in line order."""
    out = bytearray()
    i = 0
    while i < len(raw):
        c = raw[i]
        i += 1
        if text and c == 0x5C:
            if i >= len(raw):
                return fails("line-bad-escape")
            e = raw[i]
            i += 1
            mapped = {0x5C: 0x5C, 0x3B: 0x3B, 0x2C: 0x2C, 0x6E: 0x0A, 0x4E: 0x0A}.get(e)
            if mapped is None:
                return fails("line-bad-escape")
            c = mapped
        elif is_control(c):
            return fails("line-bad-value")
        if past(len(out) + 1, max_size):
            return fails("line-too-long")
        out.append(c)
    try:
        return ("ok", bytes(out).decode("utf-8"))
    except UnicodeDecodeError:
        return fails("line-bad-value")


def read_number(raw: bytes, type_: str):
    if not re.fullmatch(rb"[+-]?[0-9]+", raw):
        return fails("line-bad-value")
    low, high = INT_RANGE[type_]
    if raw.startswith(b"-") and low == 0:
        return fails("line-bad-value")
    value = int(raw)
    return ("ok", value) if low <= value <= high else fails("line-bad-value")


def read_bool(raw: bytes):
    word = raw.upper()
    if word == b"TRUE":
        return ("ok", True)
    if word == b"FALSE":
        return ("ok", False)
    return fails("line-bad-value")


def read_enum(raw: bytes, vocabulary: Vocabulary):
    """The carrier of the variant `raw` is the text of. A text no variant
    declares is a bad value, whatever the bytes are: nothing of it is kept, and
    it is not read as a TEXT, so a backslash in it is not an escape."""
    carrier = vocabulary.carrier_of(raw)
    return ("ok", carrier) if carrier is not None else fails("line-bad-value")


def split_values(raw: bytes, separator: int, text: bool):
    """The raw parts of a line's value cut at `separator`, before any is
    unescaped. In a TEXT a backslash takes the next byte with it, so a separator
    it precedes is part of the value (docs/adr/0014); in any other value there is
    no escape and every separator cuts. A backslash that ends the value stays on
    its part, where reading the part refuses it."""
    parts = []
    current = bytearray()
    i = 0
    while i < len(raw):
        c = raw[i]
        if text and c == 0x5C and i + 1 < len(raw):
            current += raw[i : i + 2]
            i += 2
        elif c == separator:
            parts.append(bytes(current))
            current = bytearray()
            i += 1
        else:
            current.append(c)
            i += 1
    parts.append(bytes(current))
    return parts


def read_values(raw: bytes, entry: "Entry"):
    """A line's list of values, judged left to right: the first failure is the
    line's. A part past `sce:max-values` is too many, an empty one is a bad value,
    any other is unescaped and held to `sce:max-size`."""
    values = []
    for index, part in enumerate(split_values(raw, ord(entry.separator), entry.text)):
        if past(index + 1, entry.max_values):
            return fails("line-too-many")
        if part == b"":
            return fails("line-bad-value")
        read = read_text(part, entry.text, entry.max_size)
        if read[0] == "fails":
            return read
        values.append(read[1])
    return ("ok", values)


def scan_param_values(body: bytes, i: int):
    """The values of one parameter from `i`: ([bytes], index of the `;` or `:`
    that follows), or None when the line does not admit it."""
    values = []
    while True:
        if body[i : i + 1] == b'"':
            close = body.find(b'"', i + 1)
            if close < 0:
                return None
            values.append(body[i + 1 : close])
            i = close + 1
        else:
            j = i
            while j < len(body) and body[j : j + 1] not in (b";", b":", b",", b'"'):
                j += 1
            if body[j : j + 1] == b'"':
                return None
            values.append(body[i:j])
            i = j
        follow = body[i : i + 1]
        if follow == b",":
            i += 1
            continue
        if follow in (b";", b":"):
            return values, i
        return None


class Model:
    def __init__(self, component: str, entries: list[Entry]):
        self.component = component.encode()
        self.entries = entries
        self.values = [e for e in entries if e.param is None]
        self.params_of = {
            v.id: [
                p
                for p in entries
                if p.param is not None and p.prop.upper() == v.prop.upper()
            ]
            for v in self.values
        }
        #: A repeated property that declares a parameter, or whose line holds a
        #: list of values, reads each line into a record (docs/adr/0014).
        self.records = {
            v.id for v in self.values if v.repeated and (self.params_of[v.id] or v.separator)
        }
        #: The entries a decoded object names at its top: a record's parameters are
        #: members of its records and not entries of the object.
        in_record = {p.id for v in self.values if v.id in self.records for p in self.params_of[v.id]}
        self.top = [e for e in entries if e.id not in in_record]

    def initial(self, entry: Entry):
        """What a decoded object holds for `entry` when no line gave it a value."""
        return [] if (entry.repeated or entry.separator) else None

    # -- decode --------------------------------------------------------

    def decode(self, data: bytes):
        lines = unfold(data)
        n = len(lines)
        i = 0
        while True:
            if i >= n:
                return fails("need-more-bytes")
            body, terminated = lines[i]
            i += 1
            if not terminated:
                return fails("need-more-bytes")
            head = split_head(body)
            if (
                head
                and head[1] == b":"
                and head[0].upper() == b"BEGIN"
                and body[head[2] :].upper() == self.component.upper()
            ):
                break
        got = {e.id: self.initial(e) for e in self.top}
        appeared = set()
        depth = 0
        while True:
            if i >= n:
                return fails("need-more-bytes")
            body, terminated = lines[i]
            i += 1
            head = split_head(body)
            if depth > 0:
                if head and head[1] == b":":
                    name = head[0].upper()
                    if name == b"BEGIN":
                        depth += 1
                    elif name == b"END":
                        depth -= 1
                continue
            if head is None:
                return fails("line-malformed" if terminated else "need-more-bytes")
            name = head[0].upper()
            if head[1] == b":":
                if name == b"END":
                    if body[head[2] :].upper() == self.component.upper():
                        break
                    return fails("line-malformed" if terminated else "need-more-bytes")
                if terminated and name == b"BEGIN":
                    depth = 1
                    continue
            if not terminated:
                return fails("need-more-bytes")
            entry = next((v for v in self.values if v.prop.upper().encode() == name), None)
            if entry is None:
                continue
            failure = self.read_line(entry, body, head, got, appeared)
            if failure:
                return failure
        for e in self.top:
            if not e.required:
                continue
            # A property is missing when no line of it appeared; a parameter of a
            # single-valued property, when it never took a value.
            missing = e.id not in appeared if e.param is None else got[e.id] is None
            if missing:
                return fails("line-required-missing")
        return ("ok", got)

    def read_line(self, entry: Entry, body: bytes, head, got, appeared):
        if entry.repeated:
            if past(len(got[entry.id]) + 1, entry.max_count):
                return fails("line-too-many")
        elif entry.id in appeared:
            return fails("line-too-many")
        declared = {p.param.upper().encode(): p for p in self.params_of[entry.id]}
        i = head[2]
        separator = head[1]
        seen = {}
        while separator == b";":
            m = NAME.match(body, i)
            if not m:
                return fails("line-malformed")
            name = m.group(0).upper()
            i = m.end()
            if body[i : i + 1] != b"=":
                return fails("line-malformed")
            scanned = scan_param_values(body, i + 1)
            if scanned is None:
                return fails("line-malformed")
            values, i = scanned
            separator = body[i : i + 1]
            i += 1
            param = declared.get(name)
            if param is None:
                continue
            if param.id in seen:
                return fails("line-too-many")
            if param.vocabulary:
                read = read_enum(values[0], param.vocabulary)
            else:
                read = read_text(values[0], False, param.max_size)
            if read[0] == "fails":
                return read
            if len(values) > 1:
                return fails("line-bad-value")
            seen[param.id] = read[1]
        # A line of a record is judged for its required parameters once they are
        # read, and before its value is looked at (docs/adr/0014).
        if entry.id in self.records:
            for p in self.params_of[entry.id]:
                if p.required and p.id not in seen:
                    return fails("line-required-missing")
        raw = body[i:]
        if entry.separator:
            read = read_values(raw, entry)
        elif entry.vocabulary:
            read = read_enum(raw, entry.vocabulary)
        elif entry.type == "string":
            read = read_text(raw, entry.text, entry.max_size)
        elif entry.type == "bool":
            read = read_bool(raw)
        else:
            read = read_number(raw, entry.type)
        if read[0] == "fails":
            return read
        appeared.add(entry.id)
        if entry.id in self.records:
            record = {p.id: seen.get(p.id) for p in self.params_of[entry.id]}
            record["values" if entry.separator else "value"] = read[1]
            got[entry.id].append(record)
        elif entry.repeated:
            got[entry.id].append(read[1])
        else:
            got[entry.id] = read[1]
            got.update(seen)
        return None

    # -- encode --------------------------------------------------------

    def encode(self, decoded: dict):
        out = bytearray(b"BEGIN:" + self.component + b"\r\n")
        for entry in self.values:
            params = self.params_of[entry.id]
            if entry.id in self.records:
                records = decoded.get(entry.id) or []
                if past(len(records), entry.max_count):
                    return fails("line-too-many")
                if entry.required and not records:
                    return fails("line-required-missing")
                for record in records:
                    member = "values" if entry.separator else "value"
                    line = self.line(entry, params, record, record.get(member))
                    if line[0] == "fails":
                        return line
                    out += line[1]
                continue
            if entry.repeated:
                values = decoded.get(entry.id) or []
                if past(len(values), entry.max_count):
                    return fails("line-too-many")
                if entry.required and not values:
                    return fails("line-required-missing")
                for value in values:
                    line = self.line(entry, [], decoded, value)
                    if line[0] == "fails":
                        return line
                    out += line[1]
                continue
            value = decoded.get(entry.id)
            if not value and entry.separator:
                value = None
            if value is None:
                if entry.required:
                    return fails("line-required-missing")
                if any(decoded.get(p.id) is not None for p in params):
                    return fails("line-required-missing")
                continue
            line = self.line(entry, params, decoded, value)
            if line[0] == "fails":
                return line
            out += line[1]
        out += b"END:" + self.component + b"\r\n"
        return ("ok", bytes(out))

    def line(self, entry: Entry, params, decoded: dict, value):
        units = [bytes([b]) for b in entry.prop.encode()]
        for p in params:
            pv = decoded.get(p.id)
            if pv is None:
                if p.required:
                    return fails("line-required-missing")
                continue
            if p.vocabulary:
                # A text is letters, digits and hyphens, so it is never quoted.
                text = p.vocabulary.text_of(pv)
                if text is None:
                    return fails("line-bad-value")
                units += [b";"] + [bytes([b]) for b in p.param.encode()] + [b"="]
                units += [bytes([b]) for b in text.encode()]
                continue
            raw = pv.encode("utf-8")
            if past(len(raw), p.max_size):
                return fails("line-too-long")
            if any(b == 0x22 or is_control(b) for b in raw):
                return fails("line-bad-value")
            quoted = any(b in b":;," for b in raw)
            units += [b";"] + [bytes([b]) for b in p.param.encode()] + [b"="]
            if quoted:
                units.append(b'"')
            units += [c.encode("utf-8") for c in pv]
            if quoted:
                units.append(b'"')
        units.append(b":")
        if entry.separator:
            if not value:
                return fails("line-required-missing")
            if past(len(value), entry.max_values):
                return fails("line-too-many")
            for index, item in enumerate(value):
                if index:
                    units.append(entry.separator.encode())
                written = self.string_units(entry, item, in_list=True)
                if written[0] == "fails":
                    return written
                units += written[1]
        elif entry.vocabulary:
            text = entry.vocabulary.text_of(value)
            if text is None:
                return fails("line-bad-value")
            units += [bytes([b]) for b in text.encode()]
        elif entry.type == "string":
            written = self.string_units(entry, value, in_list=False)
            if written[0] == "fails":
                return written
            units += written[1]
        elif entry.type == "bool":
            units += [bytes([b]) for b in (b"TRUE" if value else b"FALSE")]
        else:
            low, high = INT_RANGE[entry.type]
            if not low <= value <= high:
                return fails("line-bad-value")
            units += [bytes([b]) for b in str(value).encode()]
        return ("ok", fold(units) + b"\r\n")

    def string_units(self, entry: Entry, value: str, in_list: bool):
        """The units a string value is written as, or the failure that refuses it.
        In a list a value that is empty is refused, and so is one that is not a
        TEXT and holds the separator: either would be read back as other than it
        was (docs/adr/0014)."""
        raw = value.encode("utf-8")
        if past(len(raw), entry.max_size):
            return fails("line-too-long")
        if any(is_control(b) and not (entry.text and b == 0x0A) for b in raw):
            return fails("line-bad-value")
        if in_list and (not raw or (not entry.text and entry.separator.encode() in raw)):
            return fails("line-bad-value")
        units = []
        for c in value:
            if entry.text and c in "\\;,\n":
                units.append(b"\\" + {"\\": b"\\", ";": b";", ",": b",", "\n": b"n"}[c])
            else:
                units.append(c.encode("utf-8"))
        return ("ok", units)


def fold(units: list[bytes]) -> bytes:
    """One logical line from its units, cut before the unit that would take a
    physical line past the fold width."""
    out = bytearray()
    column = 0
    for unit in units:
        if column + len(unit) > FOLD_WIDTH:
            out += b"\r\n "
            column = 1
        out += unit
        column += len(unit)
    return bytes(out)


# ── The cases ───────────────────────────────────────────────────────────

BASE = {
    "uid": "evt-1",
    "dtstart": "20261008T090000",
    "dtstartTzid": "Asia/Seoul",
}


def decoded_of(**fields):
    """A full `decoded` object: every entry named, absent as null and an empty
    list."""
    out = {
        "uid": None,
        "dtstart": None,
        "dtstartTzid": None,
        "summary": None,
        "description": None,
        "organizer": None,
        "organizerCn": None,
        "rrule": None,
        "exdate": [],
        "sequence": None,
        "priority": None,
        "allDay": None,
    }
    out.update(BASE)
    out.update(fields)
    return out


def based(**fields):
    """`decoded_of` over the required lines `component()` writes."""
    return decoded_of(
        **{"uid": "u", "dtstart": "20260101T000000", "dtstartTzid": "Z", **fields}
    )


LONG_DESCRIPTION = (
    "Quarterly planning for the platform group: roadmap review, staffing, "
    "budget and the list of risks carried over from the last quarter, "
    "with notes."
)

#: (note, decoded) — each is written by the model and read back.
HAND_CASES = [
    ("the smallest component: the required entries, their parameter, nothing else", decoded_of()),
    (
        "every entry present; the list has as many values as it holds",
        decoded_of(
            summary="Design review",
            description="Agenda attached.",
            organizer="mailto:kim@example.org",
            organizerCn="Kim",
            rrule="FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10",
            exdate=["20261015T090000", "20261022T090000", "20261029T090000"],
            sequence=65535,
            priority=-2147483648,
            allDay=True,
        ),
    ),
    (
        "a TEXT writes its backslash, semicolon, comma and line feed as escapes",
        decoded_of(summary="a;b,c\\d\ne"),
    ),
    (
        "a parameter holding a comma is written between quotes",
        decoded_of(organizer="mailto:kim@example.org", organizerCn="Kim, Lee"),
    ),
    (
        "a parameter holding a colon and a semicolon is written between quotes",
        decoded_of(dtstartTzid="Zone:A;B"),
    ),
    (
        "a value past 75 octets is folded; the cut is before the unit that would pass it",
        decoded_of(description=LONG_DESCRIPTION),
    ),
    (
        "a cut falls between two characters of two octets, and none is split",
        decoded_of(description="\u00e9" * 80),
    ),
    (
        "a cut falls before a character of four octets that would pass the width",
        decoded_of(description="x" * 52 + "\U0001F600" * 20),
    ),
    (
        "a cut falls before an escape, and the escape is not split",
        decoded_of(description="x" * 55 + ";" * 20),
    ),
    (
        "zero, false and an empty string are values like another",
        decoded_of(summary="", sequence=0, priority=0, allDay=False),
    ),
    (
        "the bounds of the widest integer types the document names",
        decoded_of(sequence=1, priority=2147483647, allDay=True),
    ),
    (
        "an unreserved character that is not ASCII is written as it is",
        decoded_of(summary="\ud55c\uae00 \u2713"),
    ),
]

CANON = decoded_of(
    summary="Review",
    organizer="mailto:kim@example.org",
    organizerCn="Kim",
    exdate=["20261015T090000"],
    sequence=2,
    priority=5,
    allDay=False,
)

COMPONENT_HEAD = b"BEGIN:VEVENT\r\n"
COMPONENT_TAIL = b"END:VEVENT\r\n"
BASE_LINES = b"UID:u\r\nDTSTART;TZID=Z:20260101T000000\r\n"


def component(*lines: bytes, base: bytes = BASE_LINES) -> bytes:
    return COMPONENT_HEAD + base + b"".join(lines) + COMPONENT_TAIL


#: (note, decoded, input) — inputs that decode to `decoded` and are not what the
#: encoder writes for it.
HAND_ACCEPTS = [
    (
        "LF line ends and lower-case names are read",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z", summary="s"),
        b"begin:vevent\nuid:u\ndtstart;tzid=Z:20260101T000000\nsummary:s\nend:vevent\n",
    ),
    (
        "a value cut by a fold is read whole, and a tab folds like a space",
        decoded_of(uid="abcdef", dtstart="20260101T000000", dtstartTzid="Z"),
        b"BEGIN:VEVENT\r\nUID:abc\r\n def\r\nDTSTART;TZID=Z:20260101T000000\r\nEND:VEVENT\r\n".replace(
            b"abc\r\n def", b"ab\r\n\tc\r\n d\r\n ef"
        ),
    ),
    (
        "a name cut by a fold is read whole",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        b"BEGIN:VEVENT\r\nUI\r\n D:u\r\nDTSTART;TZ\r\n ID=Z:20260101T000000\r\nEND:VEVENT\r\n",
    ),
    (
        "a character of two octets cut between them is whole once unfolded",
        based(summary="\u00e9"),
        component(b"SUMMARY:\xc3\r\n \xa9\r\n"),
    ),
    (
        "the lines around the component are not the codec's",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//y//EN\r\n"
        + component()
        + b"END:VCALENDAR\r\n",
    ),
    (
        "a property the codec does not declare is skipped, whatever it holds",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        component(b"X-NOISE;A=\"b:c\";D=e,f:ggg\\xhh\r\n", b"LOCATION:Room 4\r\n"),
    ),
    (
        "a nested component is skipped whole, its own properties included",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        component(
            b"BEGIN:VALARM\r\n",
            b"UID:inner\r\n",
            b"BEGIN:X-NESTED\r\n",
            b"END:X-NESTED\r\n",
            b"ACTION:DISPLAY\r\n",
            b"END:VALARM\r\n",
        ),
    ),
    (
        "properties come in any order",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z", summary="s"),
        b"BEGIN:VEVENT\r\nSUMMARY:s\r\nDTSTART;TZID=Z:20260101T000000\r\nUID:u\r\nEND:VEVENT\r\n",
    ),
    (
        "a parameter no entry declares is skipped, and one that does is found among them",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;VALUE=DATE-TIME;TZID=Z;X-Q=\"a,b\",c:20260101T000000\r\nEND:VEVENT\r\n",
    ),
    (
        "an unescaped semicolon or comma in a TEXT is itself; N is a line feed too",
        based(summary="a;b,c\nd"),
        component(b"SUMMARY:a;b,c\\Nd\r\n"),
    ),
    (
        "a backslash in a value that is not a TEXT is a byte like another",
        based(rrule="a\\nb"),
        component(b"RRULE:a\\nb\r\n"),
    ),
    (
        "a plus sign and leading zeros are read in a number",
        based(sequence=7, priority=-3),
        component(b"SEQUENCE:+007\r\n", b"PRIORITY:-003\r\n"),
    ),
    (
        "true and false are read in either case",
        based(allDay=True),
        component(b"X-ALL-DAY:true\r\n"),
    ),
    (
        "the END line needs no line break after it",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        COMPONENT_HEAD + BASE_LINES + b"END:VEVENT",
    ),
    (
        "bytes after the END line are the next component's and are not read",
        decoded_of(uid="u", dtstart="20260101T000000", dtstartTzid="Z"),
        component() + b"BEGIN:VEVENT\r\nUID:next\r\n",
    ),
    (
        "a parameter value may be empty, and a value too",
        decoded_of(uid="", dtstart="20260101T000000", dtstartTzid="", summary=""),
        b"BEGIN:VEVENT\r\nUID:\r\nDTSTART;TZID=:20260101T000000\r\nSUMMARY:\r\nEND:VEVENT\r\n",
    ),
]

#: (why, input, failure) — single faults in an otherwise valid component. An
#: empty input is not here: a reject vector carries at least one byte (a C array
#: has no zero length), and every backend's own test holds the empty input.
HAND_REJECTS = [
    ("the input ends before the component begins", b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\n", "need-more-bytes"),
    ("the component begins and nothing follows", b"BEGIN:VEVENT\r\n", "need-more-bytes"),
    ("the END line is missing", COMPONENT_HEAD + BASE_LINES, "need-more-bytes"),
    ("the END line is cut short", COMPONENT_HEAD + BASE_LINES + b"END:VEVE", "need-more-bytes"),
    ("the last property is cut short", COMPONENT_HEAD + BASE_LINES + b"SUMMARY:ab", "need-more-bytes"),
    ("a nested component never ends", component(b"BEGIN:VALARM\r\n", b"ACTION:AUDIO\r\n"), "need-more-bytes"),
    ("an empty line inside the component", component(b"\r\n"), "line-malformed"),
    ("a line with a name and no separator", component(b"SUMMARY\r\n"), "line-malformed"),
    ("a line whose name is not a name", component(b"=x:y\r\n"), "line-malformed"),
    ("a line that begins with a separator", component(b":x\r\n"), "line-malformed"),
    ("an END that is another component's", COMPONENT_HEAD + BASE_LINES + b"END:VTODO\r\n", "line-malformed"),
    ("a parameter with no equals sign", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID:20260101T000000\r\nEND:VEVENT\r\n", "line-malformed"),
    ("a quoted parameter value that never closes", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=\"Z:20260101T000000\r\nEND:VEVENT\r\n", "line-malformed"),
    ("text after the closing quote of a parameter value", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=\"Z\"x:20260101T000000\r\nEND:VEVENT\r\n", "line-malformed"),
    ("a quote inside an unquoted parameter value", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=a\"b:20260101T000000\r\nEND:VEVENT\r\n", "line-malformed"),
    ("a parameter with no name", component(b"SUMMARY;=x:y\r\n"), "line-malformed"),
    ("a parameter of a property nobody reads is still a parameter of a declared one: DTSTART's has no colon", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=Z\r\nEND:VEVENT\r\n", "line-malformed"),
    ("the required UID is absent", b"BEGIN:VEVENT\r\nDTSTART;TZID=Z:20260101T000000\r\nEND:VEVENT\r\n", "line-required-missing"),
    ("the required DTSTART is absent", b"BEGIN:VEVENT\r\nUID:u\r\nEND:VEVENT\r\n", "line-required-missing"),
    ("the required TZID of DTSTART is absent", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART:20260101T000000\r\nEND:VEVENT\r\n", "line-required-missing"),
    ("UID occurs twice", component(b"UID:v\r\n"), "line-too-many"),
    ("TZID is given twice in one line", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=A;TZID=B:20260101T000000\r\nEND:VEVENT\r\n", "line-too-many"),
    ("a fourth EXDATE past the list's three", component(b"EXDATE:1\r\n", b"EXDATE:2\r\n", b"EXDATE:3\r\n", b"EXDATE:4\r\n"), "line-too-many"),
    ("a UID of 25 octets past its 24", b"BEGIN:VEVENT\r\nUID:" + b"x" * 25 + b"\r\nDTSTART;TZID=Z:20260101T000000\r\nEND:VEVENT\r\n", "line-too-long"),
    ("a SUMMARY of 25 octets once unescaped", component(b"SUMMARY:" + b"x" * 25 + b"\r\n"), "line-too-long"),
    ("a TZID of 25 octets past its 24", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=" + b"z" * 25 + b":20260101T000000\r\nEND:VEVENT\r\n", "line-too-long"),
    ("an EXDATE of 21 octets past its 20", component(b"EXDATE:" + b"d" * 21 + b"\r\n"), "line-too-long"),
    ("a backslash before a letter that is not an escape", component(b"SUMMARY:a\\xb\r\n"), "line-bad-escape"),
    ("a backslash that ends the value", component(b"SUMMARY:ab\\\r\n"), "line-bad-escape"),
    ("a control character in a UID", b"BEGIN:VEVENT\r\nUID:a\x01b\r\nDTSTART;TZID=Z:20260101T000000\r\nEND:VEVENT\r\n", "line-bad-value"),
    ("a carriage return alone inside a value", component(b"RRULE:a\rb\r\n"), "line-bad-value"),
    ("a delete character in a value", component(b"RRULE:a\x7fb\r\n"), "line-bad-value"),
    ("bytes that are not UTF-8 in a value", component(b"RRULE:a\xffb\r\n"), "line-bad-value"),
    ("an incomplete UTF-8 sequence at the end of a value", component(b"RRULE:a\xc3\r\n"), "line-bad-value"),
    ("a number past its type: 65536 in a uint16", component(b"SEQUENCE:65536\r\n"), "line-bad-value"),
    ("a minus sign on an unsigned number", component(b"SEQUENCE:-1\r\n"), "line-bad-value"),
    ("a number that is not digits", component(b"SEQUENCE:12a\r\n"), "line-bad-value"),
    ("a number with a space in it", component(b"SEQUENCE: 1\r\n"), "line-bad-value"),
    ("no digits at all", component(b"SEQUENCE:\r\n"), "line-bad-value"),
    ("2147483648 in an int32", component(b"PRIORITY:2147483648\r\n"), "line-bad-value"),
    ("-2147483649 in an int32", component(b"PRIORITY:-2147483649\r\n"), "line-bad-value"),
    ("a number with more digits than any type holds", component(b"PRIORITY:" + b"9" * 60 + b"\r\n"), "line-bad-value"),
    ("a truth value that is not one", component(b"X-ALL-DAY:yes\r\n"), "line-bad-value"),
    ("a truth value with extra letters", component(b"X-ALL-DAY:TRUEE\r\n"), "line-bad-value"),
    ("two values for a parameter that holds one", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=a,b:20260101T000000\r\nEND:VEVENT\r\n", "line-bad-value"),
    ("two quoted values for a parameter that holds one", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=\"a\",\"b\":20260101T000000\r\nEND:VEVENT\r\n", "line-bad-value"),
    ("a control character in a parameter value", b"BEGIN:VEVENT\r\nUID:u\r\nDTSTART;TZID=a\x02b:20260101T000000\r\nEND:VEVENT\r\n", "line-bad-value"),
]


class SplitMix64:
    """Sebastiano Vigna's SplitMix64, so a seed means one stream everywhere."""

    def __init__(self, seed: int) -> None:
        self.state = seed & (2**64 - 1)

    def next(self) -> int:
        self.state = (self.state + 0x9E3779B97F4A7C15) & (2**64 - 1)
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & (2**64 - 1)
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & (2**64 - 1)
        return z ^ (z >> 31)

    def below(self, bound: int) -> int:
        return self.next() % bound

    def between(self, low: int, high: int) -> int:
        return low + self.below(high - low + 1)

    def pick(self, items):
        return items[self.below(len(items))]


SEED = 0xE116_0001

#: Characters a drawn string takes from: plain, the three a TEXT escapes, a line
#: feed, a space, a quote, a colon, and characters of two, three and four octets.
PLAIN = list("abcXYZ019-_./ ") + [";", ",", ":", "\\", "\u00e9", "\u20ac", "\U0001F600", "\ud55c"]
#: A TEXT may hold a line feed, which it writes as an escape.
TEXT = PLAIN + ["\n", '"']
#: A value carried as written may hold a quote; a parameter value may not.
VALUE = PLAIN + ['"']
PARAM = PLAIN


def draw_text(rng: SplitMix64, limit: int, alphabet=VALUE) -> str:
    """A string of at most `limit` octets."""
    out = ""
    for _ in range(rng.between(0, limit)):
        c = rng.pick(alphabet)
        if len((out + c).encode("utf-8")) > limit:
            break
        out += c
    return out


def draw_decoded(rng: SplitMix64, entries: list[Entry]) -> dict:
    out = decoded_of()
    out["uid"] = draw_text(rng, 24)
    out["dtstart"] = draw_text(rng, 20)
    out["dtstartTzid"] = draw_text(rng, 24, PARAM)
    for e in entries:
        if e.id in ("uid", "dtstart", "dtstartTzid", "organizerCn"):
            continue
        if e.repeated:
            out[e.id] = [draw_text(rng, e.max_size) for _ in range(rng.between(0, e.max_count))]
        elif rng.below(3) == 0:
            continue
        elif e.type == "string":
            out[e.id] = draw_text(rng, e.max_size, TEXT if e.text else VALUE)
        elif e.type == "bool":
            out[e.id] = bool(rng.below(2))
        else:
            low, high = INT_RANGE[e.type]
            out[e.id] = rng.pick([low, high, 0, 1, rng.between(low, high)])
    if out["organizer"] is not None and rng.below(2):
        out["organizerCn"] = draw_text(rng, 24, PARAM)
    return out


def reshape(rng: SplitMix64, text: bytes) -> bytes:
    """A reading of `text` that means the same: LF for CRLF, other case in the
    names, a fold at drawn places (even inside a character), extra lines the
    codec ignores around and inside the component."""
    lines = [body for body, _ in unfold(text)]
    out = []
    for line in lines:
        name_end = min((line.find(c) for c in (b";", b":") if line.find(c) >= 0), default=0)
        if rng.below(2):
            line = line[:name_end].lower() + line[name_end:]
        out.append(line)
    lines = out
    lines.insert(rng.between(1, len(lines) - 1), b"X-NOISE;K=\"v:w\":some, text")
    if rng.below(2):
        at = rng.between(1, len(lines) - 1)
        lines[at:at] = [b"BEGIN:VALARM", b"UID:inner", b"END:VALARM"]
    folded = []
    for line in lines:
        pieces = []
        start = 0
        while len(line) - start > 3 and rng.below(3) == 0:
            cut = rng.between(start + 1, len(line) - 1)
            pieces.append(line[start:cut])
            start = cut
        pieces.append(line[start:])
        folded.append(b"\r\n ".join(pieces) if rng.below(2) else b"\r\n\t".join(pieces))
    ending = b"\n" if rng.below(2) else b"\r\n"
    body = ending.join(folded) + ending
    if rng.below(2):
        body = b"BEGIN:VCALENDAR" + ending + b"VERSION:2.0" + ending + body + b"END:VCALENDAR" + ending
    return body


def fault(rng: SplitMix64, base: bytes):
    """(why, input, failure) with one fault put into the canonical component."""
    lines = base.split(b"\r\n")[:-1]
    kind = rng.below(8)
    at = rng.between(1, len(lines) - 2)
    if kind == 0:
        return "a property line repeated", b"\r\n".join(lines[: at + 1] + [lines[1]] + lines[at + 1 :]) + b"\r\n", "line-too-many"
    if kind == 1:
        return "the END line dropped", b"\r\n".join(lines[:-1]) + b"\r\n", "need-more-bytes"
    if kind == 2:
        return "a control character put into the UID", base.replace(b"UID:", b"UID:\x07", 1), "line-bad-value"
    if kind == 3:
        return "the UID removed", b"\r\n".join(lines[:1] + lines[2:]) + b"\r\n", "line-required-missing"
    if kind == 4:
        return "the UID grown past its bound", base.replace(b"UID:", b"UID:" + b"u" * 40, 1), "line-too-long"
    if kind == 5:
        return "an empty line put among the properties", b"\r\n".join(lines[:at] + [b""] + lines[at:]) + b"\r\n", "line-malformed"
    if kind == 6:
        return "a stray backslash put into a TEXT", base.replace(b"SUMMARY:", b"SUMMARY:\\q", 1), "line-bad-escape"
    return "the sequence made not a number", base.replace(b"SEQUENCE:", b"SEQUENCE:x", 1), "line-bad-value"


def array(bytes_: bytes) -> list[int]:
    return list(bytes_)


def readable(bytes_: bytes):
    try:
        return bytes_.decode("utf-8")
    except UnicodeDecodeError:
        return None


class Written:
    """The cases and rejects the model writes, each held to the model."""

    def __init__(self, path: Path = RESOURCE):
        component_name, entries = load(path)
        self.model = Model(component_name, entries)
        self.entries = entries
        self.cases: list[dict] = []
        self.rejects: list[dict] = []
        self.accepts = 0
        self.build()

    def round_trip(self, note: str, decoded: dict):
        written = self.model.encode(decoded)
        if written[0] != "ok":
            raise SystemExit(f"content-line model: {note}: encode answers {written}")
        back = self.model.decode(written[1])
        if back != ("ok", decoded):
            raise SystemExit(f"content-line model: {note}: decode answers {back}, wanted {decoded}")
        self.cases.append(
            {"decoded": decoded, "encoded": array(written[1]), "text": readable(written[1]), "note": note}
        )

    def accept(self, note: str, decoded: dict, data: bytes):
        back = self.model.decode(data)
        if back != ("ok", decoded):
            raise SystemExit(f"content-line model: {note}: decode answers {back}, wanted {decoded}")
        self.cases.append(
            {
                "decoded": decoded,
                "encoded": array(data),
                "text": readable(data),
                "decode_only": True,
                "note": note,
            }
        )
        self.accepts += 1

    def reject(self, why: str, data: bytes, failure: str):
        answer = self.model.decode(data)
        if answer != fails(failure):
            raise SystemExit(f"content-line model: {why}: decode answers {answer}, wanted {failure}")
        entry = {"why": why, "encoded": array(data), "error": failure}
        text = readable(data)
        if text is not None:
            entry["text"] = text
        self.rejects.append(entry)

    def build(self):
        for note, decoded in HAND_CASES:
            self.round_trip(note, decoded)
        for note, decoded, data in HAND_ACCEPTS:
            self.accept(note, decoded, data)
        for why, data, failure in HAND_REJECTS:
            self.reject(why, data, failure)
        rng = SplitMix64(SEED)
        for _ in range(40):
            self.round_trip("fuzz: a drawn value written and read back", draw_decoded(rng, self.entries))
        canonical = self.model.encode(CANON)[1]
        for _ in range(30):
            decoded = draw_decoded(rng, self.entries)
            written = self.model.encode(decoded)[1]
            self.accept("fuzz: the same component read from a reshaped input", decoded, reshape(rng, written))
        for _ in range(30):
            why, data, failure = fault(rng, canonical)
            self.reject("fuzz: " + why, data, failure)


# ── The records fixture (docs/adr/0014) ─────────────────────────────────

RECORDS_FIXTURE = "codec_content_line_records"
RECORDS_RESOURCE = Path("tests/forge/resources/codec_content_line_records.scxml")
RECORDS_SEED = 0xE116_0002


def attendee(value, role, cn=None):
    """A line record of ATTENDEE: its two parameters and its one value."""
    return {"attendeeCn": cn, "attendeeRole": role, "value": value}


def exdate(values, tzid=None):
    """A line record of EXDATE: its parameter and its list of values."""
    return {"exdateTzid": tzid, "values": values}


def records_of(**fields):
    """A full `decoded` object of the records fixture: every entry named, an
    absent list as `[]`."""
    out = {"uid": "u", "attendee": [], "exdate": [], "categories": [], "geo": []}
    out.update(fields)
    return out


RECORDS_BASE = b"UID:u\r\n"


def rcomponent(*lines: bytes, base: bytes = RECORDS_BASE) -> bytes:
    return COMPONENT_HEAD + base + b"".join(lines) + COMPONENT_TAIL


LONG_CN = "n" * 24

#: (note, decoded) — each is written by the model and read back.
RECORDS_CASES = [
    ("the smallest component: the required UID, every list empty", records_of()),
    (
        "each line of a repeated property carries the parameters it has",
        records_of(
            attendee=[
                attendee("mailto:kim@example.org", "REQ-PARTICIPANT", "Kim"),
                attendee("mailto:lee@example.org", "CHAIR"),
            ]
        ),
    ),
    (
        "a parameter holding a comma is written between quotes on a record's line",
        records_of(attendee=[attendee("mailto:k@example.org", "R", "Kim, Lee")]),
    ),
    (
        "the list is full: as many lines as it holds",
        records_of(
            attendee=[attendee("a", "R"), attendee("b", "R", "B"), attendee("c", "R", "C")]
        ),
    ),
    (
        "an empty value and an empty parameter are values like another",
        records_of(attendee=[attendee("", "R", "")]),
    ),
    (
        "a line of a repeated property past 75 octets is folded",
        records_of(
            attendee=[attendee("mailto:" + "a" * 20 + "@example.org", "REQ-PARTICIPANT", LONG_CN)]
        ),
    ),
    (
        "a line holds a list of values, and its zone is the line's",
        records_of(exdate=[exdate(["20261015T090000", "20261022T090000"], "Asia/Seoul")]),
    ),
    (
        "a line without its optional parameter, beside one with it and the most values",
        records_of(
            exdate=[
                exdate(["20261001T000000"]),
                exdate(["20261002T000000", "20261003T000000", "20261004T000000"], "Z"),
            ]
        ),
    ),
    (
        "the list of EXDATE lines is full, each line with its own zone or none",
        records_of(
            exdate=[exdate(["1", "2"], "A"), exdate(["3"]), exdate(["4", "5", "6"], "B")]
        ),
    ),
    (
        "a TEXT list writes a comma, a semicolon and a backslash of a value as escapes, and they are not cuts",
        records_of(categories=["a,b", "c;d", "e\\f"]),
    ),
    (
        "a TEXT list holds the most values, each at its bound",
        records_of(categories=["x" * 12] * 4),
    ),
    (
        "a TEXT list of characters of more than one octet",
        records_of(categories=[chr(0xD55C) + chr(0xAE00), chr(0xE9) + chr(0x20AC)]),
    ),
    (
        "a list cut at a semicolon has no escape: a backslash in it is a byte",
        records_of(geo=["a\\b", "c"]),
    ),
    (
        "a list cut at a semicolon",
        records_of(geo=["37.386013", "-122.082932"]),
    ),
    (
        "every entry present at once",
        records_of(
            attendee=[attendee("mailto:k@example.org", "R", "Kim")],
            exdate=[exdate(["1", "2"], "Z")],
            categories=["a", "b"],
            geo=["1", "2"],
        ),
    ),
]

RECORDS_CANON = records_of(
    attendee=[attendee("mailto:k@example.org", "R", "Kim")],
    exdate=[exdate(["20261015T090000", "20261022T090000"], "Z")],
    categories=["a", "b"],
    geo=["1", "2"],
)

#: (note, decoded, input) — inputs that decode to `decoded` and are not what the
#: encoder writes for it.
RECORDS_ACCEPTS = [
    (
        "a comma list on one EXDATE line is one record of values, with the line's zone",
        records_of(exdate=[exdate(["20261008T093000", "20261015T093000"], "Asia/Seoul")]),
        rcomponent(b"EXDATE;TZID=Asia/Seoul:20261008T093000,20261015T093000\r\n"),
    ),
    (
        "two lines of EXDATE keep a zone each",
        records_of(exdate=[exdate(["1"], "A"), exdate(["2", "3"], "B")]),
        rcomponent(b"EXDATE;TZID=A:1\r\n", b"EXDATE;TZID=B:2,3\r\n"),
    ),
    (
        "a line may hold fewer values than the bound, and one",
        records_of(exdate=[exdate(["1"])]),
        rcomponent(b"EXDATE:1\r\n"),
    ),
    (
        "a TEXT list reads an escaped comma as part of a value, and N as a line feed",
        records_of(categories=["a,b", "c\nd"]),
        rcomponent(b"CATEGORIES:a\\,b,c\\Nd\r\n"),
    ),
    (
        "an unescaped semicolon in a TEXT list is part of a value",
        records_of(categories=["a;b", "c"]),
        rcomponent(b"CATEGORIES:a;b,c\r\n"),
    ),
    (
        "a part keeps its spaces",
        records_of(categories=[" a ", " b"]),
        rcomponent(b"CATEGORIES: a , b\r\n"),
    ),
    (
        "a list line cut by a fold is read whole, a cut inside a part included",
        records_of(categories=["a", "bc"]),
        rcomponent(b"CATEGORIES:a,b\r\n c\r\n"),
    ),
    (
        "a list that is not a TEXT cuts at every separator and has no escape",
        records_of(geo=["a\\b", "c"]),
        rcomponent(b"GEO:a\\b;c\r\n"),
    ),
    (
        "parameters come in any order; one nobody declares is skipped; a quoted value holds a comma",
        records_of(attendee=[attendee("mailto:k", "REQ", "Kim, Lee")]),
        rcomponent(b'ATTENDEE;RSVP=TRUE;ROLE=REQ;CN="Kim, Lee";X-Y=1:mailto:k\r\n'),
    ),
    (
        "lower-case names and LF line ends are read",
        records_of(attendee=[attendee("v", "R")]),
        b"begin:vevent\nuid:u\nattendee;role=R:v\nend:vevent\n",
    ),
]

#: (why, input, failure) — single faults in an otherwise valid component.
RECORDS_REJECTS = [
    ("a list line with no value", rcomponent(b"CATEGORIES:\r\n"), "line-bad-value"),
    ("an empty part between two separators", rcomponent(b"CATEGORIES:a,,b\r\n"), "line-bad-value"),
    ("an empty part at the start", rcomponent(b"CATEGORIES:,a\r\n"), "line-bad-value"),
    ("an empty part at the end", rcomponent(b"CATEGORIES:a,\r\n"), "line-bad-value"),
    ("an empty part in a list cut at a semicolon", rcomponent(b"GEO:1;\r\n"), "line-bad-value"),
    ("a fifth value past the four", rcomponent(b"CATEGORIES:a,b,c,d,e\r\n"), "line-too-many"),
    ("an empty part past the bound is still past it", rcomponent(b"CATEGORIES:a,b,c,d,\r\n"), "line-too-many"),
    ("a fourth value of an EXDATE line past three", rcomponent(b"EXDATE:1,2,3,4\r\n"), "line-too-many"),
    ("a third value of a GEO line past two", rcomponent(b"GEO:1;2;3\r\n"), "line-too-many"),
    ("a part of 13 octets past its 12", rcomponent(b"CATEGORIES:a," + b"x" * 13 + b"\r\n"), "line-too-long"),
    ("the first failure in order: a long part before an empty one", rcomponent(b"CATEGORIES:" + b"x" * 13 + b",,\r\n"), "line-too-long"),
    ("the first failure in order: an empty part before a long one", rcomponent(b"CATEGORIES:,,"+ b"x" * 13 + b"\r\n"), "line-bad-value"),
    ("a bad escape in a later part", rcomponent(b"CATEGORIES:a,b\\x\r\n"), "line-bad-escape"),
    ("a backslash that ends the last part", rcomponent(b"CATEGORIES:a,b\\\r\n"), "line-bad-escape"),
    ("a value of an EXDATE line of 21 octets past its 20", rcomponent(b"EXDATE:" + b"d" * 21 + b"\r\n"), "line-too-long"),
    ("a line of ATTENDEE without its required ROLE", rcomponent(b"ATTENDEE:mailto:x\r\n"), "line-required-missing"),
    ("the second line lacks the role the first has", rcomponent(b"ATTENDEE;ROLE=R:a\r\n", b"ATTENDEE;CN=K:b\r\n"), "line-required-missing"),
    ("the required parameter is judged before the value: a value past its bound and no role", rcomponent(b"ATTENDEE:" + b"v" * 41 + b"\r\n"), "line-required-missing"),
    ("a fourth ATTENDEE line past three", rcomponent(b"ATTENDEE;ROLE=R:a\r\n", b"ATTENDEE;ROLE=R:b\r\n", b"ATTENDEE;ROLE=R:c\r\n", b"ATTENDEE;ROLE=R:d\r\n"), "line-too-many"),
    ("the count is judged on the line before its parameters are read", rcomponent(b"ATTENDEE;ROLE=R:a\r\n", b"ATTENDEE;ROLE=R:b\r\n", b"ATTENDEE;ROLE=R:c\r\n", b"ATTENDEE;ROLE:d\r\n"), "line-too-many"),
    ("a fourth EXDATE line past three", rcomponent(b"EXDATE:1\r\n", b"EXDATE:2\r\n", b"EXDATE:3\r\n", b"EXDATE:4\r\n"), "line-too-many"),
    ("ROLE given twice in one line", rcomponent(b"ATTENDEE;ROLE=A;ROLE=B:v\r\n"), "line-too-many"),
    ("two values for ROLE, which holds one", rcomponent(b"ATTENDEE;ROLE=A,B:v\r\n"), "line-bad-value"),
    ("two values for TZID, which holds one", rcomponent(b"EXDATE;TZID=a,b:1\r\n"), "line-bad-value"),
    ("a CN of 25 octets past its 24", rcomponent(b"ATTENDEE;ROLE=R;CN=" + b"c" * 25 + b":v\r\n"), "line-too-long"),
    ("a value of ATTENDEE of 41 octets past its 40", rcomponent(b"ATTENDEE;ROLE=R:" + b"v" * 41 + b"\r\n"), "line-too-long"),
    ("a parameter of a record's line with no equals sign", rcomponent(b"ATTENDEE;ROLE:v\r\n"), "line-malformed"),
    ("the required UID is absent", COMPONENT_HEAD + b"GEO:1;2\r\n" + COMPONENT_TAIL, "line-required-missing"),
    ("UID occurs twice", rcomponent(b"UID:v\r\n"), "line-too-many"),
    ("the END line is missing", COMPONENT_HEAD + RECORDS_BASE + b"CATEGORIES:a,b\r\n", "need-more-bytes"),
]


def draw_nonempty(rng: SplitMix64, limit: int, alphabet) -> str:
    text = draw_text(rng, limit, alphabet)
    return text if text else rng.pick(alphabet)


def draw_records(rng: SplitMix64) -> dict:
    """A drawn `decoded` of the records fixture that the codec writes."""
    out = records_of(uid=draw_text(rng, 24))
    no_comma = [c for c in VALUE if c != ","]
    no_semicolon = [c for c in VALUE if c != ";"]
    for _ in range(rng.between(0, 3)):
        cn = draw_text(rng, 24, PARAM) if rng.below(2) else None
        out["attendee"].append(attendee(draw_text(rng, 40), draw_text(rng, 16, PARAM), cn))
    for _ in range(rng.between(0, 3)):
        values = [draw_nonempty(rng, 20, no_comma) for _ in range(rng.between(1, 3))]
        tzid = draw_text(rng, 24, PARAM) if rng.below(2) else None
        out["exdate"].append(exdate(values, tzid))
    out["categories"] = [draw_nonempty(rng, 12, TEXT) for _ in range(rng.between(0, 4))]
    if rng.below(2):
        out["geo"] = [draw_nonempty(rng, 16, no_semicolon) for _ in range(2)]
    return out


def fault_records(rng: SplitMix64, base: bytes):
    """(why, input, failure) with one fault put into the canonical component."""
    lines = base.split(b"\r\n")[:-1]
    kind = rng.below(8)
    at = rng.between(1, len(lines) - 2)
    if kind == 0:
        return "a property line repeated", b"\r\n".join(lines[: at + 1] + [lines[1]] + lines[at + 1 :]) + b"\r\n", "line-too-many"
    if kind == 1:
        return "the END line dropped", b"\r\n".join(lines[:-1]) + b"\r\n", "need-more-bytes"
    if kind == 2:
        return "a control character put into the UID", base.replace(b"UID:", b"UID:\x07", 1), "line-bad-value"
    if kind == 3:
        return "the UID removed", b"\r\n".join(lines[:1] + lines[2:]) + b"\r\n", "line-required-missing"
    if kind == 4:
        return "an empty part put into the categories", base.replace(b"CATEGORIES:a,b", b"CATEGORIES:a,,b", 1), "line-bad-value"
    if kind == 5:
        return "the role taken from the attendee", base.replace(b";ROLE=R", b"", 1), "line-required-missing"
    if kind == 6:
        return "a fifth category", base.replace(b"CATEGORIES:a,b", b"CATEGORIES:a,b,c,d,e", 1), "line-too-many"
    return "an empty line put among the properties", b"\r\n".join(lines[:at] + [b""] + lines[at:]) + b"\r\n", "line-malformed"


class RecordsWritten(Written):
    """The records fixture's cases and rejects, each held to the model."""

    def __init__(self, path: Path = RECORDS_RESOURCE):
        super().__init__(path)

    def build(self):
        for note, decoded in RECORDS_CASES:
            self.round_trip(note, decoded)
        for note, decoded, data in RECORDS_ACCEPTS:
            self.accept(note, decoded, data)
        for why, data, failure in RECORDS_REJECTS:
            self.reject(why, data, failure)
        rng = SplitMix64(RECORDS_SEED)
        for _ in range(40):
            self.round_trip("fuzz: a drawn value written and read back", draw_records(rng))
        canonical = self.model.encode(RECORDS_CANON)[1]
        for _ in range(30):
            decoded = draw_records(rng)
            written = self.model.encode(decoded)[1]
            self.accept("fuzz: the same component read from a reshaped input", decoded, reshape(rng, written))
        for _ in range(30):
            why, data, failure = fault_records(rng, canonical)
            self.reject("fuzz: " + why, data, failure)


# ── The required-lists fixture (docs/adr/0014) ──────────────────────────

REQUIRED_FIXTURE = "codec_content_line_required_lists"
REQUIRED_RESOURCE = Path("tests/forge/resources/codec_content_line_required_lists.scxml")
REQUIRED_SEED = 0xE116_0003


def rec(value, kind=None):
    """A line record of REC: its one parameter and its one value."""
    return {"recKind": kind, "value": value}


def required_of(**fields):
    """A full `decoded` object of the required-lists fixture, each list a valid
    one unless a field says otherwise."""
    out = {"uid": "u", "tag": ["a"], "cats": ["x"], "rec": [rec("v")]}
    out.update(fields)
    return out


def lcomponent(*lines: bytes) -> bytes:
    return COMPONENT_HEAD + b"".join(lines) + COMPONENT_TAIL


#: The three lists, each present once: the smallest valid component.
_TAG = b"TAG:a\r\n"
_CATS = b"CATS:x\r\n"
_REC = b"REC:v\r\n"
_UID = b"UID:u\r\n"

REQUIRED_CASES = [
    ("each required list holds one value", required_of()),
    (
        "each required list holds as much as it may",
        required_of(
            tag=["t" * 8, "u"],
            cats=["a" * 8, "b", "c"],
            rec=[rec("r" * 8, "k" * 8), rec("s", "Z")],
        ),
    ),
    (
        "a TEXT list holds an escaped comma and a record holds a quoted parameter",
        required_of(cats=["a,b"], rec=[rec("v", "x:y")]),
    ),
]

REQUIRED_ACCEPTS = [
    (
        "the lists are read in any order, with names in any case",
        required_of(tag=["a", "b"], cats=["x", "y"], rec=[rec("v", "k"), rec("w")]),
        lcomponent(
            b"rec;kind=k:v\r\n", b"cats:x,y\r\n", b"TAG:a\r\n", b"uid:u\r\n", b"REC:w\r\n", b"Tag:b\r\n"
        ),
    ),
]

REQUIRED_REJECTS = [
    ("the repeated property absent", lcomponent(_UID, _CATS, _REC), "line-required-missing"),
    ("the TEXT list absent", lcomponent(_UID, _TAG, _REC), "line-required-missing"),
    ("the record list absent", lcomponent(_UID, _TAG, _CATS), "line-required-missing"),
    ("every list absent", lcomponent(_UID), "line-required-missing"),
    ("only the UID absent", lcomponent(_TAG, _CATS, _REC), "line-required-missing"),
    ("a third TAG line past two", lcomponent(_UID, _TAG, _TAG, _TAG, _CATS, _REC), "line-too-many"),
    ("a third REC line past two", lcomponent(_UID, _TAG, _CATS, _REC, _REC, _REC), "line-too-many"),
    ("the CATS line twice", lcomponent(_UID, _TAG, _CATS, _CATS, _REC), "line-too-many"),
    ("a fourth CATS value past three", lcomponent(_UID, _TAG, b"CATS:a,b,c,d\r\n", _REC), "line-too-many"),
    ("an empty CATS part", lcomponent(_UID, _TAG, b"CATS:a,,b\r\n", _REC), "line-bad-value"),
    ("a CATS value of 9 octets past 8", lcomponent(_UID, _TAG, b"CATS:" + b"c" * 9 + b"\r\n", _REC), "line-too-long"),
    ("a TAG value of 9 octets past 8", lcomponent(_UID, b"TAG:" + b"t" * 9 + b"\r\n", _CATS, _REC), "line-too-long"),
    ("a stray backslash in CATS", lcomponent(_UID, _TAG, b"CATS:a\\q\r\n", _REC), "line-bad-escape"),
    ("an empty line among the properties", lcomponent(_UID, _TAG, b"\r\n", _CATS, _REC), "line-malformed"),
    ("the END line missing", COMPONENT_HEAD + _UID + _TAG + _CATS + _REC, "need-more-bytes"),
]


def draw_required(rng: SplitMix64) -> dict:
    """A drawn `decoded` of the required-lists fixture that the codec writes."""
    return {
        "uid": draw_text(rng, 16),
        "tag": [draw_text(rng, 8) for _ in range(rng.between(1, 2))],
        "cats": [draw_nonempty(rng, 8, TEXT) for _ in range(rng.between(1, 3))],
        "rec": [
            rec(draw_text(rng, 8), draw_text(rng, 8, PARAM) if rng.below(2) else None)
            for _ in range(rng.between(1, 2))
        ],
    }


class RequiredWritten(Written):
    """The required-lists fixture's cases and rejects, each held to the model."""

    def __init__(self, path: Path = REQUIRED_RESOURCE):
        super().__init__(path)

    def build(self):
        for note, decoded in REQUIRED_CASES:
            self.round_trip(note, decoded)
        for note, decoded, data in REQUIRED_ACCEPTS:
            self.accept(note, decoded, data)
        for why, data, failure in REQUIRED_REJECTS:
            self.reject(why, data, failure)
        rng = SplitMix64(REQUIRED_SEED)
        canonical = self.model.encode(required_of())[1]
        for _ in range(30):
            self.round_trip("fuzz: a drawn value written and read back", draw_required(rng))
        for _ in range(20):
            decoded = draw_required(rng)
            written = self.model.encode(decoded)[1]
            self.accept("fuzz: the same component read from a reshaped input", decoded, reshape(rng, written))
        for line, why in ((b"TAG:a\r\n", "the TAG line"), (b"CATS:x\r\n", "the CATS line"), (b"REC:v\r\n", "the REC line")):
            self.reject("fuzz: " + why + " removed", canonical.replace(line, b"", 1), "line-required-missing")


# ── The enums fixture (docs/adr/0015) ───────────────────────────────────

ENUMS_FIXTURE = "codec_content_line_enums"
ENUMS_RESOURCE = Path("tests/forge/resources/codec_content_line_enums.scxml")
ENUMS_SEED = 0xE116_0004

# The carriers of the three enum documents (enum_content_line_*.scxml). They are
# written here as numbers, not read, so a vector names the variant it means.
NEEDS_ACTION, IN_PROCESS, COMPLETED, CANCELLED = 1, 2, 4, 8
STATUSES = [NEEDS_ACTION, IN_PROCESS, COMPLETED, CANCELLED]
PUBLIC, PRIVATE, CONFIDENTIAL = 0, 1, 2
CLASSES = [PUBLIC, PRIVATE, CONFIDENTIAL]
CHAIR, PARTICIPANT, OBSERVER = 10, 300, 4000
ROLES = [CHAIR, PARTICIPANT, OBSERVER]


def attendee_of(value, role, status=None):
    """A line record of ATTENDEE: its two enum parameters and its string value."""
    return {"attendeeRole": role, "attendeeStatus": status, "value": value}


def step(status, note=None):
    """A line record of X-STEP: its string parameter and its enum value."""
    return {"stepNote": note, "value": status}


def enums_of(**fields):
    """A full `decoded` object of the enums fixture: every entry named, an
    absent optional as null and an absent list as `[]`. The required CLASS is
    PUBLIC unless a field says otherwise."""
    out = {
        "uid": "u",
        "status": None,
        "clazz": PUBLIC,
        "history": [],
        "attendee": [],
        "step": [],
        "note": None,
    }
    out.update(fields)
    return out


ENUMS_BASE = b"UID:u\r\nCLASS:PUBLIC\r\n"


def ecomponent(*lines: bytes, base: bytes = ENUMS_BASE) -> bytes:
    return COMPONENT_HEAD + base + b"".join(lines) + COMPONENT_TAIL


LONG_NOTE = "w" * 60 + ";" * 30 + "," * 30

#: (note, decoded) — each is written by the model and read back.
ENUMS_CASES = [
    ("the smallest component: the required UID and CLASS, nothing else", enums_of()),
    ("a variant whose text is not its name: NEEDS-ACTION", enums_of(status=NEEDS_ACTION)),
    ("a variant whose text is not its name: IN-PROCESS", enums_of(status=IN_PROCESS)),
    ("a variant whose text is its name in capitals: COMPLETED", enums_of(status=COMPLETED)),
    ("a variant with no text is written as its declared name: cancelled", enums_of(status=CANCELLED)),
    ("a required open enum takes the variant it names: PRIVATE", enums_of(clazz=PRIVATE)),
    ("a required open enum takes the variant it names: CONFIDENTIAL", enums_of(clazz=CONFIDENTIAL)),
    (
        "a list of an enum holds as many lines as it may, each a variant",
        enums_of(history=[NEEDS_ACTION, IN_PROCESS, CANCELLED]),
    ),
    ("a list of an enum may repeat a variant", enums_of(history=[COMPLETED, COMPLETED])),
    (
        "each line of a repeated property carries its enum parameters: a role on each, a status on some",
        enums_of(
            attendee=[
                attendee_of("mailto:a@example.org", CHAIR, NEEDS_ACTION),
                attendee_of("mailto:b@example.org", PARTICIPANT),
                attendee_of("mailto:c@example.org", OBSERVER, CANCELLED),
            ]
        ),
    ),
    (
        "a record's line past 75 octets, with the longest texts, is folded",
        enums_of(attendee=[attendee_of("mailto:" + "a" * 17, PARTICIPANT, NEEDS_ACTION)]),
    ),
    (
        "a line record's value is an enum, beside a string parameter, and the list is full",
        enums_of(step=[step(NEEDS_ACTION, "n"), step(CANCELLED)]),
    ),
    (
        "a record's string parameter at its bound beside an enum value",
        enums_of(step=[step(IN_PROCESS, "n" * 16)]),
    ),
    (
        "a TEXT beside the enums writes its escapes, and a long one is folded",
        enums_of(status=IN_PROCESS, note=LONG_NOTE),
    ),
    ("a UID at its bound, with an escape", enums_of(uid="u" * 14 + "\\;")),
    (
        "every entry present at once",
        enums_of(
            uid="evt-1",
            status=COMPLETED,
            clazz=CONFIDENTIAL,
            history=[CANCELLED, NEEDS_ACTION],
            attendee=[attendee_of("mailto:k@example.org", CHAIR, IN_PROCESS)],
            step=[step(COMPLETED, "done")],
            note="a;b",
        ),
    ),
]

ENUMS_CANON = enums_of(
    status=IN_PROCESS,
    clazz=PRIVATE,
    history=[NEEDS_ACTION, CANCELLED],
    attendee=[attendee_of("mailto:k", CHAIR, COMPLETED)],
    step=[step(IN_PROCESS, "n")],
    note="x",
)

#: (note, decoded, input) — inputs that decode to `decoded` and are not what the
#: encoder writes for it.
ENUMS_ACCEPTS = [
    (
        "a text in other letter case is the same variant",
        enums_of(status=NEEDS_ACTION),
        ecomponent(b"STATUS:needs-action\r\n"),
    ),
    (
        "a text in mixed case is the same variant",
        enums_of(status=IN_PROCESS),
        ecomponent(b"STATUS:In-Process\r\n"),
    ),
    (
        "a variant with no text is read by its declared name in any case",
        enums_of(status=CANCELLED),
        ecomponent(b"STATUS:CANCELLED\r\n"),
    ),
    (
        "a text cut by a fold is read whole",
        enums_of(status=IN_PROCESS),
        ecomponent(b"STATUS:IN-PRO\r\n CESS\r\n"),
    ),
    (
        "an open enum's text in other letter case",
        enums_of(clazz=PRIVATE),
        b"BEGIN:VEVENT\r\nUID:u\r\nCLASS:private\r\nEND:VEVENT\r\n",
    ),
    (
        "parameter values between quotes are taken off before the match",
        enums_of(attendee=[attendee_of("a", CHAIR, NEEDS_ACTION)]),
        ecomponent(b'ATTENDEE;ROLE="chair";PARTSTAT="needs-action":a\r\n'),
    ),
    (
        "parameters in any order, one nobody declares skipped, a text in any case",
        enums_of(attendee=[attendee_of("a", PARTICIPANT, COMPLETED)]),
        ecomponent(b"ATTENDEE;RSVP=TRUE;PARTSTAT=completed;ROLE=Req-Participant:a\r\n"),
    ),
    (
        "a list of an enum is read from its lines, each in its own case",
        enums_of(history=[NEEDS_ACTION, CANCELLED]),
        ecomponent(b"X-HISTORY:needs-action\r\n", b"x-history:Cancelled\r\n"),
    ),
    (
        "a record's value is read as an enum after its parameter",
        enums_of(step=[step(COMPLETED, "n")]),
        ecomponent(b"X-STEP;NOTE=n:completed\r\n"),
    ),
    (
        "lower-case names, LF line ends and a text in lower case",
        enums_of(status=IN_PROCESS),
        b"begin:vevent\nuid:u\nclass:public\nstatus:in-process\nend:vevent\n",
    ),
]

#: (why, input, failure) — single faults in an otherwise valid component.
ENUMS_REJECTS = [
    ("a text no variant declares", ecomponent(b"STATUS:DONE\r\n"), "line-bad-value"),
    ("an empty value", ecomponent(b"STATUS:\r\n"), "line-bad-value"),
    ("the start of a text is not a text", ecomponent(b"STATUS:NEEDS\r\n"), "line-bad-value"),
    ("a text with more after it", ecomponent(b"STATUS:NEEDS-ACTION-\r\n"), "line-bad-value"),
    ("a value longer than the longest text", ecomponent(b"STATUS:NEEDS-ACTION-NEEDS-ACTION\r\n"), "line-bad-value"),
    ("a space before a text is part of the value", ecomponent(b"STATUS: IN-PROCESS\r\n"), "line-bad-value"),
    ("a space after a text is part of the value", ecomponent(b"STATUS:IN-PROCESS \r\n"), "line-bad-value"),
    (
        "the declared name of a variant that has a text is not its text",
        ecomponent(b"STATUS:needsAction\r\n"),
        "line-bad-value",
    ),
    ("a name that is neither the text nor an open enum's variant", ecomponent(b"STATUS:inProcess\r\n"), "line-bad-value"),
    (
        "a text is not a TEXT: an escape in it is part of the value, not a bad escape",
        ecomponent(b"STATUS:IN\\-PROCESS\r\n"),
        "line-bad-value",
    ),
    ("a backslash that ends a text", ecomponent(b"STATUS:IN-PROCESS\\\r\n"), "line-bad-value"),
    ("a control character in a text", ecomponent(b"STATUS:IN-\x07PROCESS\r\n"), "line-bad-value"),
    (
        "a letter that Unicode folds to an ASCII one is not that letter: U+017F for S",
        ecomponent(b"STATUS:IN-PROCE\xc5\xbf\xc5\xbf\r\n"),
        "line-bad-value",
    ),
    (
        "a letter that Unicode folds to an ASCII one is not that letter: U+0131 for I",
        ecomponent(b"STATUS:\xc4\xb1N-PROCESS\r\n"),
        "line-bad-value",
    ),
    (
        "an open enum reads only the texts it declares",
        COMPONENT_HEAD + b"UID:u\r\nCLASS:SECRET\r\n" + COMPONENT_TAIL,
        "line-bad-value",
    ),
    (
        "an open enum's text with more after it",
        COMPONENT_HEAD + b"UID:u\r\nCLASS:PUBLICS\r\n" + COMPONENT_TAIL,
        "line-bad-value",
    ),
    (
        "an open enum's declared name is not its text",
        COMPONENT_HEAD + b"UID:u\r\nCLASS:unclassified\r\n" + COMPONENT_TAIL,
        "line-bad-value",
    ),
    ("the STATUS line twice", ecomponent(b"STATUS:IN-PROCESS\r\n", b"STATUS:COMPLETED\r\n"), "line-too-many"),
    ("the required CLASS twice", ecomponent(b"CLASS:PRIVATE\r\n"), "line-too-many"),
    (
        "a fourth line of a list of an enum past three",
        ecomponent(*[b"X-HISTORY:COMPLETED\r\n"] * 4),
        "line-too-many",
    ),
    (
        "a bad value on the line that is past the bound is still past the bound",
        ecomponent(*[b"X-HISTORY:COMPLETED\r\n"] * 3, b"X-HISTORY:DONE\r\n"),
        "line-too-many",
    ),
    ("a bad value in a list of an enum", ecomponent(b"X-HISTORY:COMPLETED\r\n", b"X-HISTORY:DONE\r\n"), "line-bad-value"),
    (
        "a third line of X-STEP past two",
        ecomponent(*[b"X-STEP:COMPLETED\r\n"] * 3),
        "line-too-many",
    ),
    ("the required CLASS absent", COMPONENT_HEAD + b"UID:u\r\n" + COMPONENT_TAIL, "line-required-missing"),
    ("the required UID absent", COMPONENT_HEAD + b"CLASS:PUBLIC\r\n" + COMPONENT_TAIL, "line-required-missing"),
    ("a line of ATTENDEE without its required ROLE", ecomponent(b"ATTENDEE:mailto:x\r\n"), "line-required-missing"),
    (
        "a line of ATTENDEE with only its optional PARTSTAT",
        ecomponent(b"ATTENDEE;PARTSTAT=COMPLETED:mailto:x\r\n"),
        "line-required-missing",
    ),
    (
        "the second line lacks the role the first has",
        ecomponent(b"ATTENDEE;ROLE=CHAIR:a\r\n", b"ATTENDEE;PARTSTAT=COMPLETED:b\r\n"),
        "line-required-missing",
    ),
    ("a role no variant declares", ecomponent(b"ATTENDEE;ROLE=BOSS:a\r\n"), "line-bad-value"),
    ("an empty role", ecomponent(b"ATTENDEE;ROLE=:a\r\n"), "line-bad-value"),
    (
        "the name of a variant that has a text is not its role",
        ecomponent(b"ATTENDEE;ROLE=participant:a\r\n"),
        "line-bad-value",
    ),
    ("two values for ROLE, which holds one", ecomponent(b"ATTENDEE;ROLE=CHAIR,CHAIR:a\r\n"), "line-bad-value"),
    ("two quoted values for ROLE", ecomponent(b'ATTENDEE;ROLE="CHAIR","CHAIR":a\r\n'), "line-bad-value"),
    ("ROLE given twice in one line", ecomponent(b"ATTENDEE;ROLE=CHAIR;ROLE=OBSERVER:a\r\n"), "line-too-many"),
    (
        "a status no variant declares, beside a good role",
        ecomponent(b"ATTENDEE;ROLE=CHAIR;PARTSTAT=ZZZ:a\r\n"),
        "line-bad-value",
    ),
    ("an empty PARTSTAT", ecomponent(b"ATTENDEE;ROLE=CHAIR;PARTSTAT=:a\r\n"), "line-bad-value"),
    (
        "a fourth ATTENDEE line past three",
        ecomponent(*[b"ATTENDEE;ROLE=CHAIR:a\r\n"] * 4),
        "line-too-many",
    ),
    ("a value of ATTENDEE of 25 octets past its 24", ecomponent(b"ATTENDEE;ROLE=CHAIR:" + b"v" * 25 + b"\r\n"), "line-too-long"),
    ("a record's enum value that no variant declares", ecomponent(b"X-STEP;NOTE=n:DONE\r\n"), "line-bad-value"),
    (
        "a record's parameter is judged before its enum value: a note past 16 and a bad status",
        ecomponent(b"X-STEP;NOTE=" + b"n" * 17 + b":DONE\r\n"),
        "line-too-long",
    ),
    ("a NOTE of 17 octets past its 16", ecomponent(b"X-STEP;NOTE=" + b"n" * 17 + b":COMPLETED\r\n"), "line-too-long"),
    ("a UID of 17 octets past its 16", COMPONENT_HEAD + b"UID:" + b"u" * 17 + b"\r\nCLASS:PUBLIC\r\n" + COMPONENT_TAIL, "line-too-long"),
    ("a stray backslash in the UID, a TEXT", COMPONENT_HEAD + b"UID:a\\q\r\nCLASS:PUBLIC\r\n" + COMPONENT_TAIL, "line-bad-escape"),
    ("a control character in the UID", COMPONENT_HEAD + b"UID:\x07\r\nCLASS:PUBLIC\r\n" + COMPONENT_TAIL, "line-bad-value"),
    ("a line that has no colon", ecomponent(b"STATUS\r\n"), "line-malformed"),
    ("an empty line among the properties", ecomponent(b"\r\n", b"STATUS:IN-PROCESS\r\n"), "line-malformed"),
    ("the END line is missing", COMPONENT_HEAD + ENUMS_BASE + b"STATUS:IN-PROCESS\r\n", "need-more-bytes"),
]


def draw_enums(rng: SplitMix64) -> dict:
    """A drawn `decoded` of the enums fixture that the codec writes."""
    out = enums_of(uid=draw_text(rng, 16, TEXT), clazz=rng.pick(CLASSES))
    if rng.below(2):
        out["status"] = rng.pick(STATUSES)
    out["history"] = [rng.pick(STATUSES) for _ in range(rng.between(0, 3))]
    for _ in range(rng.between(0, 3)):
        status = rng.pick(STATUSES) if rng.below(2) else None
        out["attendee"].append(attendee_of(draw_text(rng, 24), rng.pick(ROLES), status))
    for _ in range(rng.between(0, 2)):
        note = draw_text(rng, 16, PARAM) if rng.below(2) else None
        out["step"].append(step(rng.pick(STATUSES), note))
    if rng.below(2):
        out["note"] = draw_text(rng, 120, TEXT)
    return out


def fault_enums(rng: SplitMix64, base: bytes):
    """(why, input, failure) with one fault put into the canonical component."""
    lines = base.split(b"\r\n")[:-1]
    kind = rng.below(10)
    at = rng.between(1, len(lines) - 2)
    if kind == 0:
        return "a property line repeated", b"\r\n".join(lines[: at + 1] + [lines[1]] + lines[at + 1 :]) + b"\r\n", "line-too-many"
    if kind == 1:
        return "the END line dropped", b"\r\n".join(lines[:-1]) + b"\r\n", "need-more-bytes"
    if kind == 2:
        return "a control character put into the UID", base.replace(b"UID:", b"UID:\x07", 1), "line-bad-value"
    if kind == 3:
        return "the UID removed", b"\r\n".join(lines[:1] + lines[2:]) + b"\r\n", "line-required-missing"
    if kind == 4:
        return "a status text no variant declares", base.replace(b"STATUS:IN-PROCESS", b"STATUS:DONE", 1), "line-bad-value"
    if kind == 5:
        return "the role taken from the attendee", base.replace(b";ROLE=CHAIR", b"", 1), "line-required-missing"
    if kind == 6:
        return "a fourth line of the history", base.replace(b"X-HISTORY:NEEDS-ACTION\r\n", b"X-HISTORY:NEEDS-ACTION\r\n" * 3, 1), "line-too-many"
    if kind == 7:
        return "an empty line put among the properties", b"\r\n".join(lines[:at] + [b""] + lines[at:]) + b"\r\n", "line-malformed"
    if kind == 8:
        return "the CLASS text cut short", base.replace(b"CLASS:PRIVATE", b"CLASS:PRIVAT", 1), "line-bad-value"
    return "a variant's declared name written for its text", base.replace(b"STATUS:IN-PROCESS", b"STATUS:inProcess", 1), "line-bad-value"


class EnumsWritten(Written):
    """The enums fixture's cases and rejects, each held to the model."""

    def __init__(self, path: Path = ENUMS_RESOURCE):
        super().__init__(path)

    def build(self):
        for note, decoded in ENUMS_CASES:
            self.round_trip(note, decoded)
        for note, decoded, data in ENUMS_ACCEPTS:
            self.accept(note, decoded, data)
        for why, data, failure in ENUMS_REJECTS:
            self.reject(why, data, failure)
        # An open enum has a carrier no text names, which the codec refuses to
        # write. A backend's vectors state decodes only, so the model holds this
        # one to itself.
        unwritable = self.model.encode(enums_of(clazz=9))
        if unwritable != fails("line-bad-value"):
            raise SystemExit(f"content-line model: an undeclared carrier is written: {unwritable}")
        rng = SplitMix64(ENUMS_SEED)
        for _ in range(40):
            self.round_trip("fuzz: a drawn value written and read back", draw_enums(rng))
        canonical = self.model.encode(ENUMS_CANON)[1]
        for _ in range(30):
            decoded = draw_enums(rng)
            # The texts are written in another letter case, and read as the same.
            loud = Model(
                self.model.component.decode(),
                [replace(e, vocabulary=e.vocabulary.recased(rng)) if e.vocabulary else e for e in self.entries],
            )
            written = loud.encode(decoded)[1]
            self.accept("fuzz: the same component read from a reshaped input", decoded, reshape(rng, written))
        for _ in range(30):
            why, data, failure = fault_enums(rng, canonical)
            self.reject("fuzz: " + why, data, failure)


# ── The open fixture (docs/adr/0077 §7) ─────────────────────────────────

OPEN_FIXTURE = "codec_content_line_open"
OPEN_RESOURCE = Path("tests/forge/resources/codec_content_line_open.scxml")
OPEN_SEED = 0xE116_0005


def guest(value, cn=None):
    """A line record of ATTENDEE: its one parameter and its one value."""
    return {"attendeeCn": cn, "value": value}


def open_of(**fields):
    """A full `decoded` object of the open fixture: one attendee, the one line a
    component needs, unless a field says otherwise."""
    out = {
        "uid": "u",
        "description": None,
        "attendee": [guest("mailto:a@x")],
        "categories": [],
        "resources": [],
    }
    out.update(fields)
    return out


def ocomponent(*lines: bytes) -> bytes:
    return COMPONENT_HEAD + b"".join(lines) + COMPONENT_TAIL


_OUID = b"UID:u\r\n"
_GUEST = b"ATTENDEE:mailto:a@x\r\n"

#: Each case holds more than any number a default once stood in for a bound
#: the protocol does not state: 256 octets of a text, 64 lines, 8 values.
OPEN_CASES = [
    ("the smallest component: one attendee", open_of()),
    ("a description of 300 octets, folded", open_of(description="d" * 300)),
    (
        "a description that escapes every TEXT special",
        open_of(description="a,b;c\\d\ne" * 40),
    ),
    (
        "seventy attendees, some named, one address and one name of 300 octets",
        open_of(
            attendee=[
                guest(
                    "mailto:" + "v" * 293 if n == 1 else f"mailto:a{n}@x",
                    "n" * 300 if n == 0 else (f"N{n}" if n % 3 else None),
                )
                for n in range(70)
            ]
        ),
    ),
    (
        "twenty categories on one line, one of 300 octets",
        open_of(categories=[f"c{n}" for n in range(19)] + ["k" * 300]),
    ),
    ("two resources, the most a component holds, one of 300 octets", open_of(resources=["r" * 300, "s"])),
]

OPEN_ACCEPTS = [
    (
        "the lines are read in any order, with names in any case",
        open_of(attendee=[guest("b", "B"), guest("a")], resources=["x"], categories=["p", "q"]),
        ocomponent(b"resources:x\r\n", b"attendee;cn=B:b\r\n", b"Categories:p,q\r\n", b"uid:u\r\n", b"ATTENDEE:a\r\n"),
    ),
]

OPEN_REJECTS = [
    ("the attendees absent", ocomponent(_OUID), "line-required-missing"),
    ("a third RESOURCES line past two", ocomponent(_OUID, _GUEST, b"RESOURCES:a\r\n" * 3), "line-too-many"),
    ("a UID of 17 octets past 16", ocomponent(b"UID:" + b"u" * 17 + b"\r\n", _GUEST), "line-too-long"),
    ("an empty CATEGORIES part", ocomponent(_OUID, _GUEST, b"CATEGORIES:a,,b\r\n"), "line-bad-value"),
    ("the CATEGORIES line twice", ocomponent(_OUID, _GUEST, b"CATEGORIES:a\r\n" * 2), "line-too-many"),
    ("a stray backslash in the description", ocomponent(_OUID, _GUEST, b"DESCRIPTION:a\\q\r\n"), "line-bad-escape"),
    ("a control character in an attendee", ocomponent(_OUID, b"ATTENDEE:a\x01b\r\n"), "line-bad-value"),
    ("an empty line among the properties", ocomponent(_OUID, _GUEST, b"\r\n"), "line-malformed"),
    ("the END line missing", COMPONENT_HEAD + _OUID + _GUEST, "need-more-bytes"),
]


def draw_open(rng: SplitMix64) -> dict:
    """A drawn `decoded` of the open fixture that the codec writes. The sizes are
    kept small so the vectors stay readable; the hand cases hold the large ones."""
    return {
        "uid": draw_text(rng, 16),
        "description": draw_text(rng, 120, TEXT) if rng.below(2) else None,
        "attendee": [
            guest(draw_text(rng, 40), draw_text(rng, 30, PARAM) if rng.below(2) else None)
            for _ in range(rng.between(1, 6))
        ],
        "categories": [draw_nonempty(rng, 20, TEXT) for _ in range(rng.between(0, 6))],
        "resources": [draw_text(rng, 40) for _ in range(rng.between(0, 2))],
    }


class OpenWritten(Written):
    """The open fixture's cases and rejects, each held to the model."""

    def __init__(self, path: Path = OPEN_RESOURCE):
        super().__init__(path)

    def build(self):
        for note, decoded in OPEN_CASES:
            self.round_trip(note, decoded)
        for note, decoded, data in OPEN_ACCEPTS:
            self.accept(note, decoded, data)
        for why, data, failure in OPEN_REJECTS:
            self.reject(why, data, failure)
        rng = SplitMix64(OPEN_SEED)
        for _ in range(30):
            self.round_trip("fuzz: a drawn value written and read back", draw_open(rng))
        for _ in range(20):
            decoded = draw_open(rng)
            written = self.model.encode(decoded)[1]
            self.accept("fuzz: the same component read from a reshaped input", decoded, reshape(rng, written))


# ── Splicing into numerical_reference.json ──────────────────────────────


def case_text(case: dict) -> str:
    return "        " + json.dumps(case, ensure_ascii=True)


#: Each fixture of this module: its name in numerical_reference.json and the
#: writer that holds its cases to the model.
WRITERS = (
    (FIXTURE, Written),
    (RECORDS_FIXTURE, RecordsWritten),
    (REQUIRED_FIXTURE, RequiredWritten),
    (ENUMS_FIXTURE, EnumsWritten),
    (OPEN_FIXTURE, OpenWritten),
)


def span(text: str, fixture: str, key: str):
    """(start, end) of the contents of `fixture`'s `key` array."""
    anchor = text.index(f'"{fixture}": {{')
    opening = text.index(f'"{key}": [', anchor) + len(f'"{key}": [')
    closing = text.index("\n      ]", opening)
    return opening, closing


def regenerate(text: str) -> tuple[str, str]:
    """`text` with the fixture's cases and rejects written, and a one-line report."""
    reports = []
    for fixture, writer in WRITERS:
        written = writer()
        for key, items in (("rejects", written.rejects), ("cases", written.cases)):
            start, end = span(text, fixture, key)
            body = "\n" + ",\n".join(case_text(item) for item in items)
            text = text[:start] + body + text[end:]
        reports.append(
            f"{fixture}: {len(written.cases)} cases ({written.accepts} read only), "
            f"{len(written.rejects)} rejects; the model holds each"
        )
    return text, "\n".join(reports)
