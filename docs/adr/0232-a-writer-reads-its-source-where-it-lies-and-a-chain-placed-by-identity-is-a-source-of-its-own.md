# ADR 0232 — A writer reads its source where it lies, and a chain placed by identity is a source of its own

- Status: Proposed (2026-12-16). The acceptance criteria below are fixed before any measurement is read.
- Requested by: a downstream consumer, 2026-12-16 (SR18, W1 of its requests): its records hold what a frame says in
  types of its own, so writing one means copying each record into the codec's parts first, and a chain whose parts
  are placed by identity (ADR 0199, D7) means filling a placed value, place by place, from a record that already
  holds each entry by its identity.
- Amends: ADR 0058 (the source interface a consumer implements, and its amendment of 2026-11-25), ADR 0180 D5 (the
  form trait is sealed and a consumer's value reaches the encode through the parts alone), ADR 0199 D7 (the placed
  parts are the one way to present a chain by identity).
- Related: ADR 0081 (a codec is planned once and each backend prints the plan), ADR 0126 (the writes before a
  variant's body are printed once), ADR 0171 D2 (the entry of an arm, `encode_{arm}`), ADR 0200 (a codec's size,
  found without writing it), ADR 0219 (where a printed write is placed).

## Context

A Rust codec is written from any of its forms (its value, its view, its parts) through one form trait,
`{Codec}Form`, which ADR 0180 D5 sealed: the codec's own unit alone implements it. A consumer's value reaches the
encode through `{Codec}Source`, whose accessors `{Codec}Parts::of` reads once into the parts, and the encode writes
the parts. Two costs follow for a consumer whose records hold the frame's facts in types of their own.

- Every write builds a parts value first: a copy of each field, each body of a variant in place as the body's own
  parts, each list as a slice of its entries' parts, so a list the record holds in its own type is copied into an
  array of parts before the write reads it. The copy is code, a stack frame as large as the parts, and a second
  statement of what the record already says.
- A chain placed by identity (ADR 0199, D7) is presented only as `{Codec}{Chain}Placed`, a struct of a `Maybe` of
  the entry's parts for each identity the chain knows and a slice of the forwarded entries' parts. A record that
  holds each entry by its identity fills that struct place by place.

Neither cost is a fact of the wire. The printed writer of a codec, `{Codec}Wire::write_printed`, is already generic
over its form: it reads each accessor of the value it is handed where the value lies, applies ADR 0126's split of the
head and ADR 0219's placement, and its count, `size_of`, is the same plan with each write summed and none made
(ADR 0200). What makes a consumer copy is the seal on the trait and the parts-lowering of ADR 0058's amendment of
2026-11-25, which reads every form into the parts so that one writer is compiled per sink and not one per form.

## The textbook structure

A serializer that writes a value through an interface the value's own type implements, reading each field once
where it lies, is the visitor form of serialization: the value presents itself, the serializer walks the format, and
nothing is built between them (serde's `Serialize` over a `Serializer` is the common Rust instance). An
intermediate representation the caller fills first is the other form, and is chosen where one writer for every form
of the value matters more than a copy: code size against copying, decided per codec. Both forms write the same bytes,
because both are the one program the codec's plan states; what changes is which type the program reads.

A collection keyed by identity is, in the same structure, an accessor per key and a walk of the rest: the collection
answers "the entry of this identity, or none" and "the entries no key names", and the order of the walk is the
format's, not the collection's.

## Decision

### D1. A codec states what its Rust writer reads a value from: `sce:source`

A codec states on its root `sce:source="parts"` (the default) or `sce:source="in-place"`. It is one attribute of
the codec, declared in `schemas/sce-forge-ext.xsd`, read by the parser into `CodecModel::source`
(`CodecSource::Parts` or `CodecSource::InPlace`), left out of the serialized model where it is `parts` so every
existing document serializes as before, and said on the codec's page as the word `in-place` after its head. A codec
of another encoding (CBOR, content line, grammar) states `parts` alone: its writer is its own and is not printed
from a plan. Any other value is `validation/invalid-attribute`, or `xml/schema-validation` where the grammar runs.

### D2. An in-place codec's source trait is the trait every form is written through, unsealed

For a codec that states `in-place` the Rust printer prints `{Codec}Source` (and `{Codec}EnvelopeSource` for a codec
with a variant, the fields beside the arm that an arm's entry reads, ADR 0171) as the trait every form of the
value is written through, with no `__private::Form` supertrait, and `{Codec}Form` (`{Codec}EnvelopeForm`) as its
other name, hidden, so every write of the codec and of a codec that holds it names the one trait whichever the
codec's source is. Its accessors are the form trait's: a field's value, an optional field's `Option`, a list's
counted walk (`BoundedIter`), the arm of the variant as `{Codec}VariantForm` over each arm's own source trait.

The trait provides the write, hidden: `write_form` (and `write_form_in` where a parent sets a flag of the codec) is
`{Codec}Wire::write_printed` (`write_printed_in`) of `self`, the codec's printed body, which reads each accessor
once where the value lies and builds no parts. Every implementation, the codec's own value, view and parts among
them, takes it; none prints a write of its own. The count is the same plan's count: `{Codec}Wire::size_of` of the
value, or a counting sink over the same writer. There is one writer, out of line where ADR 0219 places it, and no
second layout of the wire.

The codec's parts stay, as one implementation of the trait among others: `{Codec}Parts::encode` writes them by the
same writer. `{Codec}Parts::of` is not printed, and the codec does not lower its forms to its parts (`lowered`,
`write_parts`, `size_parts` are not printed for it).

### D3. The entry of an arm reads its two sources where they lie

The entry of an arm (ADR 0171, D2) of an in-place codec, `encode_{arm}`, `write_{arm}`, `write_{arm}_in` and
`count_{arm}`, is generic over the source of the fields beside the arm (`S: {Codec}EnvelopeForm + ?Sized`) and the
source of the arm's body (`B`, the arm codec's form trait): a consumer hands its own record and its own body, and
the entry writes the program with the arm fixed, as it does for the parts. The default arm takes its tag, or its
checked pair, as before.

### D4. A chain placed by identity is a source of its own

For each chain whose parts are placed by identity in an in-place codec, the printer prints `{Codec}{Chain}Source`:

- `type Entry<'s>`: an entry as the source presents it, a form of the entry's codec, one type for every place, since
  the chain is one walk of the one codec its entries are;
- for each identity the chain knows, in the order the document states them, an accessor named by its `keep` that
  returns the entry of that identity, whole, or none;
- `forwarded`: the entries the sender forwards unread, at most the chain's bound less its places;
- `entries`, provided: the walk the encode writes, the places that hold an entry in the document's order and then
  the forwarded entries, made by the runtime's one walk of any such source, `placed_walk`, whose bound the build
  checks as `placed_entries` does.

`{Codec}{Chain}Placed` is one implementation of it, and the codec's parts present the chain by its `entries`. A
consumer's record that holds each entry by its identity implements the trait and builds no list; its implementation
of the codec's source presents the chain as `entries` of it (`.present::<LEAST>()` where a gate decides the
chain is there, as the parts do). No identity is kept in a field named `entries`.

### D5. An in-place codec holds in-place codecs, and is never a table

A codec read where it lies holds only codecs read where they lie, in a list, an embedded body or an arm: the Rust
printer refuses one that holds a codec reading its parts, naming the codec it holds, since its consumer would build
that codec's parts after all. A codec that reads its parts may hold an in-place codec, whose parts stay.

An in-place codec is not laid out as a table (ADR 0180): `rust_table::lower` refuses it as `NotATable`, so its
reads and writes are printed in every build, and a parent that would be a table over it is printed too.

### D6. The other lanes refuse the statement by name

C11, C++, Go, Kotlin, Swift and Python write a value their own types hold, and print no source a consumer's type
implements. Each refuses a codec that states `in-place` by name, before any construct inside it:
`codec '<name>': sce:source="in-place", a writer that reads a consumer's value where it lies, has no <Lang>
lowering yet` (`prints_in_place_source`, `own_in_place_refusal`), and a codec or document that holds one by the
refusal of what it holds, as every construct a lane does not print is refused. Each lane's in-place source is owed:

| Lane   | Owed                                                                                       |
|--------|--------------------------------------------------------------------------------------------|
| C11    | a source as a table of accessor functions over `const void *`, read by the printed write    |
| C++    | a source as a template parameter of the printed write, a concept stating its accessors       |
| Go     | a source interface the printed write takes                                                 |
| Kotlin | a source interface the printed write takes                                                 |
| Swift  | a source protocol the printed write is generic over                                        |
| Python | a source protocol the printed write reads by attribute                                     |

### D7. The lowered path stays for `parts`; its removal is a follow-up the consumer's measurement decides

The parts-lowering of ADR 0058's amendment of 2026-11-25 stays, as the writer of a codec that states `parts`. The
finding, from the corpus on 2026-12-16:

- **Behaviour**: no codec depends on it. Lowering reads a form into the parts and writes the parts by the codec's
  printed program; printing writes the form by the same program. The byte-equality test of this ADR holds a lowered
  codec (`codec_zenoh_put`, `codec_chain_admit_entry`) and its in-place twin, which is printed, to the same bytes.
- **Size**: the one dependency on record is a consumer's measurement, the reason for the amendment: a program that
  writes one codec from two forms (the builder of a decoded frame and the parts a sender fills) held two copies of
  the codec's writer, and lowering made it one copy per sink. That holds of every codec that states `parts` and is
  written from two forms. No codec of the corpus (the forge fixtures, `sce-specs`, `backends/rust/mesh`, the
  tests) commits its generated Rust, which is the build's output (ADR 0097), so no corpus file measures it.

So removing it now would grow the image of the consumer it was made for. The follow-up is named: once the consumer
moves its codecs to `in-place` and reports the measurement of Acceptance 3, a codec that states `parts` either
keeps lowering (where the measurement shows a second form still written) or the lowered path is removed with
`parts` printed as `in-place` is.

## Consequences

- A consumer implements `{Codec}Source` on its own record and writes it with `{Codec}Wire::encode_form`, counts it
  with `{Codec}Wire::size_of`, and writes an arm with `encode_{arm}` handed its own record and body. No parts value
  is built; each accessor is read once where the value lies.
- The writer is generic over the consumer's type, so each type written is one instantiation of the printed body: a
  program that writes one codec from two types holds two copies, which is the trade D7 keeps `parts` for.
- The codec's own value, view and parts write by the same provided method, so an in-place codec has one write
  wherever it is written from, and its parts write the bytes its value writes.
- A codec that states nothing is printed byte for byte as before: no generated tree changes, and no wire byte
  changes anywhere.
- An in-place codec is printed in every build, never a table; a build that asks for tables leaves it printed.
- The surface of the Rust lane changes for in-place codecs only: `{Codec}Parts::of` and the parts-typed
  `{Codec}Source` are not printed, and the source trait names the forms of the codecs it holds.

## Acceptance

Fixed before any measurement is read:

1. **No wire byte moves.** `backends/rust/forge-conformance/tests/forge_in_place_writer.rs` holds, for a codec with
   a variant (every arm and the catch-all, every value of the bits beside the tag), for the entry of each arm and
   its count, and for a chain placed by identity (every identity placed or not, with a forwarded entry and without,
   the sender's header with and without its flag), the bytes written from a consumer's own types and from the twin's
   own parts equal to the bytes the catalog's parts write, and every count equal to their length.
2. **The other lanes refuse by name.** `sce-build/tests/a_codec_read_where_it_lies_is_written_from_its_source.rs`
   holds each of C11, C++, Go, Kotlin, Swift and Python to the refusal of D6, and Rust to printing the codec.
3. **The consumer's image.** The consumer builds its release image with its codecs stating `in-place` and its
   records implementing their sources, and reports, against the same image with `parts`: the text size of the
   codecs' writers, and the peak stack of the send that writes its largest frame. The ADR is accepted where neither
   is larger; where either is, the statement stays opt-in per codec and the report says which codecs it costs.
4. **The lowered path's follow-up** (D7) is decided on the report of 3, in an amendment of this ADR.

## Amendment (2026-12-17): the lowered path is removed, and the statement says no more than «never a table»

ADR 0171's amendment of the same date answers D7: every codec a Rust build prints is written as D2 to D4 print an
in-place codec, whatever it states, and the lowered path is gone. What this ADR says changes in these places alone:

- **D1**: `sce:source="in-place"` states that no build reads the codec by its table. Under `parts`, the default, the
  codec is read where it lies in a build that prints it, and by the parts its table reads in a build that does not.
- **D2 to D4** hold for every printed codec.
- **D7 and the consequence that a codec stating nothing is printed byte for byte as before** are superseded. No wire
  byte moves; the Rust goldens and generated trees do.
- **D5 and D6 stand**: an in-place codec holds in-place codecs, and the other lanes refuse the statement by name.

Acceptance 1 is held for the statement by `forge_in_place_writer.rs`, and for what every codec prints by
`backends/rust/forge-conformance/tests/forge_source_against_its_table.rs`, against the one writer that shares no
printed body with it. Acceptance 3, the consumer's image, is still the consumer's to report.
