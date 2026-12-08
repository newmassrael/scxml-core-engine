# ADR 0200 — A codec's size is the sum of its fields' widths, found by the program its write runs without writing

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored.
- Requested by: a downstream consumer, 2026-12-07, whose frames carry the encoded length of a body before the body
  (SR14).
- Related: ADR 0058 (an encoded length is a derived field), ADR 0061 (the counted-source witness), ADR 0065 (a codec
  says whether its encode can refuse, and refuses before its first byte), ADR 0126 (the writes before a variant's
  body printed apart), ADR 0138 (a VLE is encoded and read by one function out of line), ADR 0171 (an arm's entry),
  ADR 0180 D5 (a codec's own forms, its parts, and the table route), ADR 0198 (a QUIC variable-length integer).

## Context

A Rust positional codec found how many bytes a value encodes to by writing it into a sink that counts
(`CountSink`): the encode's guard ran `count_printed`, which is `write_printed` over that sink; a parent that
writes the encoded length of a body before the body (`sce:length-from`, ADR 0058) ran the body's `write_form` into a
`CountSink` in a block of its own; an arm's `count_{arm}` ran the arm's write likewise; and `codec::measure` ran
`SourceWrite::write` into one.

Each of those is a second instantiation of the whole writer over a second sink type: every branch, every list walk,
every byte write and every VLE encode, copied into the program once more, to answer one number. A frame whose body
holds a body whose length it states (a reply's value, a query's body) copies each level's writer once for each level
above it that counts it. The sum the writes add is known from the plan without running them.

## Decision

**D1. `{Codec}Wire::size_of(src)` is public.** Every Rust positional codec's wire has `size_of`, generic over its
form trait as `encode_form` is, taking the flag inputs `encode_form` takes. It answers the number of bytes
`encode_form` writes for `src`. A codec whose encode refuses no value answers `usize`; one whose encode can refuse
answers `Result<usize, CodecError>` and refuses exactly what the encode refuses, with the same error, before
anything is written (ADR 0065).

**D2. It is the write's program printed in a sizing mode.** The generator prints `size_of` from the same
`EncodePlan` program and the same prologue as the writer (the derived lengths, counts and flags, the gate checks, the
checks a QUIC integer's width makes), with each write replaced by the width it adds to a local sum:

- a byte, and each byte of a fixed field, adds one; adjacent constant widths in one block are added into one;
- a VLE adds `codec::vle_width(value, bits)`, the one width function of the runtime, out of line (ADR 0138's rule
  for the VLE's encode and read applied to its width); a QUIC integer adds `codec::quic_varint_len(value)`;
- a byte string adds the length of the run its source presents, and a text the length of its UTF-8 bytes;
- a codec the value holds (an embed, each entry of a list, the arm of a variant) adds its own `size_of`, its
  refusal passed on where its encode can refuse one; a list adds the size of each entry, the inputs a chain hands
  the next entry updated as the write updates them; a variant's arm is sized under its `#[cfg]` where it has one
  (ADR 0072);
- a padded positional tail sets the sum to at least the tail's offset, as the write fills the frame up to it from
  the start of its sink.

**D2a. The size takes what the write takes.** A codec with flags a parent sets in place of the ones the value
presents (a chain's "another follows", `{Codec}Overrides`) writes by `write_printed_in(src, w, over)`, whose
prologue folds those flags into the carrier; a field gated on such a flag and derived whole is written where the
folded carrier says, so a width can depend on the flag. Its wire has `size_of_in(src, over)`, the size of
`write_printed_in` with the same flags, printed from the same prologue, and `size_of(src)` is `size_of_in` with
none set, as `write_printed` is `write_printed_in` with none set. A chain that writes its entries with the flag
set from where each stands sizes each entry by `size_of_in` with that flag; `count_{arm}`, the size of an arm's
entry, which sets no such flag, is found with none set. Because the size and the write are one program printed twice, they cannot disagree; the test-vector sidecars and
`Measured::write_into` hold each size to the bytes the write wrote.

**D3. A constant-size codec folds to its constant.** Where every write of the program has a width the plan states
(a byte, a whole fixed field, a fixed field always written) and the encode refuses nothing, `size_of` returns that
constant, which a parent's sum folds. It carries the attribute every function that writes carries:
`#[inline(always)]` where the build asks every write inlined (`generate --inline-encode`, ADR 0061), and none
otherwise, since a build that does not ask marks no function so.

**D4. Every length is measured by it.** A parent's encoded length of a body is `{Body}Wire::size_of(body)`; the
encode's guard, which finds a refusal from inside a codec the value holds before the first byte, is
`Self::size_of(src)?`; `count_{arm}` of an arm's entry (ADR 0171) is the size of the entry's program with the arm
fixed, or of the parts it makes where the codec writes its parts alone (`size_parts`). `count_printed` is removed.
`SourceWrite` gains `size(src)`, by default its write run into a `CountSink`; a positional codec's impl answers it
with `size_of`, and `codec::measure` asks `C::size`, so the witness no longer runs a write to find its window.

**D5. What stays on the counting path, by name.** Three cases count a write, and no other:

1. **A codec the build writes by its table** (ADR 0180 D5) has no printed program to size: its `size_of` runs the
   table's write into a `CountSink`, which walks the runtime's one walker and copies no writer.
2. **A CBOR codec and a content-line codec** have no plan of fixed and variable widths (a CBOR head's length and a
   content line's escapes are the value's): their `count_source` and the default `SourceWrite::size` count the
   write.
3. **Every backend but Rust** has no `size_of`; its encode's own count is unchanged. A consumer that needs a size
   there writes into its runtime's counting sink, as before. `docs/SCE_ACCEPTED_SUBSET.md` §2.27 records it.

There is no fallback: a printed write the sizing mode has no width for is a generator defect, which the generated
code shows as a write into a sink the size does not have and does not compile.

## Consequences

- Each printed codec's wire gains `size_of`, `size_of_in` where a parent sets a flag of it, and `size_parts`
  where it writes its parts alone; `count_printed` is gone. A consumer that called `count_printed` (hidden from the documentation) calls `size_of`.
- No byte any codec writes or reads changes. The committed goldens of `tests/forge/expected` regenerate with
  `size_of` printed and `count_printed` removed.
- A frame that states the encoded length of a body no longer holds a second copy of that body's writer for each
  level that counts it; the program holds one writer per codec and one sum per codec.
- The test-vector sidecar of each codec holds `size_of` to the length of the bytes `encode` wrote for each vector.

## Alternatives considered

- **Keep counting through the write, and make the counting sink cheaper.** The copy of the writer is the cost, not
  the sink: every branch and every encode of a VLE is still printed once more. Refused.
- **A size computed by hand-written rules beside the writer.** Two programs that state one wire can disagree, and
  nothing but a test would say so. Refused: the size is the writer's own program.
- **Size a table-route codec by a table of widths.** The walker would need a second mode of every row kind, which is
  ADR 0180's second program of the wire by another name; its one write over a counting sink already copies nothing.
  Refused while the table route is the cold path.
- **A `size_of` on every backend in one step.** The Rust consumer asked for it and the other runtimes count through
  their own sinks without a copy of the writer per sink type. Left for each backend when a consumer of it asks.
