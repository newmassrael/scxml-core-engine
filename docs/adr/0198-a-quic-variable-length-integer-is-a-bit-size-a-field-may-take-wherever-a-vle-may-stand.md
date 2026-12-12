# ADR 0198 — A QUIC variable-length integer is a bit size a field may take wherever a VLE may stand

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored.
- Requested by: a downstream consumer, 2026-12-07, for a QUIC link whose frames carry RFC 9000 variable-length
  integers in the places a Zenoh frame carries a ZInt.
- Related: ADR 0065 (a codec says whether its encode can refuse), ADR 0077 (a declared bound is part of a field's
  type), ADR 0099 (the decode's failure vocabulary), ADR 0118 (a document's cost from its plan), ADR 0138 (a VLE is
  encoded and read by one function out of line), ADR 0155 and ADR 0173 (a cold codec is a table its walker reads).

## Context

A positional codec knows one variable-length integer, `sce:bit-size="vle"`: the Zenoh ZInt, seven data bits a byte
with a continuation flag and a ninth byte of eight. QUIC (RFC 9000 §16) encodes its integers another way: the two
highest bits of the first byte name a length of one, two, four or eight bytes, and the remaining bits of those bytes
are the value, most significant first, so a value holds at most sixty-two bits. A document that states a QUIC frame
has no way to say so: no fixed width reads it, and a ZInt is another wire.

## Decision

**D1. `quic-varint` is a value of `sce:bit-size`.** `bitSizeType` in `schemas/sce-forge-ext.xsd` takes it beside
`vle`, which is unchanged. The model holds it as `BitSize::QuicVarint { width_bits }`, the width of the field's
type; the AST names it `QuicVarint`.

**D2. Its type is unsigned.** `sce:type` is `uint8`, `uint16`, `uint32` or `uint64`; any other is refused at
validation as `vle` refuses one, with `validation/attribute-rule-violated` and the rule written out. No code of its own is
added: the refusal is the same kind of fact as `vle`'s, an attribute whose value a rule forbids with that type.

**D3. A decode reads every length.** The two-bit prefix names the length and the decode reads it, a longer one than
the value needs included: RFC 9000 asks for the shortest encoding only of a frame type, which is a fact of the
document that reads one, not of the integer. A value past the field's width is refused with the failure a VLE past
its width is refused with, `vle-width-overflow`, and the read is past the integer; an input that ends inside the
integer is `need-more-bytes`.

**D4. An encode writes the shortest length.** One byte below 2^6, two below 2^14, four below 2^30, eight from there.
The domain of the field is its type's met with 0 to 2^62 - 1: for `uint8`, `uint16` and `uint32` that is the type,
and the write is total; for `uint64` a value past 2^62 - 1 has no encoding.

**D5. A 64-bit one's refusal is the codec's to state (ADR 0065).** The totality analysis names a `VarintOutOfRange`
refusal at a `uint64` `quic-varint` field whose value the source presents or the codec states (a value a group or
an absent field states), which every backend's encode answers with `vle-width-overflow` before it writes the first
byte of the frame. A number the encode derives into such a field, a length, a
count or an encoded length, is held to 2^62 - 1 as a length is held to the width of its field: it refuses with
`length-out-of-range` unless what it measures has a declared bound (ADR 0077) within 2^62 - 1, and then the encode
is total; the cold table's walker holds such a number to 62 bits by the width it derives it into. A variant tag
is declared: a known arm's tag past 2^62 - 1 is refused at validation (`validation/attribute-rule-violated` on the
arm's `value`), and a default arm's tag is held inside 62 bits, the bits a 64-bit tag of this wire is read from.

**D6. It stands wherever a VLE may.** A plain field; the `sce:length-field` of a `length-ref` field; the count of
an `<sce:repeat count="…">`; the `sce:length-from` of an `<sce:embed>`; a variant's `tag`. Every analysis that knows
a VLE knows it: the size of a frame (one to eight bytes, the shortest encoding of the type's largest value written,
eight received; ADR 0118's cost), the totality analysis, the failure vocabulary, the link rows, the pseudo form and its
reading back, the diagram, the cold tables (`Form::QuicVarint`, ADR 0155 and 0173) and the Rust table printer, the
mesh deployment, and the conformance renderer.

**D7. One read and one write in each runtime.** As ADR 0138 decided for a VLE: each runtime has one read of a QUIC
variable-length integer, out of line, and one write, for every width, and a generated codec calls them by width
(`read_quic_varint_u16`, `write_quic_varint_u16`, and their spellings in Rust, C11, C++, Go, Kotlin, Python and
Swift). The Rust frame reader's read calls the cursor's, so the program holds one decode; the cold forms, the bounded
writes (`QuicVarint<T>` of `u8`, `u16` and `u32`: the write of a `u64` can be refused, and a bounded write is
one that cannot) and the table walker read and write through them. Where a runtime's write has an error of its own
(C11, C++, Go, Kotlin, Python, Swift), its `u64` write refuses a value past 2^62 - 1 itself; the Rust sink's write
is total over what a generated encode hands it, and the encode holds the value with `codec::quic_varint_of` first.

**D8. A length the caller supplies is not decided here.** A field whose length its decode is handed and the frame
does not carry, the destination connection id of a QUIC short header among them, is a parameter of the codec, not a
bit size. A separate record decides it.

## Consequences

- No byte of any existing codec changes: `vle` keeps its model, its names and its runtime functions, and every
  committed tree of generated code regenerates to the same text but its `source-hash` where a fixture document
  changed.
- The AST schema gains one case of `BitSize`; the XSD one enumeration value. Both are additive.
- A codec of a `uint64` `quic-varint` that the source presents states `sce:encode-may-fail="true"`; one of
  `uint8`, `uint16` or `uint32` does not on its account.

## Alternatives considered

- **A parameter of `vle` naming its encoding** (`sce:vle-encoding="quic"`). One name for two wires, and every reader
  of `vle` would read the parameter to know what it reads. Refused: the bit size is the wire.
- **`uint64` refused for `quic-varint`.** QUIC's own integers are 62-bit values carried in 64-bit types, a stream
  offset first among them; a document that cannot say so states a narrower protocol than RFC 9000. Refused.
- **The 64-bit write's refusal inside the runtime only.** The encode's type would not say it can refuse, which ADR
  0065 forbids. Refused; a runtime whose write has an error refuses as well, which is no second statement of the
  rule but the write's own totality.
- **A new diagnostic code for a signed `quic-varint`.** `vle` states the same kind of refusal with
  `validation/attribute-rule-violated`; a second code would split one fact in two. Refused.
- **Refusing a padded encoding on decode.** RFC 9000 §16 does not ask it of an integer, and a peer that pads its
  lengths to a fixed size is a conforming one. Refused.

## Amendment of 2026-12-12: a Rust codec writes through the sink's one write

D7 stands for every runtime but the Rust codec's call. The Rust sink's one write of a QUIC variable-length integer is
`SceSink::write_quic_varint_inner`, the method a sink may write for itself (`CountSink` and the table walker's
count write its length with no encoding made). The writes of each width are one call of it, which no sink writes for
itself, and they leave `SceSink` for `SceSinkExt`, the trait of the writes made of a sink's own methods (ADR 0061,
amendment of 2026-12-12). A printed Rust encode therefore calls `write_quic_varint_inner` with the value widened to
`u64`, in a hot body as the cold form `cold::put_quic_varint` already did, and names no method of `SceSinkExt`, so
no generated module brings that trait into scope. The bytes written are the same; the bounded writes
(`QuicVarint<T>`) and a hand-written caller still write by width.
