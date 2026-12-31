# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An independent model of the positional codec, and the byte cases it writes.

`SCE_FORGE.md` §4.6 writes the wire rules of a positional codec once, and seven
backends implement them. This file is another reading of the same page, written
from the page and the fixture's document alone (docs/adr/0081 §5): it never
looks at a runtime, a template, the generator or a generated file. It takes the
fields of a codec from the codec's own document, so a change to the document
moves the model with it.

A case states a value as the codec's interface presents it, its `source`: one
member for each element the value presents, named by its field id. An element
the encoding determines is not a member, because no value states it; the model
derives it, as the encoder must. Which element is which is decided by
declaration, as docs/adr/0058 §1 writes it: the field a `sce:length-field` names
is the encoded length of what it bounds, and the flag a one-flag
`sce:present-if` names is set exactly where the field is present. A length whose
content is gated while the length is not is derived where the content is there
and stated by the value where it is not, so the member is `null` in the one
case and the length in the other.

The model writes the frame of each `source`, reads the frame back, and requires
the `source` again, so every case it writes holds against the model before it is
written. A backend that disagrees with a case reads the page differently from
this file, and which of the two is wrong is decided against the page.

What the model reads so far, and refuses by name past it:

* a field of a fixed width (`sce:bit-size` a number of bits `N`) at
  `sce:byte` `B` and `sce:bit-offset` `O` (0 where absent), as docs/adr/0095
  writes it: the `W = ceil((O + N) / 8)` bytes from `B` on, read as one
  unsigned integer in the field's byte order (its `sce:endian`, else the
  codec's `sce:default-endian`, else big; `native` reads as big), are its
  word, and its value is bits `O` to `O + N` of the word counted from the
  least significant, two's complement where the type is signed, which only a
  field of whole bytes is. A value states
  a number of the field's type, and one its `N` bits do not hold is refused
  (`value-out-of-range`, docs/adr/0095, amendment of 2026-12-25), whether the
  field is a number, a carrier of flags or of an open enum. A layout of fixed fields and then byte strings, none of
  them gated, is positional ([`Codec.positional`]): its fixed bytes run from 0
  to the end of the last fixed field, each the or of the bits each field holds
  in it, a byte no field holds written zero and not read. Any other layout
  writes each element in turn, so its fixed fields are whole bytes. Two fields
  over one bit, a partial field in a layout written in turn, a word past 64
  bits and more bits than the type holds are refused by name ([`Refused`]);
* an unsigned field written as a VLE (`sce:bit-size="vle"`): seven bits a byte,
  low group first, the high bit set on every byte but the last, and the ninth
  byte, where a value reaches it, all eight bits
  (docs/spec/synth/rfc-sce-protocol-synthesis.md, Appendix B);
* an unsigned field written as a QUIC variable-length integer
  (`sce:bit-size="quic-varint"`, RFC 9000 §16, docs/adr/0198): the two highest
  bits of the first byte name a length of 1, 2, 4 or 8 bytes, the shortest
  that holds the value, and the rest of those bytes hold it, most significant
  first, so it holds at most 62 bits. A 64-bit one the value states past them
  is refused (`vle-width-overflow`), and a number derived into one past them
  is refused as a number past any field is;
* a flag set (`<sce:flags>`), of a fixed width or a VLE, presented whole: its
  value is the carrier, with each flag the encoding derives set by the encoder;
* bytes or text (`sce:type="bytes"`, `"string"`, the text as UTF-8) whose
  length a field before it says (`sce:bit-size="length-ref"`), a sibling or a
  flag of a carrier (`sce:length-field="carrier.flag"`), less the
  `sce:length-arith` offset on the wire, within `sce:max-size`;
* bytes or text to the end of the frame (`sce:bit-size="tail"`), within
  `sce:max-size`;
* a field aligned to a DMA burst (`sce:dma-burst-align`): it starts at its
  declared byte, a multiple of the burst; the encode writes zeros up to it
  and the decode skips to it unread;
* a codec it imports (`<sce:import>`), read from its own document: embedded
  in place (`<sce:embed>`), its encoded length said by a field before it where
  `sce:length-from` names one; or the entries of a list (`<sce:repeat>`),
  counted by a field before it (`count=`) or read to the end of the scope
  (`until-eof`), or of a chain (`<sce:tlv-chain>`) read to the end of the
  scope or until an entry whose flag (`terminate-on="entry-flag"`) is clear,
  within `max-count` or `max-depth`; any of them gated as a field is. A body
  is stated as its codec's value, a list as an array of them, and a count or
  a body's length is derived as a byte length is, as is the flag a chain ends
  on: set on every entry but the last, so such a chain holds one or more. Two
  lists of one count, one always there and one gated on a flag, are a group
  of that flag (R5) whose arm where it holds holds both, each stated by its
  id and of one length, a list held to a law (below) as such a list is;
  other lists of one count are not read yet;
* which entries a chain admits (`unknown-mandatory="refuse"` with its
  `mandatory-flag` and `<sce:known>` children, docs/adr/0173 decision 5,
  docs/adr/0199): it says nothing of the wire, which the decode reads whole, as
  an observer of the traffic reads it; a case of a codec whose read judges such
  a chain, its own or a body's, says beside its frame what a participant's
  read answers (`admission`), by the document's own rule (`document`) and by
  each set the document names (`<sce:admission-set>`, D1): the entry that
  refuses the frame, by its codec, its chain, its place, its identity, whole,
  whether it is marked mandatory and why (`refused`, `null` where none does),
  and, of the codec's own chains, the places of the entries shown (`shown`)
  and the place of the entry the field of each `<sce:known keep>` holds
  (`kept`, docs/adr/0180 D6). A set's rules and the chain's reserved value
  (D2) are judged in the order D5 fixes, and a known identity's body is read by
  the codec the set or the document names for it (D4, amendment of
  2026-12-10), its refusal and the bytes it leaves unread the entry's. An
  identity known under a build feature (D3) is known: the corpus states what
  the default build reads. A chain whose parts are placed by identity (D7) is
  stated by its places, by each identity's `keep`, and `forwarded`: it is
  written as the places in the order the document states the identities, then
  the forwarded entries, and a frame so written reads back to its places;
* a field of an enum the codec imports (`sce:type="enum:<alias>"`,
  `<sce:import kind="enum">`), written as the enum's carrier (its
  `sce:underlying-type`) and stated by the name of the variant it holds; an
  open enum (`sce:strict-variants="false"`) holds every number of its
  carrier, one no variant names stated as the number. A closed enum holds no
  number no variant declares, so the decode of a frame that carries one fails;
* a field gated on one flag of a carrier (`sce:present-if="c.f"` or `"!c.f"`),
  present exactly where the gate holds, its flag derived from its presence;
* a gate group ([`Group`], docs/adr/0065 §6 R4b, R4c, R6): two or more
  elements one flag decides, a stated length whose content is all on one side
  of it counting on the other, or the fields a disjunction `c.a || c.b` of the
  codec's own flags decides where no other gate reads them, or the fields the
  kinds of a chain's entries decide with the flags joined to them; a body or a
  list it holds is stated in its arm as an element is. A stated length whose
  content is under more than one gate, or one side of none, is no member of a
  group: it is presented alone, the value's own where all of its content is
  absent and `null` where some is there;
* the flag inputs a codec declares (`<sce:flag-inputs>`, one bit each): a gate
  on one is decided by the value the parent hands, which a case states in its
  `inputs`, and two elements one input decides are a group keyed by its name.
  An embedded body or an arm of a variant whose codec takes inputs is handed
  each as its import binds it (`<sce:flag-bind>`): the parent's own input, or
  a flag of a carrier, which is then derived from what the held codec says
  (docs/adr/0065 §6 R4a) and is the value's own where nothing held says it.
  The entries of a list are handed each input it binds, and, for one a chain
  supplies (`<sce:entry-flag-bind previous-entry-id>`), whether the entry
  before is of that kind, the first clear. Where they say an input they take,
  they follow a law over it (R8): the list is `{"start": {input: 0|1},
  "entries": [..]}`, each entry handed the start for an input the list binds,
  and a flag bound to the start is derived from it. A list a group holds is
  stated so in its arm: the flag is derived from its start where the value
  holds an arm that holds the list, and is the value's own where it holds
  another or none, as where a gate leaves a list out; a codec's own input
  bound to it is said by its start where the value holds an arm that holds
  it, and by nothing where it holds another or none. An input they do not say
  is no law's: the list is its entries alone, each handed the parent's input
  or the value's own flag, or what the entry before is, as the walk writes it.
  A codec handed an input its value does not say takes it at its encode as
  its decode does, and a case states it in its `inputs`;
* a flag input the arms of a variant say (docs/adr/0065 §6 R4d, R4e): a value
  holds one arm, so the input is what that arm says. Where every arm is
  handed it and says it in all its values, every value says it, and a flag of
  a parent bound to it is derived from the arm the body holds. Where some arm
  is not handed it, or says it in some of its values only, a value in such an
  arm says nothing of it: a flag bound to it is then the value's own, held to
  what the arm says where the arm says it, and the encode refuses a value
  whose flag says otherwise (`present-if-mismatch`);
* a variant (`<sce:variant>`), stated as its member `body`: the arm's codec
  and its value, its tag derived from the arm where a field or a carrier's
  flag holds it; where a peeked byte holds it (`<sce:peek-byte>`), the tag is
  the arm's own first byte, which the arm's value states and the decode reads
  without moving past. A variant with no `tag` has no tag on its wire: its
  caller hands the decode the tag of the arm, a byte, as it hands it a flag
  input, and a case states it in its `tag`, the tag of the arm its source
  holds (a known arm's the document's, the default arm's the one it keeps).
  A parent that embeds such a variant names the flag of its own carrier that
  holds the tag (`<sce:variant-dispatch flag="c.f">` on the import): the
  encode derives the flag from the arm the body holds, the value's own where a
  gate leaves the body out, and the decode hands the body what it read there.
  The default arm of the body holds any tag of a byte that no arm names, and
  the encode refuses one past the flag's bits ([`EncodeRefused`],
  `length-out-of-range`), as the bits it would leave are another arm's: a
  document that dispatches such a body on a flag of fewer than eight bits
  states `sce:encode-may-fail`. The import's dispatch holds
  wherever the import is used, an arm and the default arm as an embed
  (docs/adr/0100 §1.2): where the flag lies outside the variant's own tag it
  is derived from the body's arm as an embed's is, and the value's own where
  the value holds an arm that does not use the import; where it lies inside
  the tag it is the tag's, so the body's arm is held to the one the tag's bits
  name, and a value whose body holds another is no value of the codec. At a
  known arm the tag is the arm's own, so the body is that one arm of it, and
  the value states the arm's value alone: the frame is that arm's, and the
  decode reads it by the arm the tag's bits name. Such a
  variant held as the entries of a list, or used with no flag to read its tag
  from, is not read yet;
* a variant on a whole carrier with flags left out (`tag-except="c.Z"`,
  docs/adr/0100 §1.1): the discriminant is the carrier with the bits of the
  flags it lists cleared, and no arm's tag, nor the default arm's, sets one of
  them. The carrier is presented whole; the encode writes the arm's tag, a
  known arm's value or the tag the default arm holds, into the bits the tag
  covers, and the flags left out keep the value's bits or the role something
  else gives them, as the flag a chain ends on. The decode reads the arm by
  the carrier with those bits cleared;
* a fixed value (docs/adr/0100 §3): `fixed` on a flag of a carrier, or
  `sce:fixed` on a whole field of an unsigned type or of an enum, a number of
  bits or a VLE, states the one value every frame holds in the element. No
  value states it: a fixed field is no member, and the bits of a fixed flag
  are the document's in its carrier, which is presented whole. The encode
  writes the value, and the decode refuses a frame that holds another
  ([`DecodeRefused`], `fixed-value-mismatch`); a VLE is compared by its
  value, so a longer encoding of it is read. An element something else
  derives takes none and no gate reads a fixed flag, so a document that says
  either is refused ([`Refused`]); a fixed field under a gate and a fixed flag
  an import is bound to are not read yet;
* a value constraint (docs/adr/0100 §6): `sce:range="min..max"` on an integer
  field or carrier, a number of bits, a VLE or a QUIC integer, each end
  inclusive and either left out, states the values a frame holds in it, and
  `sce:nonzero="true"` on a byte string (`length-ref`, `tail`) states that it
  holds a byte other than zero. The encode refuses a value that breaks either
  before its first byte ([`EncodeRefused`], `value-out-of-range`,
  `bytes-all-zero`), and the decode refuses a frame that holds one where it
  reads the element ([`DecodeRefused`]). A range beside a fixed value, on an
  element something else derives or on a carrier a flag of which something
  else derives, an end outside what the element holds, and a range of every
  value it holds are refused ([`Refused`]);
* a gate the encode cannot derive a flag from: no group (R4c, R6) but a
  check (`codec_roles::source_checks`). It is a disjunction of the codec's own
  flags one of whose flags another gate reads, a disjunction that reads a flag
  input, or a gate on the kinds of a chain's entries no group holds, because
  it joins them with an input or another chain's kinds or reads more of them
  than a group holds. Each flag it reads is derived where something else
  derives it and is the value's own where nothing does, an input is the one
  the parent hands, and a kind is tested on the entries the value presents.
  The field it gates is presented alone, present or not as the value says; a
  value whose field contradicts the gate is one the encode refuses
  ([`EncodeRefused`]).

The encode refuses a value of the codec's interface only where the page says
it does (docs/adr/0065 §2): a gate it cannot derive that the value
contradicts, a flag bound to an input the body says in some of its values
only that disagrees with what the body says (R4e), two things the value says
of one number that disagree (two
byte strings of one length, or a length the value states beside content
that says another), a codec it holds refusing, the tag a body's default arm
holds past the flag its importer dispatches it on, or a
derived number past the field that carries it where no type of the value
bounds it. It raises [`EncodeRefused`] there, naming the refusal. A value no
type of the interface holds (a byte string past its bound, two lists of one
count that differ, an entry of a list that says other than its law) is no
value of the codec, and a case that states one is written wrong: the model
raises `ValueError` for it, as for any other.

Each fixture this module writes is listed in FIXTURES with its hand-chosen
sources and, where its encode can refuse, its hand-chosen refused cases;
`regenerate` writes them into `numerical_reference.json` under the fixture's
`sources` and `refused`, adding the keys, and the fixture's entry, where the
file has none. A refused case states the value and the refusal (`error`) its
encode answers it with; the model holds it to refusing exactly that.

A fixture may also state frames its decode refuses for what they hold (its
reject vectors): `regenerate` writes them under the fixture's `rejects`, each
the frame, the refusal (`error`) the decode answers it with and why, and the
model holds each to being refused with exactly that. The `rejects` of a
fixture that states none here are written by hand in the file and are not the
model's: `regenerate` leaves them as they are.
"""

from __future__ import annotations

import json
import re
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from pathlib import Path

from named_bound import bound_or_none

RESOURCES = Path("tests/forge/resources")

SCE = "{http://sce.dev/ext}"
SCXML = "{http://www.w3.org/2005/07/scxml}"

WIDTH = {"uint8": 8, "uint16": 16, "uint32": 32, "uint64": 64}
#: The signed types, which a field of a fixed width takes too.
SIGNED_WIDTH = {"int8": 8, "int16": 16, "int32": 32, "int64": 64}
SEQUENCE = ("bytes", "string")

#: The attributes of each element of a datamodel the model reads; any other is
#: refused by name, so a rule the document states is never silently left out of
#: a case.
READ_ATTRIBUTES = {
    "field": {
        "id",
        f"{SCE}type",
        f"{SCE}byte",
        f"{SCE}bit-size",
        f"{SCE}bit-offset",
        f"{SCE}endian",
        f"{SCE}present-if",
        f"{SCE}length-field",
        f"{SCE}length-arith",
        f"{SCE}max-size",
        f"{SCE}dma-burst-align",
        f"{SCE}fixed",
        f"{SCE}range",
        f"{SCE}nonzero",
    },
    "embed": {"id", "type", f"{SCE}byte", f"{SCE}present-if", f"{SCE}length-from"},
    "repeat": {
        "id",
        "type",
        f"{SCE}byte",
        "count",
        "until-eof",
        "until",
        "max-count",
        f"{SCE}present-if",
    },
    "tlv-chain": {
        "id",
        "type",
        f"{SCE}byte",
        "max-depth",
        "terminate-on",
        "entry-flag-name",
        "entry-id",
        "entry-id-except",
        "unknown-mandatory",
        "mandatory-flag",
        "reserved-flag",
        "reserved-value",
        "reserved",
        "place",
        f"{SCE}present-if",
    },
    "variant": {"tag", "tag-except"},
}

#: The attributes of the document root the model reads. `sce:encode-may-fail`
#: says nothing of the wire: it states that the encode refuses some value
#: (docs/adr/0065 §1), which a refused case is held to. Nor does SCXML's own
#: `version`.
READ_ROOT_ATTRIBUTES = {
    "name",
    "version",
    f"{SCE}kind",
    f"{SCE}default-endian",
    f"{SCE}encode-may-fail",
}

#: The attributes of an enum document's root the model reads: its carrier
#: (`sce:underlying-type`) and whether a number no variant declares is a value
#: of it (`sce:strict-variants`); and of each of its variants. A variant's
#: `sce:text` is how a content line writes it, which says nothing of a
#: positional wire.
READ_ENUM_ATTRIBUTES = {
    "name",
    "version",
    f"{SCE}kind",
    f"{SCE}underlying-type",
    f"{SCE}strict-variants",
}
READ_VARIANT_ATTRIBUTES = {"name", "value", f"{SCE}text"}

#: The children of the document root besides its datamodel that say nothing of
#: the wire: why the document is a codec, and its own decoded examples.
SILENT_CHILDREN = {f"{SCE}kind-basis", f"{SCE}test-vector"}

#: How a measured element is measured: the bytes of a `length-ref` field, the
#: entries of a list (`count=`), the encoded bytes of a body (`sce:length-from`).
LENGTH, COUNT, BODY_LENGTH = "length", "count", "body length"

#: The most atoms a group of a chain's kinds is made of (docs/adr/0065 §6 R6):
#: a value holds an arm for each assignment of them.
MOST_GROUP_ATOMS = 8


class Unread(Exception):
    """A shape of the document this model does not read yet."""


class Refused(Exception):
    """A document the page refuses (`validation/attribute-rule-violated`,
    docs/adr/0095 §3): no frame is written for it."""


#: The refusals an encode answers a value of its interface with
#: (docs/adr/0065 §2), as a refused case names them.
LENGTH_OUT_OF_RANGE = "length-out-of-range"
PRESENT_IF_MISMATCH = "present-if-mismatch"
INCONSISTENT_SOURCE = "inconsistent-source"
VLE_WIDTH_OVERFLOW = "vle-width-overflow"
#: The refusals of a value constraint (docs/adr/0100 §6): the encode answers a
#: value that breaks the rule with one, and the decode a frame that holds it.
#: The encode answers the first, too, a number the bits of its field do not hold
#: (docs/adr/0095, amendment of 2026-12-25), which no frame does.
VALUE_OUT_OF_RANGE = "value-out-of-range"
BYTES_ALL_ZERO = "bytes-all-zero"
#: The refusal of a value a codec it holds reads to the end of the frame with
#: where another read follows it (docs/adr/0102, amendment of 2026-12-22).
READ_TO_END_NOT_LAST = "read-to-end-not-last"
REFUSALS = (
    LENGTH_OUT_OF_RANGE,
    PRESENT_IF_MISMATCH,
    INCONSISTENT_SOURCE,
    VLE_WIDTH_OVERFLOW,
    VALUE_OUT_OF_RANGE,
    BYTES_ALL_ZERO,
    READ_TO_END_NOT_LAST,
)

#: The bits a QUIC variable-length integer holds (RFC 9000 §16): its first
#: byte's two highest name its length, so eight bytes hold 62.
QUIC_VARINT_BITS = 62


class EncodeRefused(Exception):
    """A value of the codec's interface that its encode refuses
    (docs/adr/0065 §2): the value says what no frame can carry, and the
    encode answers it with the refusal `kind`, before its first byte.

    A value outside the type its interface presents (a byte string past its
    bound, two lists of one count that differ, an entry of a list that says
    other than its law) is no value of the codec at all and is not this: the
    type refuses it before an encode is called, and the model raises
    `ValueError` for it, as for any case written wrong."""

    def __init__(self, kind: str, why: str):
        assert kind in REFUSALS, kind
        super().__init__(f"{kind}: {why}")
        self.kind = kind


#: The refusals a decode answers a frame with that the model names, as a reject
#: vector names them (`error`): an element the document fixes holds another
#: value (docs/adr/0100 §3, §8), an element breaks a rule the document states
#: of its value (§6), the bytes of a text are no UTF-8 (docs/adr/0099), a tag
#: is one a refusal of its variant covers (docs/adr/0100 §2.2), a tag of a
#: variant on a peeked byte with no default arm is one no arm names and no
#: refusal covers (§5.2), and a list ended by lookahead holds an element past
#: its bound (§5.1).
FIXED_VALUE_MISMATCH = "fixed-value-mismatch"
INVALID_UTF8 = "invalid-utf8"
TAG_REFUSED = "tag-refused"
TAG_UNMATCHED = "tag-unmatched"
TOO_MANY_ELEMENTS = "too-many-elements"
DECODE_REFUSALS = (
    FIXED_VALUE_MISMATCH,
    VALUE_OUT_OF_RANGE,
    BYTES_ALL_ZERO,
    INVALID_UTF8,
    TAG_REFUSED,
    TAG_UNMATCHED,
    TOO_MANY_ELEMENTS,
)


class DecodeRefused(Exception):
    """A frame the codec's decode refuses for what it holds, with the refusal
    `kind`, raised where the decode reads the element that holds it.

    Any other frame that is none of the codec's (one that ends inside an
    element, a length past its bound, a number no closed enum declares) fails
    the model's decode with `ValueError`, which names no refusal: the reject
    vectors of those are written by hand.

    A refused tag names the ordinal of the refusal that covers it, `rule`
    (docs/adr/0100 §2.2), and no other refusal names one."""

    def __init__(self, kind: str, why: str, rule: int | None = None):
        assert kind in DECODE_REFUSALS, kind
        assert (rule is not None) == (kind == TAG_REFUSED), (kind, rule)
        super().__init__(f"{kind}: {why}")
        self.kind = kind
        self.rule = rule


@dataclass(frozen=True)
class Refusal:
    """A `<sce:refuse mask value [feature]>` of a variant (docs/adr/0100 §2.1):
    it covers each tag `t` with `t & mask == value`, in every build where it
    names no feature and where its feature is on where it names one."""

    mask: int
    value: int
    feature: str | None

    def covers(self, tag: int) -> bool:
        return tag & self.mask == self.value


def refused_by(variant: "Field", tag: int) -> int | None:
    """The ordinal of the first refusal of `variant` that covers `tag`, in
    document order from 0 (docs/adr/0100 §2.2), or `None`. The corpus states
    what the default build reads, every feature on, so a refusal that names a
    feature is in force here."""
    return next((i for i, r in enumerate(variant.refusals) if r.covers(tag)), None)


@dataclass(frozen=True)
class Range:
    """The values `sce:range` states a frame holds in a number (docs/adr/0100
    §6): each end inclusive, `None` for an end left out."""

    least: int | None
    most: int | None

    def admits(self, value: int) -> bool:
        """Whether `value` lies within the range."""
        return ((self.least is None or value >= self.least)
                and (self.most is None or value <= self.most))

    def __str__(self) -> str:
        least = "" if self.least is None else f"{self.least:#x}"
        most = "" if self.most is None else f"{self.most:#x}"
        return f"{least}..{most}"


@dataclass
class Flag:
    name: str
    bit: int
    width: int
    #: The one value every frame holds in the flag (`fixed`, docs/adr/0100
    #: §3); `None` where the document fixes none.
    fixed_to: int | None = None

    def mask(self) -> int:
        """The bits of its carrier the flag holds."""
        return ((1 << self.width) - 1) << self.bit


@dataclass
class Enum:
    """An enum a codec imports (`<sce:import kind="enum">`): the carrier its
    values are written as, the number each variant declares, and whether a
    number no variant declares is a value of it (`sce:strict-variants="false"`,
    an open enum)."""

    name: str
    carrier: str
    variants: dict[str, int]
    open: bool

    def number(self, value) -> int:
        """The number a source's value of this enum is written as: the one the
        variant it names declares, or, of an open enum, a number no variant
        declares, stated as itself."""
        if isinstance(value, str) and value in self.variants:
            return self.variants[value]
        if (self.open and isinstance(value, int) and not isinstance(value, bool)
                and value not in self.variants.values()):
            return value
        raise ValueError(
            f"a value of {self.name} is the name of a variant it declares"
            + (", or a number none declares" if self.open else "")
            + f", not {value!r}"
        )

    def value_of(self, number: int):
        """What a decode presents for the carrier `number`: the variant that
        declares it, or, of an open enum, the number itself where none does. A
        closed enum holds no other number, so a frame that carries one is no
        frame of the codec and its decode fails."""
        for name, declared in self.variants.items():
            if declared == number:
                return name
        if self.open:
            return number
        raise ValueError(f"{self.name} declares no variant of {number}: the decode refuses it")


@dataclass
class Clause:
    """One atom a gate reads, or its negation: a flag of a carrier
    (`carrier.flag`), a flag input the parent hands the codec (`flag`,
    `carrier` empty), or whether a chain holds an entry of the kind `key`
    (`carrier.has(key)`, `carrier` the chain, `SCE_FORGE.md` §4.6.2)."""

    carrier: str
    flag: str
    when_clear: bool
    key: int | None = None

    def label(self) -> str:
        if self.is_member():
            return f"{self.carrier}.has(0x{self.key:X})"
        return f"{self.carrier}.{self.flag}" if self.carrier else self.flag

    def is_input(self) -> bool:
        return not self.carrier

    def is_member(self) -> bool:
        return self.key is not None

    def atom(self) -> Clause:
        """The clause read as it is, not negated: the atom it reads."""
        return Clause(self.carrier, self.flag, False, self.key)


@dataclass
class Gate:
    """`sce:present-if`: one clause, or a disjunction `a.X || b.Y` of them,
    and its text as the document writes it."""

    clauses: list[Clause]
    text: str

    def one(self) -> Clause | None:
        """The clause of a gate of one flag; `None` for a disjunction."""
        return self.clauses[0] if len(self.clauses) == 1 else None

    @property
    def carrier(self) -> str:
        return self.only().carrier

    @property
    def flag(self) -> str:
        return self.only().flag

    @property
    def when_clear(self) -> bool:
        return self.only().when_clear

    def only(self) -> Clause:
        clause = self.one()
        if clause is None:
            raise AssertionError(f"`{self.text}` is a disjunction, not one flag")
        return clause


@dataclass
class Group:
    """The fields one gate decides, held together (`SCE_FORGE.md` §4.6,
    docs/adr/0065 §6 R4b, R4c): a member of the source keyed by the gate as
    the document writes it, whose value is the arm the value holds, `{"arm": i,
    ...its members}`, or `null` where it may hold none.

    The page names the arms and leaves their order to a case's notation
    (docs/adr/0081 §5): for one flag, the side where it holds and then the
    side where it does not, each where it holds an element; for a
    disjunction, each assignment of its flags that satisfies it, the ones
    holding fewer flags set first, and among those the one holding the
    earlier flags the gate names. A disjunction's flags are derived from the
    arm, and so is one flag."""

    label: str
    clauses: list[Clause]
    arms: list[tuple[tuple[bool, ...], list[Field]]]
    optional: bool
    #: Of a group the kinds a chain holds decide (docs/adr/0065 §6 R6): the
    #: chain, which every arm holds refined by the kinds it sets and clears.
    chain: Field | None = None
    #: Where that group has one atom, a kind whose entry is its kind alone (a
    #: bare entry): the kind. The arm that holds it states the chain as the
    #: other entries and the place of the first of the kind among them,
    #: `{"rest": [..], "place": n}`, and the encode derives the entry.
    placed: int | None = None

    def members(self) -> list[Field]:
        """Each element any arm holds, once, in the order the arms hold them."""
        out: list[Field] = []
        for _, fields in self.arms:
            out += [f for f in fields if f not in out]
        return out


@dataclass
class Arm:
    """An arm of a variant: the codec it holds, imported as `alias`, the tag
    that names it (`None` for the default arm, which keeps a tag no arm names),
    and what the parent hands each flag input of the codec."""

    tag: int | None
    alias: str
    codec: Codec
    binds: dict[str, str]
    #: Of an arm whose codec is a variant that takes its tag from its caller:
    #: the flag of a carrier of the parent that holds it, as the import names
    #: it (`<sce:variant-dispatch flag="carrier.flag">`, docs/adr/0100 §1.2).
    dispatch: str | None = None


@dataclass
class Field:
    id: str
    #: The `sce:type` of a field, or the kind of element: `embed`, `repeat`,
    #: `tlv-chain`.
    sce_type: str
    #: `fixed`, `vle`, `quic`, `length-ref` or `tail` for a field; `body`,
    #: `list` for the codec it holds.
    size: str
    #: The bits of a fixed field, or of the type a VLE or a QUIC integer is
    #: of.
    bits: int
    byte: int
    bit_offset: int | None
    endian: str
    carrier: bool = False
    flags: list[Flag] = field(default_factory=list)
    gate: Gate | None = None
    #: The element that measures it, `sce:length-field` (a sibling id or
    #: `carrier.flag`), `count=` or `sce:length-from`; `None` where nothing
    #: does, as for a `tail`, a list to the end of its scope or a body that
    #: ends where its own fields do.
    measured_by: str | None = None
    #: What the wire's length is short of the field's (`sce:length-arith`).
    arith: int = 0
    #: The most bytes (`sce:max-size`) or entries (`max-count`, `max-depth`).
    most: int | None = None
    #: The codec of a body or of each entry of a list.
    child: Codec | None = None
    #: Of a variant (`<sce:variant>`): the field or `carrier.flag` its tag is
    #: in, each known arm, and the default arm. A variant with no `tag` has
    #: none: its caller hands the decode the tag.
    tag_ref: str | None = None
    arms: list[Arm] = field(default_factory=list)
    default_arm: Arm | None = None
    #: Of a variant whose tag is a whole carrier: the flags of it the tag leaves
    #: out (`tag-except`, docs/adr/0100 §1.1), in the order listed.
    tag_except: list[str] = field(default_factory=list)
    #: Of a variant: its refusals (`<sce:refuse>`, docs/adr/0100 §2), in
    #: document order, the order their ordinals count.
    refusals: list[Refusal] = field(default_factory=list)
    #: Of a list: whether it ends before a byte its element names no arm for
    #: (`until="unmatched"`, docs/adr/0100 §5), its element a variant on a
    #: peeked byte with no default arm.
    until_unmatched: bool = False
    #: Of a variant whose tag a peeked byte holds (`<sce:peek-byte>`): that
    #: byte's flags, `tag_ref` naming one as `peek.flag`. The byte is the arm's
    #: own first, which the arm's value states: the variant writes no tag, and
    #: the decode reads it without moving past it.
    peek: list[Flag] | None = None
    #: Of a chain that ends on a flag of its entries (`terminate-on=
    #: "entry-flag"`): the entry's carrier and the flag, set on every entry
    #: but the last, which the chain derives (docs/adr/0058 §1).
    end_flag: tuple[str, str] | None = None
    #: Of an embedded body: what the parent hands each flag input of the body's
    #: codec (`<sce:flag-bind input source>` on its import), a flag input of
    #: the parent or a flag of its carrier (`carrier.flag`).
    binds: dict[str, str] = field(default_factory=dict)
    #: Of an embedded body whose codec's variant takes its tag from its caller:
    #: the flag of a carrier of the parent that holds the tag
    #: (`<sce:variant-dispatch flag="carrier.flag">` on its import). The encode
    #: derives it from the arm the body holds; the decode hands it to the body.
    dispatch: str | None = None
    #: Of a chain whose entries carry a kind (`entry-id`): the element of the
    #: entry the kind is, a field, a carrier or `carrier.flag`, and the flags of
    #: a whole carrier it leaves out (`entry-id-except`).
    entry_id: str | None = None
    entry_except: list[str] = field(default_factory=list)
    #: Of a chain: each input its entries take as whether the entry before is
    #: of a kind (`<sce:entry-flag-bind previous-entry-id>`), the first clear.
    after_key: dict[str, int] = field(default_factory=dict)
    #: Of a chain that states which entries it admits (docs/adr/0173 decision
    #: 5): the one-bit flag of its kind's carrier that marks an entry
    #: mandatory, and each identity it knows, whole, its kind with the flag
    #: clear and the mark its entries bear (docs/adr/0199, amendment of
    #: 2026-12-10), with what a second entry of it does (`last` or
    #: `refuse`). It says nothing of the wire: the frame is the one the peer
    #: sent, which the decode reads whole; it is what a participant's read
    #: shows of it ([`Field.participant`]).
    mandatory: tuple[str, str] | None = None
    known: dict[tuple[int, bool], str] = field(default_factory=dict)
    #: Of such a chain: each identity it knows, whole, in the order the
    #: document states them, the order a chain whose parts are placed by
    #: identity writes them in (docs/adr/0199, D7); the field a view keeps the
    #: entry of each kept identity in (`keep`, docs/adr/0180 D6), which names
    #: the place of a placed chain's entry; the codec the body of each that
    #: names one is read by (`body`, docs/adr/0199 D4), the entry's bytes after
    #: its identifier carrier; the flag of that carrier a value of which the
    #: chain reserves, and the value (`reserved-flag`, `reserved-value`, D2),
    #: and whether the chain's own rule refuses an entry of it
    #: (`reserved="refuse"`, D2, amendment of 2026-12-31);
    #: and whether its parts place its entries by identity
    #: (`place="by-identity"`, D7). An identity known only in a build with a
    #: feature (`feature`, D3) is known here: the corpus states what the
    #: default build reads, every feature on.
    known_order: list[tuple[int, bool]] = field(default_factory=list)
    keeps: dict[tuple[int, bool], str] = field(default_factory=dict)
    bodies: dict[tuple[int, bool], Codec] = field(default_factory=dict)
    reserved: tuple[str, int] | None = None
    refuse_reserved: bool = False
    placed: bool = False
    #: Of a field aligned to a DMA burst: the byte it starts at, up to which
    #: the encode writes zeros and which the decode skips to unread.
    aligned_at: int | None = None
    #: Of a field of an imported enum (`sce:type="enum:<alias>"`): the enum.
    enum: Enum | None = None
    #: The one value every frame holds in the field whole (`sce:fixed`,
    #: docs/adr/0100 §3), the number of the variant where the field is of an
    #: enum; `None` where the document fixes none. No value states such a
    #: field ([`Codec.presented`]).
    fixed_to: int | None = None
    #: The values a frame holds in the number (`sce:range`, docs/adr/0100 §6);
    #: `None` where the document narrows none.
    range: Range | None = None
    #: Of a number: the bits of the type a value holds it in, its own or its
    #: enum's carrier's, never fewer than [`Field.bits`], and whether the type
    #: is signed.
    type_bits: int = 0
    signed: bool = False
    #: Whether the byte string holds a byte other than zero (`sce:nonzero`,
    #: docs/adr/0100 §6).
    nonzero: bool = False

    def law(self) -> list[str]:
        """The inputs of this list's entries its law runs over (docs/adr/0065
        §6 R8): each one the list hands them, as its parent's or from the entry
        before, that they say. An input they do not say is handed to each as
        the walk writes it, and no law holds them to it."""
        if self.size != "list":
            return []
        return [name for name in [*self.binds, *self.after_key] if codec_says(self.child, name)]

    def lawful(self) -> bool:
        """Whether this is a list held to a law (R8): its entries say an input
        it hands them. Its value is then `{"start": {..}, "entries": [..]}`,
        the start giving each input of the law the list hands all its entries
        from its parent."""
        return bool(self.law())

    def started(self) -> list[str]:
        """The inputs of this list's law its start gives: those it hands every
        entry from its parent; one the entry before decides starts clear."""
        return [name for name in self.law() if name in self.binds]

    def handed_entries(
        self, given: dict[str, int], entries: list[dict]
    ) -> list[dict[str, int]]:
        """What each entry of this list is handed: `given` for an input the
        list hands every entry, its law's start or what its parent hands, and
        for one the chain supplies whether the entry before is of its kind."""
        out = []
        for i, _ in enumerate(entries):
            handed = dict(given)
            for name, key in self.after_key.items():
                handed[name] = int(i > 0 and self.kind_of(entries[i - 1]) == key)
            out.append(handed)
        return out

    def identity(self, entry: dict) -> tuple[tuple[int, bool], int]:
        """The identity of an entry of this chain, which states its admission:
        as a `<sce:known>` states it, the kind with the mandatory flag clear
        and that flag (docs/adr/0199, amendment of 2026-12-10), and whole, as a
        reader that matches an extension's whole identity reads it, the bits
        of the carrier `entry-id` reads and the mark, read down from the
        lowest of them (the number a refused entry is named by)."""
        carrier, flag = self.mandatory
        mark = self.child.flag(carrier, flag)
        kind = self.kind_of(entry)
        # A kind that is a whole carrier holds the mark, which an identity has
        # clear; a kind that is one flag of it does not.
        if not self.entry_id.partition(".")[2]:
            kind &= ~(1 << mark.bit)
        mandatory = (entry[carrier] >> mark.bit) & 1
        bits = self.identity_bits()
        shift = (bits & -bits).bit_length() - 1
        return (kind, bool(mandatory)), (entry[carrier] & bits) >> shift

    def identity_bits(self) -> int:
        """The bits of the carrier an entry's identity is, whole: those
        `entry-id` reads, less the flags `entry-id-except` leaves out, and the
        mandatory flag."""
        carrier, _, flag = self.entry_id.partition(".")
        if flag:
            bits = self.child.flag(carrier, flag)
            held = ((1 << bits.width) - 1) << bits.bit
        else:
            held = (1 << self.child.field(carrier).bits) - 1
            for name in self.entry_except:
                bits = self.child.flag(carrier, name)
                held &= ~(((1 << bits.width) - 1) << bits.bit)
        return held | (1 << self.child.flag(*self.mandatory).bit)

    def holds_reserved(self, entry: dict) -> bool:
        """Whether the carrier of `entry` holds the value the chain reserves
        (docs/adr/0199, D2)."""
        if self.reserved is None:
            return False
        name, value = self.reserved
        carrier = self.entry_id.partition(".")[0]
        bits = self.child.flag(carrier, name)
        return (entry[carrier] >> bits.bit) & ((1 << bits.width) - 1) == value

    def body_at(self) -> int:
        """Where an entry's body starts within its bytes: after its identifier
        carrier, the entry codec's first field, of whole bytes
        (docs/adr/0199, D4)."""
        return self.child.field(self.entry_id.partition(".")[0]).bits // 8

    def kind_of(self, entry: dict) -> int:
        """The kind of an entry of this chain, as the entry's value states the
        element it is in."""
        carrier, _, flag = self.entry_id.partition(".")
        value = entry[carrier]
        if flag:
            bits = self.child.flag(carrier, flag)
            return (value >> bits.bit) & ((1 << bits.width) - 1)
        for name in self.entry_except:
            bits = self.child.flag(carrier, name)
            value &= ~(((1 << bits.width) - 1) << bits.bit)
        return value

    def whole(self) -> bool:
        """Whether this fixed field is whole bytes: no bit offset, and a
        width of whole bytes (docs/adr/0095 §2)."""
        return self.size == "fixed" and not self.bit_offset and self.bits % 8 == 0

    def word_bytes(self) -> int:
        """`W`, the bytes the word of this fixed field spans from its
        `sce:byte` on: ceil((O + N) / 8) (docs/adr/0095 §1)."""
        return ((self.bit_offset or 0) + self.bits + 7) // 8

    def order(self) -> str:
        """The byte order of the word: `native` reads as big."""
        return "little" if self.endian == "little" else "big"

    def word(self, value: int) -> bytes:
        """The `W` bytes of the word that holds `value` in this field's bits
        and nothing in any other bit, a negative one as its two's complement
        in them."""
        held = value & ((1 << self.bits) - 1)
        return (held << (self.bit_offset or 0)).to_bytes(self.word_bytes(), self.order())

    def of_word(self, data: bytes) -> int:
        """The value of this field in the `W` bytes `data` of its word: bits
        `O` to `O + N`, counted from the least significant, two's complement
        where the type is signed."""
        word = int.from_bytes(data, self.order())
        value = (word >> (self.bit_offset or 0)) & ((1 << self.bits) - 1)
        if self.signed and value >> (self.bits - 1):
            value -= 1 << self.bits
        return value

    def numbers(self, bits: int) -> range:
        """The numbers `bits` bits hold, two's complement where the type of
        this field is signed."""
        if self.signed:
            return range(-(1 << (bits - 1)), 1 << (bits - 1))
        return range(0, 1 << bits)

    def held_bits(self) -> int:
        """The bits a value of this field takes on the wire: its own, or for a
        QUIC integer of 64 bits the 62 its encoding holds."""
        return min(self.bits, QUIC_VARINT_BITS) if self.size == "quic" else self.bits

    def measure(self) -> str:
        """How the element that measures this one measures it."""
        if self.size == "list":
            return COUNT
        return BODY_LENGTH if self.size == "body" else LENGTH


@dataclass
class Codec:
    name: str
    fields: list[Field]
    #: The flag inputs the codec declares (`<sce:flag-inputs>`), in order: the
    #: values a parent hands its decode, each one bit.
    inputs: list[str] = field(default_factory=list)
    #: Whether the document states that its encode refuses some value
    #: (`sce:encode-may-fail`, docs/adr/0065 §1).
    may_fail: bool = False
    #: The sets a read of the codec may judge its chains by
    #: (`<sce:admission-set>`, docs/adr/0199, D1), in the order the document
    #: names them.
    sets: list[AdmissionSet] = field(default_factory=list)

    def field(self, id: str) -> Field:
        return next(f for f in self.fields if f.id == id)

    def flag(self, carrier: str, name: str) -> Flag:
        return next(f for f in self.field(carrier).flags if f.name == name)

    def positional(self) -> bool:
        """Whether each fixed field is at its declared byte: the layout is
        fixed fields, none gated or aligned to a burst, and after them only
        byte strings (`tail`, `length-ref`), none gated, written in turn. Any
        other layout writes every element in turn (docs/adr/0095 §2, §3)."""
        strings = False
        for f in self.fields:
            if f.size == "fixed" and f.gate is None and f.aligned_at is None:
                if strings:
                    return False
            elif f.sce_type in SEQUENCE and f.gate is None:
                strings = True
            else:
                return False
        return True

    def fixed(self) -> list[Field]:
        """The fixed fields, in the order the document declares them."""
        return [f for f in self.fields if f.size == "fixed"]

    def fixed_end(self) -> int:
        """Of a positional layout, the end of its last fixed field: its fixed
        bytes run from 0 to here, a byte no field holds among them."""
        return max((f.byte + f.word_bytes() for f in self.fixed()), default=0)

    def fixed_frame(self, values: dict[str, int]) -> bytes:
        """The fixed bytes of a positional layout holding `values`, by field
        id: each byte the or of the bits each field holds in it, and zero where
        no field holds a bit (docs/adr/0095 §2)."""
        out = bytearray(self.fixed_end())
        for f in self.fixed():
            for i, bits in enumerate(f.word(values[f.id])):
                out[f.byte + i] |= bits
        return bytes(out)

    def check_bits(self) -> None:
        """Refuse what docs/adr/0095 §3 refuses of where the fixed fields'
        bits lie: in a positional layout two fields over one bit, and in a
        layout written in turn a field that is not whole bytes."""
        if not self.positional():
            for f in self.fixed():
                if not f.whole():
                    raise Refused(
                        f"{self.name}: `{f.id}` is not whole bytes in a layout written in turn"
                    )
            return
        held = bytearray(self.fixed_end())
        for f in self.fixed():
            for i, bits in enumerate(f.word((1 << f.bits) - 1)):
                if held[f.byte + i] & bits:
                    raise Refused(
                        f"{self.name}: `{f.id}` holds a bit of byte {f.byte + i} "
                        "another field holds"
                    )
                held[f.byte + i] |= bits

    def measured(self) -> dict[str, list[Field]]:
        """Each measuring element named, and the elements it measures."""
        out: dict[str, list[Field]] = {}
        for f in self.fields:
            if f.measured_by is not None:
                out.setdefault(f.measured_by, []).append(f)
        return out

    def is_length(self, f: Field) -> bool:
        return f.id in self.measured()

    def stated(self, f: Field) -> bool:
        """A measure not gated itself whose every content is gated: the value
        states it where the content is absent (docs/adr/0058 §1)."""
        contents = self.measured().get(f.id, [])
        return f.gate is None and bool(contents) and all(c.gate is not None for c in contents)

    def variant(self) -> Field | None:
        return next((f for f in self.fields if f.size == "variant"), None)

    def caller_tag(self) -> bool:
        """Whether the codec's variant has no tag on its wire: its caller hands
        the decode the tag of the arm (`<sce:variant>` with no `tag`)."""
        variant = self.variant()
        return variant is not None and variant.tag_ref is None

    def dispatched(self) -> dict[tuple[str, str], Field]:
        """Each flag of a carrier that holds the tag of an embedded body whose
        variant takes its tag from its caller, and the body
        (`<sce:variant-dispatch>`)."""
        out = {}
        for f in self.fields:
            if f.dispatch is not None:
                carrier, _, flag = f.dispatch.partition(".")
                out[(carrier, flag)] = f
        return out

    def is_tag(self, f: Field) -> bool:
        """Whether `f` is the field a variant's tag is in: a known arm's tag is
        that arm's, and a default arm's the one it holds (docs/adr/0058 §1). A
        carrier whose tag leaves flags out is not: the flags it leaves out are
        the value's or their own role's, so the carrier is presented whole and
        the bits the tag covers are the arm's (docs/adr/0100 §1.1)."""
        variant = self.variant()
        return variant is not None and variant.tag_ref == f.id and not variant.tag_except

    def tag_mask(self, variant: Field) -> int | None:
        """Of a variant whose tag leaves flags out (`tag-except`, docs/adr/0100
        §1.1): the bits of the discriminant, the carrier's with each listed
        flag's bits cleared; `None` for any other variant, whose tag is read
        whole."""
        if not variant.tag_except:
            return None
        carrier = self.field(variant.tag_ref)
        left_out = 0
        for name in variant.tag_except:
            bits = self.flag(carrier.id, name)
            left_out |= ((1 << bits.width) - 1) << bits.bit
        return ((1 << carrier.bits) - 1) & ~left_out

    def inside_tag(self, variant: Field, carrier: str, name: str) -> bool:
        """Whether the flag `name` of `carrier` lies inside the tag of
        `variant`, a tag that leaves flags out: every bit of it is a bit of the
        discriminant, so its value is the tag's (docs/adr/0100 §1.1, §1.2)."""
        mask = self.tag_mask(variant)
        if mask is None or carrier != variant.tag_ref:
            return False
        bits = self.flag(carrier, name)
        held = ((1 << bits.width) - 1) << bits.bit
        return held & mask == held

    def presented(self, f: Field) -> bool:
        """Whether the value states `f`: a measure is derived, but where the
        value states it for content that is absent, a variant's tag is its
        arm's, and a field the document fixes is the document's
        (docs/adr/0100 §3)."""
        return ((not self.is_length(f) or self.stated(f)) and not self.is_tag(f)
                and f.fixed_to is None)

    def one_flag_gated(self) -> dict[tuple[str, str], list[Field]]:
        """Each flag a gate of one flag names, a carrier's or a flag input
        (carrier empty), and the presented fields it gates; a gate a chain's
        kinds decide belongs to their group, and one no group holds is a check
        ([`Codec.checked`])."""
        held = self.by_kind()
        out: dict[tuple[str, str], list[Field]] = {}
        for f in self.fields:
            if (f.gate is not None and f.gate.one() is not None and self.presented(f)
                    and f.id not in held and not f.gate.one().is_member()):
                out.setdefault((f.gate.carrier, f.gate.flag), []).append(f)
        return out

    def aligned(self, count: str) -> tuple[Field, Field] | None:
        """The two lists `count` counts where they are aligned (docs/adr/0065
        §6 R5): one always there and one gated on one flag of a carrier, as
        (always there, gated). The gate decides the second whole, so the first
        is on both sides of its group, and both are held to the one count."""
        lists = [m for m in self.measured().get(count, []) if m.size == "list"]
        if len(lists) != 2:
            return None
        always = [m for m in lists if m.gate is None]
        gated = [m for m in lists if m.gate is not None and m.gate.one() is not None
                 and not m.gate.one().is_input() and not m.gate.one().is_member()]
        if len(always) != 1 or len(gated) != 1:
            return None
        return always[0], gated[0]

    def by_kind(self) -> set[str]:
        """Each element a group of a chain's kinds decides (R6): the chain's
        own gate, if it has one, stays its own."""
        return {m.id for g in self.membership_groups() for m in g.members() if m is not g.chain}

    def membership_groups(self) -> list[Group]:
        """The groups the kinds a chain holds decide (docs/adr/0065 §6 R6,
        `codec_roles::membership_groups`): for each chain a gate reads the kinds
        of, the least set of atoms closed under the gates that read one, the
        chain's kinds first and then the flags joined with them, each in the
        order the gates first name them, and an arm for every assignment of
        them, the ones setting more first and among those the one setting the
        earlier atoms. Each arm holds the chain, the fields whose gates hold
        and a stated length where its content is absent; a flag among the atoms
        is derived from the arm."""
        gated = [(f, [c.atom() for c in f.gate.clauses]) for f in self.fields
                 if f.gate is not None and self.presented(f)]
        out = []
        for chain in self.fields:
            atoms: list[Clause] = []
            for _, read in gated:
                atoms += [a for a in read
                          if a.is_member() and a.carrier == chain.id and a not in atoms]
            if not atoms:
                continue
            if chain.entry_id is None:
                raise Unread(f"{self.name}: a gate reads the kinds of `{chain.id}`, which has none")
            while True:
                more = [a for _, read in gated if any(x in atoms for x in read)
                        for a in read if a not in atoms]
                if not more:
                    break
                atoms += [a for i, a in enumerate(more) if a not in more[:i]]
            for a in atoms:
                if a.is_member() and a.carrier == chain.id and not kind_fits(chain, a.key):
                    raise Unread(f"{self.name}: `{a.label()}` names a kind no entry can be")
                if not a.is_member() and not a.is_input() and self.flag(a.carrier, a.flag).width != 1:
                    raise Unread(f"{self.name}: `{a.label()}` is wider than one bit")
            # An arm is an assignment of the atoms the value holds, so the value
            # decides each: a flag input is the parent's, which no value holds,
            # and another chain's kinds are that chain's. A gate that joins one
            # with this chain's kinds, or reads more of them than a group holds,
            # leaves every field the atoms reach to the checks (R6).
            if len(atoms) > MOST_GROUP_ATOMS or any(
                a.is_input() or (a.is_member() and a.carrier != chain.id) for a in atoms
            ):
                continue
            atoms = [a for a in atoms if a.is_member()] + [a for a in atoms if not a.is_member()]
            reached = [f for f, read in gated if any(x in atoms for x in read)]

            def holds(gate: Gate, values: tuple[bool, ...]) -> bool:
                return any(values[atoms.index(c.atom())] != c.when_clear for c in gate.clauses)

            stated = {}
            for f in self.fields:
                contents = self.measured().get(f.id, [])
                if (self.stated(f) and all(c in reached for c in contents)
                        and len({c.gate.text for c in contents}) == 1):
                    stated[f.id] = contents[0].gate
            k = len(atoms)
            assignments = [tuple(bool(mask >> (k - 1 - i) & 1) for i in range(k))
                           for mask in range(1 << k)]
            assignments.sort(key=lambda values: (-sum(values), tuple(not v for v in values)))
            arms = [
                (values, [f for f in self.fields
                          if f is chain or (f in reached and holds(f.gate, values))
                          or (f.id in stated and not holds(stated[f.id], values))])
                for values in assignments
            ]
            group = Group(
                label=" || ".join(a.label() for a in atoms),
                clauses=atoms,
                arms=arms,
                optional=False,
                chain=chain,
            )
            if k == 1 and bare(chain, atoms[0].key):
                group.placed = atoms[0].key
            out.append(group)
        return out

    def checked(self, f: Field) -> bool:
        """Whether the gate of `f` is one the encode cannot derive a flag from,
        and so holds the value to, refusing one that contradicts it
        (docs/adr/0065 §2, `codec_roles::source_checks`): a gate on the kinds
        of a chain's entries no group holds (R6); a disjunction that reads a
        flag input, which the parent hands and no value says (R4c); or a
        disjunction of the codec's own flags that is no group, because another
        gate reads one of its flags, so that flag is not the disjunction's to
        derive. Its field is then presented alone, present or not as the value
        says."""
        if f.gate is None or f.id in self.by_kind():
            return False
        if any(c.is_member() for c in f.gate.clauses):
            return True
        if f.gate.one() is not None:
            return False
        if any(c.is_input() for c in f.gate.clauses):
            return True
        one_flag = {(c.carrier, c.flag) for g in self.fields
                    if g.gate is not None and g.gate.one() is not None for c in g.gate.clauses}
        return any(
            (c.carrier, c.flag) in one_flag or any(
                g.gate is not None and g.gate.one() is None and g.gate.text != f.gate.text
                and any((d.carrier, d.flag) == (c.carrier, c.flag) for d in g.gate.clauses)
                for g in self.fields
            )
            for c in f.gate.clauses
        )

    def check_arm_dispatch(self, variant: Field) -> None:
        """Refuse what the model does not read of a tag that leaves flags out
        and of a dispatch at an arm (docs/adr/0100 §1.1, §1.2): a flag the tag
        covers is the arm's, so nothing else derives or reads it here; a
        dispatched flag is a flag of a carrier, and one outside the tag is
        derived by nothing but the arm's body."""
        mask = self.tag_mask(variant)
        others = [c.label() for g in self.groups() for c in g.clauses]
        others += [bound for f in self.fields for bound in f.binds.values()]
        others += [bound for a in [*variant.arms, variant.default_arm] if a is not None
                   for bound in a.binds.values()]
        others += [f.dispatch for f in self.fields if f.dispatch is not None]
        others += [f"{c}.{n}" for c, n in self.gate_flags()]
        others += list(self.measured())
        if mask is not None:
            carrier = self.field(variant.tag_ref)
            for flag in carrier.flags:
                if self.inside_tag(variant, carrier.id, flag.name) and \
                        f"{carrier.id}.{flag.name}" in others:
                    raise Unread(f"{self.name}: {carrier.id}.{flag.name} lies inside the tag and "
                                 "something else reads or derives it, which is not read yet")
        for a in [*variant.arms, variant.default_arm]:
            if a is None or a.dispatch is None:
                continue
            carrier, _, name = a.dispatch.partition(".")
            held_in = next((f for f in self.fields if f.id == carrier and f.carrier), None)
            if held_in is None or not any(g.name == name for g in held_in.flags):
                raise Unread(f"{self.name}: the arm of `{a.alias}` takes its tag from "
                             f"`{a.dispatch}`, no flag of a carrier")
            if self.inside_tag(variant, carrier, name):
                continue
            if mask is not None and carrier == variant.tag_ref:
                raise Unread(f"{self.name}: `{a.dispatch}` lies partly inside the tag")
            if a.dispatch in others or a.dispatch == variant.tag_ref:
                raise Unread(f"{self.name}: {a.dispatch} is derived by two kinds")

    def gate_flags(self) -> dict[tuple[str, str], list[Field]]:
        """Each flag of a carrier a gate of one flag names, and the presented
        fields it gates: the encoder sets it from their presence. A flag input
        is the parent's to set, and no field of this codec holds it."""
        return {key: gated for key, gated in self.one_flag_gated().items() if key[0]}

    def decided(self) -> dict[tuple[str, str], list[tuple[Field, bool]]]:
        """Each flag a gate of one flag names, and every element of the value
        its gate decides with the side it is on, the value of the flag while it
        is present: the presented fields it gates, and each stated length whose
        content is all on one side of it, which the value holds on the other
        side (`SCE_FORGE.md` §4.6, docs/adr/0065 §6 R4b). A stated length whose
        content is under two gates, or on both sides of one, or under a gate of
        no one flag, joins no side: it is presented alone."""
        one_flag = self.one_flag_gated()
        out: dict[tuple[str, str], list[tuple[Field, bool]]] = {}
        for key, gated in one_flag.items():
            out[key] = [(f, not f.gate.when_clear) for f in gated]
        held = self.by_kind()
        for f in self.fields:
            if not self.stated(f) or f.id in held:
                continue
            sides = set()
            for c in self.measured()[f.id]:
                clause = c.gate.one()
                key = (clause.carrier, clause.flag) if clause is not None else None
                if key is None or c not in one_flag.get(key, []):
                    sides = None
                    break
                sides.add((key, clause.when_clear))
            if sides is not None and len(sides) == 1:
                ((key, when_clear),) = sides
                out[key].append((f, when_clear))
        # Two lists of one count, one always there and one the flag gates (R5):
        # the first is on both sides, so the arm where the flag holds holds the
        # two together, of one count, and the other the first alone.
        for name in self.measured():
            pair = self.aligned(name)
            if pair is not None:
                always, gated = pair
                clause = gated.gate.one()
                out.setdefault((clause.carrier, clause.flag), []).extend(
                    [(always, True), (always, False)]
                )
        return out

    def groups(self) -> list[Group]:
        """The gate groups of the codec (`SCE_FORGE.md` §4.6, R4b, R4c, R6)."""
        out = self.membership_groups()
        held = {m.id for g in out for m in g.members()}
        for (carrier, name), decided in self.decided().items():
            if len(decided) < 2:
                continue
            sides = [
                (side, [f for f, s in decided if s == side])
                for side in (True, False)
                if any(s == side for _, s in decided)
            ]
            out.append(
                Group(
                    label=Clause(carrier, name, False).label(),
                    clauses=[Clause(carrier, name, False)],
                    arms=[((side,), fields) for side, fields in sides],
                    optional=len(sides) == 1,
                )
            )
        disjunctions: dict[str, list[Field]] = {}
        for f in self.fields:
            if (f.gate is not None and f.gate.one() is None and f.id not in held
                    and not self.checked(f)):
                disjunctions.setdefault(f.gate.text, []).append(f)
        for label, fields in disjunctions.items():
            clauses = fields[0].gate.clauses
            n = len(clauses)
            assignments = [tuple(bool(v >> i & 1) for i in range(n)) for v in range(1, 1 << n)]
            assignments.sort(key=lambda values: (sum(values), tuple(not v for v in values)))
            arms = [(values, list(fields)) for values in assignments]
            out.append(Group(label=label, clauses=list(clauses), arms=arms, optional=True))
        return out

    def check_fixed(self) -> None:
        """Refuse what the page refuses of a fixed value (docs/adr/0100 §3,
        `codec/constraint-on-derived-element`): one on an element another
        declaration derives, a measure, a variant's tag or a flag the tag
        covers, a flag that holds a body's tag, and the flag a chain ends on in
        its entries; and a gate that reads a fixed flag, whose truth would be a
        constant of the document. And name what the model does not read of one
        yet."""
        variant = self.variant()
        # A peeked byte is the arm's own and no element of this codec.
        tag_ref = variant.tag_ref if variant is not None and variant.peek is None else None
        dispatches = set(self.dispatched())
        bound = [source for f in self.fields for source in f.binds.values()]
        if variant is not None:
            for a in [*variant.arms, variant.default_arm]:
                if a is None:
                    continue
                bound += a.binds.values()
                if a.dispatch is not None:
                    carrier, _, name = a.dispatch.partition(".")
                    dispatches.add((carrier, name))
        read_by_gate = {
            (c.carrier, c.flag)
            for f in self.fields if f.gate is not None
            for c in f.gate.clauses if not c.is_input() and not c.is_member()
        }
        for f in self.fields:
            if f.fixed_to is not None:
                if f.id in self.measured() or tag_ref == f.id:
                    raise Refused(f"{self.name}: `{f.id}` is fixed, and a measure or the tag of "
                                  "the variant is derived")
                # What says a gated field is in a frame is the member the value
                # holds it in, and a fixed field has none.
                if f.gate is not None:
                    raise Refused(f"{self.name}: `{f.id}` is fixed, and a gate decides "
                                  "whether a frame holds it")
            for flag in f.flags:
                if flag.fixed_to is None:
                    continue
                name = f"{f.id}.{flag.name}"
                covered = (tag_ref == name
                           or (tag_ref == f.id and flag.name not in variant.tag_except))
                if name in self.measured() or covered or (f.id, flag.name) in dispatches:
                    raise Refused(f"{self.name}: `{name}` is fixed, and a measure, the tag of "
                                  "the variant or the tag of a body is derived")
                if (f.id, flag.name) in read_by_gate:
                    raise Refused(f"{self.name}: a gate reads `{name}`, a fixed flag")
                if name in bound:
                    raise Unread(f"{self.name}: `{name}`, a fixed flag an import is bound to, "
                                 "is not read yet")
            # The flag a chain ends on is derived in each of its entries.
            if f.end_flag is not None and f.child.flag(*f.end_flag).fixed_to is not None:
                raise Refused(f"{self.name}: `{f.id}` ends on "
                              f"`{f.end_flag[0]}.{f.end_flag[1]}`, which its entry fixes")

    def check_value_rules(self) -> None:
        """Refuse what the page refuses of a value constraint (docs/adr/0100
        §6, `codec/constraint-on-derived-element`): a range on an element
        another declaration derives, a measure or the tag of the variant, or on
        a carrier a flag of which another declaration derives, a measure, the
        tag of the variant or of a body, a gate's flag, a bound input's; and a
        range on the carrier of the flag a chain's entries end on, which the
        chain derives in each."""
        variant = self.variant()
        # A peeked byte is the arm's own and no element of this codec.
        tag_ref = variant.tag_ref if variant is not None and variant.peek is None else None
        derived = set(self.dispatched()) | set(self.decided())
        bound = {source for f in self.fields for source in f.binds.values()}
        if variant is not None:
            for a in [*variant.arms, variant.default_arm]:
                if a is None:
                    continue
                bound |= set(a.binds.values())
                if a.dispatch is not None:
                    carrier, _, name = a.dispatch.partition(".")
                    derived.add((carrier, name))
        for f in self.fields:
            if f.end_flag is not None and f.child.field(f.end_flag[0]).range is not None:
                raise Refused(f"{self.name}: `{f.id}` ends on "
                              f"`{f.end_flag[0]}.{f.end_flag[1]}`, whose carrier its entry "
                              "narrows")
            if f.range is None:
                continue
            if f.id in self.measured() or tag_ref == f.id:
                raise Refused(f"{self.name}: `{f.id}` states sce:range, and a measure or the "
                              "tag of the variant is derived")
            for flag in f.flags:
                name = f"{f.id}.{flag.name}"
                if (name in self.measured() or tag_ref == name or (f.id, flag.name) in derived
                        or name in bound):
                    raise Refused(f"{self.name}: `{f.id}` states sce:range, and its flag "
                                  f"`{flag.name}` is derived")

    def check(self) -> None:
        """Refuse what the model does not read among the relations of fields,
        and what the page refuses of where their bits lie and of what a fixed
        value or a value constraint is stated on."""
        self.check_bits()
        self.check_fixed()
        self.check_value_rules()
        for (carrier, name), decided in self.decided().items():
            if carrier and self.flag(carrier, name).width != 1:
                raise Unread(f"{self.name}: a gate on the {name} flag, wider than one bit")
        held = self.by_kind()
        for f in self.fields:
            if f.gate is None or f.id in held:
                continue
            # A gate the value is held to reads each atom as it is: a flag of
            # one bit, an input the parent hands, a kind an entry can be. A
            # disjunction that is a group reads set flags, an arm for each
            # assignment of them that satisfies it.
            checked = self.checked(f)
            for c in f.gate.clauses:
                if c.is_member():
                    chain = self.field(c.carrier)
                    if chain.entry_id is None or not kind_fits(chain, c.key):
                        raise Unread(f"{self.name}: `{c.label()}` names a kind no entry can be")
                elif c.is_input():
                    continue
                elif f.gate.one() is not None:
                    continue
                elif (c.when_clear and not checked) or self.flag(c.carrier, c.flag).width != 1:
                    raise Unread(f"{self.name}: the disjunction `{f.gate.text}` is not of set flags")
        # A disjunction one of whose flags another gate reads is no group but a
        # check ([`Codec.checked`]): each of its flags is derived by what derives
        # it elsewhere or is the value's own, and the field is held to it.
        for (carrier, name) in self.gate_flags():
            if f"{carrier}.{name}" in self.measured():
                raise Unread(f"{self.name}: {carrier}.{name} is derived by two kinds")
        # A flag that holds a body's tag is derived from the arm the body holds,
        # so nothing else derives it, and the decode reads it before the body:
        # a flag of a carrier declared before it.
        for (carrier, name), body in self.dispatched().items():
            held_in = next((f for f in self.fields if f.id == carrier and f.carrier), None)
            if held_in is None or not any(g.name == name for g in held_in.flags):
                raise Unread(f"{self.name}: `{body.id}` takes its tag from `{carrier}.{name}`, "
                             "no flag of a carrier")
            if self.fields.index(held_in) > self.fields.index(body):
                raise Unread(f"{self.name}: `{body.id}` takes its tag from `{carrier}.{name}`, "
                             "which follows it")
            elsewhere = [bound for f in self.fields for bound in f.binds.values()]
            variant = self.variant()
            if variant is not None:
                elsewhere += [bound for a in [*variant.arms, variant.default_arm] if a is not None
                              for bound in a.binds.values()]
                elsewhere.append(variant.tag_ref)
            elsewhere += [c.label() for g in self.groups() for c in g.clauses]
            if ((carrier, name) in self.gate_flags() or f"{carrier}.{name}" in self.measured()
                    or f"{carrier}.{name}" in elsewhere
                    or sum(f.dispatch == f"{carrier}.{name}" for f in self.fields) > 1):
                raise Unread(f"{self.name}: {carrier}.{name} is derived by two kinds")
        variant = self.variant()
        if variant is not None:
            self.check_arm_dispatch(variant)
        for name, measured in self.measured().items():
            carrier, _, flag = name.partition(".")
            if flag:
                self.flag(carrier, flag)
            elif self.field(name).sce_type not in WIDTH:
                raise Unread(f"{self.name}: the measure {name} is not an unsigned number")
            if len({m.measure() for m in measured}) > 1:
                raise Unread(f"{self.name}: {name} is measured by declarations of two kinds")
            if sum(m.size == "list" for m in measured) > 1 and self.aligned(name) is None:
                raise Unread(
                    f"{self.name}: {name} counts lists other than one always there and one "
                    "gated on a flag, which is not read yet"
                )


def kind_fits(chain: Field, key: int) -> bool:
    """Whether an entry's kind can be `key` (`codec_roles::named_key_fits`):
    no wider than the element it is, and no bit of a flag it leaves out."""
    carrier, _, flag = chain.entry_id.partition(".")
    width = chain.child.flag(carrier, flag).width if flag else chain.child.field(carrier).bits
    left_out = 0
    for name in chain.entry_except:
        bits = chain.child.flag(carrier, name)
        left_out |= ((1 << bits.width) - 1) << bits.bit
    return key < 1 << width and not key & left_out


def bare(chain: Field, key: int) -> bool:
    """Whether the entry of the kind `key` in `chain` is its kind alone
    (docs/adr/0065 §6 R6a, `codec_roles::named_entry_is_bare`): the kind is a
    whole carrier, the entry's one field besides its variant, the flags it
    leaves out are the chain's own, and the known arm the kind's tag selects
    presents nothing."""
    carrier, _, flag = chain.entry_id.partition(".")
    entry = chain.child
    held_in = entry.field(carrier)
    if flag or not held_in.carrier:
        return False
    if [f.id for f in entry.fields if f.size != "variant"] != [carrier]:
        return False
    if any(chain.end_flag is None or name != chain.end_flag[1] for name in chain.entry_except):
        return False
    variant = entry.variant()
    if variant is None:
        return True
    tag_carrier, _, tag_flag = variant.tag_ref.partition(".")
    if tag_carrier != carrier or not tag_flag or tag_flag in chain.entry_except:
        return False
    bits = entry.flag(carrier, tag_flag)
    tag = (key >> bits.bit) & ((1 << bits.width) - 1)
    arm = next((a for a in variant.arms if a.tag == tag), None)
    return arm is not None and not any(arm.codec.presented(f) for f in arm.codec.fields)


def named_entry(chain: Field, key: int) -> dict:
    """The value of the bare entry of the kind `key` in `chain`: its carrier
    the kind, the chain's own flag clear (the chain sets it where the entry
    stands), and the empty arm its tag selects."""
    carrier, _, _ = chain.entry_id.partition(".")
    entry = {carrier: key}
    variant = chain.child.variant()
    if variant is not None:
        _, _, tag_flag = variant.tag_ref.partition(".")
        bits = chain.child.flag(carrier, tag_flag)
        tag = (key >> bits.bit) & ((1 << bits.width) - 1)
        arm = next(a for a in variant.arms if a.tag == tag)
        entry[variant.id] = {"arm": arm.alias, "body": {}}
    return entry


def aligned_at(stem: str, node) -> int | None:
    """Where a field aligned to a DMA burst (`sce:dma-burst-align`) starts:
    its declared byte, a multiple of the burst, which the encode pads up to
    with zeros and the decode moves to."""
    burst = attribute_int(node, "dma-burst-align")
    if burst is None:
        return None
    at = int(node.get(f"{SCE}byte"))
    if burst <= 0 or at % burst:
        raise Unread(f"{stem}: `{node.get('id')}` at byte {at} is not aligned to {burst}")
    return at


def attribute_int(node, name: str, namespace: str = SCE) -> int | None:
    value = node.get(f"{namespace}{name}")
    return int(value, 0) if value is not None else None


def attribute_bound(node, name: str, namespace: str = SCE) -> int | None:
    """A bound attribute, a number or `name=N` (docs/adr/0077, section 8), as
    the number the document builds with when no limit is given."""
    return bound_or_none(node.get(f"{namespace}{name}"))


def read_enum(path: Path) -> Enum:
    """The enum at `path` (`sce:kind="enum"`), as its document declares it: its
    carrier, an unsigned number, and each variant's name and number, within
    the carrier, two variants never declaring one number."""
    stem = path.stem
    root = ET.parse(path).getroot()
    if root.get(f"{SCE}kind") != "enum":
        raise Unread(f"{stem}: not an enum")
    if extra := sorted(set(root.attrib) - READ_ENUM_ATTRIBUTES):
        raise Unread(f"{stem}: the root declares {', '.join(extra)}, which is not read yet")
    carrier = root.get(f"{SCE}underlying-type")
    if carrier not in WIDTH:
        raise Unread(f"{stem}: the carrier {carrier!r} is not an unsigned number")
    strict = root.get(f"{SCE}strict-variants", "true").strip()
    if strict not in ("true", "false"):
        raise Unread(f"{stem}: sce:strict-variants={strict!r} is not read yet")
    variants: dict[str, int] = {}
    for node in root.iter(f"{SCE}variant"):
        if extra := sorted(set(node.attrib) - READ_VARIANT_ATTRIBUTES):
            raise Unread(f"{stem}: a variant declares {', '.join(extra)}, which is not read yet")
        name, value = node.get("name"), int(node.get("value"), 0)
        if name in variants or value in variants.values() or not 0 <= value < 1 << WIDTH[carrier]:
            raise Unread(f"{stem}: the variant `{name}` = {value} is not one more of its carrier")
        variants[name] = value
    if not variants:
        raise Unread(f"{stem}: declares no variant")
    return Enum(root.get("name"), carrier, variants, strict == "false")


def read_codec(stem: str) -> Codec:
    """The codec `stem` of the resources, as its document declares it."""
    return read_document(RESOURCES / f"{stem}.scxml")


def read_gate(stem: str, node, inputs: list[str]) -> Gate | None:
    present_if = node.get(f"{SCE}present-if")
    if present_if is None:
        return None
    text = present_if.strip()
    if "&" in text or "(" in re.sub(r"\.has\([^()]*\)", "", text):
        raise Unread(f"{stem}: gate {present_if!r} is not atoms joined by ||")
    clauses = []
    for part in text.split("||"):
        part = part.strip()
        when_clear = part.startswith("!")
        member = re.fullmatch(r"(\w+)\.has\((0[xX][0-9a-fA-F]+|\d+)\)", part.lstrip("!"))
        if member is not None:
            clauses.append(Clause(member[1], "", when_clear, int(member[2], 0)))
            continue
        carrier, _, flag = part.lstrip("!").partition(".")
        if not flag:
            name = carrier.strip()
            if name not in inputs:
                raise Unread(f"{stem}: gate {present_if!r} names `{name}`, no flag input")
            clauses.append(Clause("", name, when_clear))
        else:
            clauses.append(Clause(carrier.strip(), flag.strip(), when_clear))
    return Gate(clauses, " || ".join(c.label() for c in clauses))


def fixed_number(stem: str, what: str, text: str, bits: int) -> int:
    """The value `fixed` or `sce:fixed` states for `what`, written in decimal
    or `0x` hex, which fits the `bits` of the element (docs/adr/0100 §3)."""
    text = text.strip()
    try:
        value = int(text[2:], 16) if text[:2] in ("0x", "0X") else int(text, 10)
    except ValueError:
        raise Refused(f"{stem}: {what} is fixed to {text!r}, no number") from None
    if not 0 <= value < 1 << bits:
        raise Refused(f"{stem}: {what} is fixed to {value:#x}, past its {bits} bits")
    return value


#: An end of a range as the page writes it: a decimal, `0x` hex or `0b` binary
#: number, signed or not.
RANGE_END = re.compile(r"-?(0[xX][0-9a-fA-F]+|0[bB][01]+|[0-9]+)")


def read_range(stem: str, what: str, text: str, bits: int, signed: bool) -> Range:
    """The values `sce:range` states for `what`, a number of `bits` bits, two's
    complement where it is `signed` (docs/adr/0100 §6): `min..max`, either end
    left out, each one a number of [`RANGE_END`]'s form that the element holds;
    the least end not past the most, and the two not every value the element
    holds, which states nothing."""
    least_text, dots, most_text = text.strip().partition("..")
    if not dots:
        raise Refused(f"{stem}: {what} states the range {text!r}, no `min..max`")
    least_held = -(1 << (bits - 1)) if signed else 0
    most_held = least_held + (1 << bits) - 1

    def end(written: str) -> int | None:
        written = written.strip()
        if not written:
            return None
        if RANGE_END.fullmatch(written) is None:
            raise Refused(f"{stem}: {what} states the range {text!r}, whose end {written!r} is "
                          "no number")
        value = int(written, 0)
        if not least_held <= value <= most_held:
            raise Refused(f"{stem}: {what} states the range {text!r}, whose end {written} is "
                          f"outside the {bits} bits it holds")
        return value

    least, most = end(least_text), end(most_text)
    if least is not None and most is not None and least > most:
        raise Refused(f"{stem}: {what} states the range {text!r}, its least end past its most")
    if least in (None, least_held) and most in (None, most_held):
        raise Refused(f"{stem}: {what} states the range {text!r}, every value it holds")
    return Range(least, most)


def read_nonzero(stem: str, what: str, text: str | None) -> bool:
    """Whether `sce:nonzero` states that `what` holds a byte other than zero
    (docs/adr/0100 §6): a boolean of XML Schema, absent for false."""
    if text is None:
        return False
    written = text.strip()
    if written not in ("true", "1", "false", "0"):
        raise Refused(f"{stem}: {what} states sce:nonzero={text!r}, no boolean")
    return written in ("true", "1")


def read_flags(stem: str, what: str, node, peeked: bool = False) -> list[Flag]:
    """The `<sce:flag>` children of `node`, a carrier or, where `peeked`, a
    peeked byte. A flag's `value` is the carrier's value in the builder's
    default instance; it says nothing of the wire. Its `fixed` is the one value
    every frame holds in it (docs/adr/0100 §3): the two on one flag state one
    constant twice, and a peeked byte, which is the arm's body's, takes none."""
    flags = []
    for f in node:
        if f.tag != f"{SCE}flag" or set(f.attrib) - {"name", "bit", "width", "value", "fixed"}:
            raise Unread(f"{stem}: a flag of {what} declares what is not read yet")
        name, width = f.get("name"), int(f.get("width", "1"))
        fixed_to = None
        if f.get("fixed") is not None:
            if peeked:
                raise Refused(f"{stem}: the flag `{name}` of {what} is fixed, and the byte is "
                              "the arm's body's")
            if f.get("value") is not None:
                raise Refused(f"{stem}: the flag `{name}` of {what} states `fixed` beside "
                              "`value`")
            fixed_to = fixed_number(stem, f"the flag `{name}` of {what}", f.get("fixed"), width)
        flags.append(Flag(name, int(f.get("bit")), width, fixed_to))
    return flags


def bound_inputs(
    stem: str,
    what: str,
    alias: str,
    child: Codec,
    binds: dict[str, dict[str, str]],
    inputs: list[str],
    supplied: set[str] = frozenset(),
) -> dict[str, str]:
    """What the parent hands each flag input of the codec imported as `alias`,
    which `what` holds: every input bound, each to an input of the parent or a
    flag of one of its carriers (`carrier.flag`), but those the holder
    `supplied` otherwise (a chain's entry from the entry before)."""
    bound = binds.get(alias, {})
    if set(bound) & supplied or sorted([*bound, *supplied]) != sorted(child.inputs):
        raise Unread(f"{stem}: {what} binds {sorted(bound)}, not every input of `{alias}`")
    for source in bound.values():
        _, _, flag = source.partition(".")
        if not flag and source not in inputs:
            raise Unread(f"{stem}: {what} binds `{source}`, no flag input of the codec")
    return dict(bound)


def read_held(
    stem: str,
    node,
    kind: str,
    imports: dict[str, Codec],
    inputs: list[str],
    binds: dict[str, dict[str, str]],
    dispatch: dict[str, str],
) -> Field:
    """An embedded body, a `<sce:repeat>` or a `<sce:tlv-chain>`: a field
    holding the codec imported as its `type`, and what the parent hands each
    flag input of it: as its import binds it, or, for an entry of a chain, as
    the entry before it is or is not of a kind (`<sce:entry-flag-bind>`). A
    body whose variant takes its tag from its caller is handed it from the
    flag its import dispatches it by (`<sce:variant-dispatch>`)."""
    id = node.get("id")
    after_key: dict[str, int] = {}
    known: dict[tuple[int, bool], str] = {}
    known_order: list[tuple[int, bool]] = []
    keeps: dict[tuple[int, bool], str] = {}
    bodies: dict[tuple[int, bool], Codec] = {}
    for child_node in node:
        if (kind == "tlv-chain" and child_node.tag == f"{SCE}entry-flag-bind"
                and set(child_node.attrib) == {"input", "previous-entry-id"}):
            after_key[child_node.get("input")] = int(child_node.get("previous-entry-id"), 0)
        elif (kind == "tlv-chain" and child_node.tag == f"{SCE}known"
                and set(child_node.attrib) <= {"id", "mandatory", "repeat", "keep", "feature",
                                               "body"}):
            identity = int(child_node.get("id"), 0)
            repeat = child_node.get("repeat", "last")
            if repeat not in ("last", "refuse") or any(k == identity for k, _ in known):
                raise Unread(f"{stem}: `{id}` knows the kind {identity} as {repeat!r}")
            # docs/adr/0199, amendment of 2026-12-10: every known kind states
            # the mark its entries bear, a bit of the identity the chain knows.
            marked = child_node.get("mandatory")
            if marked not in ("true", "false"):
                raise Unread(f"{stem}: `{id}` knows the kind {identity} marked {marked!r}")
            # The field the view keeps the entry in (docs/adr/0180 D6) is no
            # part of the decoded value the cases state.
            keep = child_node.get("keep")
            if keep is not None and not keep.strip().isidentifier():
                raise Unread(f"{stem}: `{id}` keeps the kind {identity} in {keep!r}")
            whole = (identity, marked == "true")
            known[whole] = repeat
            known_order.append(whole)
            if keep is not None:
                keeps[whole] = keep.strip()
            # The codec its body is read by is one the document imports whose
            # decode is handed no input (docs/adr/0199, D4).
            body = child_node.get("body")
            if body is not None:
                if body not in imports or imports[body].inputs:
                    raise Unread(f"{stem}: `{id}` reads the body of the kind {identity} by "
                                 f"{body!r}, no codec the document imports that takes no input")
                bodies[whole] = imports[body]
        else:
            raise Unread(f"{stem}: `{id}` holds <{child_node.tag}>, which is not read yet")
    alias = node.get("type")
    child = imports.get(alias)
    if child is None:
        raise Unread(f"{stem}: `{id}` holds `{alias}`, which is not imported")
    bound = bound_inputs(stem, f"`{id}`", alias, child, binds, inputs, supplied=set(after_key))
    # A variant whose caller hands its tag is handed it here, from the flag its
    # import names; only an embedded body has one to read.
    dispatched = dispatch.get(alias)
    if child.caller_tag():
        if kind != "embed":
            raise Unread(f"{stem}: `{id}` holds entries of `{alias}`, a variant whose caller hands "
                         "its tag, which a list does not hand")
        if dispatched is None:
            raise Unread(f"{stem}: `{id}` holds `{alias}`, a variant whose caller hands its tag, "
                         "and no <sce:variant-dispatch> names the flag that holds it")
    elif dispatched is not None:
        raise Unread(f"{stem}: the import of `{alias}` dispatches a codec whose wire form "
                     "holds its own tag")
    if kind == "embed":
        size, measured_by, most = "body", node.get(f"{SCE}length-from"), None
    elif kind == "repeat":
        count, until_eof = node.get("count"), node.get("until-eof") == "true"
        until_unmatched = node.get("until") is not None
        if until_unmatched and node.get("until") != "unmatched":
            raise Unread(f"{stem}: `{id}` ends {node.get('until')!r}")
        if [count is not None, until_eof, until_unmatched].count(True) != 1:
            raise Unread(f"{stem}: `{id}` is counted, read to the end or read until a byte "
                         "its element does not name, not one of them")
        size, measured_by, most = "list", count, attribute_bound(node, "max-count", "")
        if until_unmatched:
            # docs/adr/0100 §5.1: the element dispatches on a peeked byte, has
            # no default arm and reads nothing before its variant, so the byte
            # it peeks says whether an element begins; every list states its
            # bound.
            element = child.variant()
            if (element is None or element.peek is None or element.default_arm is not None
                    or len(child.fields) != 1):
                raise Refused(f"{stem}: `{id}` ends before a byte `{alias}` does not name, "
                              "which is no variant on a peeked byte without a default arm")
            if most is None:
                raise Refused(f"{stem}: `{id}` states no max-count")
    else:
        size, measured_by, most = "list", None, attribute_bound(node, "max-depth", "")
    end_flag = None
    if kind == "tlv-chain" and node.get("terminate-on", "exhaust-or-depth") != "exhaust-or-depth":
        if node.get("terminate-on") != "entry-flag":
            raise Unread(f"{stem}: `{id}` ends by {node.get('terminate-on')!r}")
        name = node.get("entry-flag-name")
        carrier = next((f for f in child.fields if f.carrier and any(g.name == name for g in f.flags)),
                       None)
        if carrier is None or child.flag(carrier.id, name).width != 1:
            raise Unread(f"{stem}: the entries of `{id}` hold no one-bit flag `{name}`")
        end_flag = (carrier.id, name)
    elif node.get("entry-flag-name") is not None:
        raise Unread(f"{stem}: `{id}` names an entry flag and does not end on it")
    entry_id = node.get("entry-id")
    entry_except: list[str] = []
    if entry_id is not None:
        carrier, _, flag = entry_id.partition(".")
        held_in = next((f for f in child.fields if f.id == carrier), None)
        # An entry states nothing of what its document fixes (docs/adr/0100
        # §3), so no kind is read off a field it fixes.
        if held_in is not None and held_in.fixed_to is not None:
            raise Refused(f"{stem}: the kind `{entry_id}` of `{id}` is a field its entry fixes")
        # The kind is read from what the entry's value states, so it is an
        # element the value presents: a number, or a carrier stated whole.
        if held_in is None or held_in.sce_type not in WIDTH or not child.presented(held_in):
            raise Unread(f"{stem}: the kind `{entry_id}` of `{id}` is no number an entry states")
        if flag:
            child.flag(carrier, flag)
        for name in filter(None, (n.strip() for n in node.get("entry-id-except", "").split(","))):
            except_carrier, _, except_flag = name.partition(".")
            if flag or except_carrier != carrier:
                raise Unread(f"{stem}: `{id}` leaves `{name}` out of a kind it is not in")
            child.flag(carrier, except_flag)
            entry_except.append(except_flag)
        # Nor off a flag it fixes: the one flag the kind is, or a flag of the
        # carrier the kind is that the chain does not leave out of it.
        fixed = [g.name for g in held_in.flags if g.fixed_to is not None
                 and (g.name == flag if flag else g.name not in entry_except)]
        if fixed:
            raise Refused(f"{stem}: the kind `{entry_id}` of `{id}` holds "
                          f"`{carrier}.{fixed[0]}`, which its entry fixes")
    elif node.get("entry-id-except") is not None:
        raise Unread(f"{stem}: `{id}` leaves a flag out of a kind it does not declare")
    if after_key and entry_id is None:
        raise Unread(f"{stem}: `{id}` hands an input by the entry before's kind, and has none")
    # Which entries the chain admits (docs/adr/0173 decision 5): one statement
    # headed by `unknown-mandatory="refuse"`, its mark a one-bit flag of the
    # carrier its kind is read from.
    mandatory = None
    if node.get("unknown-mandatory") is not None:
        mark = node.get("mandatory-flag", "")
        mark_carrier, _, mark_flag = mark.partition(".")
        if (node.get("unknown-mandatory") != "refuse" or entry_id is None
                or mark_carrier != entry_id.partition(".")[0]
                or child.flag(mark_carrier, mark_flag).width != 1):
            raise Unread(f"{stem}: `{id}` admits by `{mark}`, which is no one-bit flag of the "
                         "carrier its kind is read from")
        mandatory = (mark_carrier, mark_flag)
    elif known or node.get("mandatory-flag") is not None:
        raise Unread(f"{stem}: `{id}` states a part of an admission and not its head")
    # The value of a flag of the kind's carrier the chain reserves
    # (docs/adr/0199, D2).
    reserved = None
    if node.get("reserved-flag") is not None or node.get("reserved-value") is not None:
        flag_text = node.get("reserved-flag", "")
        flag_carrier, _, flag_name = flag_text.partition(".")
        value_text = node.get("reserved-value")
        if (mandatory is None or value_text is None
                or flag_carrier != entry_id.partition(".")[0]
                or not any(g.name == flag_name for g in child.field(flag_carrier).flags)):
            raise Unread(f"{stem}: `{id}` reserves {value_text!r} of {flag_text!r}, no flag of "
                         "the carrier its kind is read from")
        value = int(value_text, 0)
        if value >> child.flag(flag_carrier, flag_name).width:
            raise Refused(f"{stem}: `{id}` reserves {value_text}, past the flag {flag_text}")
        reserved = (flag_name, value)
    # What the chain's own rule does with an entry of that value, which it states
    # only of a value it reserves (docs/adr/0199, D2).
    reserved_rule = node.get("reserved")
    if reserved_rule is not None and (reserved is None or reserved_rule not in ("refuse", "read")):
        raise Unread(f"{stem}: `{id}` states reserved={reserved_rule!r} and reserves "
                     f"{'nothing' if reserved is None else 'a value'}")
    # A body is the bytes of an entry after its identifier carrier, the entry
    # codec's first field (docs/adr/0199, D4).
    if bodies and child.fields[0].id != entry_id.partition(".")[0]:
        raise Unread(f"{stem}: `{id}` reads a body of an entry whose kind is not its first field")
    # A chain whose parts are placed by identity names the place of each
    # identity it knows by its keep (docs/adr/0199, D7).
    placed = node.get("place") is not None
    if placed and (node.get("place") != "by-identity" or mandatory is None or after_key
                   or any(whole not in keeps for whole in known_order)):
        raise Unread(f"{stem}: `{id}` is placed {node.get('place')!r}, which the model reads "
                     "only by identity, of a chain whose every known identity names its place "
                     "and that hands its entries nothing")
    return Field(
        id=id,
        sce_type=kind,
        size=size,
        bits=0,
        byte=int(node.get(f"{SCE}byte")),
        bit_offset=None,
        endian="big",
        gate=read_gate(stem, node, inputs),
        measured_by=measured_by,
        most=most,
        until_unmatched=kind == "repeat" and node.get("until") is not None,
        child=child,
        end_flag=end_flag,
        binds=bound,
        dispatch=dispatched,
        entry_id=entry_id,
        entry_except=entry_except,
        after_key=after_key,
        mandatory=mandatory,
        known=known,
        known_order=known_order,
        keeps=keeps,
        bodies=bodies,
        reserved=reserved,
        refuse_reserved=reserved_rule == "refuse",
        placed=placed,
    )


def read_variant(
    stem: str,
    node,
    fields: list[Field],
    imports: dict[str, Codec],
    inputs: list[str],
    binds: dict[str, dict[str, str]],
    dispatch: dict[str, str],
) -> Field:
    """A `<sce:variant>`: the value holds one arm, `body`, and the tag is the
    arm's, in a field or a flag before it, or, with no `tag`, handed to the
    decode by its caller; the parent hands the arm's codec each flag input as
    its import binds it, and the tag of a variant whose caller hands it from
    the flag its import dispatches it by (docs/adr/0100 §1.2). A tag on a whole
    carrier may leave flags of it out (`tag-except`, §1.1), `fields` being
    the fields declared before the variant."""
    tag_ref = node.get("tag")
    arms: list[Arm] = []
    default_arm = None
    peek: list[Flag] | None = None
    tag_except: list[str] = []
    refusals: list[Refusal] = []
    if node.get("tag-except") is not None:
        # The grammar of a chain's `entry-id-except` (SCE_FORGE.md §4.6.2):
        # whitespace-separated `carrier.flag`, each a flag of the whole carrier
        # the tag names, once each, and some bit left over.
        carrier = next((f for f in fields if f.id == tag_ref and f.carrier), None)
        if carrier is None:
            raise Refused(f"{stem}: tag-except leaves flags out of `{tag_ref}`, no whole "
                          "carrier of the codec")
        for token in node.get("tag-except").split():
            held_in, _, name = token.partition(".")
            if (held_in != tag_ref or not any(g.name == name for g in carrier.flags)
                    or name in tag_except):
                raise Refused(f"{stem}: tag-except lists `{token}`, no flag of `{tag_ref}` "
                              "listed once")
            tag_except.append(name)
        if not tag_except:
            raise Refused(f"{stem}: tag-except lists no flag")

    def arm(tag: int | None, alias: str) -> Arm:
        codec = imports.get(alias)
        if codec is None:
            raise Unread(f"{stem}: an arm holds `{alias}`, which is not imported")
        # An arm is chosen by this variant's tag. A body whose own variant takes
        # its tag from its caller is handed it from the flag its import names,
        # wherever the import is used (docs/adr/0100 §1.2).
        dispatched = dispatch.get(alias)
        if codec.caller_tag():
            if dispatched is None:
                raise Unread(f"{stem}: the arm of `{alias}` is a variant whose caller hands its "
                             "tag, and no <sce:variant-dispatch> names the flag that holds it")
        elif dispatched is not None:
            raise Unread(f"{stem}: the import of `{alias}` dispatches a codec whose wire form "
                         "holds its own tag")
        bound = bound_inputs(stem, f"the arm of `{alias}`", alias, codec, binds, inputs)
        return Arm(tag, alias, codec, bound, dispatched)

    for child in node:
        if child.tag == f"{SCE}arm" and not set(child.attrib) - {"value", "type", "default"}:
            arms.append(arm(int(child.get("value"), 0), child.get("type")))
        elif (child.tag == f"{SCE}refuse" and default_arm is None
              and {"mask", "value"} <= set(child.attrib) <= {"mask", "value", "feature"}):
            # docs/adr/0100 §2.1: after the arms and before the default arm; a
            # value with a bit outside the mask covers no tag.
            mask, value = int(child.get("mask"), 0), int(child.get("value"), 0)
            if value & ~mask:
                raise Refused(f"{stem}: the refusal {mask:#x}/{value:#x} covers no tag")
            refusals.append(Refusal(mask, value, child.get("feature")))
        elif child.tag == f"{SCE}default" and set(child.attrib) == {"type"}:
            default_arm = arm(None, child.get("type"))
        elif (child.tag == f"{SCE}peek-byte" and set(child.attrib) == {"id", f"{SCE}type"}
              and child.get(f"{SCE}type") == "uint8" and peek is None):
            peek_id = child.get("id")
            peek = read_flags(stem, f"the peeked byte `{peek_id}`", child, peeked=True)
            carrier, _, flag = (tag_ref or "").partition(".")
            if carrier != peek_id or not any(f.name == flag for f in peek):
                raise Unread(f"{stem}: the tag `{tag_ref}` is no flag of the peeked byte")
        else:
            raise Unread(f"{stem}: a variant's <{child.tag}> is not read yet")
    # No arm's tag sets a bit the tag leaves out (docs/adr/0100 §1.1).
    left_out = 0
    for name in tag_except:
        bits = next(g for g in carrier.flags if g.name == name)
        left_out |= ((1 << bits.width) - 1) << bits.bit
    for a in arms:
        if a.tag & left_out:
            raise Refused(f"{stem}: the arm {a.tag:#x} sets a bit tag-except leaves out")
    return Field(
        id="body",
        sce_type="variant",
        size="variant",
        bits=0,
        byte=-1,
        bit_offset=None,
        endian="big",
        tag_ref=tag_ref,
        arms=arms,
        default_arm=default_arm,
        peek=peek,
        tag_except=tag_except,
        refusals=refusals,
    )


@dataclass
class AdmissionSet:
    """The rules a read judges each chain that states which entries it admits
    by (`<sce:admission-set>`, docs/adr/0199, D1): whether an entry of an
    identity the chain does not know and marked mandatory refuses the frame,
    whether one whose carrier holds the chain's reserved value does (D2),
    `None` where the set leaves it to the chain's own rule, and
    whether the bytes a known identity's body leaves unread do (D4); and the
    codec the set reads a known identity's body by in place of the document's
    (`<sce:body>`, amendment of 2026-12-10), by the codec whose chain it is,
    the chain and the identity, whole. A set the read of a codec is judged by
    judges every chain the frame holds, a body's among them, as the one set a
    reader names for the read."""

    name: str
    refuse_unknown_mandatory: bool = True
    refuse_reserved: bool | None = False
    refuse_unread_body: bool = False
    bodies: dict[tuple[str, str, tuple[int, bool]], Codec] = field(default_factory=dict)


#: The set a read is judged by where its reader names none: the document's own
#: rule (docs/adr/0173 decision 5), an unknown mandatory entry refused, the
#: reserved value refused where the chain's own rule refuses it
#: (docs/adr/0199, D2, amendment of 2026-12-31) and the bytes a body leaves
#: unread read.
DOCUMENT_SET = AdmissionSet("document", refuse_reserved=None)

#: Why a chain's admission refuses an entry (docs/adr/0199, D5), as the corpus
#: names it.
REFUSAL_WHYS = ("unknown-mandatory", "reserved", "repeated", "malformed-body", "unread-body")


def read_admission_set(
    stem: str, node, codec_name: str, fields: list[Field], imports: dict[str, Codec]
) -> AdmissionSet:
    """An `<sce:admission-set>` of the codec `codec_name` (docs/adr/0199, D1):
    each rule as it states it or its default, and each body it reads by a codec
    of its own, of an identity a chain of the codec that states its admission
    knows, by a codec the document imports whose decode is handed no input."""
    name = node.get("name")
    if set(node.attrib) - {"name", "unknown-mandatory", "reserved", "unread-body"}:
        raise Unread(f"{stem}: the set {name!r} states what is not read yet")

    def rule(attr: str, refuse: str, other: str, default: bool) -> bool:
        value = node.get(attr)
        if value is None:
            return default
        if value not in (refuse, other):
            raise Unread(f"{stem}: the set {name!r} states {attr}={value!r}")
        return value == refuse

    bodies: dict[tuple[str, str, tuple[int, bool]], Codec] = {}
    for body in node:
        if body.tag != f"{SCE}body" or set(body.attrib) != {"chain", "id", "codec"}:
            raise Unread(f"{stem}: the set {name!r} holds <{body.tag}>, which is not read yet")
        chain = next((f for f in fields if f.id == body.get("chain") and f.mandatory is not None),
                     None)
        stated = int(body.get("id"), 0)
        identity = (next((whole for whole in chain.known_order if whole[0] == stated), None)
                    if chain is not None else None)
        codec = imports.get(body.get("codec"))
        if identity is None or codec is None or codec.inputs:
            raise Unread(f"{stem}: the set {name!r} reads the body of {body.get('id')} of "
                         f"{body.get('chain')!r} by {body.get('codec')!r}, no codec it can read "
                         "a known identity's body by")
        bodies[(codec_name, chain.id, identity)] = codec
    return AdmissionSet(
        name,
        rule("unknown-mandatory", "refuse", "read-past", True),
        rule("reserved", "refuse", "read", False),
        rule("unread-body", "refuse", "read-past", False),
        bodies,
    )


def read_document(path: Path) -> Codec:
    """The codec at `path`, as its document declares it, with each codec it
    imports read in turn."""
    stem = path.stem
    root = ET.parse(path).getroot()
    default_endian = root.get(f"{SCE}default-endian", "big")
    if extra := sorted(set(root.attrib) - READ_ROOT_ATTRIBUTES):
        raise Unread(f"{stem}: the root declares {', '.join(extra)}, which is not read yet")
    if root.get(f"{SCE}kind") != "codec":
        raise Unread(f"{stem}: not a codec")
    imports: dict[str, Codec] = {}
    enums: dict[str, Enum] = {}
    #: For each import, what the parent hands each flag input of it.
    binds: dict[str, dict[str, str]] = {}
    #: For each import of a variant whose caller hands its tag, the flag of a
    #: carrier that holds it (`<sce:variant-dispatch flag>`).
    dispatch: dict[str, str] = {}
    inputs: list[str] = []
    set_nodes = []
    for child in root:
        if child.tag == f"{SCE}admission-set":
            set_nodes.append(child)
        elif child.tag == f"{SCE}flag-inputs":
            for item in child:
                if item.tag != f"{SCE}flag-input" or set(item.attrib) - {"name", "width"}:
                    raise Unread(f"{stem}: a flag input declares what is not read yet")
                if item.get("width", "1") != "1":
                    raise Unread(f"{stem}: the flag input `{item.get('name')}` is wider than a bit")
                inputs.append(item.get("name"))
        elif child.tag == f"{SCE}import":
            kind = child.get("kind")
            if kind not in ("codec", "enum") or set(child.attrib) - {"src", "kind", "as"}:
                raise Unread(f"{stem}: an import other than of a codec or an enum by its file")
            src = child.get("src")
            if src.startswith("sce:"):
                raise Unread(f"{stem}: the standard document {src} is not read yet")
            alias = child.get("as")
            if kind == "enum":
                if len(child):
                    raise Unread(f"{stem}: the import of the enum `{alias}` holds <{child[0].tag}>")
                enums[alias] = read_enum(path.parent / src)
                continue
            imports[alias] = read_document(path.parent / src)
            for bind in child:
                if (bind.tag == f"{SCE}variant-dispatch" and set(bind.attrib) == {"flag"}
                        and alias not in dispatch):
                    carrier, dot, flag = bind.get("flag").strip().partition(".")
                    if not dot or not carrier or not flag or "." in flag:
                        raise Unread(f"{stem}: the import of `{alias}` dispatches by "
                                     f"{bind.get('flag')!r}, no `carrier.flag`")
                    dispatch[alias] = f"{carrier}.{flag}"
                    continue
                if bind.tag != f"{SCE}flag-bind" or set(bind.attrib) != {"input", "source"}:
                    raise Unread(f"{stem}: the import of `{alias}` holds <{bind.tag}>")
                binds.setdefault(alias, {})[bind.get("input")] = bind.get("source")
        elif child.tag != f"{SCXML}datamodel" and child.tag not in SILENT_CHILDREN:
            raise Unread(f"{stem}: <{child.tag}> is not read yet")
    datamodel = root.find(f"{SCXML}datamodel")
    if datamodel is None:
        raise Unread(f"{stem}: no datamodel")
    fields = []
    for node in datamodel:
        tag = node.tag
        kind = tag.removeprefix(SCE).removeprefix(SCXML)
        kind = "field" if kind in ("flags", "data") else kind
        if kind not in READ_ATTRIBUTES:
            raise Unread(f"{stem}: <{tag}> is not read yet")
        id = node.get("id")
        if extra := sorted(set(node.attrib) - READ_ATTRIBUTES[kind]):
            raise Unread(f"{stem}: `{id}` declares {', '.join(extra)}, which is not read yet")
        if kind == "variant":
            fields.append(read_variant(stem, node, fields, imports, inputs, binds, dispatch))
            continue
        if kind != "field":
            fields.append(read_held(stem, node, kind, imports, inputs, binds, dispatch))
            continue
        sce_type = node.get(f"{SCE}type")
        size_text = node.get(f"{SCE}bit-size")
        # A field of an imported enum is written as the enum's carrier.
        enum = None
        written_as = sce_type
        if (sce_type or "").startswith("enum:"):
            enum = enums.get(sce_type.removeprefix("enum:"))
            if enum is None:
                raise Unread(f"{stem}: `{id}` is of `{sce_type}`, no enum the codec imports")
            written_as = enum.carrier
        signed = written_as in SIGNED_WIDTH
        type_bits = (WIDTH | SIGNED_WIDTH).get(written_as, 0)
        if sce_type in SEQUENCE:
            if size_text not in ("length-ref", "tail"):
                raise Unread(f"{stem}: `{id}` is {sce_type} of bit-size {size_text!r}")
            size, bits = size_text, 0
        elif type_bits:
            if size_text == "vle" and not signed:
                size, bits = "vle", type_bits
            elif size_text == "quic-varint" and not signed:
                size, bits = "quic", type_bits
            elif size_text is not None and size_text.isdigit():
                size, bits = "fixed", int(size_text)
                offset = attribute_int(node, "bit-offset") or 0
                if bits == 0 or offset < 0:
                    raise Unread(f"{stem}: `{id}` has {bits} bits at bit {offset}")
                if bits > type_bits:
                    raise Refused(f"{stem}: `{id}` has {bits} bits, more than {written_as} holds")
                if offset + bits > 64:
                    raise Refused(f"{stem}: the word of `{id}` is {offset + bits} bits, past 64")
                if signed and (offset or bits % 8):
                    raise Refused(f"{stem}: `{id}` is part of its bytes, which holds an unsigned "
                                  "number of its bits")
            else:
                raise Unread(f"{stem}: bit-size {size_text!r} of `{id}` is not read yet")
        else:
            raise Unread(f"{stem}: type {sce_type!r} of `{id}` is not read yet")
        flags = read_flags(stem, f"`{id}`", node)
        fixed_to = None
        if node.get(f"{SCE}fixed") is not None:
            # docs/adr/0100 §3: a whole field of an unsigned type or of an enum,
            # a number of bits or a VLE; a carrier's flags are fixed one by one.
            if tag == f"{SCE}flags" or size not in ("fixed", "vle") or signed:
                raise Refused(f"{stem}: `{id}` states sce:fixed, and is no whole field of an "
                              "unsigned number of bits or a VLE")
            fixed_to = fixed_number(stem, f"`{id}`", node.get(f"{SCE}fixed"), bits)
            if enum is not None and fixed_to not in enum.variants.values():
                raise Refused(f"{stem}: `{id}` is fixed to {fixed_to}, which no variant of "
                              f"{enum.name} declares")
        value_range = None
        if node.get(f"{SCE}range") is not None:
            # docs/adr/0100 §6: a number the field or the carrier holds itself,
            # never one the document fixes, whole or in a flag.
            if enum is not None or sce_type in SEQUENCE:
                raise Refused(f"{stem}: `{id}` states sce:range, and is no integer")
            if fixed_to is not None or any(flag.fixed_to is not None for flag in flags):
                raise Refused(f"{stem}: `{id}` states sce:range beside a fixed value")
            held = min(bits, QUIC_VARINT_BITS) if size == "quic" else bits
            value_range = read_range(stem, f"`{id}`", node.get(f"{SCE}range"), held, signed)
        nonzero = read_nonzero(stem, f"`{id}`", node.get(f"{SCE}nonzero"))
        if nonzero and sce_type != "bytes":
            raise Refused(f"{stem}: `{id}` states sce:nonzero, and is no byte string")
        length_field = node.get(f"{SCE}length-field")
        if (size == "length-ref") != (length_field is not None):
            raise Unread(f"{stem}: `{id}` pairs length-ref and length-field otherwise")
        endian = node.get(f"{SCE}endian", default_endian)
        if endian not in ("big", "little", "native"):
            raise Unread(f"{stem}: the byte order {endian!r} of `{id}` is not read yet")
        fields.append(
            Field(
                id=id,
                sce_type=sce_type,
                size=size,
                bits=bits,
                byte=int(node.get(f"{SCE}byte")),
                bit_offset=attribute_int(node, "bit-offset"),
                endian=endian,
                carrier=tag == f"{SCE}flags",
                flags=flags,
                gate=read_gate(stem, node, inputs),
                measured_by=length_field,
                arith=attribute_int(node, "length-arith") or 0,
                most=attribute_bound(node, "max-size"),
                aligned_at=aligned_at(stem, node),
                enum=enum,
                fixed_to=fixed_to,
                range=value_range,
                nonzero=nonzero,
                type_bits=type_bits,
                signed=signed,
            )
        )
    may_fail = root.get(f"{SCE}encode-may-fail", "false").strip() in ("true", "1")
    sets = [read_admission_set(stem, node, root.get("name"), fields, imports) for node in set_nodes]
    codec = Codec(root.get("name"), fields, inputs, may_fail, sets)
    codec.check()
    return codec


def vle(value: int) -> bytes:
    """Appendix B: at most eight bytes of seven bits each with the high bit set,
    then one byte of all eight."""
    out = bytearray()
    while value > 0x7F and len(out) < 8:
        out.append((value & 0x7F) | 0x80)
        value >>= 7
    out.append(value & 0xFF)
    return bytes(out)


def quic_varint(value: int) -> bytes:
    """RFC 9000 §16: the shortest of one, two, four or eight bytes that holds
    the value, most significant first, its length in the first byte's two
    highest bits."""
    for prefix, length in enumerate((1, 2, 4, 8)):
        if value < 1 << (8 * length - 2):
            encoded = bytearray(value.to_bytes(length, "big"))
            encoded[0] |= prefix << 6
            return bytes(encoded)
    raise ValueError(f"{value} is past the 62 bits of a QUIC variable-length integer")


def read_quic_varint(frame: bytes, at: int) -> tuple[int, int]:
    length = 1 << (frame[at] >> 6)
    if at + length > len(frame):
        raise ValueError("the frame ends inside a QUIC variable-length integer")
    value = int.from_bytes(frame[at : at + length], "big") & ((1 << (8 * length - 2)) - 1)
    return value, at + length


def read_vle(frame: bytes, at: int) -> tuple[int, int]:
    value = 0
    for i in range(9):
        byte = frame[at + i]
        if i == 8:
            return value | byte << 56, at + 9
        value |= (byte & 0x7F) << (7 * i)
        if byte & 0x80 == 0:
            return value, at + i + 1
    raise AssertionError("unreachable")


def chain_of(codec: Codec, group: Group, values: tuple[bool, ...], stated) -> list | None:
    """The entries of the chain an arm of a group of its kinds holds (R6): as
    the arm states them, or for a bare entry's arm the others with the entry
    derived at its place; refused where they disagree with the kinds the arm
    sets and clears."""
    chain = group.chain
    if group.placed is not None and values[0]:
        if not isinstance(stated, dict) or sorted(stated) != ["place", "rest"]:
            raise ValueError(f"{codec.name}: `{chain.id}` is stated as its rest and the place")
        rest, place = stated["rest"], stated["place"]
        if not 0 <= place <= len(rest) or any(
            chain.kind_of(e) == group.placed for e in rest[:place]
        ):
            raise ValueError(f"{codec.name}: the place {place} of `{chain.id}` is not its first")
        entries = rest[:place] + [named_entry(chain, group.placed)] + rest[place:]
    else:
        entries = stated
    kinds = {chain.kind_of(e) for e in entries or []}
    for clause, value in zip(group.clauses, values):
        if clause.is_member() and (clause.key in kinds) != value:
            raise ValueError(f"{codec.name}: `{chain.id}` disagrees with `{clause.label()}`")
    return entries


def gate_holds(
    codec: Codec,
    gate: Gate,
    carriers: dict[str, int],
    inputs: dict[str, int],
    values: dict,
) -> bool:
    """Whether some clause of `gate` holds of the carriers read so far, the
    flag inputs the parent hands the codec, and the kinds of the entries of a
    chain among `values`, the elements so far."""
    for clause in gate.clauses:
        if clause.is_member():
            chain = codec.field(clause.carrier)
            set_ = any(chain.kind_of(e) == clause.key for e in entries_of(values.get(chain.id)))
        elif clause.is_input():
            set_ = inputs[clause.flag] == 1
        else:
            flag = codec.flag(clause.carrier, clause.flag)
            set_ = (carriers[clause.carrier] >> flag.bit) & 1 == 1
        if set_ != clause.when_clear:
            return True
    return False


def content(f: Field, value) -> bytes:
    """The bytes a sequence field's member states."""
    if f.sce_type == "string":
        if not isinstance(value, str):
            raise ValueError(f"`{f.id}` is text, a JSON string")
        return value.encode("utf-8")
    if not isinstance(value, list) or any(not 0 <= b <= 0xFF for b in value):
        raise ValueError(f"`{f.id}` is bytes, an array of numbers in 0..=255")
    return bytes(value)


def stated_element(codec: Codec, source: dict, f: Field):
    """What `source`, a value of `codec` as a case states it, holds of the
    element `f`: its member, or, for an element a group holds, its member in
    the arm the value holds, `None` where that arm does not hold it or the
    value holds no arm (docs/adr/0065 §6 R4b)."""
    for group in codec.groups():
        if any(m.id == f.id for m in group.members()):
            held_arm = source[group.label]
            return None if held_arm is None else held_arm.get(f.id)
    return source.get(f.id)


def held_alone(codec: Codec, source: dict) -> dict:
    """`source`, a value of `codec` as a case states it, with each element a
    group holds beside the others by its own id, as if the value held it alone:
    its member in the arm the value holds, `None` where that arm does not hold
    it; and the chain whose kinds decide a group as its entries whole, a bare
    entry's arm stating the others and its place ([`chain_of`])."""
    alone = dict(source)
    for group in codec.groups():
        for m in group.members():
            alone[m.id] = stated_element(codec, source, m)
        if group.chain is not None:
            values, _ = group.arms[source[group.label]["arm"]]
            alone[group.chain.id] = chain_of(codec, group, values, alone[group.chain.id])
    return alone


def said_input(codec: Codec, source: dict, name: str) -> int | None:
    """The value `source` says of the flag input `name` of `codec`, or `None`
    where it says none (`SCE_FORGE.md` §4.6, docs/adr/0065 §6 R4a): a field it
    presents gated on the input alone, present exactly where the gate holds;
    the arm of a group the input decides; a body, always there, the input is
    handed on to and whose codec says it; the start of a list held to a law
    over it (R8), where the value holds the list, in the arm of its group for
    one a group holds; or the arm of a variant the input is handed to."""
    grouped = {m.id for g in codec.groups() for m in g.members()}
    for group in codec.groups():
        if [c.label() for c in group.clauses] == [name] and group.clauses[0].is_input():
            held_arm = source[group.label]
            if held_arm is None:
                (side,), _ = group.arms[0]
                return int(not side)
            return int(group.arms[held_arm["arm"]][0][0])
    for f in codec.fields:
        clause = f.gate.one() if f.gate is not None else None
        if (clause is not None and clause.is_input() and clause.flag == name
                and codec.presented(f) and f.id not in grouped):
            return int((source[f.id] is not None) != clause.when_clear)
    for f in codec.fields:
        if f.size == "body" and f.gate is None:
            for child_input, bound in f.binds.items():
                if bound == name:
                    said = said_input(f.child, source[f.id], child_input)
                    if said is not None:
                        return said
    # The start of a list that hands the input to its entries (R8), where the
    # value holds the list, in the arm of its group for one a group holds; and
    # the arm of a variant the input is handed to.
    for f in codec.fields:
        held_list = stated_element(codec, source, f) if f.lawful() else None
        if held_list is not None:
            for child_input in f.started():
                if f.binds[child_input] == name:
                    return held_list["start"][child_input]
        if f.size == "variant":
            arm = arm_held(codec, f, source[f.id])
            for child_input, bound in arm.binds.items():
                if bound == name:
                    said = said_input(arm.codec, source[f.id]["body"], child_input)
                    if said is not None:
                        return said
    return None


def codec_says(codec: Codec, name: str) -> bool:
    """Whether some value of `codec` says its flag input `name` (R4a): a group
    the input decides, a field gated on it alone, or a body, a list or an arm
    the input is handed to whose codec says it."""
    if any([c.label() for c in g.clauses] == [name] and g.clauses[0].is_input()
           for g in codec.groups()):
        return True
    for f in codec.fields:
        clause = f.gate.one() if f.gate is not None else None
        if clause is not None and clause.is_input() and clause.flag == name and codec.presented(f):
            return True
        holders = [(f.child, f.binds)] if f.child is not None else []
        if f.size == "variant":
            holders = [(a.codec, a.binds) for a in [*f.arms, f.default_arm] if a is not None]
        for child, binds in holders:
            if any(bound == name and codec_says(child, child_input)
                   for child_input, bound in binds.items()):
                return True
    return False


def says_partly(codec: Codec, name: str) -> bool:
    """Whether `codec` says its flag input `name` in some of its values only
    (docs/adr/0065 §6 R4e), read in the order [`said_input`] reads what says
    it: a group or a field the input decides says it in every value; a body
    always there it is handed on to says it where that body's codec does; a
    list held to a law says it where the list is there; and a variant says it
    in every value only where every arm, the default among them, is handed it
    and says it in all of its values. A value in an arm that is not handed it
    has no bit the input could change, and says nothing of it."""
    if any([c.label() for c in g.clauses] == [name] and g.clauses[0].is_input()
           for g in codec.groups()):
        return False
    for f in codec.fields:
        clause = f.gate.one() if f.gate is not None else None
        if clause is not None and clause.is_input() and clause.flag == name and codec.presented(f):
            return False
    for f in codec.fields:
        if f.size == "body" and f.gate is None:
            for child_input, bound in f.binds.items():
                if bound == name and codec_says(f.child, child_input):
                    return says_partly(f.child, child_input)
    for f in codec.fields:
        if f.lawful() and any(f.binds[child_input] == name for child_input in f.started()):
            return f.gate is not None
        if f.size == "variant":
            holders = [a for a in [*f.arms, f.default_arm] if a is not None]
            handed = [(a, child_input) for a in holders
                      for child_input, bound in a.binds.items() if bound == name]
            if handed:
                return len({a.alias for a, _ in handed}) < len(holders) or any(
                    not codec_says(a.codec, child_input) or says_partly(a.codec, child_input)
                    for a, child_input in handed
                )
    return False


def entries_of(value) -> list[dict]:
    """The entries of a list's value: the array itself, a lawful list's
    `entries`, or the places and then the forwarded entries of a chain whose
    parts are placed by identity ([`placed_entries`] orders the places); none
    where the list is absent."""
    if value is None:
        return []
    if isinstance(value, dict) and "entries" not in value:
        return [*(e for k, e in value.items() if k != PLACED_FORWARDED and e is not None),
                *value[PLACED_FORWARDED]]
    return value["entries"] if isinstance(value, dict) else value


#: The member of a chain's placed parts that holds the entries the sender
#: forwards unread (docs/adr/0199, D7), as the generator names it.
PLACED_FORWARDED = "forwarded"


def placed_entries(f: Field, value) -> list[dict] | None:
    """The entries the chain `f`, whose parts are placed by identity, writes of
    `value` (docs/adr/0199, D7): the entry of each place, in the order the
    document states the identities, then the forwarded entries; `None`, no
    chain, where it places and forwards none. `value` holds a member for each
    place, by its `keep`, its entry or `null`, and `forwarded`."""
    if value is None:
        return None
    places = [f.keeps[whole] for whole in f.known_order]
    if not isinstance(value, dict) or sorted(value) != sorted([*places, PLACED_FORWARDED]):
        raise ValueError(f"`{f.id}` is placed by identity: {{{', '.join(places)}, "
                         f"{PLACED_FORWARDED}}}, not {value!r}")
    entries = [value[p] for p in places if value[p] is not None] + list(value[PLACED_FORWARDED])
    return entries or None


def placed_form(f: Field, entries: list[dict]) -> dict:
    """The places of the entries `entries` of the chain `f`, whose parts are
    placed by identity, read back (docs/adr/0199, D7): each entry of a known
    identity placed while the entries stand in the order the document states
    the identities and none was forwarded, each other entry forwarded. The
    inverse of [`placed_entries`] on what it writes."""
    order = list(f.known_order)
    places: dict[str, dict | None] = {f.keeps[whole]: None for whole in order}
    forwarded: list[dict] = []
    at = 0
    for entry in entries:
        identity, _ = f.identity(entry)
        if not forwarded and identity in order[at:]:
            at = order.index(identity, at) + 1
            places[f.keeps[identity]] = entry
        else:
            forwarded.append(entry)
    return places | {PLACED_FORWARDED: forwarded}


def chain_entries(f: Field, value) -> list[dict]:
    """The entries of the chain `f` in the order it writes them."""
    if f.placed:
        return placed_entries(f, value) or []
    return entries_of(value)


class AdmissionRefusal(Exception):
    """The entry a chain's admission refused, the frame's refusal: nothing after
    it is judged (docs/adr/0199, D5)."""

    def __init__(self, entry: dict):
        super().__init__(entry["why"])
        self.entry = entry


def reaches_admission(codec: Codec) -> bool:
    """Whether a read of `codec` judges a chain that states which entries it
    admits: one of its own, or one of a codec it holds."""
    held_codecs_ = [f.child for f in codec.fields if f.child is not None]
    for f in codec.fields:
        if f.size == "variant":
            held_codecs_ += [a.codec for a in [*f.arms, f.default_arm] if a is not None]
    return (any(f.mandatory is not None for f in codec.fields)
            or any(reaches_admission(c) for c in held_codecs_))


def admission(codec: Codec, source: dict, inputs: dict | None = None) -> dict:
    """What a participant's read of the frame of `source` answers (docs/adr/0173
    decision 5, docs/adr/0199), `inputs` what its parent hands it: by the
    document's own rule (`document`) and by each set the document names, keyed
    by its name, each the entry that refuses the frame (`refused`, `None`
    where none does) and, of the codec's own chains, the places of the entries
    shown (`shown`) and the place of the entry each kept identity's field
    holds (`kept`, docs/adr/0180 D6), `None` where the chain holds none of it;
    no field is kept of a frame refused."""
    return {rules.name: judged(codec, source, inputs, rules)
            for rules in [DOCUMENT_SET, *codec.sets]}


def judged(codec: Codec, source: dict, inputs: dict | None, rules: AdmissionSet) -> dict:
    """What a participant's read of the frame of `source` answers under
    `rules` ([`admission`])."""
    shown: dict[str, list[int]] = {}
    kept: dict[str, dict[str, int | None]] = {}
    try:
        judge_codec(codec, source, handed(codec, inputs), rules, shown, kept)
    except AdmissionRefusal as refusal:
        return {"refused": refusal.entry, "shown": shown, "kept": {}}
    return {"refused": None, "shown": shown, "kept": kept}


def judge_codec(
    codec: Codec,
    source: dict,
    inputs: dict[str, int],
    rules: AdmissionSet,
    shown: dict | None = None,
    kept: dict | None = None,
) -> None:
    """Judge each chain the frame of `source` holds that states which entries it
    admits by `rules`, in the order the read reads them: the codec's own, and
    a body's where the codec embeds one whose read judges a chain, each wherever
    the value holds it ([`held_alone`]). `shown` and `kept` are written of the
    codec's own chains, and are `None` for a body's."""
    source = held_alone(codec, source)
    for f in codec.fields:
        value = source.get(f.id)
        if value is None:
            # A chain the frame does not hold shows nothing and keeps nothing.
            if f.mandatory is not None and shown is not None:
                shown[f.id] = []
                kept[f.id] = {f.keeps[w]: None for w in f.known_order if w in f.keeps}
            continue
        if f.mandatory is not None:
            judge_chain(codec, f, source, inputs, rules, shown, kept)
        elif f.size == "body" and reaches_admission(f.child):
            given = handed_to(codec, f.child, f.binds, value, source, inputs) if f.binds else {}
            judge_codec(f.child, value, handed(f.child, given), rules)
        elif f.size == "list" and reaches_admission(f.child):
            raise Unread(f"{codec.name}: the entries of `{f.id}` hold a chain that states its "
                         "admission, which the model does not judge yet")
        elif f.size == "variant" and reaches_admission(arm_held(codec, f, value).codec):
            raise Unread(f"{codec.name}: an arm of `{f.id}` holds a chain that states its "
                         "admission, which the model does not judge yet")


def judge_chain(
    codec: Codec,
    f: Field,
    source: dict,
    inputs: dict[str, int],
    rules: AdmissionSet,
    shown: dict | None,
    kept: dict | None,
) -> None:
    """Judge each entry of the chain `f` of `codec`, which states which entries it
    admits, by `rules`, in the order D5 of docs/adr/0199 fixes: the reserved
    value where the set refuses it, or leaves it to the chain and the chain's
    own rule does, whatever the entry's mark; then the
    identity, whole, a known one by its repeat and then its body, read by the
    codec the set names for it or else the document's, an unknown one by its
    mark where the set refuses such an entry. A known identity's body is the
    entry's bytes after its identifier carrier, as the entry is written in the
    frame."""
    value = source[f.id]
    entries = chain_entries(f, value)
    given = entries_handed(codec, f, source, inputs)
    if f.lawful():
        given |= value["start"]
    handed_each = f.handed_entries(given, entries)
    seen: set[tuple[int, bool]] = set()
    own_shown: list[int] = []
    own_kept: dict[str, int | None] = {f.keeps[w]: None for w in f.known_order if w in f.keeps}
    for place, entry in enumerate(entries):
        identity, whole = f.identity(entry)

        def refused(why: str) -> AdmissionRefusal:
            if shown is not None:
                shown[f.id] = own_shown
            return AdmissionRefusal({"codec": codec.name, "chain": f.id, "entry": place,
                                     "identity": whole, "mandatory": identity[1], "why": why})

        refuses = (f.refuse_reserved if rules.refuse_reserved is None
                   else rules.refuse_reserved)
        if refuses and f.holds_reserved(entry):
            raise refused("reserved")
        repeat = f.known.get(identity)
        if repeat is None:
            if identity[1] and rules.refuse_unknown_mandatory:
                raise refused("unknown-mandatory")
            continue
        if identity in seen and repeat == "refuse":
            raise refused("repeated")
        seen.add(identity)
        body = rules.bodies.get((codec.name, f.id, identity)) or f.bodies.get(identity)
        if body is not None:
            framed = entry
            if f.end_flag is not None:
                carrier, name = f.end_flag
                mask = 1 << f.child.flag(carrier, name).bit
                framed = entry | {carrier: (entry[carrier] | mask) if place + 1 < len(entries)
                                  else (entry[carrier] & ~mask)}
            data = encode(f.child, framed, handed_each[place])[f.body_at():]
            try:
                _, at = decode_at(body, data, 0, len(data), handed(body, None))
            except (ValueError, DecodeRefused):
                raise refused("malformed-body") from None
            if at != len(data) and rules.refuse_unread_body:
                raise refused("unread-body")
        own_shown.append(place)
        if identity in f.keeps:
            own_kept[f.keeps[identity]] = place
    if shown is not None:
        shown[f.id] = own_shown
        kept[f.id] = own_kept


def handed_to(
    codec: Codec,
    child: Codec,
    binds: dict[str, str],
    value: dict,
    source: dict,
    inputs: dict[str, int],
) -> dict[str, int]:
    """What the parent `codec` hands each flag input of the held `child`
    holding `value`, as `binds` binds it: the parent's own input, or the flag
    of its carrier, which the held codec says where it says the input and the
    value presents where it does not."""
    out = {}
    for child_input, bound in binds.items():
        carrier, _, flag = bound.partition(".")
        if not flag:
            out[child_input] = inputs[bound]
            continue
        said = said_input(child, value, child_input)
        if said is None:
            said = (source[carrier] >> codec.flag(carrier, flag).bit) & 1
        out[child_input] = said
    return out


def entries_handed(
    codec: Codec, f: Field, source: dict, inputs: dict[str, int]
) -> dict[str, int]:
    """What the list `f` of `codec` hands every entry for each input it binds
    that no law of the entries runs over (docs/adr/0065 §6 R4a, R8): the
    parent's own input, or the bit of its carrier the value presents, since an
    entry that does not say the input derives nothing of it."""
    out = {}
    started = f.started()
    for child_input, bound in f.binds.items():
        if child_input in started:
            continue
        carrier, _, flag = bound.partition(".")
        out[child_input] = (
            inputs[bound] if not flag else (source[carrier] >> codec.flag(carrier, flag).bit) & 1
        )
    return out


def handed_on(
    codec: Codec, binds: dict[str, str], carriers: dict[str, int], inputs: dict[str, int]
) -> dict[str, int]:
    """What the decode of `codec` hands a held codec for each input `binds`
    binds: its own input, or the flag of a carrier read before it."""
    out = {}
    for child_input, bound in binds.items():
        carrier, _, flag = bound.partition(".")
        out[child_input] = (
            inputs[bound] if not flag else (carriers[carrier] >> codec.flag(carrier, flag).bit) & 1
        )
    return out


def held_codecs(codec: Codec, source: dict) -> list[tuple[Codec, dict[str, str], dict]]:
    """Each codec the value of `codec` holds that its parent binds inputs of:
    a present embedded body and the arm of the variant, with its binds and the
    value it holds."""
    out = []
    for f in codec.fields:
        if f.size == "body" and f.binds and source.get(f.id) is not None:
            out.append((f.child, f.binds, source[f.id]))
        elif f.size == "variant":
            arm = arm_held(codec, f, source[f.id])
            if arm.binds:
                out.append((arm.codec, arm.binds, source[f.id]["body"]))
    return out


def bound_flags(codec: Codec, source: dict) -> dict[tuple[str, str], int]:
    """Each flag of a carrier bound to an input of a codec the value holds and
    says in every one of its values: the encoder derives it from what the held
    codec says (R4a, R4d). One the held codec says in some values only is the
    value's own ([`held_to_said`])."""
    out = {}
    for child, binds, value in held_codecs(codec, source):
        for child_input, bound in binds.items():
            carrier, _, flag = bound.partition(".")
            if flag and not says_partly(child, child_input):
                said = said_input(child, value, child_input)
                if said is not None:
                    out[(carrier, flag)] = said
    # A flag bound to the entries of a list held to a law is its start, where
    # the value holds the list (R8, the plan's `Start` measure).
    for f in codec.fields:
        if f.lawful() and source.get(f.id) is not None:
            for child_input in f.started():
                carrier, _, flag = f.binds[child_input].partition(".")
                if flag:
                    out[(carrier, flag)] = source[f.id]["start"][child_input]
    return out


def held_to_said(codec: Codec, source: dict) -> list[tuple[str, str, int]]:
    """Each flag of a carrier bound to an input that a codec the value holds
    says in some of its values only (docs/adr/0065 §6 R4e), where the held
    value says it, with what it says: the flag is the value's own, and the
    encode refuses a value whose flag says otherwise. Where the held value
    says nothing, the flag is the value's and nothing holds it."""
    out = []
    for child, binds, value in held_codecs(codec, source):
        for child_input, bound in binds.items():
            carrier, _, flag = bound.partition(".")
            if flag and says_partly(child, child_input):
                said = said_input(child, value, child_input)
                if said is not None:
                    out.append((carrier, flag, said))
    return out


def holds_bytes(f: Field) -> bool:
    """Whether `f` writes what it holds rather than a number: bytes, text, a
    body or a list."""
    return f.sce_type in SEQUENCE or f.child is not None


def held(f: Field, value, handed: dict[str, int] | None = None) -> bytes | list[bytes]:
    """What a present element that holds bytes writes: the bytes of a sequence,
    the frame of a body, handed the flag inputs `handed`, the frame of each
    entry of a list, each within its bound. A list's entries are handed
    `handed` for each input the list binds that no law of theirs runs over,
    its start for each one that does, and what the entry before is for each
    one the chain supplies."""
    if f.sce_type in SEQUENCE:
        data = content(f, value)
    elif f.size == "body":
        if not isinstance(value, dict):
            raise ValueError(f"`{f.id}` is a body, a JSON object")
        return encode(f.child, value, handed)
    else:
        given = dict(handed or {})
        if f.lawful():
            # A list held to a law (R8) is its start and its entries; each
            # entry is handed the start, or whether the entry before is of a
            # kind, and its encode refuses a value that says otherwise.
            if not isinstance(value, dict) or sorted(value) != ["entries", "start"]:
                raise ValueError(f"`{f.id}` is held to a law: {{\"start\": .., \"entries\": ..}}")
            start, value = value["start"], value["entries"]
            started = f.started()
            if sorted(start) != sorted(started) or any(v not in (0, 1) for v in start.values()):
                raise ValueError(f"`{f.id}`'s start gives each of {sorted(started)} as 0 or 1")
            given |= start
        if not isinstance(value, list):
            raise ValueError(f"`{f.id}` is a list, a JSON array")
        # An input no law runs over is handed as the walk writes the entries:
        # an entry its value cannot say it in is held to it by its own encode.
        handed_each = f.handed_entries(given, value) if f.child.inputs else None
        if f.end_flag is not None:
            # The chain ends on its entries' flag: it is set on every entry
            # but the last, so the chain holds one entry or more.
            if not value:
                raise ValueError(f"`{f.id}` ends on an entry's flag, so it holds one or more")
            carrier, name = f.end_flag
            mask = 1 << f.child.flag(carrier, name).bit
            value = [
                entry | {carrier: (entry[carrier] | mask) if i + 1 < len(value)
                         else (entry[carrier] & ~mask)}
                for i, entry in enumerate(value)
            ]
        data = [
            encode(f.child, entry, handed_each[i] if handed_each is not None else None)
            for i, entry in enumerate(value)
        ]
    if f.most is not None and len(data) > f.most:
        raise ValueError(f"`{f.id}` holds {len(data)}, past its bound of {f.most}")
    return data


def peek_flag(variant: Field) -> Flag:
    """The flag of the peeked byte a variant's tag is in."""
    _, _, name = variant.tag_ref.partition(".")
    return next(f for f in variant.peek if f.name == name)


#: The bits of the tag a caller hands the decode of a variant with no tag of its
#: own: a byte.
CALLER_TAG_BITS = 8


def tag_width(codec: Codec, variant: Field) -> int:
    """The bits a variant's tag is written in: its field's, or its flag's,
    of a carrier or of the peeked byte; or, for a tag the caller hands, the
    byte it is handed in."""
    if variant.tag_ref is None:
        return CALLER_TAG_BITS
    carrier, _, flag = variant.tag_ref.partition(".")
    if variant.peek is not None:
        return peek_flag(variant).width
    if flag:
        return codec.flag(carrier, flag).width
    tag = codec.field(carrier)
    if tag.sce_type not in WIDTH:
        raise Unread(f"{codec.name}: the tag `{carrier}` is not an unsigned number")
    return tag.held_bits()


def arm_held(codec: Codec, variant: Field, value) -> Arm:
    """The arm `value` holds: `{"arm": alias, "body": ..}` for a known arm, or
    `{"tag": n, "body": ..}` for the default arm, which holds a tag no arm
    names and fits the tag's bits."""
    if not isinstance(value, dict) or "body" not in value:
        raise ValueError(f"{codec.name}: a variant is an object with `body`")
    if sorted(value) == ["arm", "body"]:
        arm = next((a for a in variant.arms if a.alias == value["arm"]), None)
        if arm is None:
            raise ValueError(f"{codec.name}: no arm holds `{value['arm']}`")
        return arm
    if sorted(value) == ["body", "tag"]:
        tag = value["tag"]
        if variant.default_arm is None:
            raise ValueError(f"{codec.name}: the variant has no default arm")
        if tag in (a.tag for a in variant.arms) or not 0 <= tag < 1 << tag_width(codec, variant):
            raise ValueError(f"{codec.name}: {tag} is an arm's tag or past the tag's bits")
        # A tag that leaves flags out has none of their bits (docs/adr/0100
        # §1.1): a default arm holds a tag of the discriminant's domain.
        mask = codec.tag_mask(variant)
        if mask is not None and tag & ~mask:
            raise ValueError(f"{codec.name}: {tag:#x} sets a bit the tag leaves out")
        # Nor one a refusal covers (docs/adr/0100 §2.3): the default arm's
        # tags are those no arm names and no refusal in force covers.
        if refused_by(variant, tag) is not None:
            raise ValueError(f"{codec.name}: {tag:#x} is a tag a refusal covers")
        return variant.default_arm
    raise ValueError(f"{codec.name}: a variant states `arm` or `tag`, and `body`")


def known_inner(codec: Codec, variant: Field, arm: Arm) -> Arm | None:
    """The one arm of its body a known arm holds where its import's dispatch
    lies inside the variant's tag (docs/adr/0100 §1.2): the tag is the arm's
    own, so the body's arm is the one the tag's bits name, or the body's
    default arm where none does. `None` for any other arm."""
    if arm.tag is None or arm.dispatch is None:
        return None
    carrier, _, name = arm.dispatch.partition(".")
    if not codec.inside_tag(variant, carrier, name):
        return None
    bits = codec.flag(carrier, name)
    value = (arm.tag >> bits.bit) & ((1 << bits.width) - 1)
    body = arm.codec.variant()
    inner = next((a for a in body.arms if a.tag == value), body.default_arm)
    if inner is None:
        raise Refused(f"{codec.name}: the arm {arm.tag:#x} names {value}, which no arm of "
                      f"`{arm.alias}` takes")
    if inner.binds:
        raise Unread(f"{codec.name}: the arm {arm.tag:#x} holds `{inner.alias}`, which takes "
                     "inputs of its body's")
    return inner


def chosen_arm(
    codec: Codec, variant: Field, value, source: dict, inputs: dict[str, int]
) -> tuple[int, bytes]:
    """The tag and the frame of the arm `value` holds, a known arm's tag the
    document's and the default arm's the one it keeps, the arm's codec handed
    each input as its import binds it."""
    arm = arm_held(codec, variant, value)
    tag = value["tag"] if arm.tag is None else arm.tag
    # A known arm whose body's tag is its own holds the one arm of the body that
    # tag names, whose value the arm states (docs/adr/0100 §1.2).
    inner = known_inner(codec, variant, arm)
    if inner is not None:
        return tag, encode(inner.codec, value["body"])
    handed = handed_to(codec, arm.codec, arm.binds, value["body"], source, inputs)
    return tag, encode(arm.codec, value["body"], handed)


def value_tag(codec: Codec, source: dict) -> int:
    """The tag of the arm a value of `codec`, whose variant takes its tag from
    its caller, holds: a known arm's the document's, the default arm's the one
    it keeps. It is what the caller writes where it holds the tag and hands
    the decode."""
    variant = codec.variant()
    value = source[variant.id]
    arm = arm_held(codec, variant, value)
    return value["tag"] if arm.tag is None else arm.tag


def said_length(codec: Codec, name: str, contents: dict[str, bytes | list[bytes]]) -> int | None:
    """What the measure `name` says on the wire, from the contents it measures
    that are present: the bytes of a sequence or a body less the
    `sce:length-arith` offset, or the entries of a list; `None` where none is
    present. Every present one must agree: two lists of one count (R5) are held
    of one count by their type, so a pair that differs is no value of the
    codec; any other contents that differ are two things the value says of one
    number, which the encode refuses."""
    lengths = set()
    for f in codec.measured()[name]:
        if f.id in contents:
            lengths.add(len(contents[f.id]) - f.arith)
    if len(lengths) > 1:
        if codec.aligned(name) is not None:
            raise ValueError(f"{codec.name}: the two lists `{name}` counts differ")
        raise EncodeRefused(INCONSISTENT_SOURCE, f"{codec.name}: the contents `{name}` "
                            "measures disagree")
    if not lengths:
        return None
    wire = lengths.pop()
    # A content that holds a length offset (`sce:length-arith`) holds at least
    # that many bytes by its type (docs/adr/0077 §3), so a shorter one is no
    # value of the codec.
    if wire < 0:
        raise ValueError(f"{codec.name}: a length below what `{name}` can say")
    return wire


def past_measure(codec: Codec, name: str, wire: int, bits: int) -> None:
    """Refuse the number `wire` the measure `name` derives where it is past the
    `bits` that carry it. A byte string, a text or a list is held within what
    its measure can say by its type (docs/adr/0077 §1, §3), so one past it is
    no value of the codec; the encoded length of a body is bounded by nothing
    its type holds, and the encode refuses it (docs/adr/0065 §2)."""
    if wire < 1 << bits:
        return
    if all(m.measure() == BODY_LENGTH for m in codec.measured()[name]):
        raise EncodeRefused(LENGTH_OUT_OF_RANGE, f"{codec.name}: {wire} is past the {bits} bits "
                            f"of `{name}`")
    raise ValueError(f"{codec.name}: {wire} is past the {bits} bits of `{name}`")


def refuse_broken_rules(codec: Codec, source: dict) -> None:
    """Refuse a value an element of which breaks a rule the document states of
    it (docs/adr/0100 §6): a number outside its `sce:range`
    ([`VALUE_OUT_OF_RANGE`]), a byte string empty or all zeros where it is
    `sce:nonzero` ([`BYTES_ALL_ZERO`]). An element the value leaves out is
    held to neither. A number the bits of its field do not hold is refused
    beside them (docs/adr/0095, amendment of 2026-12-25): a value of the type
    states it, and no frame does. The elements are judged in the order the
    document declares them, before the encode writes a byte."""
    for f in codec.fields:
        value = source.get(f.id)
        if f.size == "fixed" and value is not None:
            number = f.enum.number(value) if f.enum is not None else value
            if not isinstance(number, int) or number not in f.numbers(f.type_bits):
                raise ValueError(f"{codec.name}: `{f.id}` = {value!r} is no value of its type")
            if number not in f.numbers(f.bits):
                raise EncodeRefused(VALUE_OUT_OF_RANGE, f"{codec.name}: `{f.id}` = {number} is "
                                    f"past the {f.bits} bits of the field")
        if f.range is not None and isinstance(value, int) and not f.range.admits(value):
            raise EncodeRefused(VALUE_OUT_OF_RANGE, f"{codec.name}: `{f.id}` = {value:#x} is "
                                f"outside {f.range}")
        if f.nonzero and isinstance(value, list) and not any(value):
            raise EncodeRefused(BYTES_ALL_ZERO, f"{codec.name}: `{f.id}` holds no byte other "
                                "than zero")


def reads_itself_to_end(f: Field) -> bool:
    """Whether `f` reads every byte left in its frame whatever the value: bytes
    or a text to the end of the frame, a list to the end of its scope, or a
    chain that ends where its scope does, its entries carrying no flag that
    ends it."""
    return f.size == "tail" or (f.size == "list" and f.measured_by is None
                                and f.end_flag is None)


def holds_unbounded(f: Field) -> bool:
    """Whether `f` holds a codec whose read may end where the frame does: a
    list, whose last entry is read in what is left of the frame, or a body
    whose length the frame does not state."""
    return f.child is not None and (f.size == "list"
                                    or (f.size == "body" and f.measured_by is None))


def may_read_to_end(codec: Codec) -> bool:
    """Whether some value of `codec` reads to the end of its frame: its last
    read does, a read a gate leaves out handing the question to the one
    before it. A variant's arm is its last read."""
    variant = codec.variant()
    if variant is not None:
        arms = [*variant.arms, *([variant.default_arm] if variant.default_arm else [])]
        return any(may_read_to_end(arm.codec) for arm in arms)
    for f in reversed(codec.fields):
        if reads_itself_to_end(f) or (holds_unbounded(f) and may_read_to_end(f.child)):
            return True
        if f.gate is None:
            return False
    return False


def value_reads_to_end(codec: Codec, source: dict) -> bool:
    """Whether the frame of `source` ends with a read to the end of the frame:
    its last read that is there is bytes, a text or a list to the end of the
    frame, a chain that ends where the frame does, or a body or a last entry
    that ends so itself. A value whose variant holds an arm that may is not
    read here yet."""
    if codec.variant() is not None:
        if may_read_to_end(codec):
            raise Unread(f"{codec.name}: a variant whose arm may read to the end of the frame")
        return False
    for f in reversed(codec.fields):
        value = source.get(f.id) if codec.presented(f) else None
        if f.gate is not None and not codec.presented(f):
            # A gated number the encode derives is never the read that ends a
            # frame; whether it is there is the gate's, which reads nothing past
            # what the value says.
            continue
        if f.gate is not None and value is None:
            continue
        if reads_itself_to_end(f):
            return True
        if holds_unbounded(f) and may_read_to_end(f.child):
            if f.size == "body":
                return value_reads_to_end(f.child, value)
            entries = entries_of(value)
            return bool(entries) and value_reads_to_end(f.child, entries[-1])
        return False
    return False


def refuse_read_to_end_before_read(codec: Codec, source: dict) -> None:
    """Refuse a value that holds, where another read follows it, a value of a
    codec it holds that reads to the end of the frame ([`READ_TO_END_NOT_LAST`],
    docs/adr/0102, amendment of 2026-12-22): an entry of a list but its last,
    the last too where a read the value holds follows the list, or a body a
    read the value holds follows. The decode of such a frame would read what
    follows as the held value's own, so no frame says the value. Judged in
    declaration order, before the encode writes a byte."""
    for place, f in enumerate(codec.fields):
        if not holds_unbounded(f) or source.get(f.id) is None or not may_read_to_end(f.child):
            continue
        follows = False
        for later in codec.fields[place + 1:]:
            if later.gate is None:
                follows = True
            elif not codec.presented(later):
                raise Unread(f"{codec.name}: `{later.id}`, a gated element the encode "
                             f"derives, after `{f.id}`, which may read to the end")
            elif source.get(later.id) is not None:
                follows = True
        if f.size == "body":
            ends = [source[f.id]]
            last = 0
        else:
            ends = entries_of(source[f.id])
            last = len(ends) - 1
        for at, value in enumerate(ends):
            if (at < last or follows) and value_reads_to_end(f.child, value):
                raise EncodeRefused(READ_TO_END_NOT_LAST, f"{codec.name}: `{f.id}` holds a "
                                    "value read to the end of the frame before another read")


def handed(codec: Codec, inputs: dict | None) -> dict[str, int]:
    """The flag inputs a parent hands `codec`, each one bit, every one named."""
    inputs = inputs or {}
    if sorted(inputs) != sorted(codec.inputs) or any(v not in (0, 1) for v in inputs.values()):
        raise ValueError(f"{codec.name}: the parent hands {codec.inputs} as 0 or 1, not {inputs}")
    return inputs


def encode(codec: Codec, source: dict, inputs: dict | None = None) -> bytes:
    """The frame of `source`, `inputs` the flag inputs its parent hands it: the
    fields in declaration order, a field gated off left out, each derived
    element computed from what the value presents, and the fixed fields of a
    positional layout written together as its fixed bytes."""
    if not isinstance(source, dict):
        raise ValueError(f"{codec.name}: a source is a JSON object")
    inputs = handed(codec, inputs)
    groups = codec.groups()
    grouped = {m.id for g in groups for m in g.members()}
    presented = [f.id for f in codec.fields if codec.presented(f) and f.id not in grouped]
    presented += [g.label for g in groups]
    if sorted(source) != sorted(presented):
        raise ValueError(f"{codec.name}: a source states {presented}, not {sorted(source)}")
    # A group's arm says each of its members, the others absent, and the flags
    # of a disjunction: the value of each while the value holds the arm.
    source = dict(source)
    # A chain whose parts are placed by identity is written as its entries
    # (docs/adr/0199, D7).
    for f in codec.fields:
        if f.placed and f.id in source:
            source[f.id] = placed_entries(f, source[f.id])
    forced: dict[tuple[str, str], bool] = {}
    for group in groups:
        held_arm = source.pop(group.label)
        for m in group.members():
            source[m.id] = None
        values = tuple(False for _ in group.clauses)
        if held_arm is None:
            if not group.optional:
                raise ValueError(f"{codec.name}: `{group.label}` always holds an arm")
        else:
            values, fields = group.arms[held_arm["arm"]]
            if sorted(held_arm) != sorted(["arm"] + [m.id for m in fields]):
                raise ValueError(f"{codec.name}: arm {held_arm['arm']} of `{group.label}` "
                                 f"states {sorted(held_arm)}")
            for m in fields:
                source[m.id] = held_arm[m.id]
        if group.chain is not None:
            source[group.chain.id] = chain_of(codec, group, values, source[group.chain.id])
        if len(group.clauses) > 1 or group.chain is not None:
            for clause, value in zip(group.clauses, values):
                if not clause.is_member():
                    forced[(clause.carrier, clause.flag)] = value
    # A value that breaks a rule the document states of an element is refused
    # before the first byte (docs/adr/0100 §6).
    refuse_broken_rules(codec, source)
    refuse_read_to_end_before_read(codec, source)
    contents = {
        f.id: held(
            f,
            source[f.id],
            # A body is handed its inputs here; a list hands each of its entries
            # an input its law runs over from its start, and any other it binds
            # from here (`held`).
            handed_to(codec, f.child, f.binds, source[f.id], source, inputs)
            if f.binds and f.size == "body"
            else entries_handed(codec, f, source, inputs) if f.size == "list" else None,
        )
        for f in codec.fields
        if holds_bytes(f) and source[f.id] is not None
    }
    bound = bound_flags(codec, source)
    variant = codec.variant()
    tag = None
    # A tag in a flag of a carrier is that flag, derived from the arm. A tag in
    # a peeked byte is written by no one but the arm, as its own first byte,
    # and one the caller hands by no one here: the caller writes it.
    forced_tag = None
    # A tag that leaves flags out: its carrier and the bits the tag covers.
    masked = None
    # The flag a dispatch at the held arm derives, outside the tag, and its value.
    arm_dispatched: dict[tuple[str, str], int] = {}
    if variant is not None:
        tag, contents[variant.id] = chosen_arm(codec, variant, source[variant.id], source, inputs)
        carrier, _, flag_name = (variant.tag_ref or "").partition(".")
        if flag_name and variant.peek is None:
            forced_tag = (carrier, flag_name)
        mask = codec.tag_mask(variant)
        if mask is not None:
            masked = (carrier, mask)
        # A dispatch at the arm the value holds (docs/adr/0100 §1.2). Outside
        # the tag it is derived from the arm the body holds, as an embed's is.
        # Inside it the flag is the tag's: the body's arm is held to the one
        # the tag's bits name, and a value whose body holds another is no value
        # of the codec, as a known arm's body is that one arm's type and the
        # default arm's pair is built by a checked constructor.
        held_arm = arm_held(codec, variant, source[variant.id])
        if held_arm.dispatch is not None and known_inner(codec, variant, held_arm) is None:
            d_carrier, _, d_name = held_arm.dispatch.partition(".")
            body_tag = value_tag(held_arm.codec, source[variant.id]["body"])
            if codec.inside_tag(variant, d_carrier, d_name):
                bits = codec.flag(d_carrier, d_name)
                named = (tag >> bits.bit) & ((1 << bits.width) - 1)
                if body_tag != named:
                    raise ValueError(f"{codec.name}: the tag {tag:#x} names the arm {named} of "
                                     f"`{held_arm.alias}`, and the body holds {body_tag}")
            else:
                arm_dispatched[(d_carrier, d_name)] = body_tag
    # The flag that holds the tag of a body whose caller hands it is the tag of
    # the arm the body holds; where a gate leaves the body out, nothing derives
    # it.
    dispatched = {
        key: value_tag(body.child, source[body.id])
        for key, body in codec.dispatched().items()
        if source[body.id] is not None
    } | arm_dispatched
    carriers: dict[str, int] = {}
    for f in codec.fields:
        if not f.carrier:
            continue
        value = source[f.id]
        if masked is not None and masked[0] == f.id:
            # The bits the tag covers are the arm's: a known arm's value or the
            # tag the default arm holds, neither of which sets a bit the tag
            # leaves out. Those bits stay the value's, or their own role's
            # below (docs/adr/0100 §1.1).
            value = (value & ~masked[1]) | tag
        for flag in f.flags:
            mask = ((1 << flag.width) - 1) << flag.bit
            if flag.fixed_to is not None:
                # The document's value, whatever the value says of those bits
                # (docs/adr/0100 §3); nothing else derives a fixed flag
                # ([`Codec.check_fixed`]).
                value = (value & ~mask) | (flag.fixed_to << flag.bit)
                continue
            gated = codec.gate_flags().get((f.id, flag.name))
            if forced_tag == (f.id, flag.name):
                value = (value & ~mask) | (tag << flag.bit)
            elif (f.id, flag.name) in dispatched:
                # A named arm's tag is one the flag has, and a default arm holds
                # any tag of the byte its caller hands it: one past the flag's
                # bits is in no frame, as the bits it would leave are the tag of
                # another arm (docs/adr/0100 §1.2).
                held_tag = dispatched[(f.id, flag.name)]
                if held_tag >> flag.width:
                    raise EncodeRefused(LENGTH_OUT_OF_RANGE, f"{codec.name}: the tag "
                                        f"{held_tag:#x} the body holds is past the "
                                        f"{flag.width} bits of `{f.id}.{flag.name}`")
                value = (value & ~mask) | (held_tag << flag.bit)
            elif (f.id, flag.name) in forced:
                value = (value & ~mask) | (mask if forced[(f.id, flag.name)] else 0)
            elif (f.id, flag.name) in bound:
                value = (value & ~mask) | (mask if bound[(f.id, flag.name)] else 0)
            elif gated is not None:
                # Fields one flag gates that no group holds announce it each;
                # where they disagree the value says two things of one flag.
                sets = {(source[g.id] is not None) != g.gate.when_clear for g in gated}
                if len(sets) > 1:
                    raise EncodeRefused(INCONSISTENT_SOURCE, f"{codec.name}: the fields "
                                        f"`{flag.name}` gates disagree")
                value = (value & ~mask) | (mask if sets.pop() else 0)
            elif f"{f.id}.{flag.name}" in codec.measured():
                wire = said_length(codec, f"{f.id}.{flag.name}", contents)
                if wire is None:
                    continue
                past_measure(codec, f"{f.id}.{flag.name}", wire, flag.width)
                value = (value & ~mask) | (wire << flag.bit)
        carriers[f.id] = value
    # A flag bound to an input a held codec says in some of its values only is
    # the value's own; where the held value says the input, the two must agree
    # (docs/adr/0065 §6 R4e), and the encode refuses a flag that says otherwise.
    for carrier, name, said in held_to_said(codec, source):
        if (carriers[carrier] >> codec.flag(carrier, name).bit) & 1 != said:
            raise EncodeRefused(PRESENT_IF_MISMATCH, f"{codec.name}: {carrier}.{name} says "
                                f"otherwise than the body that says it")
    out = bytearray()
    # A positional layout's fixed fields lead it, and their bytes are written
    # once the last of them is known (docs/adr/0095 §2).
    fixed = codec.fixed() if codec.positional() else []
    words: dict[str, int] = {}
    for f in codec.fields:
        if f.gate is not None:
            holds = gate_holds(codec, f.gate, carriers, inputs, source)
            if codec.presented(f) and holds != (source[f.id] is not None):
                # A gate the encode cannot derive a flag from is one the value
                # is held to, and the encode refuses a value that contradicts
                # it (docs/adr/0065 §2). Every other gate is derived from what
                # the value presents, or decided by the inputs the case hands,
                # which the value says: there the case is written wrong.
                if codec.checked(f):
                    raise EncodeRefused(PRESENT_IF_MISMATCH, f"{codec.name}: `{f.id}` "
                                        f"disagrees with `{f.gate.text}`")
                raise ValueError(f"{codec.name}: `{f.id}` disagrees with its gate")
            if not holds:
                continue
        if f.aligned_at is not None:
            # A field aligned to a DMA burst starts at its declared byte: zeros
            # fill the frame up to it.
            if len(out) > f.aligned_at:
                raise ValueError(f"{codec.name}: `{f.id}` is past byte {f.aligned_at}")
            out += bytes(f.aligned_at - len(out))
        if f.size == "variant":
            out += contents[f.id]
            continue
        if f.carrier:
            value = carriers[f.id]
        elif f.fixed_to is not None:
            # The one value every frame holds here (docs/adr/0100 §3).
            value = f.fixed_to
        elif codec.is_tag(f):
            value = tag
        elif codec.is_length(f):
            value = said_length(codec, f.id, contents)
            if value is None:
                value = source[f.id] if codec.stated(f) else None
            else:
                # A derived number past its field; a stated one is the value's
                # own number, held to its field's bits below.
                past_measure(codec, f.id, value, f.held_bits())
                # A number the value states beside content that says it is
                # said twice, and the two must agree (docs/adr/0065 §6 R4b).
                if codec.stated(f) and source[f.id] not in (None, value):
                    raise EncodeRefused(INCONSISTENT_SOURCE, f"{codec.name}: `{f.id}` is "
                                        f"stated as {source[f.id]} beside content of {value}")
            if value is None:
                raise ValueError(f"{codec.name}: nothing says `{f.id}`")
        elif holds_bytes(f):
            data = contents[f.id]
            out += b"".join(data) if f.size == "list" else data
            continue
        elif f.enum is not None:
            value = f.enum.number(source[f.id])
        else:
            value = source[f.id]
        if not isinstance(value, int) or value not in f.numbers(f.bits):
            raise ValueError(f"{codec.name}: `{f.id}` = {value!r} has more than {f.bits} bits")
        if f.size == "quic" and value >= 1 << f.held_bits():
            # A value of the field's type its encoding does not hold: a 64-bit
            # QUIC integer past 62 bits, which the encode refuses
            # (docs/adr/0198 D4, D5).
            raise EncodeRefused(VLE_WIDTH_OVERFLOW, f"{codec.name}: `{f.id}` = {value} is past "
                                f"the {f.held_bits()} bits its encoding holds")
        if f.size == "vle":
            out += vle(value)
        elif f.size == "quic":
            out += quic_varint(value)
        elif fixed and f.size == "fixed":
            words[f.id] = value
            if f is fixed[-1]:
                out += codec.fixed_frame(words)
        else:
            # A layout written in turn holds only whole fields (check_bits).
            out += f.word(value)
    return bytes(out)


def decode(codec: Codec, frame: bytes, inputs: dict | None = None, tag: int | None = None) -> dict:
    """The `source` a frame says, the inverse of [`encode`]: a derived element
    is not a member, a stated measure is a member only where its content is
    absent, and a carrier is presented as read. A codec whose variant takes
    its tag from its caller is handed `tag`, and no other codec is."""
    if codec.caller_tag() != (tag is not None):
        raise ValueError(f"{codec.name}: the caller hands a tag exactly to a variant with none "
                         f"of its own, not {tag!r}")
    source, at = decode_at(codec, frame, 0, len(frame), handed(codec, inputs), tag)
    if at != len(frame):
        raise ValueError(f"{codec.name}: {len(frame) - at} bytes left over")
    return source


def measure_on_wire(codec: Codec, name: str, raw: dict, carriers: dict[str, int]) -> int:
    """What the measure `name` read so far says: a sibling, or a flag of a
    carrier."""
    carrier, _, flag = name.partition(".")
    if flag:
        bits = codec.flag(carrier, flag)
        return (carriers[carrier] >> bits.bit) & ((1 << bits.width) - 1)
    return raw[carrier]


def unmatched_entries(
    codec: Codec, f: Field, frame: bytes, at: int, end: int, handed: dict[str, int]
) -> tuple[list[dict], int]:
    """The entries of a list ended by lookahead (`until="unmatched"`,
    docs/adr/0100 §5.1) read from `frame` at `at`, and where the list ends.
    Before each entry one byte is peeked and nothing consumed: the scope has
    ended, or the tag in the byte is one no arm of the element names and no
    refusal covers, and the list ends there, the byte left for what follows;
    a refusal covers it, and the frame is refused; an arm names it, and the
    entry is read, past `max-count` refused before it is read."""
    variant = f.child.variant()
    flag = peek_flag(variant)
    entries: list[dict] = []
    while at < end:
        tag = (frame[at] >> flag.bit) & ((1 << flag.width) - 1)
        if not any(a.tag == tag for a in variant.arms):
            rule = refused_by(variant, tag)
            if rule is not None:
                raise DecodeRefused(TAG_REFUSED, f"{codec.name}: an entry of `{f.id}` begins "
                                    f"with the tag {tag:#x}, covered by the refusal {rule}", rule)
            break
        if len(entries) == f.most:
            raise DecodeRefused(TOO_MANY_ELEMENTS, f"{codec.name}: `{f.id}` holds more than "
                                f"{f.most} entries")
        entry, at = decode_at(f.child, frame, at, end, dict(handed))
        entries.append(entry)
    return entries, at


def decode_at(
    codec: Codec,
    frame: bytes,
    at: int,
    end: int,
    inputs: dict[str, int],
    tag: int | None = None,
) -> tuple[dict, int]:
    """The `source` of `codec` read from `frame` at `at`, within a scope that
    ends at `end`, where a `tail` and a list read to the end stop, its parent
    handing it `inputs`, and `tag` where its variant takes its tag from its
    caller; and where the read stopped."""
    raw: dict = {}
    carriers: dict[str, int] = {}

    def within(n: int, what: str) -> None:
        if at + n > end:
            raise ValueError(f"{codec.name}: the frame ends inside `{what}`")

    start = at
    # Where the codec's frame begins, from which a positional layout's fixed
    # fields lie at their declared bytes; they lead the layout.
    origin = at
    fixed = codec.fixed() if codec.positional() else []
    for f in codec.fields:
        if f.gate is not None and not gate_holds(codec, f.gate, carriers, inputs, raw):
            raw[f.id] = None
            continue
        if f.aligned_at is not None:
            # The padding before a field aligned to a DMA burst is skipped
            # unread, as the generated decode skips it.
            if at - start > f.aligned_at:
                raise ValueError(f"{codec.name}: `{f.id}` is past byte {f.aligned_at}")
            within(start + f.aligned_at - at, f.id)
            at = start + f.aligned_at
        if f.sce_type in SEQUENCE:
            if f.measured_by is None:
                n = end - at
            else:
                n = measure_on_wire(codec, f.measured_by, raw, carriers) + f.arith
            if n < 0 or (f.most is not None and n > f.most):
                raise ValueError(f"{codec.name}: `{f.id}` of {n} bytes is past its bound")
            within(n, f.id)
            data = frame[at : at + n]
            at += n
            # A byte string the document states holds a byte other than zero is
            # held to it where the decode reads it (docs/adr/0100 §6).
            if f.nonzero and not any(data):
                raise DecodeRefused(BYTES_ALL_ZERO, f"{codec.name}: `{f.id}` of {n} bytes holds "
                                    "no byte other than zero")
            if f.sce_type != "string":
                raw[f.id] = list(data)
                continue
            # A text, of a stated length or to the end of its frame, is held to
            # UTF-8 where the decode reads it (docs/adr/0099).
            try:
                raw[f.id] = data.decode("utf-8")
            except UnicodeDecodeError as exc:
                raise DecodeRefused(INVALID_UTF8, f"{codec.name}: `{f.id}` of {n} bytes is "
                                    f"no UTF-8 ({exc.reason})") from None
            continue
        if f.size == "body":
            handed = handed_on(codec, f.binds, carriers, inputs)
            # A body whose caller hands its tag is handed the flag that holds it.
            child_tag = (
                measure_on_wire(codec, f.dispatch, raw, carriers) if f.dispatch is not None else None
            )
            if f.measured_by is None:
                raw[f.id], at = decode_at(f.child, frame, at, end, handed, child_tag)
            else:
                n = measure_on_wire(codec, f.measured_by, raw, carriers)
                within(n, f.id)
                raw[f.id], stop = decode_at(f.child, frame, at, at + n, handed, child_tag)
                if stop != at + n:
                    raise ValueError(f"{codec.name}: `{f.id}` ends before the bytes it is given")
                at += n
            continue
        if f.size == "variant":
            if f.tag_ref is None:
                # The tag the caller hands, which nothing on the wire holds.
                if tag is None:
                    raise ValueError(f"{codec.name}: the caller hands no tag")
                arm_tag = tag
            elif f.peek is not None:
                # The arm's own first byte, read here and left for the arm.
                within(1, f.id)
                flag = peek_flag(f)
                arm_tag = (frame[at] >> flag.bit) & ((1 << flag.width) - 1)
            else:
                arm_tag = measure_on_wire(codec, f.tag_ref, raw, carriers)
                # A tag that leaves flags out is read with their bits cleared
                # (docs/adr/0100 §1.1).
                mask = codec.tag_mask(f)
                if mask is not None:
                    arm_tag &= mask
            # An arm, then a refusal, then the default arm (docs/adr/0100 §2.2).
            arm = next((a for a in f.arms if a.tag == arm_tag), None)
            if arm is None:
                rule = refused_by(f, arm_tag)
                if rule is not None:
                    raise DecodeRefused(TAG_REFUSED, f"{codec.name}: the tag {arm_tag:#x} is "
                                        f"covered by the refusal {rule}", rule)
                arm = f.default_arm
            if arm is None and f.peek is not None:
                # The one answer a list ended by lookahead reads as its end
                # (docs/adr/0100 §5.2), the peeked byte left unread.
                raise DecodeRefused(TAG_UNMATCHED, f"{codec.name}: no arm has the peeked tag "
                                    f"{arm_tag:#x} and no refusal covers it")
            if arm is None:
                raise ValueError(f"{codec.name}: no arm has the tag {arm_tag}")
            handed = handed_on(codec, arm.binds, carriers, inputs)
            # A body whose caller hands its tag is handed the flag that holds
            # it, read from the carrier: inside the tag, `(tag >> bit) & mask`
            # (docs/adr/0100 §1.2). At a known arm whose body's tag is its own,
            # the body is the one arm of it that tag names, read as that arm.
            inner = known_inner(codec, f, arm)
            arm_child_tag = (
                measure_on_wire(codec, arm.dispatch, raw, carriers)
                if arm.dispatch is not None else None
            )
            if inner is not None:
                body, at = decode_at(inner.codec, frame, at, end, {})
            else:
                body, at = decode_at(arm.codec, frame, at, end, handed, arm_child_tag)
            raw[f.id] = {"body": body} | (
                {"tag": arm_tag} if arm.tag is None else {"arm": arm.alias}
            )
            continue
        if f.size == "list":
            entries = []
            count = None
            if f.measured_by is not None:
                count = measure_on_wire(codec, f.measured_by, raw, carriers)
            # What the parent hands the entries: its own input, or a flag of a
            # carrier read before the list. A lawful list's start is that of
            # each input its law runs over.
            start = handed_on(codec, f.binds, carriers, inputs)
            if f.until_unmatched:
                raw[f.id], at = unmatched_entries(codec, f, frame, at, end, start)
                continue
            more = True
            while more and ((len(entries) < count) if count is not None else (at < end)):
                if f.most is not None and len(entries) == f.most:
                    raise ValueError(f"{codec.name}: `{f.id}` holds more than {f.most} entries")
                handed = dict(start)
                for name, key in f.after_key.items():
                    handed[name] = int(bool(entries) and f.kind_of(entries[-1]) == key)
                entry, stop = decode_at(f.child, frame, at, end, handed)
                if stop == at:
                    raise ValueError(f"{codec.name}: an entry of `{f.id}` reads no byte")
                entries.append(entry)
                at = stop
                if f.end_flag is not None:
                    # Read until an entry whose flag says no other follows.
                    carrier, name = f.end_flag
                    more = (entry[carrier] >> f.child.flag(carrier, name).bit) & 1 == 1
            if f.end_flag is not None and (not entries or more):
                raise ValueError(f"{codec.name}: the frame ends inside `{f.id}`")
            if f.lawful():
                raw[f.id] = {"start": {n: start[n] for n in f.started()}, "entries": entries}
            elif f.placed:
                raw[f.id] = placed_form(f, entries)
            else:
                raw[f.id] = entries
            continue
        if f.size == "vle":
            within(1, f.id)
            value, at = read_vle(frame[:end], at)
        elif f.size == "quic":
            within(1, f.id)
            value, at = read_quic_varint(frame[:end], at)
            if value >= 1 << f.bits:
                raise ValueError(f"{codec.name}: `{f.id}` = {value} is past its type")
        elif fixed and f.size == "fixed":
            # Each field is read from its word, and a byte no field holds is
            # not read (docs/adr/0095 §2).
            if f is fixed[0]:
                within(codec.fixed_end(), "the fixed bytes")
            value = f.of_word(frame[origin + f.byte : origin + f.byte + f.word_bytes()])
            if f is fixed[-1]:
                at = origin + codec.fixed_end()
        else:
            n = f.word_bytes()
            within(n, f.id)
            value = f.of_word(frame[at : at + n])
            at += n
        # An element the document fixes holds that value in every frame
        # (docs/adr/0100 §3): the decode refuses another where it reads the
        # element, a VLE by its value, however long its encoding.
        if f.fixed_to is not None and value != f.fixed_to:
            raise DecodeRefused(FIXED_VALUE_MISMATCH, f"{codec.name}: `{f.id}` holds "
                                f"{value:#x}, not {f.fixed_to:#x}")
        for flag in f.flags:
            read = (value & flag.mask()) >> flag.bit
            if flag.fixed_to is not None and read != flag.fixed_to:
                raise DecodeRefused(FIXED_VALUE_MISMATCH, f"{codec.name}: `{f.id}.{flag.name}` "
                                    f"holds {read:#x}, not {flag.fixed_to:#x}")
        # A number the document narrows is held to its range where the decode
        # reads it, a VLE by its value (docs/adr/0100 §6).
        if f.range is not None and not f.range.admits(value):
            raise DecodeRefused(VALUE_OUT_OF_RANGE, f"{codec.name}: `{f.id}` holds {value:#x}, "
                                f"outside {f.range}")
        raw[f.id] = value
        if f.carrier:
            carriers[f.id] = value
    source: dict = {}
    for f in codec.fields:
        if not codec.presented(f):
            continue
        if codec.stated(f) and any(raw[c.id] is not None for c in codec.measured()[f.id]):
            source[f.id] = None
        elif f.enum is not None and raw[f.id] is not None:
            source[f.id] = f.enum.value_of(raw[f.id])
        else:
            source[f.id] = raw[f.id]
    # A group is the arm its flags and its chain's kinds say, holding its
    # members; none where every flag of an optional group says no arm. A bare
    # entry's arm holds the chain as the others and the place of the first.
    for group in codec.groups():
        values = tuple(
            gate_holds(codec, Gate([clause], clause.label()), carriers, inputs, raw)
            for clause in group.clauses
        )
        read = {m.id: source.pop(m.id) for m in group.members()}
        arm = next((i for i, (v, _) in enumerate(group.arms) if v == values), None)
        if arm is None:
            source[group.label] = None
            continue
        if group.placed is not None and values[0]:
            chain = group.chain
            entries = read[chain.id]
            place = next(i for i, e in enumerate(entries) if chain.kind_of(e) == group.placed)
            read[chain.id] = {"rest": entries[:place] + entries[place + 1:], "place": place}
        source[group.label] = {"arm": arm} | {m.id: read[m.id] for m in group.arms[arm][1]}
    return source, at


@dataclass
class Written:
    """The sources of a fixture with their frames, its refused cases with the
    refusal of each, and its reject vectors with the refusal of each, each held
    by the model."""

    sources: list[dict]
    refused: list[dict] = field(default_factory=list)
    rejects: list[dict] = field(default_factory=list)


#: The characters a reject vector's `why` does not hold: each harness inlines
#: it into a string literal of its language, and C hands it to `fprintf` as the
#: format.
WHY_FORBIDDEN = '"\\%'


def write(
    stem: str,
    sources: list[tuple],
    refused: list[tuple] | None = None,
    rejects: list[tuple] | None = None,
) -> Written:
    """Each `(source, note)`, or `(source, note, inputs)` for a codec that
    takes flag inputs, with its frame, held by the model. A case of such a
    codec states the inputs its parent hands it, which its decode is given.

    Each refused case `(source, kind, note)`, or `(source, kind, note,
    inputs)`, is a value of the codec's interface whose encode the model holds
    to refusing with `kind` (docs/adr/0065 §2): a value it writes a frame of,
    or refuses otherwise, is a case written wrong, and so is one that is no
    value of the codec at all (`ValueError`), which no encode is called on.

    A case of a codec whose variant takes its tag from its caller states the
    tag its caller hands the decode, `tag`: the tag of the arm the source
    holds ([`value_tag`]), which the decode reads the arm back by.

    Each reject vector `(frame, kind, why)` is a frame the model's decode is
    held to refusing with `kind` ([`DecodeRefused`]): a frame it reads, or
    refuses otherwise, is a vector written wrong, and so is one that fails
    with no refusal the model names (`ValueError`). A vector of a refused tag
    names the ordinal of the refusal the model's decode refuses it by,
    `rule`. A vector is read with
    nothing handed, as each harness reads it, so a codec that takes flag
    inputs or its tag from its caller states none."""
    codec = read_codec(stem)

    def stated(source: dict, inputs: dict | None) -> dict:
        case = {"source": source}
        if codec.inputs:
            case["inputs"] = inputs
        if codec.caller_tag():
            case["tag"] = value_tag(codec, source)
        return case

    out = []
    for source, note, *rest in sources:
        inputs = rest[0] if rest else None
        frame = encode(codec, source, inputs)
        # The value says each input it says as the case hands it, which each
        # harness holds it to (`{Codec}Wire::input_<name>`, docs/adr/0065 §6
        # R4a); a value that says nothing of an input agrees with any (R4e).
        for name in codec.inputs:
            said = said_input(codec, source, name)
            if said is not None and said != inputs[name]:
                raise AssertionError(f"{stem}: {source} says `{name}` is {said}, and the "
                                     f"case hands {inputs[name]}")
        case = stated(source, inputs)
        again = decode(codec, frame, inputs, case.get("tag"))
        if again != source:
            raise AssertionError(f"{stem}: {source} reads back as {again}")
        # The decode reads the frame whole, the observer's read; a codec whose
        # read judges a chain that states which entries it admits says beside it
        # what a participant's read answers by its document's rule and by each
        # of its sets (docs/adr/0173 decision 5, docs/adr/0199).
        if reaches_admission(codec):
            case["admission"] = admission(codec, source, inputs)
        out.append(case | {"encoded": list(frame), "note": note})
    refusals = []
    if refused and not codec.may_fail:
        raise AssertionError(f"{stem}: states that its encode refuses nothing, and has refused "
                             "cases (sce:encode-may-fail, docs/adr/0065 §1)")
    for source, kind, note, *rest in refused or []:
        if kind not in REFUSALS:
            raise AssertionError(f"{stem}: `{kind}` is no refusal; one of {REFUSALS}")
        inputs = rest[0] if rest else None
        try:
            frame = encode(codec, source, inputs)
        except EncodeRefused as refusal:
            if refusal.kind != kind:
                raise AssertionError(
                    f"{stem}: {source} is refused as {refusal.kind}, not {kind}: {refusal}"
                ) from refusal
        else:
            raise AssertionError(f"{stem}: {source} is no refused value: its frame is "
                                 f"{list(frame)}")
        refusals.append(stated(source, inputs) | {"error": kind, "note": note})
    vectors = []
    if rejects and (codec.inputs or codec.caller_tag()):
        raise AssertionError(f"{stem}: its decode is handed inputs or a tag, and a reject "
                             "vector is read with nothing handed")
    for frame, kind, why in rejects or []:
        if kind not in DECODE_REFUSALS:
            raise AssertionError(f"{stem}: `{kind}` is no refusal of a decode the model names; "
                                 f"one of {DECODE_REFUSALS}")
        if not why.strip() or any(c in WHY_FORBIDDEN or ord(c) < 0x20 for c in why):
            raise AssertionError(f"{stem}: the vector's why {why!r} is empty or holds one of "
                                 f"{WHY_FORBIDDEN} or a control character")
        if not frame:
            raise AssertionError(f"{stem}: {why}: a reject vector holds a byte or more")
        try:
            read = decode(codec, bytes(frame))
        except DecodeRefused as refusal:
            if refusal.kind != kind:
                raise AssertionError(
                    f"{stem}: {list(frame)} is refused as {refusal.kind}, not {kind}: {refusal}"
                ) from refusal
            rule = refusal.rule
        else:
            raise AssertionError(f"{stem}: {list(frame)} is no refused frame: it reads as {read}")
        vector = {"why": why, "encoded": list(frame), "error": kind}
        # A refused tag names the refusal that covers it, which the model's
        # decode found (docs/adr/0100 §2.2).
        if rule is not None:
            vector["rule"] = rule
        vectors.append(vector)
    return Written(out, refusals, vectors)


@dataclass
class Fixture:
    """A fixture's hand-chosen sources, what its entry says where the model
    writes the entry itself, its hand-chosen refused cases, each a value
    of the codec's interface, the refusal its encode answers it with and a
    note, and its hand-chosen reject vectors, each a frame, the refusal its
    decode answers it with and why."""

    sources: list[tuple[dict, str]]
    description: str = ""
    refused: list[tuple[dict, str, str]] = field(default_factory=list)
    rejects: list[tuple[list[int], str, str]] = field(default_factory=list)


ABOUT = (
    "docs/adr/0081 §5: each source states the value as the codec's interface presents it, "
    "and its frame is written by tests/forge/conformance/binary_model.py, an independent "
    "reading of the page, which holds each to itself before writing it. "
)

ASCII = list(range(0x61, 0x61 + 26))


def ext_unit(ext_id: int, more: bool) -> dict:
    """A Zenoh unit extension of `codec_zenoh_ext_entry`: `enc` 0 is its arm's
    tag, and `Z` is set where another entry follows, as the chain derives it."""
    return {"header": ext_id | (0x80 if more else 0),
            "body": {"arm": "codec_zenoh_ext_unit", "body": {}}}


def ext_zint(ext_id: int, value: int, more: bool) -> dict:
    """A Zenoh zint extension: `enc` 1 (bits 5 and 6) is its arm's tag."""
    return {"header": ext_id | 0x20 | (0x80 if more else 0),
            "body": {"arm": "codec_zenoh_ext_zint", "body": {"value": value}}}


def ext_zbuf(ext_id: int, value: list, more: bool) -> dict:
    """A Zenoh zbuf extension: `enc` 2 is its arm's tag."""
    return {"header": ext_id | 0x40 | (0x80 if more else 0),
            "body": {"arm": "codec_zenoh_ext_zbuf", "body": {"value": value}}}


def flag_entry(kind: int, value: int, wide: int, more: bool) -> dict:
    """An entry of `codec_chain_flag_entry` handed `wide`: the long value
    where it is set, the short one where it is not; `Z` set where another
    entry follows."""
    arm = {"arm": 0, "long_value": value} if wide else {"arm": 1, "short_value": value}
    return {"header": kind | (0x80 if more else 0), "wide": arm}


def prev_entry(ext_id: int, value: int, after: int, tag: int | None, more: bool) -> dict:
    """An entry of `codec_chain_prev_entry` handed `after_marker` (whether the
    entry before is of kind 4) and `tagged` (whether it has a tag)."""
    arm = {"arm": 0, "long_value": value} if after else {"arm": 1, "short_value": value}
    return {"header": ext_id | (0x80 if more else 0), "after_marker": arm, "tag": tag}


#: The bodies of the entries docs/adr/0100 §1.5 writes, each an arm's codec by
#: the name its import gives it.
TE_UNIT = "codec_variant_tag_except_unit"
TE_QOS = "codec_variant_tag_except_qos"
TE_NODE_ID = "codec_variant_tag_except_node_id"
TE_TIMESTAMP = "codec_variant_tag_except_timestamp"
TE_BY_ENC = "codec_variant_tag_except_by_enc"


def ext_reserved(ext_id: int, more: bool) -> dict:
    """A Zenoh extension whose `enc` is 3, the value a chain may reserve: no arm
    names it, so the variant's default arm holds it, with no body."""
    return {"header": ext_id | 0x60 | (0x80 if more else 0), "body": {"tag": 3, "body": {}}}


#: The bodies of codec_variant_refuse (docs/adr/0100 §2), each by the name its
#: import gives it.
RF_PEEKED = "codec_variant_refuse_peeked"
RF_BY_ENC = "codec_variant_refuse_by_enc"
RF_SHORT = "codec_variant_refuse_short"
RF_LONG = "codec_variant_refuse_long"


#: A message of each arm of codec_repeat_until_unmatched_message (docs/adr/0100
#: §5), as an entry of a list of them states it.
UM_PUSH = {"body": {"arm": "codec_repeat_until_unmatched_push",
                    "body": {"header": 0x1D, "payload": 9}}}
UM_DECLARE = {"body": {"arm": "codec_repeat_until_unmatched_declare",
                       "body": {"header": 0x3E, "id": 0x0102}}}


#: A push `codec_admission_request` carries whose chain every set admits: one
#: timestamp, its body read whole.
PUSH_ADMITTED = {"kind": 2, "extensions": [ext_zbuf(0x01, [0, 0], False)], "trailer": 9}


#: A value of `codec_value_constraints` at the least edge of each of its rules:
#: the least header, port and count, a level of 0, a key of one byte other than
#: zero and a token whose last byte alone is.
VALUE_LEAST = {"header": 0x01, "port": 1, "level": 0, "count": 1, "key": [1], "token": [0, 0, 1]}

#: A value of `codec_narrow_numbers` whose every number is zero, which every
#: field holds, and whose code is a variant, by whose name a source states an
#: enum (docs/adr/0081 §5). A number of the open enum no variant declares is
#: therefore in no case: the runs of
#: `sce-build/tests/a_number_past_the_bits_of_its_field_is_refused.rs` hold the
#: code to its bits at both ends and past them.
NARROW_ZERO = {"code": "generalReject", "last": 0, "reach": 0, "step": 0, "marks": 0, "lane": 0,
               "level": 0, "serial": 0, "drift": 0}


#: Each fixture this model writes, with its hand-chosen sources: every edge of
#: each rule it touches.
FIXTURES = {
    "codec_present_if_basic": Fixture(
        [
            ({"flags": 0x00, "seq": None}, "has_seq clear: the frame is the carrier alone"),
            ({"flags": 0x01, "seq": 0x1234}, "has_seq set: seq follows, big-endian"),
            ({"flags": 0xFE, "seq": None}, "the bits the value presents are kept beside the derived one"),
            ({"flags": 0xFF, "seq": 0x0000}, "a present seq of zero is still present"),
            ({"flags": 0x01, "seq": 0xFFFF}, "seq at its largest"),
        ]
    ),
    "codec_flags_basic": Fixture(
        [
            ({"header": 0x00}, "no flag set"),
            ({"header": 0xF0}, "every named flag set"),
            ({"header": 0x0F}, "only bits no flag names: the carrier is presented whole"),
            ({"header": 0xA5}, "reliable and drop set, with unnamed bits"),
        ]
    ),
    "codec_little_endian": Fixture(
        [
            ({"sensorId": 0, "value": 0, "status": 0}, "every field zero"),
            ({"sensorId": 7, "value": 0x1234, "status": 1}, "value low byte first"),
            ({"sensorId": 0xFF, "value": 0xFFFF, "status": 0xFF}, "every field at its largest"),
        ]
    ),
    "codec_simple_frame": Fixture(
        [
            ({"msgId": 0, "length": 0, "payload": 0}, "every field zero"),
            ({"msgId": 1, "length": 2, "payload": 0x1234}, "payload high byte first"),
            ({"msgId": 0xFF, "length": 0xFF, "payload": 0xFFFF}, "every field at its largest"),
        ]
    ),
    "codec_subbyte": Fixture(
        [
            ({"priority": 0, "channel": 0, "direction": 0}, "every field zero: one zero byte"),
            ({"priority": 7, "channel": 0, "direction": 0}, "priority alone, the top three bits"),
            ({"priority": 0, "channel": 7, "direction": 0}, "channel alone, bits two to four"),
            ({"priority": 0, "channel": 0, "direction": 3}, "direction alone, the low two bits"),
            ({"priority": 5, "channel": 2, "direction": 1}, "three fields in one byte"),
        ],
        "three numbers in one byte. Each is a uint8 the value holds whole, so the encode refuses "
        "one past its bits (docs/adr/0095, amendment of 2026-12-25).",
        refused=[
            ({"priority": 8, "channel": 0, "direction": 0}, VALUE_OUT_OF_RANGE,
             "priority 8, one past its three bits, whose low three are zero"),
            ({"priority": 0, "channel": 0xFF, "direction": 0}, VALUE_OUT_OF_RANGE,
             "channel at the most its type holds, whose low three bits are seven"),
            ({"priority": 0, "channel": 0, "direction": 4}, VALUE_OUT_OF_RANGE,
             "direction 4, one past its two bits"),
        ],
    ),
    "codec_optional_field_attributes": Fixture(
        [
            ({"status": 0x0C, "reading": 0xABC},
             "ready and fault set; reading is the word 0xABC0 over bytes 1 and 2"),
            ({"status": 0x00, "reading": 0}, "every field zero: three zero bytes"),
            ({"status": 0x04, "reading": 0xFFF},
             "ready alone; reading at its largest, the low four bits of byte 2 no field's"),
            ({"status": 0x00, "reading": 0x00F},
             "the low four bits of reading are the high four of byte 2, and nothing else is set"),
        ],
        "a one-byte flags carrier read little-endian, and a 12-bit big-endian field four bits "
        "into byte 1 that spans bytes 1 and 2 (docs/adr/0095 §1).",
        refused=[
            ({"status": 0, "reading": 0x1000}, VALUE_OUT_OF_RANGE,
             "reading one past its twelve bits, whose low twelve are zero"),
        ],
    ),
    "codec_narrow_numbers": Fixture(
        [
            (NARROW_ZERO, "every number zero but the code, a variant's"),
            ({"code": "responsePending", "last": 1, "reach": 0xFFF, "step": 15, "marks": 0x3F,
              "lane": 3, "level": 127, "serial": 0xFFFFFF, "drift": (1 << 39) - 1},
             "each number at the most its bits hold but the code, a variant's"),
            ({"code": "conditionsNotCorrect", "last": 0, "reach": 0x800, "step": 8, "marks": 0,
              "lane": 0, "level": -128, "serial": 1, "drift": -(1 << 39)},
             "each signed number at the least its bits hold"),
            ({"code": "generalReject", "last": 1, "reach": 0xABC, "step": 0, "marks": 0x15,
              "lane": 2, "level": -1, "serial": 0x030201, "drift": -2},
             "signed numbers of every bit set or all but one, the serial low byte first"),
        ],
        "numbers of fewer bits than their types in one run of bytes: a number of an open enum, "
        "parts of one byte and of two, a carrier of flags, and whole bytes of a wider type, two "
        "of them signed (docs/adr/0095, amendment of 2026-12-25). The encode refuses a number "
        "the bits of its field do not hold before its first byte, at each end.",
        refused=[
            (NARROW_ZERO | {"last": 2}, VALUE_OUT_OF_RANGE, "last 2, past its one bit"),
            (NARROW_ZERO | {"reach": 0x1000}, VALUE_OUT_OF_RANGE,
             "reach one past its twelve bits, whose low twelve are zero"),
            (NARROW_ZERO | {"step": 0xFFFFFFFF}, VALUE_OUT_OF_RANGE,
             "step at the most its type holds, whose low four bits are fifteen"),
            (NARROW_ZERO | {"marks": 0x40}, VALUE_OUT_OF_RANGE,
             "a carrier with a bit set above its six"),
            (NARROW_ZERO | {"lane": 4}, VALUE_OUT_OF_RANGE, "lane 4, past its two bits"),
            (NARROW_ZERO | {"level": 128}, VALUE_OUT_OF_RANGE,
             "level one past the most of its byte, which reads back as the least"),
            (NARROW_ZERO | {"level": -129}, VALUE_OUT_OF_RANGE,
             "level one below the least of its byte, which reads back as the most"),
            (NARROW_ZERO | {"serial": 1 << 24}, VALUE_OUT_OF_RANGE,
             "serial one past its three bytes"),
            (NARROW_ZERO | {"drift": 1 << 39}, VALUE_OUT_OF_RANGE,
             "drift one past the most of its five bytes"),
            (NARROW_ZERO | {"drift": -(1 << 63)}, VALUE_OUT_OF_RANGE,
             "drift at the least its type holds, whose five low bytes are zero"),
        ],
    ),
    "codec_narrow_numbers_gated": Fixture(
        [
            ({"head": 0x00, "offset": None, "span": None,
              "head.has_note": {"arm": 1, "note_len": 255}},
             "no gate set: a length stated for no note, at the most its byte says"),
            ({"head": 0x07, "offset": -(1 << 23),
              "span": (1 << 48) - 1,
              "head.has_note": {"arm": 0, "note": list(range(16))}},
             "every gate set: offset at its least, span at its most, and a note at its bound"),
            ({"head": 0xF1, "offset": (1 << 23) - 1,
              "span": None, "head.has_note": {"arm": 1, "note_len": 0}},
             "offset at its most, and bits no flag names kept"),
        ],
        "numbers of fewer bytes than their types in a layout written in turn, each under a gate "
        "or beside one: a signed number of three bytes, one of six low byte first, and a length "
        "of one byte the value states where what it measures is absent (docs/adr/0095, amendment "
        "of 2026-12-25). Each is held to its bytes where the value says it.",
        refused=[
            ({"head": 0, "offset": 1 << 23, "span": None,
              "head.has_note": {"arm": 1, "note_len": 0}}, VALUE_OUT_OF_RANGE,
             "offset one past the most of its three bytes"),
            ({"head": 0, "offset": -(1 << 23) - 1,
              "span": None, "head.has_note": {"arm": 1, "note_len": 0}},
             VALUE_OUT_OF_RANGE, "offset one below the least of its three bytes"),
            ({"head": 0, "offset": None,
              "span": 1 << 48,
              "head.has_note": {"arm": 1, "note_len": 0}}, VALUE_OUT_OF_RANGE,
             "span one past its six bytes, whose low six are zero"),
            ({"head": 0, "offset": None, "span": None,
              "head.has_note": {"arm": 1, "note_len": 256}}, VALUE_OUT_OF_RANGE,
             "a stated length past its byte, whose low byte says none"),
        ],
    ),
    "codec_tail": Fixture(
        [
            ({"msgId": 1, "status": 0, "payload": []}, "an empty tail: the header alone"),
            ({"msgId": 2, "status": 3, "payload": [10, 20, 30]}, "a tail of three bytes"),
            ({"msgId": 0xFF, "status": 0xFF, "payload": list(range(32))}, "a tail at its bound"),
        ]
    ),
    "codec_length_ref": Fixture(
        [
            ({"msgId": 1, "payload": []}, "an empty payload: its length is zero"),
            ({"msgId": 2, "payload": [0xAA]}, "the length is derived from the payload"),
            ({"msgId": 3, "payload": list(range(32))}, "a payload at its bound"),
        ]
    ),
    "codec_length_ref_named": Fixture(
        [
            ({"msgId": 1, "payload": []}, "an empty payload: its length is zero"),
            ({"msgId": 3, "payload": list(range(32))},
             "a payload at 32, the default of its named bound payload_max"),
        ],
        "a length-ref payload whose bound names the limit payload_max (docs/adr/0077, "
        "section 8): built with no limit, its bound is the 32 after the name.",
    ),
    "codec_vle_zint_u64": Fixture(
        [
            ({"value": 0}, "zero: one byte"),
            ({"value": 0x7F}, "the largest value of one byte"),
            ({"value": 0x80}, "the smallest value of two bytes"),
            ({"value": 0x3FFF}, "the largest value of two bytes"),
            ({"value": 0x4000}, "the smallest value of three bytes"),
            ({"value": (1 << 56) - 1}, "the largest value of eight bytes"),
            ({"value": 1 << 56}, "the smallest value of nine bytes"),
            ({"value": 1 << 63}, "bit 63 rides in the ninth byte's high bit"),
            ({"value": (1 << 64) - 1}, "the largest value: the ninth byte is all eight bits"),
        ]
    ),
    "codec_quic_varint_positions": Fixture(
        [
            ({"offset": 0, "payload": [], "items": [], "inner": {"seq": 0},
              "body": {"arm": "codec_variant_session_open", "body": {"version": 0x0102}}},
             "every integer in one byte; the open arm's tag is 1"),
            ({"offset": 151288809941952652, "payload": [0x5A] * 64,
              "items": [{"seq": 1}, {"seq": 2}, {"seq": 3}], "inner": {"seq": 0xBEEF},
              "body": {"arm": "codec_variant_session_close", "body": {"reason": 9}}},
             "RFC 9000 A.1's eight-byte offset, a length of 64 in two bytes, and the close "
             "arm's tag 0x4000 in four"),
            ({"offset": 494878333, "payload": [0x25] * 37, "items": [{"seq": 7}] * 4,
              "inner": {"seq": 1}, "body": {"tag": 15293, "body": {"reason": 1}}},
             "RFC 9000 A.1's four-byte offset, a list at its bound, and a tag no arm names in "
             "two bytes"),
            ({"offset": 15293, "payload": [1, 2, 3], "items": [{"seq": 0xFFFF}],
              "inner": {"seq": 2}, "body": {"tag": 63, "body": {"reason": 0}}},
             "RFC 9000 A.1's two-byte offset, and the largest tag of one byte"),
            ({"offset": (1 << 62) - 1, "payload": [0xFF] * 100, "items": [], "inner": {"seq": 3},
              "body": {"tag": 64, "body": {"reason": 2}}},
             "the largest offset: eight bytes of ones; a payload at its bound; the smallest "
             "tag of two bytes"),
        ],
        "a QUIC variable-length integer in each place a VLE may stand: a field the value "
        "presents, a byte length, a list's count, a body's encoded length and a variant's tag, "
        "each in the shortest of its four lengths. A 64-bit one holds 62 bits, so the encode "
        "refuses an offset past them.",
        [
            ({"offset": 1 << 62, "payload": [], "items": [], "inner": {"seq": 0},
              "body": {"arm": "codec_variant_session_open", "body": {"version": 1}}},
             VLE_WIDTH_OVERFLOW, "2^62: the first offset past the 62 bits of the encoding"),
            ({"offset": (1 << 64) - 1, "payload": [], "items": [], "inner": {"seq": 0},
              "body": {"arm": "codec_variant_session_open", "body": {"version": 1}}},
             VLE_WIDTH_OVERFLOW, "the largest value of the type"),
        ],
    ),
    "codec_zenoh_close": Fixture(
        [
            ({"reason": 0}, "reason zero"),
            ({"reason": 0xFF}, "reason at its largest"),
        ]
    ),
    "codec_zenoh_keep_alive": Fixture([({}, "a codec of no field writes nothing")]),
    "codec_zenoh_put": Fixture([({"payload": 0x5A}, "one byte")]),
    "codec_zenoh_del": Fixture([({}, "a codec of no field writes nothing")]),
    "codec_zenoh_decl_final": Fixture([({}, "a codec of no field writes nothing")]),
    "codec_zenoh_ext_unit": Fixture(
        [({}, "a codec of no field writes nothing")],
        "a codec of no field: its value states nothing and its frame is empty.",
    ),
    "codec_zenoh_frame": Fixture(
        [
            ({"sn": 0, "payload": []}, "sn zero and no payload"),
            ({"sn": 0x80, "payload": [0xDE, 0xAD]}, "a two-byte sn, then the tail"),
            ({"sn": (1 << 64) - 1, "payload": [1]}, "a nine-byte sn"),
        ]
    ),
    "codec_zenoh_fragment": Fixture(
        [
            ({"sn": 0x7F, "payload": [0xCA, 0xFE]}, "a one-byte sn, then the tail"),
            ({"sn": 0x4000, "payload": []}, "a three-byte sn and no payload"),
        ]
    ),
    "codec_qos_byte": Fixture(
        [
            ({"qos": 0x00}, "no flag set"),
            ({"qos": 0x5D}, "priority 5, reliable, congestion 1, express"),
            ({"qos": 0xFF}, "every bit set"),
        ]
    ),
    "codec_zenoh_locator": Fixture(
        [
            ({"locator": ""}, "empty text: its length is zero"),
            ({"locator": "tcp/127.0.0.1:7447"}, "the length is derived from the text"),
            ({"locator": "héllo"}, "the length counts the bytes of the UTF-8, not the characters"),
            ({"locator": "".join(chr(c) for c in ASCII) * 4 + "abcdefghijklmnopqrstuvwx"},
             "128 bytes of text: the length takes two VLE bytes"),
            ({"locator": "".join(chr(c) for c in ASCII) * 9 + "abcdefghijklmnopqrstu"},
             "text at its bound of 255 bytes, the u8 length upstream reads it with"),
        ]
    ),
    "codec_length_ref_dotted_basic": Fixture(
        [
            ({"carrier": 0x00, "payload": []}, "an empty payload: the length bits are zero"),
            ({"carrier": 0x21, "payload": [0xAA, 0xBB]}, "the length bits are derived, hdr kept"),
            ({"carrier": 0xF5, "payload": list(range(15))}, "a payload at its bound of fifteen"),
        ]
    ),
    "codec_declared_bounds_gated": Fixture(
        [
            ({"flags": 0x00, "name": None, "rest": []}, "G clear: no name and no length"),
            ({"flags": 0x01, "name": "abc", "rest": [1, 2]}, "a name and a tail at their bounds"),
            ({"flags": 0x01, "name": "", "rest": []}, "an empty name is still present"),
            ({"flags": 0xFE, "name": None, "rest": [9]}, "the bits the value presents are kept"),
        ]
    ),
    "codec_origin_leaf": Fixture(
        [
            ({"data": []}, "empty: its length is zero"),
            ({"data": list(range(16))}, "at its bound"),
        ],
        "one length-ref field: its length is derived from the bytes.",
    ),
    "codec_origin_scalar": Fixture(
        [({"value": 0}, "zero"), ({"value": 0xFF}, "at its largest")],
        "one byte.",
    ),
    "codec_chain_has_slice": Fixture(
        [
            ({"kind": 0, "bytes": []}, "a one-byte kind and no bytes"),
            ({"kind": 0xFFFF, "bytes": list(range(128))},
             "a three-byte kind; 128 bytes take a two-byte VLE length"),
        ],
        "a VLE kind and a VLE length of the bytes, derived from them.",
    ),
    "codec_chain_has_marker_slice": Fixture(
        [
            ({"kind": 4, "data": [1, 2, 3]}, "the size is derived from the data"),
            ({"kind": 0x80, "data": []}, "a two-byte kind and no data"),
        ],
        "a VLE kind and a VLE size of the data, derived from them.",
    ),
    "codec_chain_has_tagged_entry": Fixture(
        [
            ({"entry_type": 1, "ctl": 0x00, "body": 7}, "more clear"),
            ({"entry_type": 2, "ctl": 0x01, "body": 0xFF}, "more set: presented with the carrier"),
        ],
        "a flag set no gate reads is presented whole.",
    ),
    "codec_zenoh_value_slice": Fixture(
        [
            ({"kind": 0, "data": []}, "no data"),
            ({"kind": 0xFF, "data": list(range(16))}, "sixteen bytes of data"),
            ({"kind": 1, "data": list(range(200))}, "200 bytes: the length takes two VLE bytes"),
        ],
        "a kind, then bytes whose VLE length is derived from them.",
    ),
    "codec_ext_attachment": Fixture(
        [
            ({"body": []}, "an empty body"),
            ({"body": list(range(64))}, "a body at its bound"),
        ],
        "bytes whose one-byte length is derived from them.",
    ),
    "codec_ext_timestamp": Fixture(
        [
            ({"time": 0, "zid": []}, "time zero and no zid"),
            ({"time": 0x3FFF, "zid": list(range(16))}, "a two-byte time and a zid at its bound"),
        ],
        "a VLE time, then a zid whose length is derived from it.",
    ),
    "codec_ext_encoding_info": Fixture(
        [
            ({"combined_id": 0x00, "combined_id.has_schema": {"arm": 1, "schema_size": 0}},
             "no schema: the value states the size, zero"),
            ({"combined_id": 0x00, "combined_id.has_schema": {"arm": 1, "schema_size": 7}},
             "no schema: the size is what the value states"),
            ({"combined_id": 0x01, "combined_id.has_schema": {"arm": 0, "schema": [1, 2, 3]}},
             "a schema: has_schema and the size are derived from it"),
            ({"combined_id": 0x81, "combined_id.has_schema": {"arm": 0, "schema": []}},
             "an empty schema is present; the carrier takes two VLE bytes"),
        ],
        "a length stated where its gated content is absent is held with that content, on the "
        "side where it is not (R4b): arm 0 holds the schema, arm 1 the size.",
    ),
    "codec_present_if_length_ref": Fixture(
        [
            ({"flags": 0x00, "flags.has_payload": {"arm": 1, "payload_size": 0}},
             "no payload, a stated size of zero"),
            ({"flags": 0x00, "flags.has_payload": {"arm": 1, "payload_size": 9}},
             "no payload, a stated size of nine"),
            ({"flags": 0x01, "flags.has_payload": {"arm": 0, "payload": [5, 6]}},
             "a payload: the size and has_payload are derived"),
            ({"flags": 0x01, "flags.has_payload": {"arm": 0, "payload": list(range(32))}},
             "a payload at its bound"),
        ],
        "a length stated where its gated content is absent is held with that content, on the "
        "side where it is not (R4b): arm 0 holds the payload, arm 1 the size.",
    ),
    "codec_present_if_length_from": Fixture(
        [
            ({"flags": 0x00, "flags.has_ts": {"arm": 1, "ext_size": 0}},
             "no body, a stated size of zero"),
            ({"flags": 0x00, "flags.has_ts": {"arm": 1, "ext_size": 9}},
             "no body: the size is what the value states"),
            ({"flags": 0x01, "flags.has_ts": {"arm": 0, "ts": {"time": 42, "zid": [1, 2, 3, 4]}}},
             "a body: has_ts and the size are derived from the body's frame of six bytes"),
            ({"flags": 0xFF, "flags.has_ts": {"arm": 0, "ts": {"time": 0x4000, "zid": []}}},
             "a body of a three-byte VLE time and no zid: the size counts the frame, and the "
             "bits the value presents are kept"),
        ],
        "the encoded length of a body a gate decides is stated where the body is absent and "
        "held with it, on the side where it is not (R4b), as a length of bytes is: arm 0 "
        "holds the body, arm 1 the size.",
    ),
    "codec_present_if_disjunction": Fixture(
        [
            ({"flags": 0x00, "flags.wants_a || flags.wants_b": None},
             "neither flag: no seq, the frame is the carrier alone"),
            ({"flags": 0x01, "flags.wants_a || flags.wants_b": {"arm": 0, "seq": 0x1234}},
             "wants_a alone: arm 0"),
            ({"flags": 0x02, "flags.wants_a || flags.wants_b": {"arm": 1, "seq": 5}},
             "wants_b alone: arm 1"),
            ({"flags": 0x03, "flags.wants_a || flags.wants_b": {"arm": 2, "seq": 0xFFFF}},
             "both flags: arm 2"),
            ({"flags": 0xFC, "flags.wants_a || flags.wants_b": None},
             "the bits the value presents are kept beside the derived ones"),
        ],
        "a disjunction no other gate reads is a group (R4c): an arm for each assignment of its "
        "flags that satisfies it, the first flag the lowest bit, and the flags derived from it.",
    ),
    "codec_present_if_checked": Fixture(
        [
            ({"flags": 0x00, "seq": None, "trailer": None},
             "neither flag: no seq and no trailer, the frame is the carrier alone"),
            ({"flags": 0x01, "seq": 0x1234, "trailer": 0x07},
             "seq sets has_seq, so the trailer is there by has_seq"),
            ({"flags": 0x02, "seq": None, "trailer": 0xFF},
             "wants_trailer alone: the trailer is there without seq"),
            ({"flags": 0x03, "seq": 0x0000, "trailer": 0x00},
             "both flags: seq and the trailer, each zero and still present"),
            ({"flags": 0xFC, "seq": None, "trailer": None},
             "the bits the value presents beside the two flags are kept"),
        ],
        "a disjunction one of whose flags another gate reads is a check and not a group: "
        "has_seq is derived from seq, wants_trailer is the value's own, and the trailer is "
        "there exactly where either is set; the encode refuses a value whose trailer says "
        "otherwise (docs/adr/0065 §2).",
        [
            ({"flags": 0x00, "seq": None, "trailer": 0x05}, PRESENT_IF_MISMATCH,
             "the trailer given where neither flag is set"),
            ({"flags": 0x00, "seq": 0x0102, "trailer": None}, PRESENT_IF_MISMATCH,
             "the trailer left out where seq sets has_seq, the value's own has_seq bit clear"),
            ({"flags": 0x02, "seq": None, "trailer": None}, PRESENT_IF_MISMATCH,
             "the trailer left out where wants_trailer is set"),
            ({"flags": 0x01, "seq": None, "trailer": 0x09}, PRESENT_IF_MISMATCH,
             "the trailer given where the value's own has_seq bit is set and no seq derives it"),
        ],
    ),
    "codec_zenoh_wireexpr": Fixture(
        [
            ({"id": 5, "suffix": None}, "N clear: the id alone", {"N": 0}),
            ({"id": 0x80, "suffix": "a/b"}, "N set: the suffix and its length follow",
             {"N": 1}),
            ({"id": 1, "suffix": ""}, "an empty suffix is present", {"N": 1}),
        ],
        "the parent hands N, which the value says: a suffix is there exactly where N is set.",
    ),
    "codec_zenoh_decl_kexpr": Fixture(
        [
            ({"id": 3, "wireexpr": {"id": 7, "suffix": None}},
             "N clear, handed on: the key expression is its id alone", {"N": 0}),
            ({"id": 0x80, "wireexpr": {"id": 1, "suffix": "a/b"}},
             "N set, handed on: the suffix follows the id", {"N": 1}),
        ],
        "the body hands its own input N to the key expression it embeds, which says it.",
    ),
    "codec_zenoh_decl_subscriber": Fixture(
        [
            ({"id": 0, "wireexpr": {"id": 0, "suffix": None}},
             "N clear: an id and a bare key expression", {"N": 0}),
            ({"id": 0x4000, "wireexpr": {"id": 2, "suffix": "x"}},
             "N set: a three-byte id, the key expression with its suffix", {"N": 1}),
        ],
        "the body hands its own input N to the key expression it embeds.",
    ),
    "codec_zenoh_decl_token": Fixture(
        [
            ({"id": 9, "wireexpr": {"id": 4, "suffix": None}}, "N clear", {"N": 0}),
            ({"id": 9, "wireexpr": {"id": 4, "suffix": ""}},
             "N set: an empty suffix is still present", {"N": 1}),
        ],
        "the body hands its own input N to the key expression it embeds.",
    ),
    "codec_zenoh_decl_queryable": Fixture(
        [
            ({"id": 1, "wireexpr": {"id": 5, "suffix": None}, "Z": None},
             "N and Z clear: no suffix, no extension", {"N": 0, "Z": 0}),
            ({"id": 1, "wireexpr": {"id": 5, "suffix": "q"},
              "Z": {"arm": 0, "ext_type": 0x21, "ext_value": 0x0301}},
             "N and Z set: the suffix, then the extension", {"N": 1, "Z": 1}),
            ({"id": 2, "wireexpr": {"id": 6, "suffix": None},
              "Z": {"arm": 0, "ext_type": 0x21, "ext_value": 1}},
             "Z set alone: the extension without a suffix", {"N": 0, "Z": 1}),
        ],
        "N is handed on to the key expression; Z, the body's own input, gates the extension.",
    ),
    "codec_zenoh_interest_body": Fixture(
        [
            ({"header": 0x01, "keyexpr": None},
             "not restricted: the flags byte alone, N its own"),
            ({"header": 0x3F, "keyexpr": {"id": 3, "suffix": "k/*"}},
             "restricted, the key expression says N: bit 5 is what it says"),
            ({"header": 0x12, "keyexpr": {"id": 8, "suffix": None}},
             "restricted, the key expression says N clear: bit 5 stays clear"),
        ],
        "the flags byte's N is the key expression's input: derived from the key expression "
        "where the body holds one, the value's own where it does not.",
    ),
    "codec_zenoh_value_zbuf": Fixture(
        [
            ({"after_shm": {"arm": 1, "value": [1, 2, 3]}},
             "after_shm clear: the value and its length", {"after_shm": 0}),
            ({"after_shm": {"arm": 0, "value_len": 7, "encoding": 3,
                            "slices": [{"kind": 1, "data": [9]}, {"kind": 2, "data": []}]}},
             "after_shm set: the stated length, the encoding and two slices, counted",
             {"after_shm": 1}),
            ({"after_shm": {"arm": 0, "value_len": 0, "encoding": 0, "slices": []}},
             "after_shm set and no slice: the count is zero", {"after_shm": 1}),
        ],
        "a group one flag input decides, one side holding a list of slices.",
    ),
    "codec_zenoh_value_entry": Fixture(
        [
            ({"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                "after_shm": {"arm": 1, "value": [5]}}}},
             "the zbuf arm, handed after_shm clear by the entry", {"after_shm": 0}),
            ({"header": 0xC3, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                "after_shm": {"arm": 0, "value_len": 1, "encoding": 2,
                              "slices": [{"kind": 0, "data": [1, 2]}]}}}},
             "the zbuf arm, handed after_shm set, Z the value's own", {"after_shm": 1}),
            ({"header": 0x21, "body": {"arm": "codec_zenoh_ext_zint", "body": {"value": 4}}},
             "the zint arm, which takes no input", {"after_shm": 1}),
        ],
        "an arm handed the entry's own input, as an embedded body is.",
    ),
    "codec_zenoh_interest": Fixture(
        [
            ({"header": 0x19, "id": 1, "header.CURRENT || header.FUTURE": None,
              "extensions": None},
             "final: neither flag, so no body"),
            ({"header": 0x39, "id": 2,
              "header.CURRENT || header.FUTURE": {"arm": 0, "body": {"header": 0x01,
                                                                    "keyexpr": None}},
              "extensions": None},
             "CURRENT alone: the body, not restricted"),
            ({"header": 0x59, "id": 0x80,
              "header.CURRENT || header.FUTURE": {"arm": 1, "body": {
                  "header": 0x3F, "keyexpr": {"id": 3, "suffix": "k/*"}}},
              "extensions": None},
             "FUTURE alone: a restricted body with its key expression"),
            ({"header": 0xF9, "id": 3,
              "header.CURRENT || header.FUTURE": {"arm": 2, "body": {"header": 0x02,
                                                                    "keyexpr": None}},
              "extensions": [{"header": 0x01, "body": {"arm": "codec_zenoh_ext_unit",
                                                       "body": {}}}]},
             "both flags and Z: the body, then one extension"),
        ],
        "a body a disjunction of two flags decides, each arm setting the flags it names.",
    ),
    "codec_dma_aligned_basic": Fixture(
        [
            ({"msg_id": 0x01, "reserved": 0x00, "aligned_payload": list(b"HELLO")},
             "the document's own oracle: 30 zero bytes, then the payload at byte 32"),
            ({"msg_id": 0xFF, "reserved": 0x7E, "aligned_payload": []},
             "no payload: the frame ends at the aligned byte"),
            ({"msg_id": 2, "reserved": 3, "aligned_payload": list(range(64))},
             "a payload at its bound"),
        ],
        "a field aligned to a DMA burst starts at its declared byte, zeros before it.",
    ),
    "codec_repeat_unconditional_count": Fixture(
        [
            ({"options": 0x01, "options.H": {"arm": 0, "links": [{"seq": 1}, {"seq": 2}],
                                             "weights": [{"seq": 0x10}, {"seq": 0x20}]}},
             "H set: the links and the weights, two of each, one count"),
            ({"options": 0x00, "options.H": {"arm": 1, "links": [{"seq": 3}]}},
             "H clear: the links alone"),
            ({"options": 0x01, "options.H": {"arm": 0, "links": [], "weights": []}},
             "H set and no entry: both lists empty, the count zero"),
        ],
        "two lists of one count (R5): the gated one held with the other, of one length.",
    ),
    "codec_chain_flag_carrier": Fixture(
        [
            ({"head": 0x00, "entries": {"start": {"wide": 0},
                                        "entries": [flag_entry(1, 5, 0, True),
                                                    flag_entry(2, 6, 0, False)]}},
             "the start clear: every entry short, W derived clear"),
            ({"head": 0x01, "entries": {"start": {"wide": 1},
                                        "entries": [flag_entry(3, 0x1234, 1, False)]}},
             "the start set: the entry long, W derived set"),
        ],
        "a flag bound to every entry of a chain is its law's start (R8, Uniform).",
    ),
    "codec_chain_flag_forward": Fixture(
        [
            ({"head": 0x01, "entries": {"start": {"wide": 1},
                                        "entries": [flag_entry(1, 0x0102, 1, False)]}},
             "the codec's own input handed on: the start says it", {"wide": 1}),
            ({"head": 0x01, "entries": {"start": {"wide": 0},
                                        "entries": [flag_entry(1, 9, 0, True),
                                                    flag_entry(2, 8, 0, False)]}},
             "the input clear, two short entries", {"wide": 0}),
            ({"head": 0x00, "entries": None},
             "no chain: E clear, and the value says nothing of the input", {"wide": 1}),
        ],
        "the codec's own input bound to every entry: the list's start says it.",
    ),
    "codec_repeat_flag_carrier": Fixture(
        [
            ({"head": 0x01, "entries": {"start": {"wide": 1},
                                        "entries": [flag_entry(1, 0x10, 1, False),
                                                    flag_entry(2, 0x20, 1, False)]}},
             "two long entries, counted"),
            ({"head": 0x00, "entries": {"start": {"wide": 0}, "entries": []}},
             "no entry: the start is the value's, W clear"),
            ({"head": 0x01, "entries": {"start": {"wide": 1}, "entries": []}},
             "no entry and the start set: W follows the start, not the entries"),
        ],
        "a counted list's law: its start is the value's even where it holds no entry.",
    ),
    "codec_repeat_flag_gated": Fixture(
        [
            ({"head": 0x03, "entries": {"start": {"wide": 1},
                                        "entries": [flag_entry(1, 7, 1, False)]}},
             "L set by the list, W by its start"),
            ({"head": 0x00, "entries": None}, "no list: L clear, W the value's own"),
            ({"head": 0x01, "entries": None}, "no list and W set: nothing derives it"),
        ],
        "a gated list's law: the bound flag is its start where the list is there.",
    ),
    "codec_repeat_flag_group": Fixture(
        [
            ({"head": 0x02, "head.L": {"arm": 0, "level": 7, "entries": {
                "start": {"wide": 0},
                "entries": [flag_entry(1, 5, 0, False), flag_entry(2, 6, 0, False)]}}},
             "L set by the arm that holds the list, W clear by its start: two short entries"),
            ({"head": 0x03, "head.L": {"arm": 0, "level": 0, "entries": {
                "start": {"wide": 1}, "entries": [flag_entry(3, 0x1234, 1, False)]}}},
             "the start set: the entry long, W derived set"),
            ({"head": 0x03, "head.L": {"arm": 0, "level": 0xFF, "entries": {
                "start": {"wide": 1}, "entries": []}}},
             "no entry and the start set: W follows the start, not the entries"),
            ({"head": 0x02, "head.L": {"arm": 0, "level": 1, "entries": {
                "start": {"wide": 0}, "entries": []}}},
             "no entry and the start clear: the count zero, W clear"),
            ({"head": 0x00, "head.L": {"arm": 1, "note": 9}},
             "the arm of note: L clear, no list, W the value's own and clear"),
            ({"head": 0x01, "head.L": {"arm": 1, "note": 0xFF}},
             "the arm of note and W set: no list derives W, so the value's bit is kept"),
            ({"head": 0xFE, "head.L": {"arm": 0, "level": 2, "entries": {
                "start": {"wide": 0}, "entries": [flag_entry(4, 0x7F, 0, False)]}}},
             "the bits beside W and L are kept"),
        ],
        "a list held to its law on one side of a gate (docs/adr/0065 §6 R4b, R8): the arm "
        "where L is set holds level and the list, whose start is W; the other holds note, "
        "and there W is the value's own.",
    ),
    "codec_repeat_flag_forward_group": Fixture(
        [
            ({"head": 0x01, "head.L": {"arm": 0, "entries": {
                "start": {"wide": 0},
                "entries": [flag_entry(1, 5, 0, False), flag_entry(2, 6, 0, False)]}}},
             "L set by the arm that holds the list, its start the input handed clear: two "
             "short entries", {"wide": 0}),
            ({"head": 0x01, "head.L": {"arm": 0, "entries": {
                "start": {"wide": 1}, "entries": [flag_entry(3, 0x1234, 1, False)]}}},
             "the input handed set: the start says it, the entry long", {"wide": 1}),
            ({"head": 0x01, "head.L": {"arm": 0, "entries": {
                "start": {"wide": 1}, "entries": []}}},
             "no entry and the input set: the start says it, not the entries", {"wide": 1}),
            ({"head": 0x01, "head.L": {"arm": 0, "entries": {
                "start": {"wide": 0}, "entries": []}}},
             "no entry and the input clear: the count zero", {"wide": 0}),
            ({"head": 0x00, "head.L": {"arm": 1, "note": 9}},
             "the arm of note: L clear, the value says nothing of the input, handed clear",
             {"wide": 0}),
            ({"head": 0x00, "head.L": {"arm": 1, "note": 0xFF}},
             "the arm of note says nothing of the input, handed set", {"wide": 1}),
            ({"head": 0xFF, "head.L": {"arm": 0, "entries": {
                "start": {"wide": 1}, "entries": [flag_entry(4, 0x7F, 1, False)]}}},
             "the bits beside L are kept, L set by the arm", {"wide": 1}),
            ({"head": 0xFE, "head.L": {"arm": 1, "note": 0}},
             "the bits beside L are kept, L clear by the arm of note", {"wide": 0}),
        ],
        "a list on one side of a gate held to the law its entries say the codec's own input "
        "by (docs/adr/0065 §6 R4b, R8): the arm where L is set holds the list, whose start "
        "says wide; the other holds note, and there the value says nothing of wide.",
    ),
    "codec_repeat_flag_aligned_group": Fixture(
        [
            ({"head": 0x02, "head.H": {"arm": 0, "links": [{"seq": 1}, {"seq": 2}],
                                       "weights": {"start": {"wide": 0}, "entries": [
                                           flag_entry(1, 5, 0, False),
                                           flag_entry(2, 6, 0, False)]}}},
             "H set: two links and two short weights, one count, W clear by the start"),
            ({"head": 0x03, "head.H": {"arm": 0, "links": [{"seq": 0x1234}],
                                       "weights": {"start": {"wide": 1}, "entries": [
                                           flag_entry(3, 0xABCD, 1, False)]}}},
             "the start set: the weight long, W derived set"),
            ({"head": 0x03, "head.H": {"arm": 0, "links": [],
                                       "weights": {"start": {"wide": 1}, "entries": []}}},
             "no entry and the start set: W follows the start, not the entries"),
            ({"head": 0x02, "head.H": {"arm": 0, "links": [],
                                       "weights": {"start": {"wide": 0}, "entries": []}}},
             "no entry and the start clear: the count zero, W clear"),
            ({"head": 0x00, "head.H": {"arm": 1, "links": [{"seq": 7}]}},
             "H clear: the links alone, W the value's own and clear"),
            ({"head": 0x01, "head.H": {"arm": 1, "links": []}},
             "H clear and W set: no weights derive W, so the value's bit is kept"),
            ({"head": 0xFE, "head.H": {"arm": 0, "links": [{"seq": 9}],
                                       "weights": {"start": {"wide": 0}, "entries": [
                                           flag_entry(4, 0x7F, 0, False)]}}},
             "the bits beside W and H are kept, H set by the arm"),
            ({"head": 0xFD, "head.H": {"arm": 1, "links": [{"seq": 3}, {"seq": 4}]}},
             "the bits beside W and H are kept, W the value's own and set, H clear"),
        ],
        "two lists of one count, the gated one held to its law (docs/adr/0065 §6 R5, R8): "
        "the arm where H is set holds the links and the weights, whose start is W; the other "
        "holds the links alone, and there W is the value's own.",
    ),
    "codec_repeat_flag_aligned_always": Fixture(
        [
            ({"head": 0x02, "head.H": {"arm": 0,
                                       "links": {"start": {"wide": 0}, "entries": [
                                           flag_entry(1, 5, 0, False),
                                           flag_entry(2, 6, 0, False)]},
                                       "weights": [{"seq": 1}, {"seq": 2}]}},
             "H set: two short links and two weights, one count, W clear by the start"),
            ({"head": 0x03, "head.H": {"arm": 0,
                                       "links": {"start": {"wide": 1}, "entries": [
                                           flag_entry(3, 0xABCD, 1, False)]},
                                       "weights": [{"seq": 0x1234}]}},
             "the start set: the link long, W derived set"),
            ({"head": 0x03, "head.H": {"arm": 0,
                                       "links": {"start": {"wide": 1}, "entries": []},
                                       "weights": []}},
             "no entry and the start set: W follows the start, not the entries"),
            ({"head": 0x00, "head.H": {"arm": 1,
                                       "links": {"start": {"wide": 0}, "entries": [
                                           flag_entry(4, 7, 0, False)]}}},
             "H clear: the links alone, W still derived from their start"),
            ({"head": 0x01, "head.H": {"arm": 1,
                                       "links": {"start": {"wide": 1}, "entries": [
                                           flag_entry(5, 0x0102, 1, False),
                                           flag_entry(6, 0x0304, 1, False)]}}},
             "H clear and the start set: the links alone and long, W derived set"),
            ({"head": 0x01, "head.H": {"arm": 1,
                                       "links": {"start": {"wide": 1}, "entries": []}}},
             "H clear and no entry: W follows the start of the links in this arm too"),
            ({"head": 0xFE, "head.H": {"arm": 0,
                                       "links": {"start": {"wide": 0}, "entries": [
                                           flag_entry(7, 0x7F, 0, False)]},
                                       "weights": [{"seq": 9}]}},
             "the bits beside W and H are kept, H set by the arm"),
            ({"head": 0xFD, "head.H": {"arm": 1,
                                       "links": {"start": {"wide": 1}, "entries": [
                                           flag_entry(8, 0xFFFF, 1, False)]}}},
             "the bits beside W and H are kept, W by the start and H clear by the arm"),
        ],
        "two lists of one count, the one always there held to its law (docs/adr/0065 §6 R5, "
        "R8): each arm holds the links, whose start is W whichever arm the value holds; the "
        "arm where H is set holds the weights beside them, of one count.",
    ),
    "codec_chain_prev_carrier": Fixture(
        [
            ({"head": 0x00, "entries": {"start": {"tagged": 0}, "entries": [
                prev_entry(4, 1, 0, None, True), prev_entry(2, 0x0203, 1, None, False)]}},
             "after an entry of kind 4 the next is handed after_marker set"),
            ({"head": 0x01, "entries": {"start": {"tagged": 1}, "entries": [
                prev_entry(1, 5, 0, 9, False)]}},
             "the start sets tagged, so the entry has its tag; the first is never after"),
        ],
        "two laws run together: tagged from the start (T), after_marker from the entry before.",
    ),
    "codec_chain_prev_gated": Fixture(
        [
            ({"head": 0x03, "entries": {"start": {"tagged": 1}, "entries": [
                prev_entry(4, 1, 0, 1, True), prev_entry(4, 0x0506, 1, 2, True),
                prev_entry(1, 7, 1, 3, False)]}},
             "two of kind 4 in a row: each entry after one is handed after_marker"),
            ({"head": 0x00, "entries": None}, "no chain: E clear, T the value's own"),
        ],
        "the kind is the whole header less the chain's own Z.",
    ),
    "codec_chain_prev_tail": Fixture(
        [
            ({"head": 0x00, "entries": {"start": {"tagged": 0}, "entries": [
                prev_entry(4, 1, 0, None, False), prev_entry(5, 2, 1, None, False)]}},
             "a chain read to the end: Z is each entry's own"),
        ],
        "the entry before's kind, in a chain that ends with the frame.",
    ),
    "codec_chain_prev_tail_gated": Fixture(
        [
            ({"head": 0x02, "entries": {"start": {"tagged": 0}, "entries": [
                prev_entry(4, 9, 0, None, False)]}},
             "one entry: E set by the chain"),
            ({"head": 0x00, "entries": None}, "no chain"),
        ],
        "a gated chain read to the end, its law as an ungated one's.",
    ),
    "codec_zenoh_query_value": Fixture(
        [
            ({"exts": {"start": {}, "entries": [
                {"header": 0x84, "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 0, "value_len": 1, "encoding": 2,
                                  "slices": [{"kind": 0, "data": [1]}]}}}}]}},
             "the shared-memory marker (kind 4), then a zbuf handed after_shm"),
            ({"exts": {"start": {}, "entries": [
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}}]}},
             "a zbuf first: nothing before it, so its value inline"),
        ],
        "a law with no start: each entry is handed whether the one before is the marker.",
    ),
    "codec_admission_query": Fixture(
        [
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0x84, "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 0, "value_len": 1, "encoding": 2,
                                  "slices": [{"kind": 0, "data": [1]}]}}}}]},
              "trailer": 9},
             "the marker, then the value handed after_shm: both known, both shown"),
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}}]},
              "trailer": 9},
             "the value first: nothing before it, so its value inline, shown"),
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0xC3, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}},
                {"header": 0x21, "body": {"arm": "codec_zenoh_ext_zint", "body": {"value": 4}}}]},
              "trailer": 9},
             "a kind the chain does not know, unmarked: read past and not shown"),
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0xC3, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}},
                {"header": 0x31, "body": {"arm": "codec_zenoh_ext_zint", "body": {"value": 4}}}]},
              "trailer": 9},
             "a kind the chain does not know, marked mandatory: the participant refuses the "
             "frame there"),
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0xC3, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}},
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [8]}}}}]},
              "trailer": 9},
             "a second value, whose repeat is refused: the participant refuses the frame there"),
            ({"kind": 7, "exts": {"start": {}, "entries": [
                {"header": 0x94, "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
                {"header": 0x43, "body": {"arm": "codec_zenoh_value_zbuf", "body": {
                    "after_shm": {"arm": 1, "value": [7]}}}}]},
              "trailer": 9},
             "the marker marked mandatory, where its identity states it is not: no marker, so "
             "the value after it is inline, and an identity the chain does not know, so the "
             "participant refuses the frame there"),
        ],
        "a chain that states which entries it admits and carries whether the entry before is "
        "the marker: the decode reads every frame whole, and each case says what a "
        "participant's read shows of it.",
    ),
    "codec_admission_source_info": Fixture(
        [
            ({"ext_size": 2, "zid": 7, "sn": 2}, "a size, a zenoh id and a sequence number"),
        ],
        "the codec the push's chain reads the body of the source information by: a VLE size, a "
        "byte and a VLE sequence number.",
    ),
    "codec_admission_source_info_zid": Fixture(
        [
            ({"ext_size": 2, "zid": 7}, "a size and a zenoh id"),
        ],
        "the codec the push's audit set reads that body by: a VLE size and a byte, so a body "
        "that holds a sequence number after them is left partly unread.",
    ),
    "codec_admission_target": Fixture(
        [
            ({"target": "bestMatching"}, "the first variant"),
            ({"target": "allComplete"}, "the last variant"),
        ],
        "the codec the request's chain reads the body of the target by: a byte of a closed "
        "enum, so a byte no variant declares is a body the codec refuses.",
    ),
    "codec_admission_push": Fixture(
        [
            ({"kind": 1, "extensions": [ext_zbuf(0x01, [0, 0], True),
                                        ext_zbuf(0x03, [7, 2], False)], "trailer": 9},
             "a timestamp and the source information, each body read whole by its document's "
             "codec; the audit set reads the second by a codec that leaves its sequence "
             "number unread, which it refuses"),
            ({"kind": 1, "extensions": [ext_zbuf(0x03, [7], False)], "trailer": 9},
             "the source information with no sequence number: the document's codec refuses "
             "the body, and the audit set's reads it whole"),
            ({"kind": 1, "extensions": [ext_unit(0x12, True), ext_unit(0x15, False)],
              "trailer": 9},
             "the shared-memory marker, known under a feature and marked mandatory as its "
             "identity states, then a kind the chain does not know, marked mandatory: "
             "refused, but by the lenient set, which reads it past"),
            ({"kind": 1, "extensions": [ext_reserved(0x06, True), ext_zbuf(0x01, [0, 0], False)],
              "trailer": 9},
             "an entry of the reserved encoding 0b11, unmarked: read past, but by the strict "
             "set, which refuses it"),
            ({"kind": 1, "extensions": [ext_reserved(0x16, False)], "trailer": 9},
             "the reserved encoding on an entry marked mandatory: the strict set refuses it as "
             "reserved, which it judges first, and the document's rule as an unknown "
             "mandatory entry"),
            ({"kind": 1, "extensions": [ext_zbuf(0x03, [7, 2], True),
                                        ext_zbuf(0x03, [8, 3], False)], "trailer": 9},
             "a second source information, whose repeat is refused; the audit set refuses the "
             "first already, for the byte its codec leaves unread"),
            ({"kind": 1, "extensions": [ext_unit(0x02, True), ext_zbuf(0x01, [0, 0], True),
                                        ext_zbuf(0x01, [1, 0], False)], "trailer": 9},
             "the marker unmarked, where its identity states it mandatory: a kind the chain "
             "does not know, read past; then two timestamps, the view keeping the last"),
            ({"kind": 1, "extensions": [ext_reserved(0x06, True), ext_unit(0x15, False)],
              "trailer": 9},
             "the reserved encoding, then a kind the chain does not know, marked mandatory: "
             "each set refuses the first entry it refuses, the strict set the first, the "
             "document's rule the second"),
        ],
        "a chain that reserves a value, reads two bodies by codecs of their own and knows one "
        "identity under a build feature, judged by the document's rule and by each of its "
        "sets.",
    ),
    "codec_admission_request": Fixture(
        [
            ({"id": 1, "extensions": [ext_zint(0x01, 4, True), ext_zint(0x14, 1, False)],
              "push": PUSH_ADMITTED},
             "a known kind, then the target, marked mandatory as its identity states and read "
             "by the target's codec, which the view keeps; the push after it admitted"),
            ({"id": 1, "extensions": [ext_zint(0x14, 3, False)], "push": PUSH_ADMITTED},
             "a target of 3, which no variant of its enum declares: the target's codec refuses "
             "the body by every set"),
            ({"id": 1, "extensions": [ext_zint(0x01, 4, False)],
              "push": {"kind": 1, "extensions": [ext_unit(0x15, False)], "trailer": 9}},
             "the push holds a kind its chain does not know, marked mandatory: the read of the "
             "request refuses it there, but by the request's lenient set, which judges the "
             "push's chain too"),
            ({"id": 1, "extensions": [ext_zint(0x01, 4, False)],
              "push": {"kind": 1, "extensions": [ext_reserved(0x06, False)], "trailer": 9}},
             "the push holds an entry of the reserved encoding: the request's strict set "
             "refuses it, and the document's rule, which is the push's own there, reads it"),
            ({"id": 1, "extensions": [ext_reserved(0x06, True), ext_zint(0x14, 1, False)],
              "push": PUSH_ADMITTED},
             "the request's own chain holds an entry of the reserved encoding, unmarked: "
             "refused by the document's rule, as the chain's own rule refuses it, and by the "
             "strict set, and read past by the lenient set, which says it reads one"),
            ({"id": 1, "extensions": [ext_reserved(0x16, False)], "push": PUSH_ADMITTED},
             "the reserved encoding on an entry of the request's chain marked mandatory: "
             "refused as reserved, which is judged first, by the document's rule and by the "
             "strict set"),
            ({"id": 1, "extensions": [ext_unit(0x17, False)], "push": PUSH_ADMITTED},
             "the request's own chain holds a kind it does not know, marked mandatory: refused "
             "before the push is read, but by the lenient set"),
            ({"id": 1, "extensions": [ext_zint(0x11, 5, True), ext_zint(0x14, 1, False)],
              "push": PUSH_ADMITTED},
             "the QoS kind marked mandatory, where its identity states it is not: an unknown "
             "mandatory entry, whose identity, whole, holds the mark"),
            ({"id": 1, "extensions": [ext_zint(0x04, 3, True), ext_zint(0x14, 1, False)],
              "push": PUSH_ADMITTED},
             "the target unmarked, where its identity states it mandatory, its body outside "
             "its enum: read past, its body unread and kept nowhere; the marked one after it "
             "kept"),
        ],
        "a chain whose known identity reads its body by a codec of its own, before a push "
        "whose chain the read judges by the same set: a set the request names judges the "
        "push's chain too, and the push's own sets are not the request's.",
    ),
    "codec_admission_told_apart": Fixture(
        [
            ({"header": 0x01, "extensions.has(0x12)": {
                "arm": 1, "extensions": None, "narrow": 7}},
             "no chain, so no entry shown or kept"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 1, "extensions": [ext_zint(0x01, 5, False)], "narrow": 7}},
             "a chain without the marker, held whole: the number kept"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [], "place": 0}, "wide": 9}},
             "the marker alone: the one entry, shown and kept"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_zint(0x01, 5, False)], "place": 0},
                "wide": 9}},
             "the marker first: at 0, the number at 1"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_zint(0x01, 5, True)], "place": 1},
                "wide": 9}},
             "the marker last: at 1, the number at 0"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_zint(0x01, 5, True),
                                                  ext_zint(0x01, 6, False)], "place": 1},
                "wide": 9}},
             "the marker between two numbers: at 1, and the last number kept, at 2"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_unit(0x12, False)], "place": 0},
                "wide": 9}},
             "the marker twice: the arm places the first, and the last is kept, at 1"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_zint(0x03, 5, True)], "place": 1},
                "wide": 9}},
             "a kind the chain does not know, unmarked: read past, not shown, and counted "
             "before the marker"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_unit(0x13, False)], "place": 0},
                "wide": 9}},
             "a kind the chain does not know, marked mandatory, after the marker: the "
             "participant refuses the frame at the second entry"),
            ({"header": 0x81, "extensions.has(0x12)": {
                "arm": 1, "extensions": [ext_zint(0x01, 5, True), ext_unit(0x13, False)],
                "narrow": 7}},
             "the same in a chain without the marker"),
        ],
        "a chain that states which entries it admits, in the arms of the group its own entry "
        "decides: held as the marker's place among the others, whole, or not at all, and its "
        "entries answered alike.",
    ),
    "codec_admission_beside": Fixture(
        [
            ({"header": 0x01, "header.E": None}, "E clear: neither the chain nor the trailer"),
            ({"header": 0x81, "header.E": {
                "arm": 0, "extensions": [ext_zint(0x01, 5, True), ext_unit(0x12, False)],
                "trailer": 7}},
             "a number and the marker, each shown and kept"),
            ({"header": 0x81, "header.E": {
                "arm": 0, "extensions": [ext_zint(0x03, 5, True), ext_zint(0x01, 6, False)],
                "trailer": 7}},
             "a kind the chain does not know, unmarked, read past; then the number kept, at 1"),
            ({"header": 0x81, "header.E": {
                "arm": 0, "extensions": [ext_unit(0x12, True), ext_unit(0x13, False)],
                "trailer": 7}},
             "a kind the chain does not know, marked mandatory: the participant refuses the "
             "frame at the second entry"),
        ],
        "a chain that states which entries it admits and a field, in the one arm the header's "
        "flag decides.",
    ),
    "codec_chain_placed": Fixture(
        [
            ({"header": 0x83, "extensions": {"ext_three": {"header": 0x83, "value": 3},
                                             "ext_one": {"header": 0x81, "value": 1},
                                             "ext_two": {"header": 0x02, "value": 2},
                                             PLACED_FORWARDED: []}, "trailer": 9},
             "every place filled: written in the order the document knows the identities, "
             "not of their values"),
            ({"header": 0x83, "extensions": {"ext_three": None,
                                             "ext_one": {"header": 0x81, "value": 1},
                                             "ext_two": None,
                                             PLACED_FORWARDED: [{"header": 0x05, "value": 5}]},
              "trailer": 9},
             "one place, and an entry forwarded after it"),
            ({"header": 0x83, "extensions": {"ext_three": None, "ext_one": None,
                                             "ext_two": None,
                                             PLACED_FORWARDED: [{"header": 0x05, "value": 5}]},
              "trailer": 9},
             "no place, an entry forwarded"),
            ({"header": 0x03, "extensions": None, "trailer": 9},
             "nothing placed or forwarded: no chain, and the header's Z clear"),
        ],
        "a chain whose parts are placed by identity: the places in the order the document "
        "states the identities, then the forwarded entries, the flag that ends the chain set "
        "by each entry's place.",
    ),
    "codec_chain_has_envelope": Fixture(
        [
            ({"header": 0x80, "extensions.has(0x2)": {
                "arm": 0, "extensions": [ext_zbuf(2, [1, 2], False)],
                "slices": [{"kind": 4, "bytes": [7]}]}},
             "an entry of kind 2: the slices, counted; E set by the chain"),
            ({"header": 0x80, "extensions.has(0x2)": {
                "arm": 0, "extensions": [ext_unit(1, True), ext_zbuf(2, [], False)],
                "slices": []}},
             "kind 2 second in the chain, no slice"),
            ({"header": 0x00, "extensions.has(0x2)": {
                "arm": 1, "extensions": None, "payload": [9]}},
             "no chain: E clear, the payload and its length"),
            ({"header": 0x80, "extensions.has(0x2)": {
                "arm": 1, "extensions": [ext_unit(1, False)], "payload": []}},
             "a chain with no entry of kind 2: the payload"),
        ],
        "the fields a chain's kind 2 decides, the chain in each arm: an entry with content.",
    ),
    "codec_chain_has_marker": Fixture(
        [
            ({"header": 0x80, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [], "place": 0},
                "slices": [{"kind": 4, "data": [1]}]}},
             "the marker alone: derived from its kind, its Z clear as the last"),
            ({"header": 0x80, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_zint(1, 5, True)], "place": 1},
                "slices": []}},
             "the marker second, after a zint"),
            ({"header": 0x80, "extensions.has(0x12)": {
                "arm": 0, "extensions": {"rest": [ext_unit(3, False)], "place": 0},
                "slices": []}},
             "the marker first: the chain sets its Z, another entry following"),
            ({"header": 0x00, "extensions.has(0x12)": {
                "arm": 1, "extensions": None, "payload": [1, 2]}},
             "no chain: the payload"),
        ],
        "a bare marker (kind 0x12: id 2, M set, unit) is held as its place among the others.",
    ),
    "codec_chain_has_tagged": Fixture(
        [
            ({"header": 0x00, "entries.has(0x7) || entries.has(0x9) || header.wide": {
                "arm": 7, "entries": [{"entry_type": 1, "ctl": 0, "body": 5}],
                "checksum": 0x1234}},
             "no kind 7 or 9 and not wide: the checksum alone"),
            ({"header": 0x00, "entries.has(0x7) || entries.has(0x9) || header.wide": {
                "arm": 4, "entries": [{"entry_type": 7, "ctl": 1, "body": 1},
                                      {"entry_type": 1, "ctl": 0, "body": 2}],
                "priority": 3, "checksum": 0xABCD}},
             "kind 7: the priority and the checksum"),
            ({"header": 0x00, "entries.has(0x7) || entries.has(0x9) || header.wide": {
                "arm": 5, "entries": [{"entry_type": 9, "ctl": 0, "body": 0}]}},
             "kind 9 alone: neither field"),
            ({"header": 0x01, "entries.has(0x7) || entries.has(0x9) || header.wide": {
                "arm": 6, "entries": [{"entry_type": 2, "ctl": 0, "body": 0}],
                "priority": 1, "checksum": 2}},
             "wide alone: the flag derived from the arm"),
            ({"header": 0x01, "entries.has(0x7) || entries.has(0x9) || header.wide": {
                "arm": 0, "entries": [{"entry_type": 9, "ctl": 1, "body": 0},
                                      {"entry_type": 7, "ctl": 0, "body": 0}],
                "priority": 4}},
             "every atom set: the priority, no checksum"),
        ],
        "two kinds and a flag: an arm for each of their eight assignments, the chain in each.",
    ),
    "codec_variant_peek_basic": Fixture(
        [
            ({"body": {"arm": "codec_peek_arm_a", "body": {"header": 0x00, "payload": 5}}},
             "arm a: its header's kind is clear, and the variant writes no tag"),
            ({"body": {"arm": "codec_peek_arm_b", "body": {"header": 0x01, "payload": 0x1234}}},
             "arm b: its header's kind is set"),
            ({"body": {"arm": "codec_peek_arm_a", "body": {"header": 0xFE, "payload": 0}}},
             "only the peeked flag decides: the header's other bits are arm a's own"),
        ],
        "the tag is a flag of the arm's own first byte, read without moving past it.",
    ),
    "codec_variant_peek_after_fixed": Fixture(
        [
            ({"header": 0x00, "seq": 0x1234,
              "body": {"arm": "codec_peek_arm_a", "body": {"header": 0x00, "payload": 5}}},
             "arm a: its header's kind is clear, after three bytes the codec holds itself"),
            ({"header": 0x80, "seq": 1,
              "body": {"arm": "codec_peek_arm_b", "body": {"header": 0x01, "payload": 0x5678}}},
             "arm b: its header's kind is set"),
            ({"header": 0x01, "seq": 0xFFFF,
              "body": {"arm": "codec_peek_arm_a", "body": {"header": 0xFE, "payload": 0}}},
             "bit 0 of the codec's own first byte set, which is no tag: arm a, by its header"),
            ({"header": 0x00, "seq": 0,
              "body": {"arm": "codec_peek_arm_b", "body": {"header": 0xFF, "payload": 0}}},
             "bit 0 of the codec's own first byte clear: arm b, by its header"),
        ],
        "fields of fixed size before a peeked variant: each is read at its byte, and the tag "
        "off the byte after the last of them.",
    ),
    "codec_variant_after_counted": Fixture(
        [
            ({"header": 0x00, "label": [],
              "body": {"arm": "codec_peek_arm_a", "body": {"header": 0x00, "payload": 5}}},
             "arm a after no byte of label"),
            ({"header": 0x81, "label": [0xAA],
              "body": {"arm": "codec_peek_arm_b", "body": {"header": 0x01, "payload": 0x1234}}},
             "arm b after one, which its body does not begin with"),
            ({"header": 0x7E, "label": list(range(1, 9)),
              "body": {"arm": "codec_peek_arm_a", "body": {"header": 0xFE, "payload": 0xFF}}},
             "arm a after a label at its bound"),
        ],
        "a byte string whose length a field states before a variant: the arm's body begins "
        "where the byte string ends.",
    ),
    "codec_zenoh_request": Fixture(
        [
            ({"header": 0x1C, "rid": 1, "keyexpr": {"id": 5, "suffix": None}, "extensions": None,
              "body": {"arm": "codec_zenoh_msg_put", "body": {
                  "header": 0x01, "timestamp": None, "encoding": None, "extensions": None,
                  "payload": [0xAA]}}},
             "a put: its header's mid 1 is the tag"),
            ({"header": 0x3C, "rid": 0x80, "keyexpr": {"id": 5, "suffix": "a"}, "extensions": None,
              "body": {"arm": "codec_zenoh_msg_del", "body": {
                  "header": 0x02, "timestamp": None, "extensions": None}}},
             "a del, the key expression's suffix setting N"),
            ({"header": 0x1C, "rid": 2, "keyexpr": {"id": 0, "suffix": None}, "extensions": None,
              "body": {"arm": "codec_zenoh_query", "body": {
                  "header": 0x03, "consolidation": None, "parameters": None, "extensions": None}}},
             "a query"),
            ({"header": 0x1C, "rid": 3, "keyexpr": {"id": 0, "suffix": None}, "extensions": None,
              "body": {"tag": 0x07, "body": {
                  "header": 0x07, "consolidation": None, "parameters": None, "extensions": None}}},
             "a mid no arm names: the default query keeps it, its header stating it"),
        ],
        "the arm is the one its own header's mid names, peeked and left for the arm.",
    ),
    "codec_zenoh_response": Fixture(
        [
            ({"header": 0x1B, "request_id": 1, "key_id": 2, "suffix": None, "extensions": None,
              "body": {"arm": "codec_zenoh_reply", "body": {
                  "header": 0x04, "consolidation": None, "extensions": None,
                  "body": {"header": 0x01,
                           "body": {"arm": "codec_zenoh_put", "body": {"payload": 3}}}}}},
             "a reply holding a put"),
            ({"header": 0x3B, "request_id": 1, "key_id": 2, "suffix": "x", "extensions": None,
              "body": {"arm": "codec_zenoh_err", "body": {
                  "header": 0x05, "encoding": None, "extensions": None, "payload": [1]}}},
             "an err, the suffix setting N"),
            ({"header": 0x1B, "request_id": 0, "key_id": 0, "suffix": None, "extensions": None,
              "body": {"tag": 0x06, "body": {
                  "header": 0x06, "consolidation": None, "extensions": None,
                  "body": {"header": 0x02, "body": {"arm": "codec_zenoh_del", "body": {}}}}}},
             "a mid no arm names: the default reply keeps it"),
        ],
        "the arm is the one its own header's mid names.",
    ),
    "codec_zenoh_network_envelope": Fixture(
        [
            ({"body": {"arm": "codec_zenoh_interest", "body": {
                "header": 0x19, "id": 1, "header.CURRENT || header.FUTURE": None,
                "extensions": None}}},
             "an interest, mid 0x19"),
            ({"body": {"arm": "codec_zenoh_response_final", "body": {
                "header": 0x1A, "request_id": 7, "extensions": None}}},
             "a final response, mid 0x1a"),
            ({"body": {"arm": "codec_zenoh_response", "body": {
                "header": 0x1B, "request_id": 1, "key_id": 2, "suffix": None, "extensions": None,
                "body": {"arm": "codec_zenoh_err", "body": {
                    "header": 0x05, "encoding": None, "extensions": None, "payload": []}}}}},
             "a response holding an err, mid 0x1b"),
            ({"body": {"arm": "codec_zenoh_request", "body": {
                "header": 0x1C, "rid": 1, "keyexpr": {"id": 5, "suffix": None},
                "extensions": None,
                "body": {"arm": "codec_zenoh_msg_del", "body": {
                    "header": 0x02, "timestamp": None, "extensions": None}}}}},
             "a request holding a del, mid 0x1c"),
            ({"body": {"arm": "codec_zenoh_push", "body": {
                "header": 0x1D, "body": {"arm": "codec_zenoh_push_body", "body": {
                    "header": 0x01,
                    "body": {"arm": "codec_zenoh_put", "body": {"payload": 7}}}}}}},
             "a push, mid 0x1d"),
            ({"body": {"arm": "codec_zenoh_declare", "body": {
                "header": 0x1E, "interest_id": None, "extensions": None,
                "declaration": {"header": 0x1A, "body": {
                    "arm": "codec_zenoh_decl_final", "body": {}}}}}},
             "a declare holding the final declaration, mid 0x1e"),
            ({"body": {"arm": "codec_zenoh_oam", "body": {
                "header": 0x1F, "id": 1, "extensions": None,
                "body": {"arm": "codec_zenoh_ext_unit", "body": {}}}}},
             "an OAM, mid 0x1f"),
            ({"body": {"tag": 0x10, "body": {
                "header": 0x10, "id": 2, "extensions": None,
                "body": {"arm": "codec_zenoh_ext_unit", "body": {}}}}},
             "a mid no arm names: the default OAM keeps it, its header stating it"),
        ],
        "a Zenoh network message: the arm is the one its own header's mid names.",
    ),
    "codec_zenoh_declaration": Fixture(
        [
            ({"header": 0x20, "body": {"arm": "codec_zenoh_decl_kexpr",
                                       "body": {"id": 3, "wireexpr": {"id": 7, "suffix": "a"}}}},
             "a key-expression declaration whose suffix says N: mid 0 and N set"),
            ({"header": 0x84, "body": {"arm": "codec_zenoh_decl_queryable",
                                       "body": {"id": 1, "wireexpr": {"id": 5, "suffix": None},
                                                "Z": {"arm": 0, "ext_type": 0x21,
                                                      "ext_value": 1}}}},
             "a queryable that says Z by its extension and N clear by its key expression"),
            ({"header": 0x03, "body": {"arm": "codec_zenoh_undecl_subscriber",
                                       "body": {"id": 2, "ext_keyexpr": None}}},
             "a subscriber undeclared with no extension: Z clear"),
            ({"header": 0x61, "body": {"arm": "codec_zenoh_undecl_kexpr", "body": {"id": 0}}},
             "an arm that binds nothing: N and M are the value's own"),
            ({"header": 0x1A, "body": {"arm": "codec_zenoh_decl_final", "body": {}}},
             "the final declaration's own tag"),
            ({"header": 0x1B, "body": {"tag": 0x1B, "body": {}}},
             "a tag no arm names: the default arm keeps it"),
        ],
        "each arm's codec is handed the header's N or Z as its import binds it, and the "
        "header's flag is what the arm says: derived where the arm binds and says it, the "
        "value's own where it does not.",
    ),
    "codec_zenoh_declare": Fixture(
        [
            ({"header": 0x1E, "interest_id": None, "extensions": None,
              "declaration": {"header": 0x20, "body": {
                  "arm": "codec_zenoh_decl_kexpr",
                  "body": {"id": 3, "wireexpr": {"id": 7, "suffix": "a"}}}}},
             "no interest id, no extension: the declaration alone"),
            ({"header": 0x3E, "interest_id": 5, "extensions": None,
              "declaration": {"header": 0x06, "body": {
                  "arm": "codec_zenoh_decl_token",
                  "body": {"id": 9, "wireexpr": {"id": 4, "suffix": None}}}}},
             "I set: the interest id, then a token declared with no suffix"),
        ],
        "a declaration embedded whole: its header and the arm it holds.",
    ),
    "codec_transport_envelope": Fixture(
        [
            ({"header": 0x61, "body": {"arm": "codec_zenoh_init_body", "body": {
                "version": 1, "cbyte": 0x31, "zid": [1, 2, 3, 4],
                "S": {"arm": 0, "sn_res": 0x0A, "batch_size": 0x0102}, "cookie": [9, 9]}}},
             "an init that says S by its group and A by its cookie: both set"),
            ({"header": 0x22, "body": {"arm": "codec_zenoh_open_body", "body": {
                "lease": 10, "initial_sn": 0x80, "cookie": None}}},
             "an open with no cookie says A set"),
            ({"header": 0x02, "body": {"arm": "codec_zenoh_open_body", "body": {
                "lease": 10, "initial_sn": 0, "cookie": [1, 2]}}},
             "an open with a cookie says A clear"),
            ({"header": 0x84, "body": {"arm": "codec_zenoh_keep_alive", "body": {}}},
             "an arm that binds nothing: Z is the value's own"),
            ({"header": 0x07, "body": {"arm": "codec_zenoh_join", "body": {
                "version": 1, "cbyte": 0x02, "zid": [5], "S": None, "lease": 1,
                "next_sn_reliable": 2, "next_sn_best_effort": 3}}},
             "a join that says S clear"),
            ({"header": 0x10, "body": {"tag": 0x10, "body": {"reason": 1}}},
             "a tag no arm names: the default close keeps it"),
        ],
        "each arm's codec is handed the header's A or S as its import binds it, and the "
        "header's flag is what the arm says.",
    ),
    "codec_init_syn_envelope": Fixture(
        [
            ({"header": 0x41, "body": {"arm": "codec_init_syn_body", "body": {
                "version": 1, "S": {"arm": 0, "sn_res": 2, "batch_size": 0x1000}}}},
             "the arm says S set by its group"),
            ({"header": 0x01, "body": {"arm": "codec_init_syn_body", "body": {
                "version": 1, "S": None}}},
             "the arm says S clear"),
            ({"header": 0x42, "body": {"tag": 2, "body": {
                "version": 1, "S": {"arm": 0, "sn_res": 0, "batch_size": 0}}}},
             "the default arm binds S too, and keeps its tag"),
        ],
        "one arm, also the default, handed the header's S: the flag is what the arm says.",
    ),
    "codec_init_cookie_body": Fixture(
        [
            ({"version": 1, "cookie": None}, "A clear: no cookie", {"A": 0}),
            ({"version": 1, "cookie": [1, 2, 3]}, "A set: the cookie and its length", {"A": 1}),
            ({"version": 2, "cookie": list(range(64))}, "a cookie at its bound", {"A": 1}),
        ],
        "the parent hands A, which the value says by its cookie.",
    ),
    "codec_init_syn_body": Fixture(
        [
            ({"version": 1, "S": None}, "S clear: the version alone", {"S": 0}),
            ({"version": 1, "S": {"arm": 0, "sn_res": 2, "batch_size": 0x1000}},
             "S set: both fields it decides", {"S": 1}),
        ],
        "two fields one flag input decides are a group (R4b), keyed by the input.",
    ),
    "codec_zenoh_init_body": Fixture(
        [
            ({"version": 1, "cbyte": 0x01, "zid": [7], "S": None, "cookie": None},
             "neither input: a one-byte zid", {"S": 0, "A": 0}),
            ({"version": 1, "cbyte": 0x31, "zid": [1, 2, 3, 4],
              "S": {"arm": 0, "sn_res": 0x0A, "batch_size": 0x0102}, "cookie": [9, 9]},
             "both inputs: the group, little-endian, and the cookie", {"S": 1, "A": 1}),
        ],
        "two flag inputs the value says: one by a group, one by its cookie.",
    ),
    "codec_zenoh_open_body": Fixture(
        [
            ({"lease": 10, "initial_sn": 0, "cookie": [1, 2]}, "A clear: a cookie", {"A": 0}),
            ({"lease": 10, "initial_sn": 0x80, "cookie": None}, "A set: no cookie", {"A": 1}),
            ({"lease": 0, "initial_sn": 0, "cookie": []}, "an empty cookie is present", {"A": 0}),
        ],
        "a negated flag input: the cookie is there exactly where A is clear.",
    ),
    "codec_chain_flag_entry": Fixture(
        [
            ({"header": 0x01, "wide": {"arm": 1, "short_value": 5}}, "wide clear: one byte",
             {"wide": 0}),
            ({"header": 0x82, "wide": {"arm": 0, "long_value": 0x1234}}, "wide set: two bytes",
             {"wide": 1}),
        ],
        "a flag input both of whose sides hold a field is a group of two arms.",
    ),
    "codec_chain_admit_entry": Fixture(
        [
            ({"header": 0x01, "value": 5}, "the kind 1, unmarked"),
            ({"header": 0x93, "value": 0xFF}, "the kind 3 marked mandatory, Z set"),
        ],
        "an extension: its kind, the mark of a mandatory one and the flag that ends a chain "
        "of it share one header.",
    ),
    "codec_chain_admit": Fixture(
        [
            ({"kind": 7, "extensions": [{"header": 0x81, "value": 5},
                                        {"header": 0x02, "value": 6}], "trailer": 9},
             "two kinds the chain knows: both shown"),
            ({"kind": 7, "extensions": [{"header": 0x81, "value": 1},
                                        {"header": 0x83, "value": 2},
                                        {"header": 0x02, "value": 3}], "trailer": 9},
             "a kind the chain does not know, unmarked: read past and not shown"),
            ({"kind": 7, "extensions": [{"header": 0x81, "value": 1},
                                        {"header": 0x93, "value": 2},
                                        {"header": 0x02, "value": 3}], "trailer": 9},
             "a kind the chain does not know, marked mandatory: the participant refuses the "
             "frame there"),
            ({"kind": 7, "extensions": [{"header": 0x11, "value": 4}], "trailer": 9},
             "a known kind marked mandatory, where its identity states it is not: an "
             "identity the chain does not know, so the participant refuses the frame there"),
            ({"kind": 7, "extensions": [{"header": 0x82, "value": 1},
                                        {"header": 0x81, "value": 2},
                                        {"header": 0x02, "value": 3}], "trailer": 9},
             "a second entry of the kind 2, whose repeat is refused: the participant refuses "
             "the frame there"),
            ({"kind": 7, "extensions": [{"header": 0x81, "value": 1},
                                        {"header": 0x01, "value": 2}], "trailer": 9},
             "a second entry of the kind 1, whose repeat is the last: both shown"),
        ],
        "a chain that states which entries it admits: the decode reads every frame whole, "
        "and each case says what a participant's read shows of it.",
    ),
    "codec_chain_prev_entry": Fixture(
        [
            ({"header": 0x04, "after_marker": {"arm": 1, "short_value": 1}, "tag": None},
             "neither input", {"after_marker": 0, "tagged": 0}),
            ({"header": 0x81, "after_marker": {"arm": 0, "long_value": 2}, "tag": 7},
             "both inputs: the long value and the tag", {"after_marker": 1, "tagged": 1}),
        ],
        "two flag inputs: one a group of two arms, one said by a single field.",
    ),
    "codec_zenoh_join": Fixture(
        [
            ({"version": 1, "cbyte": 0x02, "zid": [5], "S": None, "lease": 1,
              "next_sn_reliable": 2, "next_sn_best_effort": 3},
             "S clear: no sn_res or batch_size", {"S": 0}),
            ({"version": 1, "cbyte": 0x12, "zid": [5, 6],
              "S": {"arm": 0, "sn_res": 8, "batch_size": 0x0200},
              "lease": 0x80, "next_sn_reliable": 0, "next_sn_best_effort": 0},
             "S set: the group, little-endian", {"S": 1}),
        ],
        "a group of two fields one flag input decides, among VLEs.",
    ),
    "codec_zenoh_undecl_queryable": Fixture(
        [
            ({"id": 1, "ext_keyexpr": None}, "Z clear: the id alone", {"Z": 0}),
            ({"id": 0x80, "ext_keyexpr": {"outer_header": 0x0F,
                                          "inner": {"inner_header": 0x00, "id": 5,
                                                    "suffix": None}}},
             "Z set: the key expression extension", {"Z": 1}),
        ],
        "a body gated on a flag input, which the value says by the body.",
    ),
    "codec_zenoh_undecl_subscriber": Fixture(
        [
            ({"id": 2, "ext_keyexpr": None}, "Z clear: the id alone", {"Z": 0}),
            ({"id": 3, "ext_keyexpr": {"outer_header": 0x0F,
                                       "inner": {"inner_header": 0x03, "id": 1,
                                                 "suffix": [0x61]}}},
             "Z set: the extension with a suffix", {"Z": 1}),
        ],
        "a body gated on a flag input, which the value says by the body.",
    ),
    "codec_zenoh_undecl_token": Fixture(
        [
            ({"id": 0, "ext_keyexpr": None}, "Z clear: the id alone", {"Z": 0}),
            ({"id": 9, "ext_keyexpr": {"outer_header": 0x0F,
                                       "inner": {"inner_header": 0x00, "id": 0,
                                                 "suffix": None}}},
             "Z set: the key expression extension", {"Z": 1}),
        ],
        "a body gated on a flag input, which the value says by the body.",
    ),
    "codec_variant_dispatch": Fixture(
        [
            ({"body": {"arm": "codec_variant_session_open", "body": {"version": 0x0102}}},
             "the open arm: its tag, then its body"),
            ({"body": {"arm": "codec_variant_session_close", "body": {"reason": 3}}},
             "the close arm"),
            ({"body": {"tag": 0x7F, "body": {"reason": 9}}},
             "a tag no arm names: the default arm keeps it"),
        ],
        "a variant's tag is its arm's, or the one the default arm holds: no member states it.",
    ),
    "codec_origin_choice": Fixture(
        [
            ({"body": {"arm": "codec_origin_leaf", "body": {"data": [1, 2]}}}, "the leaf arm"),
            ({"body": {"arm": "codec_origin_scalar", "body": {"value": 0xAB}}}, "the scalar arm"),
            ({"body": {"tag": 0, "body": {"value": 1}}}, "tag zero, which no arm names"),
        ],
        "a variant whose arms are a leaf and a scalar.",
    ),
    "codec_zenoh_push_body": Fixture(
        [
            ({"header": 0x01, "body": {"arm": "codec_zenoh_put", "body": {"payload": 7}}},
             "mid 1: a put; the mid bits are derived from the arm"),
            ({"header": 0x22, "body": {"arm": "codec_zenoh_del", "body": {}}},
             "mid 2: a del, the bits beside the tag kept"),
            ({"header": 0xF0, "body": {"tag": 0x10, "body": {"payload": 1}}},
             "a mid no arm names: the default arm keeps it"),
        ],
        "a variant whose tag is a flag of a carrier, derived from the arm.",
    ),
    "codec_zenoh_ext_entry": Fixture(
        [
            ({"header": 0x01, "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
             "a unit extension: enc 0"),
            ({"header": 0x22, "body": {"arm": "codec_zenoh_ext_zint", "body": {"value": 0x80}}},
             "a zint extension: enc 1"),
            ({"header": 0xC3, "body": {"arm": "codec_zenoh_ext_zbuf", "body": {"value": [1, 2]}}},
             "a zbuf extension with Z set: enc 2"),
            ({"header": 0x65, "body": {"tag": 3, "body": {}}},
             "enc 3, which no arm names: the default arm"),
        ],
        "a Zenoh extension: its encoding, two bits of the header, is the arm's tag.",
    ),
    "codec_peek_arm_a": Fixture(
        [({"header": 0x00, "payload": 5}, "the header presented whole, then one byte")],
        "a flag's `value` is the builder's default and says nothing of the wire.",
    ),
    "codec_peek_arm_b": Fixture(
        [({"header": 0x01, "payload": 0x1234}, "the header presented whole, then two bytes")],
        "a flag's `value` is the builder's default and says nothing of the wire.",
    ),
    "codec_repeat_present_if_basic": Fixture(
        [
            ({"carrier": 0x00, "elems": None}, "has_list clear: no count and no list"),
            ({"carrier": 0x01, "elems": [{"seq": 1}, {"seq": 2}]},
             "has_list and the count derived from the list"),
            ({"carrier": 0x01, "elems": []}, "an empty list is present: its count is zero"),
        ],
        "a gated list whose count is gated with it, and so follows it.",
    ),
    "codec_tlv_chain_present_if_basic": Fixture(
        [
            ({"carrier": 0x00, "entries": None}, "has_chain clear: the carrier alone"),
            ({"carrier": 0x01, "entries": [{"entry_type": 1, "entry_body": [9]}]},
             "a chain read to the end of the frame, its flag derived"),
        ],
        "a gated chain read to the end of the frame.",
    ),
    "codec_chain_depth_plain": Fixture(
        [
            ({"header_flags": 0, "extensions": [{"header": 0x01}]},
             "one entry: Z clear, the last"),
            ({"header_flags": 0, "extensions": [{"header": 0x80 | i} for i in range(1, 8)]
              + [{"header": 0x08}]},
             "eight entries, the depth: Z set on each but the last"),
        ],
        "a chain that ends on its entries' flag: Z is set on every entry but the last.",
    ),
    "codec_chain_depth_gated": Fixture(
        [
            ({"header": 0x00, "extensions": None, "payload": [0xAA]},
             "Z clear: no chain, then the payload"),
            ({"header": 0x80, "extensions": [{"header": 0x81}, {"header": 0x02}],
              "payload": []},
             "Z set: two entries, then an empty payload"),
        ],
        "a gated chain that ends on its entries' flag, followed by a payload.",
    ),
    "codec_zenoh_ext_envelope": Fixture(
        [
            ({"header_flags": 0, "extensions": [ext_unit(1, False)]}, "one unit extension"),
            ({"header_flags": 0, "extensions": [ext_unit(1, True), ext_zint(2, 5, False)]},
             "a unit and a zint: Z on the first only"),
            ({"header_flags": 0x10, "extensions": [ext_zint(1, 0x80, True), ext_unit(4, True),
                                                   ext_zbuf(3, [7, 8], False)]},
             "three extensions of each encoding"),
        ],
        "a Zenoh extension chain: each entry's enc is its arm's, its Z the chain's.",
    ),
    "codec_zenoh_msg_put": Fixture(
        [
            ({"header": 0x01, "timestamp": None, "encoding": None, "extensions": None,
              "payload": [0xAA, 0xBB]}, "a bare put: the header and the payload"),
            ({"header": 0xE1, "timestamp": {"time": 5, "zid": [1]},
              "encoding": {"packed_id": 0x00, "schema": None},
              "extensions": [ext_unit(1, True), ext_zint(2, 9, False)], "payload": []},
             "T, E and Z derived from the timestamp, the encoding and the chain"),
        ],
        "a Zenoh put: gated bodies, a gated extension chain and a payload.",
    ),
    "codec_zenoh_msg_del": Fixture(
        [
            ({"header": 0x02, "timestamp": None, "extensions": None}, "a bare del"),
            ({"header": 0xA2, "timestamp": {"time": 0x80, "zid": []},
              "extensions": [ext_unit(3, False)]}, "T and Z derived"),
        ],
        "a Zenoh del: a gated timestamp and a gated extension chain.",
    ),
    "codec_zenoh_err": Fixture(
        [
            ({"header": 0x05, "encoding": None, "extensions": None, "payload": [1]},
             "a bare err"),
            ({"header": 0xC5, "encoding": {"packed_id": 0x01, "schema": "t"},
              "extensions": [ext_zbuf(1, [], False)], "payload": []},
             "E and Z derived; an encoding with a schema"),
        ],
        "a Zenoh err: a gated encoding, a gated extension chain and a payload.",
    ),
    "codec_zenoh_reply": Fixture(
        [
            ({"header": 0x04, "consolidation": None, "extensions": None,
              "body": {"header": 0x01, "body": {"arm": "codec_zenoh_put", "body": {"payload": 3}}}},
             "a bare reply holding a put"),
            ({"header": 0xA4, "consolidation": 2, "extensions": [ext_unit(2, False)],
              "body": {"header": 0x02, "body": {"arm": "codec_zenoh_del", "body": {}}}},
             "C and Z derived; a reply holding a del"),
        ],
        "a Zenoh reply: a gated consolidation and chain, then a push body.",
    ),
    "codec_zenoh_oam": Fixture(
        [
            ({"header": 0x1F, "id": 1, "extensions": None,
              "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
             "an OAM of no body: enc 0"),
            ({"header": 0xDF, "id": 0x80, "extensions": [ext_unit(1, False)],
              "body": {"arm": "codec_zenoh_ext_zbuf", "body": {"value": [5]}}},
             "Z derived from the chain, enc 2 from the zbuf arm"),
        ],
        "a Zenoh OAM: a gated chain, then a body whose encoding is in the header.",
    ),
    "codec_zenoh_query": Fixture(
        [
            ({"header": 0x03, "consolidation": None, "parameters": None, "extensions": None},
             "a bare query"),
            ({"header": 0xE3, "consolidation": 1, "parameters": [0x61, 0x3D, 0x31],
              "extensions": [{"header": 0x01, "body": {"arm": "codec_zenoh_ext_unit", "body": {}}},
                             {"header": 0x22, "body": {"arm": "codec_zenoh_ext_zint",
                                                       "body": {"value": 4}}}]},
             "C, P and Z derived; a chain read to the end of the frame"),
        ],
        "a Zenoh query: its chain ends with the frame, so no entry's Z is the chain's.",
    ),
    "codec_zenoh_response_final": Fixture(
        [
            ({"header": 0x1A, "request_id": 7, "extensions": None}, "a bare final response"),
            ({"header": 0x9A, "request_id": 0x80,
              "extensions": [ext_unit(1, True), ext_unit(2, False)]}, "Z derived from the chain"),
        ],
        "a Zenoh final response: a request id and a gated extension chain.",
    ),
    "codec_zenoh_hello": Fixture(
        [
            ({"version": 1, "cbyte": 0x01, "zid": [3], "locators": None},
             "L clear: no locators", {"L": 0}),
            ({"version": 1, "cbyte": 0x12, "zid": [3, 4],
              "locators": [{"locator": "tcp/1"}, {"locator": ""}]},
             "L set: two locators, their count derived", {"L": 1}),
        ],
        "a Zenoh hello: locators the flag input L gates, their count gated with them.",
    ),
    "codec_zenoh_push": Fixture(
        [
            ({"header": 0x1D, "body": {"arm": "codec_zenoh_push_body", "body": {
                "header": 0x01, "body": {"arm": "codec_zenoh_put", "body": {"payload": 7}}}}},
             "mid 0x1d, derived from the arm; a put"),
            ({"header": 0x3E, "body": {"tag": 0x1E, "body": {
                "header": 0x02, "body": {"arm": "codec_zenoh_del", "body": {}}}}},
             "a mid no arm names: the default arm keeps it"),
        ],
        "a Zenoh push: a variant of one arm and a default.",
    ),
    "codec_chain_depth_entry": Fixture(
        [({"header": 0x05}, "an id, Z clear"), ({"header": 0x8F}, "id 15 and Z set")],
        "one header byte, presented whole.",
    ),
    "codec_present_if_negation": Fixture(
        [
            ({"flags": 0x00, "seq": 5}, "absent_seq clear: seq follows"),
            ({"flags": 0x01, "seq": None}, "absent_seq set: no seq"),
            ({"flags": 0xFE, "seq": 0xFFFF}, "the bits the value presents are kept beside the derived one"),
            ({"flags": 0xFF, "seq": None}, "every bit set: no seq"),
        ],
        "the flag of a negated gate is set exactly where the field is absent.",
    ),
    "codec_present_if_string": Fixture(
        [
            ({"carrier": 0x00, "text": None}, "no text: the frame is the carrier alone"),
            ({"carrier": 0x01, "text": ""}, "empty text is present: its length is zero"),
            ({"carrier": 0x01, "text": "abc"}, "has_text and the length are derived"),
            ({"carrier": 0x01, "text": "héllo"}, "the length counts UTF-8 bytes"),
        ],
        "a length gated with its content follows the content: neither is a member but the text.",
    ),
    "codec_present_if_tail": Fixture(
        [
            ({"flags": 0x00, "payload": None}, "no payload"),
            ({"flags": 0x01, "payload": []}, "an empty payload is present"),
            ({"flags": 0x01, "payload": list(range(64))}, "a payload at its bound"),
        ],
        "a gated tail: its flag is derived from its presence.",
    ),
    "codec_present_if_vle": Fixture(
        [
            ({"flags": 0x00, "optional_id": None}, "no id"),
            ({"flags": 0x01, "optional_id": 0}, "an id of zero is present"),
            ({"flags": 0x01, "optional_id": (1 << 64) - 1}, "a nine-byte id"),
        ],
        "a gated VLE: its flag is derived from its presence.",
    ),
    "codec_scout_zid_body": Fixture(
        [
            ({"zid": [0x42]}, "the shortest zid, one byte: the wire says zero"),
            ({"zid": list(range(16))}, "a zid at its bound: the wire says fifteen"),
        ],
        "the wire holds the length less one (sce:length-arith=\"+1\"), so the zid is never empty.",
    ),
    "codec_zenoh_ext_zbuf": Fixture(
        [
            ({"value": []}, "no bytes"),
            ({"value": list(range(32))}, "thirty-two bytes"),
            ({"value": list(range(200))}, "200 bytes: the length takes two VLE bytes"),
        ],
        "bytes whose VLE length is derived from them.",
    ),
    "codec_zenoh_ext_zint": Fixture(
        [({"value": 0}, "zero"), ({"value": 0x80}, "two VLE bytes")],
        "one VLE.",
    ),
    "codec_zenoh_encoding": Fixture(
        [
            ({"packed_id": 0x00, "schema": None}, "no schema"),
            ({"packed_id": 0x01, "schema": "json"}, "a schema: has_schema and its length are derived"),
            ({"packed_id": 0x80, "schema": None}, "an id of two VLE bytes, no schema"),
        ],
        "a VLE flag set whose has_schema is derived from the schema, and a length gated with it.",
    ),
    "codec_zenoh_scout": Fixture(
        [
            ({"version": 2, "cbyte": 0x05, "zid": None}, "I clear: no zid"),
            ({"version": 2, "cbyte": 0x2D, "zid": [1, 2, 3]}, "I and zid_len_m1 are derived from the zid"),
            ({"version": 2, "cbyte": 0xFD, "zid": list(range(0x10, 0x20))}, "a zid at its bound"),
            ({"version": 2, "cbyte": 0xF0, "zid": None}, "no zid: the length bits are what the value presents"),
        ]
    ),
    "codec_zenoh_source_info": Fixture(
        [
            ({"header": 0x00, "zid": [9], "eid": 0, "sn": 0}, "a zid of one byte: the bits say zero"),
            ({"header": 0xF3, "zid": list(range(16)), "eid": 0xFFFFFFFF, "sn": 0x80},
             "a zid at its bound; a five-byte eid"),
        ],
        "a zid whose length less one is in four bits of the header, derived from it.",
    ),
    "codec_zenoh_undecl_kexpr": Fixture(
        [({"id": 0}, "id zero"), ({"id": 0xFFFF}, "the largest id: three VLE bytes")],
        "one VLE id.",
    ),
    "codec_repeat_elem": Fixture(
        [({"seq": 0}, "zero"), ({"seq": 0xABCD}, "two bytes, high first")],
        "the entry of a list, written alone: two bytes.",
    ),
    "codec_tlv_entry": Fixture(
        [
            ({"entry_type": 1, "entry_body": []}, "an empty body: its length is zero"),
            ({"entry_type": 0xFF, "entry_body": list(range(32))}, "a body at its bound"),
        ],
        "a type, then a body whose one-byte length is derived from it.",
    ),
    "codec_zenoh_timestamp": Fixture(
        [
            ({"time": 0, "zid": []}, "time zero and no zid"),
            ({"time": 0x80, "zid": list(range(16))}, "a two-byte time and a zid at its bound"),
        ],
        "a VLE time, then a zid whose VLE length is derived from it.",
    ),
    "codec_zenoh_decl_ext_keyexpr_inner": Fixture(
        [
            ({"inner_header": 0x00, "id": 0, "suffix": None}, "N clear: no suffix"),
            ({"inner_header": 0x03, "id": 5, "suffix": [0x61, 0x2F, 0x62]},
             "N derived from the suffix; M is the value's"),
            ({"inner_header": 0x02, "id": 0x80, "suffix": None},
             "M set, no suffix: the frame ends after the id"),
            ({"inner_header": 0x01, "id": 1, "suffix": []}, "an empty suffix is present"),
        ],
        "a gated tail whose flag is derived; the other flag is presented with the carrier.",
    ),
    "codec_embed_basic": Fixture(
        [
            ({"tag": 1, "locator": {"locator": ""}}, "a body of empty text: its length alone"),
            ({"tag": 2, "locator": {"locator": "abc"}}, "the body's frame follows the tag"),
        ],
        "an embedded body is presented as the value of the codec it holds.",
    ),
    "codec_repeat_basic": Fixture(
        [
            ({"frags": []}, "no entry: the count is zero"),
            ({"frags": [{"seq": 1}, {"seq": 0xABCD}]}, "the count is derived from the entries"),
            ({"frags": [{"seq": i} for i in range(32)]}, "a list at its bound of 32"),
        ],
        "a list counted by a field before it: the count is derived from the entries.",
    ),
    "codec_until_eof_basic": Fixture(
        [
            ({"msgs": []}, "no entry: an empty frame"),
            ({"msgs": [{"seq": 7}, {"seq": 8}, {"seq": 0xFFFF}]}, "entries to the end of the frame"),
        ],
        "a list read to the end of the frame.",
    ),
    "codec_read_to_end_list": Fixture(
        [
            ({"items": []}, "no entry: an empty frame"),
            ({"items": [{"flags": 0x00, "payload": None}, {"flags": 0x00, "payload": None}]},
             "two entries of no payload, a byte each"),
            ({"items": [{"flags": 0x00, "payload": None}, {"flags": 0x01, "payload": [1, 2, 3]}]},
             "the last entry's payload is the rest of the frame"),
        ],
        "a list read to the end of the frame whose entries may read to the end of it too: "
        "only the last entry may hold its payload, and the encode refuses a value whose "
        "payload is there in an entry another follows (docs/adr/0102, amendment of "
        "2026-12-22).",
        [
            ({"items": [{"flags": 0x01, "payload": [9]}, {"flags": 0x00, "payload": None}]},
             READ_TO_END_NOT_LAST,
             "a payload in the first of two entries: the decode would read the second as "
             "its payload"),
            ({"items": [{"flags": 0x01, "payload": []}, {"flags": 0x01, "payload": [7]}]},
             READ_TO_END_NOT_LAST,
             "an empty payload is there, and reads the rest of the frame too"),
        ],
    ),
    "codec_declared_bounds": Fixture(
        [
            ({"key": [], "tag": [], "items": []}, "everything empty: the tag's length says one more"),
            ({"key": list(range(8)), "tag": [9, 8, 7, 6], "items": [{"seq": 1}, {"seq": 2}]},
             "every element at its bound"),
        ],
        "lengths and a count derived from what they measure; the tag's length is one more "
        "than its bytes (sce:length-arith=\"-1\").",
    ),
    "codec_declared_bounds_to_end": Fixture(
        [
            ({"items": []}, "no entry"),
            ({"items": [{"seq": 1}, {"seq": 2}]}, "a list read to the end, at its bound"),
        ],
        "a list read to the end of the frame, within its bound.",
    ),
    "codec_origin_envelope": Fixture(
        [
            ({"hdr": 0x00, "note": "", "required": {"data": []}, "optional": None, "items": []},
             "no optional body and no item"),
            ({"hdr": 0x01, "note": "hi", "required": {"data": [1]},
              "optional": {"data": [2, 3]},
              "items": [{"data": []}, {"data": [4]}, {"data": [5, 6]}]},
             "has_opt derived from the optional body; the count from the items, at its bound"),
            ({"hdr": 0xFE, "note": "x", "required": {"data": []}, "optional": None,
              "items": [{"data": [7]}]},
             "the bits the value presents are kept beside the derived one"),
        ],
        "bodies, a gated body and a counted list of bodies, each presented as its codec's value.",
    ),
    "codec_tlv_chain_basic": Fixture(
        [
            ({"header_flags": 0, "extensions": []}, "an empty chain: the header alone"),
            ({"header_flags": 0x80, "extensions": [
                {"entry_type": 1, "entry_body": [0xAA]},
                {"entry_type": 2, "entry_body": []},
            ]}, "two entries read to the end of the frame"),
        ],
        "a chain that ends where the frame does.",
    ),
    "codec_zenoh_decl_ext_keyexpr": Fixture(
        [
            ({"outer_header": 0x0F, "inner": {"inner_header": 0x00, "id": 5, "suffix": None}},
             "the total length is derived from the inner body's frame"),
            ({"outer_header": 0x9F,
              "inner": {"inner_header": 0x03, "id": 0x80, "suffix": [0x61, 0x2F, 0x62]}},
             "an inner body with its suffix: N derived inside it"),
        ],
        "a body whose encoded length a field before it says (sce:length-from).",
    ),
    "codec_zenoh_source_info_ext": Fixture(
        [
            ({"info": {"header": 0x00, "zid": [1], "eid": 0, "sn": 0}},
             "the size is derived from the body's frame"),
            ({"info": {"header": 0xF0, "zid": list(range(16)), "eid": 0x80, "sn": 1}},
             "a body with a zid at its bound"),
        ],
        "a body whose encoded length a field before it says (sce:length-from).",
    ),
    "codec_zenoh_timestamp_ext": Fixture(
        [
            ({"ts": {"time": 0, "zid": []}}, "the size is derived from the body's frame"),
            ({"ts": {"time": 0x4000, "zid": [1, 2, 3]}}, "a body of three VLE bytes and a zid"),
        ],
        "a body whose encoded length a field before it says (sce:length-from).",
    ),
    "codec_variant_session_close": Fixture(
        [({"reason": 3}, "one byte")],
        "one byte.",
    ),
    "codec_variant_session_open": Fixture(
        [({"version": 0x0102}, "two bytes, high first")],
        "two bytes.",
    ),
    "codec_length_shared": Fixture(
        [
            ({"alpha": [], "beta": []}, "two empty byte strings: the length is zero"),
            ({"alpha": [1, 2], "beta": [3, 4]}, "two byte strings of one length, after it"),
            ({"alpha": [0xA5] * 255, "beta": [0x5A] * 255},
             "the length at the most its byte says, the bound of both byte strings"),
        ],
        "one length shared by two byte strings that are always there: each is held within "
        "what the length can say by its type, and the encode refuses two that differ, since "
        "the wire has room for one number (docs/adr/0065 §2). No value of the interface is "
        "past its length, so none is refused as out of range.",
        [
            ({"alpha": [1, 2], "beta": [3]}, INCONSISTENT_SOURCE,
             "the second byte string one byte shorter than the first"),
            ({"alpha": [], "beta": [9]}, INCONSISTENT_SOURCE,
             "the first byte string empty and the second not"),
        ],
    ),
    "codec_length_stated": Fixture(
        [
            ({"flags": 0x00, "span_len": 5, "alpha": None, "beta": None},
             "neither byte string: the value states the length"),
            ({"flags": 0x00, "span_len": 0, "alpha": None, "beta": None},
             "neither byte string, a stated length of zero"),
            ({"flags": 0x01, "span_len": None, "alpha": [0x61, 0x62], "beta": None},
             "alpha alone says the length, and has_alpha is derived"),
            ({"flags": 0x02, "span_len": None, "alpha": None, "beta": [0x7A]},
             "beta alone says the length, and has_beta is derived"),
            ({"flags": 0x03, "span_len": None, "alpha": [0x78, 0x79], "beta": [1, 2]},
             "both, of one length, which both say"),
            ({"flags": 0x03, "span_len": None, "alpha": [], "beta": []},
             "both there and empty: the content says zero"),
            ({"flags": 0xFC, "span_len": 0xFF, "alpha": None, "beta": None},
             "the bits beside the two flags are kept, and the stated length at its largest"),
        ],
        "one length shared by two byte strings each gated on a flag of its own. The length's "
        "content is under two gates, so it joins no group (docs/adr/0065 §6 R4b): it is "
        "presented alone, stated by the value where neither byte string is there and derived "
        "where either is. The encode refuses two byte strings there of two lengths, and a "
        "length the value states beside content that says another.",
        [
            ({"flags": 0x03, "span_len": None, "alpha": [1, 2], "beta": [3]}, INCONSISTENT_SOURCE,
             "both byte strings there, of two lengths"),
            ({"flags": 0x01, "span_len": 7, "alpha": [1, 2], "beta": None}, INCONSISTENT_SOURCE,
             "a stated length of seven beside alpha of two bytes"),
            ({"flags": 0x02, "span_len": 0, "alpha": None, "beta": [4]}, INCONSISTENT_SOURCE,
             "a stated length of zero beside beta of one byte"),
        ],
    ),
    "codec_encoded_length_checked": Fixture(
        [
            ({"inner": {"alpha": [], "beta": []}},
             "the body of two empty byte strings is one byte long"),
            ({"inner": {"alpha": [0x0A], "beta": [0x0B]}},
             "the length is the count of the bytes the body encodes to"),
            ({"inner": {"alpha": [0xA5] * 127, "beta": [0x5A] * 127}},
             "a body of 255 bytes, the most the length's byte says"),
        ],
        "the encoded length of a body whose own encode can refuse, in a one-byte field. The "
        "body's refusal is passed on before the parent writes its first byte (docs/adr/0065 "
        "§2). The body's two byte strings are of at most 255 bytes each, so its frame may be "
        "past the 255 bytes the field says, and the encode refuses one that is.",
        [
            ({"inner": {"alpha": [1, 2], "beta": [3]}}, INCONSISTENT_SOURCE,
             "the body's two byte strings differ, which the body refuses"),
            ({"inner": {"alpha": [0xA5] * 128, "beta": [0x5A] * 128}}, LENGTH_OUT_OF_RANGE,
             "a body of 257 bytes, past the 255 the length's byte says"),
        ],
    ),
    "codec_encoded_length_narrow": Fixture(
        [
            ({"body": {"locator": ""}}, "the body of an empty text is one byte long"),
            ({"body": {"locator": "a" * 253}},
             "a body of 255 bytes, the most the eight bits of the length say"),
        ],
        "the encoded length of a body in a field of fewer bits than its type: a uint16 a "
        "frame holds eight bits of. The body's text is of at most 255 bytes behind a VLE of "
        "one byte or two, so its frame may be past the 255 bytes those bits say, which the "
        "type holds, and the encode refuses one that is (docs/adr/0065 §5).",
        [
            ({"body": {"locator": "a" * 254}}, LENGTH_OUT_OF_RANGE,
             "a body of 256 bytes, whose low eight bits say an empty one"),
        ],
    ),
    "codec_flags_wide": Fixture(
        [
            ({"whole": 0, "marks": 0, "payload": [], "near": {"id": 7, "suffix": None},
              "note": None},
             "no bit set: an empty payload, a body with no suffix, and no note"),
            ({"whole": 2**64 - 1, "marks": 0x7FFFFEF0FFFFFFFF, "payload": [],
              "near": {"id": 7, "suffix": None}, "note": None},
             "every bit of the first carrier, and of the second every one the frame does not "
             "derive"),
            ({"whole": 1 << 63, "marks": 0x8000010F80000000, "payload": list(range(15)),
              "near": {"id": 1, "suffix": [0x61, 0x62]}, "note": 0xFF},
             "the length at its bound, the body's gate and the note's set past the thirty-second "
             "bit, and the bit at the sign of thirty-two kept"),
            ({"whole": 0x0123456789ABCDEF, "marks": 0x8000030100000000, "payload": [9],
              "near": {"id": 2, "suffix": []}, "note": 0},
             "the bit above the body's gate set by the value, and an empty suffix still there"),
        ],
        "flags of carriers of sixty-four bits: one as wide as its carrier, and on another a "
        "length, a gate of a body and a gate of a field past the thirty-second bit, which the "
        "encode derives and the decode reads by a shift of the whole carrier.",
    ),
    "codec_flags_wide_tag": Fixture(
        [
            ({"head": 0x0000010000000000,
              "near": {"body": {"arm": "codec_variant_session_open", "body": {"version": 7}}},
              "body": {"arm": "codec_variant_session_open", "body": {"version": 0x0102}}},
             "the open arm of each: the inner tag clear, the outer one"),
            ({"head": 0x0001020200000002,
              "near": {"body": {"arm": "codec_variant_session_close", "body": {"reason": 4}}},
              "body": {"arm": "codec_variant_session_close", "body": {"reason": 5}}},
             "the close arm of each, and the bit thirty-two below the inner tag kept"),
            ({"head": 0x80FFFF0000000000,
              "near": {"body": {"arm": "codec_variant_session_open", "body": {"version": 1}}},
              "body": {"tag": 0xFFFF, "body": {"reason": 9}}},
             "a tag no arm names, every bit of it, beside a bit no flag names"),
        ],
        "the tags of two variants in one carrier of sixty-four bits, each past its thirty-second "
        "bit: one the codec hands the body it embeds, and one of its own, of sixteen bits.",
    ),
    "codec_group_enum": Fixture(
        [
            ({"flags": 0x00, "flags.has_session": None}, "has_session clear: the carrier alone"),
            ({"flags": 0x01,
              "flags.has_session": {"arm": 0, "state": "defaultSession", "attempts": 0}},
             "the first variant, at its declared 1, and no attempt"),
            ({"flags": 0x01,
              "flags.has_session": {"arm": 0, "state": "programming", "attempts": 5}},
             "programming is written as its carrier 2"),
            ({"flags": 0x01,
              "flags.has_session": {"arm": 0, "state": "safetySystem", "attempts": 0xFF}},
             "safetySystem is written as 64, and attempts at its largest"),
            ({"flags": 0xFF,
              "flags.has_session": {"arm": 0, "state": "extendedDiagnostic", "attempts": 1}},
             "the bits beside has_session are kept"),
            ({"flags": 0xFE, "flags.has_session": None},
             "the bits beside has_session are kept where the group is absent"),
        ],
        "an imported closed enum in a group of one flag (docs/adr/0065 §6 R4b): the value "
        "states it by the name of its variant, and the wire holds the number the variant "
        "declares.",
    ),
    "codec_chain_has_input": Fixture(
        [
            ({"entries": [{"entry_type": 7, "ctl": 0x00, "body": 5}], "priority": 9},
             "an entry of kind 7: priority is there", {"urgent": 0}),
            ({"entries": [{"entry_type": 3, "ctl": 0x00, "body": 5}], "priority": None},
             "no entry of kind 7 and urgent clear: no priority", {"urgent": 0}),
            ({"entries": [{"entry_type": 3, "ctl": 0x00, "body": 5}], "priority": 1},
             "urgent alone puts priority there", {"urgent": 1}),
            ({"entries": [{"entry_type": 3, "ctl": 0x01, "body": 1},
                          {"entry_type": 7, "ctl": 0x00, "body": 2}], "priority": 0xFF},
             "kind 7 second and urgent set: either holds", {"urgent": 1}),
            ({"entries": [{"entry_type": 1, "ctl": 0x01, "body": 0},
                          {"entry_type": 7, "ctl": 0x01, "body": 0},
                          {"entry_type": 2, "ctl": 0xFE, "body": 0}], "priority": 4},
             "three entries, the depth, kind 7 among them; the last ctl keeps its other bits",
             {"urgent": 0}),
        ],
        "a field gated on a chain's kinds or a flag input the caller hands: no group holds it, "
        "since no value holds the input (docs/adr/0065 §6 R6). The encode is handed urgent as "
        "its decode is, tests the gate on the entries the value presents, and refuses a "
        "priority that disagrees with it.",
        [
            ({"entries": [{"entry_type": 3, "ctl": 0x00, "body": 5}], "priority": None},
             PRESENT_IF_MISMATCH, "no priority where urgent is set", {"urgent": 1}),
            ({"entries": [{"entry_type": 7, "ctl": 0x00, "body": 5}], "priority": None},
             PRESENT_IF_MISMATCH, "no priority where an entry is of kind 7", {"urgent": 0}),
            ({"entries": [{"entry_type": 3, "ctl": 0x00, "body": 5}], "priority": 5},
             PRESENT_IF_MISMATCH, "a priority where neither holds", {"urgent": 0}),
        ],
    ),
    "codec_chain_handed_entry": Fixture(
        [
            ({"header": 0x02, "value": None}, "handed after_marker clear, wide clear: no value",
             {"after_marker": 0}),
            ({"header": 0x02, "value": 0x55}, "handed after_marker set: the value is there",
             {"after_marker": 1}),
            ({"header": 0x42, "value": 7}, "its own wide flag: the value is there",
             {"after_marker": 0}),
            ({"header": 0xC4, "value": 0}, "both, and Z set, which it presents",
             {"after_marker": 1}),
            ({"header": 0x30, "value": None}, "the bits no flag names are kept",
             {"after_marker": 0}),
        ],
        "an entry that takes a flag input it does not say: the disjunction reads the input, "
        "so it is no group but a check (docs/adr/0065 §6 R4c). wide is the value's own, the "
        "encode is handed after_marker, and it refuses a value that disagrees with the gate.",
        [
            ({"header": 0x02, "value": 5}, PRESENT_IF_MISMATCH,
             "a value where neither the input nor wide is set", {"after_marker": 0}),
            ({"header": 0x02, "value": None}, PRESENT_IF_MISMATCH,
             "no value where after_marker is handed set", {"after_marker": 1}),
            ({"header": 0x42, "value": None}, PRESENT_IF_MISMATCH,
             "no value where its own wide flag is set", {"after_marker": 0}),
        ],
    ),
    "codec_chain_handed": Fixture(
        [
            ({"entries": [{"header": 0x02, "value": None}]},
             "one entry, the first: handed after_marker clear, no value"),
            ({"entries": [{"header": 0x84, "value": None}, {"header": 0x02, "value": 0x55}]},
             "an entry after one of identifier 4 is handed after_marker set"),
            ({"entries": [{"header": 0xC2, "value": 7}, {"header": 0x03, "value": None}]},
             "an entry's own wide flag, then one after identifier 2, handed it clear"),
            ({"entries": [{"header": 0x84, "value": None}, {"header": 0x84, "value": 1},
                          {"header": 0x82, "value": 2}, {"header": 0x01, "value": None}]},
             "four entries, the depth: each handed what the entry before is"),
        ],
        "a chain that hands each entry whether the entry before has the identifier 4, an "
        "input the entry does not say (docs/adr/0065 §6 R8b): no law holds the entries, the "
        "list is its entries alone, and the walk hands each what the entry before is as it "
        "writes it. An entry that refuses refuses the chain.",
        [
            ({"entries": [{"header": 0x84, "value": None}, {"header": 0x02, "value": None}]},
             PRESENT_IF_MISMATCH, "no value on an entry after one of identifier 4"),
            ({"entries": [{"header": 0x02, "value": 5}]},
             PRESENT_IF_MISMATCH, "a value on the first entry, which is handed it clear"),
            ({"entries": [{"header": 0x82, "value": None}, {"header": 0x04, "value": 3}]},
             PRESENT_IF_MISMATCH, "a value on an entry after identifier 2, wide clear"),
        ],
    ),
    "codec_source_leaf": Fixture(
        [
            ({"body": {"arm": "codec_variant_session_open", "body": {"version": 7}}},
             "the open arm alone: its caller holds the tag 0"),
            ({"body": {"arm": "codec_variant_session_open", "body": {"version": 0x0102}}},
             "the open arm's version, high byte first"),
            ({"body": {"arm": "codec_variant_session_close", "body": {"reason": 4}}},
             "the close arm alone, decoded under the tag 1"),
        ],
        "a variant with no tag of its own: its wire is the arm alone, and its caller hands "
        "the decode the tag of the arm, which a case states in its tag.",
    ),
    "codec_source_parent_tag": Fixture(
        [
            ({"hdr": 0x00, "body": {"body": {"arm": "codec_variant_session_open",
                                            "body": {"version": 7}}}},
             "the open arm: kind clear"),
            ({"hdr": 0x80, "body": {"body": {"arm": "codec_variant_session_open",
                                            "body": {"version": 7}}}},
             "more set beside the open arm"),
            ({"hdr": 0x01, "body": {"body": {"arm": "codec_variant_session_close",
                                            "body": {"reason": 4}}}},
             "the close arm: kind set"),
            ({"hdr": 0x81, "body": {"body": {"arm": "codec_variant_session_close",
                                            "body": {"reason": 4}}}},
             "more set beside the close arm"),
            ({"hdr": 0x7F, "body": {"body": {"arm": "codec_variant_session_close",
                                            "body": {"reason": 0xFF}}}},
             "the bits no flag names are kept"),
        ],
        "a codec that embeds a variant with no tag of its own and holds the tag in the flag "
        "hdr.kind (<sce:variant-dispatch>): the encode derives the flag from the arm the body "
        "holds, and the decode hands the body what it read there.",
    ),
    "codec_every_arm_says_near": Fixture(
        [
            ({"id": 7, "suffix": [0x61]}, "N set: the suffix and its length follow the id",
             {"N": 1}),
            ({"id": 7, "suffix": None}, "N clear: the id alone", {"N": 0}),
            ({"id": 0, "suffix": []}, "N set and an empty suffix: its length is zero",
             {"N": 1}),
            ({"id": 0xFF, "suffix": [1, 2, 3, 4, 5, 6, 7, 8]}, "the suffix at its bound of eight",
             {"N": 1}),
        ],
        "an arm that says its flag input N (docs/adr/0065 §6 R4a): set exactly where the "
        "suffix is there, its length derived with it.",
    ),
    "codec_every_arm_says_far": Fixture(
        [
            ({"route": 0x0102}, "bare clear: the route, high byte first", {"bare": 0}),
            ({"route": None}, "bare set: nothing", {"bare": 1}),
        ],
        "an arm that says its flag input bare at the other polarity: set exactly where the "
        "route is absent.",
    ),
    "codec_every_arm_says": Fixture(
        [
            ({"body": {"arm": "codec_every_arm_says_near", "body": {"id": 7, "suffix": [0x61]}}},
             "the near arm with its suffix says N set", {"N": 1}),
            ({"body": {"arm": "codec_every_arm_says_near", "body": {"id": 7, "suffix": None}}},
             "the near arm without it says N clear", {"N": 0}),
            ({"body": {"arm": "codec_every_arm_says_far", "body": {"route": 0x0102}}},
             "the far arm with its route says N clear", {"N": 0}),
            ({"body": {"arm": "codec_every_arm_says_far", "body": {"route": None}}},
             "the far arm without it says N set, and writes nothing", {"N": 1}),
        ],
        "a variant with no tag of its own, every arm of which says the flag input N, the far "
        "arm at the other polarity (docs/adr/0065 §6 R4d): a value holds one arm, so every "
        "value says N, and the encode takes none.",
    ),
    "codec_every_arm_says_parent": Fixture(
        [
            ({"header": 0x60, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": [0x61]}}}},
             "the near arm with its suffix: N and M set"),
            ({"header": 0x40, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": None}}}},
             "the near arm without it: M alone"),
            ({"header": 0x00, "body": {"body": {"arm": "codec_every_arm_says_far",
                                               "body": {"route": 0x0102}}}},
             "the far arm with its route: neither"),
            ({"header": 0x20, "body": {"body": {"arm": "codec_every_arm_says_far",
                                               "body": {"route": None}}}},
             "the far arm without it: N alone, and no body bytes"),
            ({"header": 0x9F, "body": {"body": {"arm": "codec_every_arm_says_far",
                                               "body": {"route": 0x0102}}}},
             "the bits beside N and M are kept"),
        ],
        "a codec whose header holds the flag input its body says (N, bound to header.N) and "
        "the tag of the body's arm (M, <sce:variant-dispatch flag=\"header.M\">): every arm "
        "says N (docs/adr/0065 §6 R4d), so both bits are derived from the arm the body holds.",
    ),
    "codec_some_arms_say_plain": Fixture(
        [
            ({"id": 7}, "one byte"),
            ({"id": 0xFF}, "one byte at its largest"),
        ],
        "an arm that reads no flag input.",
    ),
    "codec_some_arms_say": Fixture(
        [
            ({"body": {"arm": "codec_every_arm_says_near", "body": {"id": 7, "suffix": [0x61]}}},
             "the near arm with its suffix says N set", {"N": 1}),
            ({"body": {"arm": "codec_every_arm_says_near", "body": {"id": 7, "suffix": None}}},
             "the near arm without it says N clear", {"N": 0}),
            ({"body": {"arm": "codec_some_arms_say_plain", "body": {"id": 7}}},
             "the plain arm says nothing of N, handed clear", {"N": 0}),
            ({"body": {"arm": "codec_some_arms_say_plain", "body": {"id": 7}}},
             "the plain arm says nothing of N, handed set", {"N": 1}),
        ],
        "a variant with no tag of its own that hands the flag input N to one arm of two "
        "(docs/adr/0065 §6 R4e): a value in that arm says N, and one in the other has no bit "
        "N could change and says nothing of it.",
    ),
    "codec_some_arms_say_parent": Fixture(
        [
            ({"header": 0x60, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": [0x61]}}}},
             "the near arm with its suffix, N set as it says"),
            ({"header": 0x40, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": None}}}},
             "the near arm without it, N clear as it says"),
            ({"header": 0x00, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the plain arm, N clear: the value's own"),
            ({"header": 0x20, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the plain arm, N set: the value's own"),
            ({"header": 0xBF, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the bits beside M are the value's, N among them"),
        ],
        "a codec whose header holds the flag input N its body says in some values only "
        "(docs/adr/0065 §6 R4e) and the tag of the body's arm (M, <sce:variant-dispatch>). "
        "M is derived from the arm; N is the value's own, held to the arm where the arm says "
        "it, and the encode refuses a value whose N says otherwise.",
        [
            ({"header": 0x20, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": None}}}},
             PRESENT_IF_MISMATCH, "N set where the near arm without its suffix says it clear"),
            ({"header": 0x40, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": [0x61]}}}},
             PRESENT_IF_MISMATCH, "N clear where the near arm with its suffix says it set"),
        ],
    ),
    "codec_some_arms_say_forward": Fixture(
        [
            ({"header": 0x40, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": [0x61]}}}},
             "the near arm with its suffix says the input N set", {"N": 1}),
            ({"header": 0x40, "body": {"body": {"arm": "codec_every_arm_says_near",
                                               "body": {"id": 7, "suffix": None}}}},
             "the near arm without it says N clear", {"N": 0}),
            ({"header": 0x00, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the plain arm says nothing of N, handed clear", {"N": 0}),
            ({"header": 0x00, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the plain arm says nothing of N, handed set", {"N": 1}),
            ({"header": 0xBF, "body": {"body": {"arm": "codec_some_arms_say_plain",
                                               "body": {"id": 7}}}},
             "the bits beside M are kept", {"N": 0}),
        ],
        "a codec that hands its flag input N on to a body always there that says it in some "
        "values only (docs/adr/0065 §6 R4a, R4e): the value says N as the body does, nothing "
        "where the body holds the arm that does not read it, and the encode takes none. M "
        "holds the tag of the body's arm (<sce:variant-dispatch>).",
    ),
    "codec_variant_tag_except_unit": Fixture(
        [({}, "an extension of the unit encoding: nothing")],
        "a body of no field: its value states nothing and its frame is empty.",
    ),
    "codec_variant_tag_except_qos": Fixture(
        [({"value": 0}, "zero, one VLE byte"), ({"value": 0x80}, "two VLE bytes")],
        "a body of the z64 encoding: one VLE.",
    ),
    "codec_variant_tag_except_node_id": Fixture(
        [({"value": 7}, "one VLE byte"), ({"value": 0x4000}, "three VLE bytes")],
        "a body of the z64 encoding: one VLE.",
    ),
    "codec_variant_tag_except_timestamp": Fixture(
        [
            ({"value": []}, "no bytes: the length alone"),
            ({"value": [1, 2, 3]}, "three bytes after their VLE length"),
            ({"value": list(range(16))}, "sixteen bytes, the bound"),
        ],
        "a body of the zbuf encoding: bytes whose VLE length is derived from them.",
    ),
    "codec_variant_tag_except_by_enc": Fixture(
        [
            ({"body": {"arm": TE_UNIT, "body": {}}}, "encoding 0, unit: no bytes"),
            ({"body": {"arm": TE_QOS, "body": {"value": 5}}}, "encoding 1, z64"),
            ({"body": {"arm": TE_TIMESTAMP, "body": {"value": [9, 8]}}},
             "encoding 2, zbuf"),
            ({"body": {"tag": 3, "body": {}}}, "encoding 3, which no arm names: the default arm"),
            ({"body": {"tag": 0xFF, "body": {}}}, "the largest tag the caller can hand"),
        ],
        "a variant with no tag of its own, read by the encoding its caller hands it: an arm "
        "for each of unit, z64 and zbuf, and a default arm for every other tag.",
    ),
    "codec_variant_tag_except_plain": Fixture(
        [
            ({"header": 0x21, "body": {"arm": TE_QOS, "body": {"value": 5}}},
             "the arm 0x21, Z clear"),
            ({"header": 0xA1, "body": {"arm": TE_QOS, "body": {"value": 5}}},
             "the arm 0x21 with Z set: Z is no bit of the tag, so the same arm"),
            ({"header": 0x42, "body": {"arm": TE_TIMESTAMP, "body": {"value": [1, 2]}}},
             "the arm 0x42, Z clear"),
            ({"header": 0xC2, "body": {"arm": TE_TIMESTAMP, "body": {"value": []}}},
             "the arm 0x42 with Z set"),
            ({"header": 0x05, "body": {"tag": 0x05, "body": {}}},
             "a tag no arm names: the default arm writes it into the bits it covers"),
            ({"header": 0x85, "body": {"tag": 0x05, "body": {}}},
             "the same tag with Z set: still the default arm, holding 0x05"),
            ({"header": 0x33, "body": {"tag": 0x33, "body": {}}},
             "0x33, an arm of the full entry and none of this one: the default arm"),
            ({"header": 0x00, "body": {"tag": 0x00, "body": {}}}, "the least tag of the domain"),
            ({"header": 0xFF, "body": {"tag": 0x7F, "body": {}}},
             "the largest tag of the domain, with Z set beside it"),
        ],
        "a variant on the whole header with Z left out (tag-except=\"header.Z\", docs/adr/0100 "
        "§1.1): the arm is chosen by header & 0x7F, its tag written into those bits, and Z "
        "is the value's own.",
    ),
    "codec_variant_tag_except": Fixture(
        [
            ({"header": 0x21, "body": {"arm": TE_QOS, "body": {"value": 4}}},
             "the arm 0x21, the arm marked as the default"),
            ({"header": 0xA1, "body": {"arm": TE_QOS, "body": {"value": 4}}},
             "the arm 0x21 with Z set"),
            ({"header": 0x42, "body": {"arm": TE_TIMESTAMP, "body": {"value": [7, 7]}}},
             "the arm 0x42"),
            ({"header": 0xC2, "body": {"arm": TE_TIMESTAMP, "body": {"value": [7, 7]}}},
             "the arm 0x42 with Z set"),
            ({"header": 0x33, "body": {"arm": TE_NODE_ID, "body": {"value": 0x80}}},
             "the arm 0x33, M set by the tag"),
            ({"header": 0xB3, "body": {"arm": TE_NODE_ID, "body": {"value": 0x80}}},
             "the arm 0x33 with Z set"),
            ({"header": 0x04, "body": {"arm": TE_BY_ENC, "body": {}}},
             "the arm 0x04, whose body's encoding 0 is its own: the unit arm, stated alone"),
            ({"header": 0x84, "body": {"arm": TE_BY_ENC, "body": {}}},
             "the arm 0x04 with Z set"),
            ({"header": 0x05, "body": {"tag": 0x05,
                                       "body": {"body": {"arm": TE_UNIT, "body": {}}}}},
             "the default arm, encoding 0: its body holds the unit arm"),
            ({"header": 0x25, "body": {"tag": 0x25,
                                       "body": {"body": {"arm": TE_QOS,
                                                         "body": {"value": 9}}}}},
             "the default arm, encoding 1: its body holds the z64 arm"),
            ({"header": 0xC5, "body": {"tag": 0x45,
                                       "body": {"body": {"arm": TE_TIMESTAMP,
                                                         "body": {"value": [1]}}}}},
             "the default arm, encoding 2, with Z set: its body holds the zbuf arm"),
            ({"header": 0x65, "body": {"tag": 0x65,
                                       "body": {"body": {"tag": 3, "body": {}}}}},
             "the default arm, encoding 3: its body's default arm holds 3"),
            ({"header": 0xB1, "body": {"tag": 0x31,
                                       "body": {"body": {"arm": TE_QOS,
                                                         "body": {"value": 1}}}}},
             "0x31, M and encoding 1 with no arm's id: the default arm, with Z set"),
        ],
        "the entry of an extension chain (docs/adr/0100 §1.5) without its refusals: a "
        "variant on the whole header with Z left out, whose default arm's body is read by "
        "the encoding, two bits inside the tag (§1.2). The encode writes the tag into the "
        "bits it covers and holds the body's arm to the one they name; Z is the value's own. "
        "The arm 0x04 holds the same body, whose encoding its tag fixes, so it holds the "
        "body's unit arm alone.",
    ),
    "codec_variant_tag_except_chain": Fixture(
        [
            ({"extensions": [{"header": 0x21, "body": {"arm": TE_QOS, "body": {"value": 1}}}]},
             "one entry: Z clear, as the chain derives it"),
            ({"extensions": [
                {"header": 0xA1, "body": {"arm": TE_QOS, "body": {"value": 1}}},
                {"header": 0xC2, "body": {"arm": TE_TIMESTAMP, "body": {"value": [5]}}},
                {"header": 0x05, "body": {"tag": 0x05, "body": {}}},
            ]}, "three entries: Z set on all but the last, each read by its tag without Z"),
            ({"extensions": [
                {"header": 0x85, "body": {"tag": 0x05, "body": {}}},
                {"header": 0x21, "body": {"arm": TE_QOS, "body": {"value": 2}}},
            ]}, "a default entry first, Z set by the chain: its tag is still 0x05"),
        ],
        "a chain that ends on Z, the flag its entry's tag leaves out (docs/adr/0100 §1.1): "
        "the chain sets Z where an entry stands, and the arm of an entry is chosen by its "
        "header without Z, wherever it stands.",
    ),
    "codec_variant_dispatch_at_arm": Fixture(
        [
            ({"header": 0x01, "body": {"arm": TE_QOS, "body": {"value": 9}}},
             "the arm 0x1, whose body takes no tag: enc is the value's own, 0"),
            ({"header": 0xB1, "body": {"arm": TE_QOS, "body": {"value": 9}}},
             "the arm 0x1 with enc 3 and more set, both the value's own"),
            ({"header": 0x02, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"arm": TE_UNIT, "body": {}}}}},
             "the arm 0x2: enc derived from its body's unit arm, 0"),
            ({"header": 0x12, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"arm": TE_QOS,
                                                         "body": {"value": 300}}}}},
             "the arm 0x2: enc derived from its body's z64 arm, 1"),
            ({"header": 0xA2, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"arm": TE_TIMESTAMP,
                                                         "body": {"value": [1, 2, 3]}}}}},
             "the arm 0x2: enc 2 from its body's zbuf arm, more set beside it"),
            ({"header": 0x32, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"tag": 3, "body": {}}}}},
             "the arm 0x2: enc 3 from its body's default arm"),
            ({"header": 0x00, "body": {"tag": 0, "body": {"body": {"arm": TE_UNIT, "body": {}}}}},
             "the default arm with kind 0: enc 0 from its body's unit arm"),
            ({"header": 0x13, "body": {"tag": 3,
                                       "body": {"body": {"arm": TE_QOS,
                                                         "body": {"value": 1}}}}},
             "the default arm with kind 3: enc 1 from its body's z64 arm"),
            ({"header": 0xA7, "body": {"tag": 7,
                                       "body": {"body": {"arm": TE_TIMESTAMP,
                                                         "body": {"value": []}}}}},
             "the default arm with kind 7, more set: enc 2 from its body's zbuf arm"),
            ({"header": 0x34, "body": {"tag": 4, "body": {"body": {"tag": 3, "body": {}}}}},
             "the default arm with kind 4: enc 3 from its body's default arm"),
        ],
        "a dispatch outside the variant's tag at an arm and at the default arm (docs/adr/0100 "
        "§1.2): where the value holds either, enc is derived from the arm its body holds, as "
        "an embed's is, and the decode hands the body what it read; where the value holds "
        "the arm 0x1, enc is the value's own. The body's default arm holds any tag of a byte "
        "past its arms, and the encode refuses one enc has no bits for.",
        refused=[
            ({"header": 0x02, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"tag": 4, "body": {}}}}},
             LENGTH_OUT_OF_RANGE,
             "the arm 0x2: its body's default arm holds 4, one past enc, whose low bits are the "
             "unit arm's"),
            ({"header": 0x12, "body": {"arm": TE_BY_ENC,
                                       "body": {"body": {"tag": 5, "body": {}}}}},
             LENGTH_OUT_OF_RANGE,
             "the arm 0x2: its body's default arm holds 5, whose low bits are the z64 arm's"),
            ({"header": 0x34, "body": {"tag": 4, "body": {"body": {"tag": 0xFF, "body": {}}}}},
             LENGTH_OUT_OF_RANGE,
             "the default arm with kind 4: its body's holds the most a byte does, whose low "
             "bits are the default arm's own 3"),
        ],
    ),
    "codec_fixed": Fixture(
        [
            ({"header": 0x14, "payload": 5},
             "kind 0 and magic 0xA in the header, then version 300 as 0xAC 0x02"),
            ({"header": 0x34, "payload": 0xFF}, "ack set beside the fixed bits of the header"),
        ],
        "a fixed flag and a fixed VLE field (docs/adr/0100 §3): the value states neither, the "
        "encode writes each, and the decode refuses a frame that holds another.",
        rejects=[
            ([0x16, 0xAC, 0x02, 5], FIXED_VALUE_MISMATCH,
             "header.magic reads 0xB, its lowest bit off the fixed 0xA"),
            ([0x04, 0xAC, 0x02, 5], FIXED_VALUE_MISMATCH,
             "header.magic reads 0x2, its highest bit off the fixed 0xA"),
            ([0x15, 0xAC, 0x02, 5], FIXED_VALUE_MISMATCH,
             "header.kind reads 1, and the document fixes 0"),
            ([0x14, 0xAD, 0x02, 5], FIXED_VALUE_MISMATCH,
             "version reads 301, one bit off the fixed 300"),
        ],
    ),
    "codec_fixed_other": Fixture(
        [
            ({"header": 0x01, "code": 9},
             "kind 1 in the header, then the marker 0xCAFE, most significant byte first"),
            ({"header": 0x03, "code": 0xFF}, "urgent set beside the fixed kind"),
        ],
        "a fixed flag and a fixed field of sixteen bits, in a layout whose fields lie at their "
        "declared bytes (docs/adr/0100 §3): the value states neither.",
        rejects=[
            ([0x01, 0xCA, 0xFF, 9], FIXED_VALUE_MISMATCH,
             "marker reads 0xCAFF, its lowest bit off the fixed 0xCAFE"),
            ([0x01, 0x4A, 0xFE, 9], FIXED_VALUE_MISMATCH,
             "marker reads 0x4AFE, its highest bit off the fixed 0xCAFE"),
            ([0x00, 0xCA, 0xFE, 9], FIXED_VALUE_MISMATCH,
             "header.kind reads 0, and the document fixes 1"),
        ],
    ),
    "codec_fixed_parent": Fixture(
        [
            ({"body": {"arm": "codec_fixed", "body": {"header": 0x14, "payload": 5}}},
             "kind 0 names the arm of codec_fixed, whose frame is the whole frame"),
            ({"body": {"arm": "codec_fixed", "body": {"header": 0x34, "payload": 0}}},
             "the same arm with ack set"),
            ({"body": {"arm": "codec_fixed_other", "body": {"header": 0x01, "code": 9}}},
             "kind 1 names the arm of codec_fixed_other"),
        ],
        "a peek-byte parent whose arms' bodies fix the flag the peek reads (docs/adr/0100 §3): "
        "the arm's own first byte holds the tag, so the body states the constant its arm is "
        "named by, and a frame the tag names an arm for is held to that arm's other fixed "
        "elements.",
        rejects=[
            ([0x16, 0xAC, 0x02, 5], FIXED_VALUE_MISMATCH,
             "kind 0 names codec_fixed, whose magic reads 0xB and not 0xA"),
            ([0x14, 0xAD, 0x02, 5], FIXED_VALUE_MISMATCH,
             "kind 0 names codec_fixed, whose version reads 301 and not 300"),
            ([0x01, 0xCA, 0xFF, 9], FIXED_VALUE_MISMATCH,
             "kind 1 names codec_fixed_other, whose marker reads 0xCAFF and not 0xCAFE"),
        ],
    ),
    "codec_fixed_sync": Fixture(
        [
            ({}, "the value states nothing: sync 0xA55A, most significant byte first, then "
                 "mode 2"),
        ],
        "a codec whose every element the document fixes, one a field of an enum "
        "(docs/adr/0100 §3): the value holds no member, the encode writes the frame from the "
        "document alone, and the decode holds mode to its number as it holds any fixed field.",
        rejects=[
            ([0xA5, 0x5B, 0x02], FIXED_VALUE_MISMATCH,
             "sync reads 0xA55B, its lowest bit off the fixed 0xA55A"),
            ([0xA5, 0x5A, 0x03], FIXED_VALUE_MISMATCH,
             "mode reads 3, another variant of the enum than the fixed 2"),
            ([0xA5, 0x5A, 0x10], FIXED_VALUE_MISMATCH,
             "mode reads 16, which no variant declares, and is held to the fixed 2 first"),
        ],
    ),
    "codec_fixed_tagged": Fixture(
        [
            ({"body": {"arm": "codec_variant_session_open", "body": {"version": 0x0102}}},
             "epoch 300 as 0xAC 0x02, then the open arm's tag and its body"),
            ({"body": {"arm": "codec_variant_session_close", "body": {"reason": 3}}},
             "the close arm after the same epoch"),
            ({"body": {"tag": 0x7F, "body": {"reason": 9}}},
             "a tag no arm names: the default arm keeps it, after the same epoch"),
        ],
        "a fixed field ahead of a variant (docs/adr/0100 §3): the value holds the arm alone, "
        "the encode writes the epoch before the arm's tag, and the decode holds the frame to "
        "it before it reads the tag.",
        rejects=[
            ([0xAD, 0x02, 0x01, 0x01, 0x02], FIXED_VALUE_MISMATCH,
             "epoch reads 301, one bit off the fixed 300, ahead of the open arm"),
            ([0x2C, 0x02, 0x03], FIXED_VALUE_MISMATCH,
             "epoch reads 44 in one byte, ahead of the close arm"),
        ],
    ),
    "codec_text_tail": Fixture(
        [
            ({"kind": 1, "name": "ok"}, "a text of two bytes, the rest of the frame"),
            ({"kind": 2, "name": "h\u00e9llo"}, "five characters in six bytes: the frame "
                                                "ends where the UTF-8 does"),
            ({"kind": 3, "name": ""}, "the empty text: the frame ends after kind"),
            ({"kind": 4, "name": "abcdefghijklmnop"}, "a text of sixteen bytes, at its bound"),
        ],
        "a text that is the rest of its frame (docs/adr/0099, amendment of 2026-12-17): the "
        "encode writes its UTF-8 and nothing after it, and the decode reads every byte left "
        "and refuses bytes that are no UTF-8, as it refuses those of a text a length measures.",
        rejects=[
            ([0x01, 0xC3, 0x28], INVALID_UTF8,
             "the text bytes C3 28 are a lead byte with no continuation"),
            ([0x01, 0x6F, 0xED, 0xA0, 0x80], INVALID_UTF8,
             "the text ends in the three bytes of the surrogate U+D800"),
            ([0x01, 0xC0, 0xAF], INVALID_UTF8,
             "the text bytes C0 AF spell a slash in two bytes, longer than UTF-8 allows"),
            ([0x01, 0x6F, 0x6B, 0xE2, 0x82], INVALID_UTF8,
             "the frame ends inside the three bytes of a character"),
        ],
    ),
    "codec_text_tail_parent": Fixture(
        [
            ({"body": {"kind": 1, "name": "ok"}, "trailer": 0x7E},
             "size 3 bounds the body, whose text ends before the trailer"),
            ({"body": {"kind": 3, "name": ""}, "trailer": 0},
             "size 1: a body of kind alone, its text empty"),
        ],
        "a text that is the rest of a body's frame, the body embedded by sce:length-from "
        "(docs/adr/0099, amendment of 2026-12-17): the size the encode derives from the "
        "body's bytes bounds the text, and the parent reads on after it.",
        rejects=[
            ([0x03, 0x01, 0xFF, 0xFE, 0x00], INVALID_UTF8,
             "the body's text FF FE is no UTF-8, inside the bytes size bounds"),
        ],
    ),
    "codec_value_constraints": Fixture(
        [
            (VALUE_LEAST, "the least end of each range, and a byte string whose last byte "
                          "alone is not zero"),
            ({"header": 0x7F, "port": 0xFFF0, "level": 100, "count": 0xFFFFFFFF,
              "key": [0] * 15 + [0x80], "token": [0xFF]},
             "the most end of each range, and a key of sixteen bytes whose last alone is not "
             "zero"),
            ({"header": 0x25, "port": 0x1234, "level": 50, "count": 300, "key": [0, 7],
              "token": [9, 0]},
             "a value inside each range, the count in two bytes of its VLE"),
        ],
        "the values a frame holds, narrowed by the document (docs/adr/0100 §6): a range on a "
        "carrier, on a number of bits and on a VLE, either end left out, and two byte strings "
        "that hold a byte other than zero. The encode refuses a value that breaks a rule "
        "before its first byte, and the decode a frame that holds one where it reads the "
        "element.",
        refused=[
            (VALUE_LEAST | {"header": 0x00}, VALUE_OUT_OF_RANGE,
             "header 0, below the least end 1: kind and prio both zero"),
            (VALUE_LEAST | {"header": 0x80}, VALUE_OUT_OF_RANGE,
             "header 0x80, one past the most end 0x7F: the bit no flag holds set"),
            (VALUE_LEAST | {"port": 0}, VALUE_OUT_OF_RANGE, "port 0, below the least end 1"),
            (VALUE_LEAST | {"port": 0xFFF1}, VALUE_OUT_OF_RANGE,
             "port 0xFFF1, one past the most end 0xFFF0"),
            (VALUE_LEAST | {"level": 101}, VALUE_OUT_OF_RANGE,
             "level 101, one past a range with no least end"),
            (VALUE_LEAST | {"count": 0}, VALUE_OUT_OF_RANGE,
             "count 0, below a range with no most end"),
            (VALUE_LEAST | {"key": [0, 0, 0]}, BYTES_ALL_ZERO, "a key of three zeros"),
            (VALUE_LEAST | {"key": []}, BYTES_ALL_ZERO, "an empty key"),
            (VALUE_LEAST | {"token": [0]}, BYTES_ALL_ZERO, "a token of one zero"),
            (VALUE_LEAST | {"token": []}, BYTES_ALL_ZERO, "an empty token"),
        ],
        rejects=[
            ([0x00, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "header reads 0, below the least end 1"),
            ([0x80, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "header reads 0x80, one past the most end 0x7F"),
            ([0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "port reads 0, below the least end 1"),
            ([0x01, 0xFF, 0xF1, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "port reads 0xFFF1, one past the most end 0xFFF0"),
            ([0x01, 0x00, 0x01, 0x65, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "level reads 101, one past a range with no least end"),
            ([0x01, 0x00, 0x01, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x01], VALUE_OUT_OF_RANGE,
             "count reads 0, below a range with no most end"),
            ([0x01, 0x00, 0x01, 0x00, 0x01, 0x80, 0x00, 0x01, 0x00, 0x00, 0x01],
             VALUE_OUT_OF_RANGE, "count reads 0 in two bytes of its VLE, held by its value"),
            ([0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01], BYTES_ALL_ZERO,
             "key reads one byte, a zero"),
            ([0x01, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01], BYTES_ALL_ZERO,
             "key_len reads 0, so the key is empty"),
            ([0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00], BYTES_ALL_ZERO,
             "token reads three zeros to the end of the frame"),
            ([0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01], BYTES_ALL_ZERO,
             "the frame ends after the key, so the token is empty"),
        ],
    ),
    "codec_variant_refuse_short": Fixture(
        [({"header": 0x00, "payload": 5}, "op 0 in the header presented whole, then one byte")],
        "the arm of a peeked op 0: its header, then one byte.",
    ),
    "codec_variant_refuse_long": Fixture(
        [({"header": 0x01, "payload": 0x1234}, "op 1 in the header, then two bytes low first")],
        "the arm of a peeked op 1: its header, then two bytes.",
    ),
    "codec_variant_refuse_peeked": Fixture(
        [
            ({"body": {"arm": RF_SHORT, "body": {"header": 0x00, "payload": 5}}},
             "op 0: the short arm, its header the peeked byte"),
            ({"body": {"arm": RF_LONG, "body": {"header": 0xFD, "payload": 0x1234}}},
             "op 1 with the header's other bits set: the long arm"),
        ],
        "a refusal on a peek-byte flag (docs/adr/0100 §2): op 0 and 1 name an arm and the "
        "refusal covers 2 and 3, so the decode refuses a frame whose first byte holds op 2 or "
        "3 with the rule 0, and no value holds one.",
        rejects=[
            ([0x02, 0x05], TAG_REFUSED, "op 2, the least tag the refusal covers"),
            ([0xFF, 0x05, 0x00], TAG_REFUSED, "op 3 with every other bit of the byte set"),
        ],
    ),
    "codec_variant_refuse_by_enc": Fixture(
        [
            ({"body": {"arm": TE_UNIT, "body": {}}}, "encoding 0, unit: no bytes"),
            ({"body": {"arm": TE_QOS, "body": {"value": 5}}}, "encoding 1, z64"),
            ({"body": {"tag": 2, "body": {}}},
             "encoding 2, which no arm names and no refusal covers: the default arm"),
            ({"body": {"tag": 0xFE, "body": {}}},
             "the largest tag the caller can hand that the refusal does not cover"),
        ],
        "a refusal on the tag a caller hands (docs/adr/0100 §2): every tag whose two low bits "
        "are 3 is refused, so the default arm holds none of them.",
    ),
    "codec_variant_refuse": Fixture(
        [
            ({"header": 0x01, "body": {"arm": TE_QOS, "body": {"value": 4}}},
             "kind 1, the arm marked as the default"),
            ({"header": 0xB1, "body": {"arm": TE_QOS, "body": {"value": 0x80}}},
             "kind 1 with enc 3 and more set, both the value's own"),
            ({"header": 0x02, "body": {"arm": RF_PEEKED, "body": {
                "body": {"arm": RF_SHORT, "body": {"header": 0x00, "payload": 5}}}}},
             "kind 2: its body peeks op 0"),
            ({"header": 0x02, "body": {"arm": RF_PEEKED, "body": {
                "body": {"arm": RF_LONG, "body": {"header": 0xFD, "payload": 0x1234}}}}},
             "kind 2: its body peeks op 1"),
            ({"header": 0x03, "body": {"arm": RF_BY_ENC,
                                       "body": {"body": {"arm": TE_UNIT, "body": {}}}}},
             "kind 3: enc derived from its body's unit arm, 0"),
            ({"header": 0x13, "body": {"arm": RF_BY_ENC,
                                       "body": {"body": {"arm": TE_QOS, "body": {"value": 7}}}}},
             "kind 3: enc derived from its body's z64 arm, 1"),
            ({"header": 0xA3, "body": {"arm": RF_BY_ENC,
                                       "body": {"body": {"tag": 2, "body": {}}}}},
             "kind 3: enc 2 from its body's default arm, more set beside it"),
            ({"header": 0x00, "body": {"tag": 0, "body": {"value": 1}}},
             "kind 0, which no arm names and no refusal covers: the default arm"),
            ({"header": 0x9B, "body": {"tag": 0xB, "body": {"value": 2}}},
             "kind 11, the largest no refusal covers, with enc 1 and more set"),
            ({"header": 0x07, "body": {"tag": 7, "body": {"value": 3}}},
             "kind 7, beside the kind 8 the second refusal covers"),
        ],
        "a variant that refuses the tags its rules cover (docs/adr/0100 §2): on an own flag, "
        "a refusal in force in every build and one in force where strict-refusal is on, which "
        "the default build turns on; on a peek-byte flag in the arm 2's body and on the tag "
        "its caller hands in the arm 3's. The decode tests the arms, then the refusals in "
        "order, then the default arm, and no value holds a refused tag.",
        rejects=[
            ([0x0C, 0x00], TAG_REFUSED, "kind 12, the least tag the first refusal covers"),
            ([0xFF, 0x00], TAG_REFUSED, "kind 15 with enc 3 and more set: the first refusal"),
            ([0x08, 0x00], TAG_REFUSED,
             "kind 8, which the second refusal covers where strict-refusal is on"),
            ([0x02, 0x02, 0x05], TAG_REFUSED,
             "kind 2, whose body peeks op 2: the body's own refusal"),
            ([0x33], TAG_REFUSED, "kind 3 with enc 3, which its body's refusal covers"),
        ],
        refused=[
            ({"header": 0x03, "body": {"arm": RF_BY_ENC,
                                       "body": {"body": {"tag": 4, "body": {}}}}},
             LENGTH_OUT_OF_RANGE,
             "kind 3: its body's default arm holds 4, one past enc, whose low bits are the "
             "unit arm's"),
            ({"header": 0x23, "body": {"arm": RF_BY_ENC,
                                       "body": {"body": {"tag": 0xFE, "body": {}}}}},
             LENGTH_OUT_OF_RANGE,
             "kind 3: its body's default arm holds the most its refusal leaves it, whose low "
             "bits are the default arm's own 2"),
        ],
    ),
    "codec_repeat_until_unmatched_push": Fixture(
        [({"header": 0x1D, "payload": 9}, "mid 0x1d in the header, then one byte")],
        "a message of the id 0x1d: its header, then one byte.",
    ),
    "codec_repeat_until_unmatched_declare": Fixture(
        [({"header": 0x3E, "id": 0x0102}, "mid 0x1e with a flag of its own, then two bytes")],
        "a message of the id 0x1e: its header, then two bytes.",
    ),
    "codec_repeat_until_unmatched_message": Fixture(
        [
            (UM_PUSH, "the id 0x1d: one message of one byte after its header"),
            (UM_DECLARE, "the id 0x1e: two bytes after its header"),
        ],
        "the element of a list ended by lookahead (docs/adr/0100 §5): a variant on the peeked "
        "id with no default arm, whose refusal covers 0x1f.",
        rejects=[
            ([0x1F, 0x00], TAG_REFUSED, "the id 0x1f, which the refusal covers"),
            ([0xFF], TAG_REFUSED, "the id 0x1f with every flag bit set"),
            ([0x04], TAG_UNMATCHED, "the id 4, which no arm names and the refusal does not "
                                    "cover: where a list of these messages ends"),
            ([0x00, 0x01], TAG_UNMATCHED, "the id 0, the least the variant names nothing for"),
        ],
    ),
    "codec_repeat_until_unmatched": Fixture(
        [
            ({"sn": 1, "messages": []}, "no message: keep_alive follows sn"),
            ({"sn": 2, "messages": [UM_PUSH]},
             "one message, then keep_alive, whose id 4 names none"),
            ({"sn": 3, "messages": [UM_DECLARE, UM_PUSH]}, "two messages of either id"),
            ({"sn": 0xFF, "messages": [UM_PUSH, UM_PUSH, UM_DECLARE]},
             "three messages, max-count"),
        ],
        "a list of network-like messages followed by a transport-like message (docs/adr/0100 "
        "§5): no count measures the list, which ends before the first byte whose id no "
        "message names. The encode writes the messages and keep_alive after them; the decode "
        "peeks each byte before it reads a message.",
        rejects=[
            ([0x01, 0x1D, 0x09, 0x1F, 0x04], TAG_REFUSED,
             "the second message begins with the id 0x1f, which the element refuses"),
            ([0x01, 0x1D, 0x01, 0x1D, 0x02, 0x1D, 0x03, 0x1D, 0x04, 0x04], TOO_MANY_ELEMENTS,
             "a fourth message, past max-count, begins before keep_alive"),
            ([0x01, 0x1D, 0x09, 0x05], FIXED_VALUE_MISMATCH,
             "the id 5 names no message, so the list ends before it, and keep_alive holds 5"),
        ],
    ),
    "codec_repeat_until_unmatched_tail": Fixture(
        [
            ({"sn": 1, "messages": []}, "no message: the frame ends after sn"),
            ({"sn": 2, "messages": [UM_DECLARE]}, "one message, ended by the end of the frame"),
            ({"sn": 3, "messages": [UM_PUSH, UM_DECLARE]}, "two messages, max-count"),
        ],
        "a list ended by lookahead that is the codec's last element (docs/adr/0100 §5): the "
        "end of the frame ends it, as a byte its element does not name would.",
        rejects=[
            ([0x01, 0x1D, 0x01, 0x1D, 0x02, 0x1D, 0x03], TOO_MANY_ELEMENTS,
             "a third message, past max-count"),
            ([0x01, 0x3F], TAG_REFUSED, "the first message begins with the refused id 0x1f"),
        ],
    ),
}


def pascal(name: str) -> str:
    return "".join(part[:1].upper() + part[1:] for part in name.split("_"))


def codecs_span(text: str) -> tuple[int, int]:
    """(start, end) of the members of the `codecs` section."""
    opening = text.index('\n  "codecs": {') + len('\n  "codecs": {')
    return opening, text.index("\n  }", opening)


def entry_span(text: str, fixture: str) -> tuple[int, int] | None:
    """(start, end) of `fixture`'s entry in the `codecs` section, the end at the
    line that closes it; `None` where there is none."""
    start, end = codecs_span(text)
    anchor = text.find(f'\n    "{fixture}": {{', start, end)
    if anchor < 0:
        return None
    return anchor, text.index("\n    }", anchor)


def ensure_sources(text: str, fixture: str, description: str) -> str:
    """`text` with a `sources` key in `fixture`'s entry, and the entry itself
    where the file has none, to be filled by [`regenerate`]."""
    found = entry_span(text, fixture)
    if found is None:
        _, end = codecs_span(text)
        entry = (
            f',\n    "{fixture}": {{\n'
            f'      "fixture": "{pascal(fixture)}",\n'
            f"      \"description\": {json.dumps(ABOUT + description, ensure_ascii=True)},\n"
            '      "sources": [\n      ]\n    }'
        )
        return text[:end] + entry + text[end:]
    start, end = found
    if '"sources": [' in text[start:end]:
        return text
    return text[:end] + ',\n      "sources": [\n      ]' + text[end:]


def span(text: str, fixture: str, key: str):
    """(start, end) of the contents of `fixture`'s `key` array."""
    anchor = text.index(f'"{fixture}": {{')
    opening = text.index(f'"{key}": [', anchor) + len(f'"{key}": [')
    closing = text.index("\n      ]", opening)
    return opening, closing


def case_text(case: dict) -> str:
    return "        " + json.dumps(case, ensure_ascii=True)


def with_refused(text: str, fixture: str, wanted: bool) -> str:
    """`text` with a `refused` key last in `fixture`'s entry where `wanted`, to
    be filled by [`regenerate`], and with none where not: the refused cases are
    the model's to write, so a fixture that states none carries none."""
    start, end = entry_span(text, fixture)
    key = ',\n      "refused": ['
    at = text.find(key, start, end)
    if wanted:
        return text if at >= 0 else text[:end] + key + "\n      ]" + text[end:]
    if at < 0:
        return text
    closing = text.index("\n      ]", at + len(key)) + len("\n      ]")
    return text[:at] + text[closing:]


def with_rejects(text: str, fixture: str) -> str:
    """`text` with a `rejects` key in `fixture`'s entry, last where the entry
    has none, to be filled by [`regenerate`]. Only a fixture that states reject
    vectors is given one: the `rejects` of any other are written by hand."""
    start, end = entry_span(text, fixture)
    if '"rejects": [' in text[start:end]:
        return text
    return text[:end] + ',\n      "rejects": [\n      ]' + text[end:]


def regenerate(text: str) -> tuple[str, str]:
    """`text` with each fixture's sources, refused cases and reject vectors
    written, and a report."""
    reports = []
    for fixture, spec in FIXTURES.items():
        written = write(fixture, spec.sources, spec.refused, spec.rejects)
        text = ensure_sources(text, fixture, spec.description)
        start, end = span(text, fixture, "sources")
        body = "\n" + ",\n".join(case_text(item) for item in written.sources)
        text = text[:start] + body + text[end:]
        text = with_refused(text, fixture, bool(written.refused))
        report = f"{fixture}: {len(written.sources)} sources"
        if written.refused:
            start, end = span(text, fixture, "refused")
            body = "\n" + ",\n".join(case_text(item) for item in written.refused)
            text = text[:start] + body + text[end:]
            report += f", {len(written.refused)} refused"
        if written.rejects:
            text = with_rejects(text, fixture)
            start, end = span(text, fixture, "rejects")
            body = "\n" + ",\n".join(case_text(item) for item in written.rejects)
            text = text[:start] + body + text[end:]
            report += f", {len(written.rejects)} rejects"
        reports.append(report + "; the model holds each")
    return text, "\n".join(reports)
