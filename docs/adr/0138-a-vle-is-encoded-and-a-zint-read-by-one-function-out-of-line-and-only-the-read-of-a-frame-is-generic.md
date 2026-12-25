# ADR 0138 — A VLE is encoded and a ZInt read by one function out of line, and only the read of a frame is generic

- Status: Accepted (2026-11-26), under the owner's standing rule: the most long-term correct, textbook structure,
  decided by measurement. Its figures are the consumer's measurement of the pin `65288b0696a` against
  `b616325c651` (section "Context").
- Amends: ADR 0130 (R1, a ZInt is read by one body): a ZInt of one byte is no longer read in place at each field;
  every ZInt, of every length, is a call of one function of its reader, which runs the one body. ADR 0130 (R5, a VLE
  is one write) and the provided VLE write of `07d17351d20`: the encoding the provided write hands to `write_bytes`
  is made by one function out of line, not assembled in each sink and at each call site. ADR 0137 (section 3, the
  one-byte read kept at the field; section 4, the reader's start inlined at each decode): both are withdrawn, and the
  start of a frame is one function of the runtime, as its verdict is.
- Amended by ADR 0140 (2026-11-26): a body on the build's hot path reads a ZInt by the frame reader's read held in
  place (`read_vle_u16_inline` and its widths), the same decode; `read_vle_inner` is one call of that held decode, and
  every other body keeps the call (section 2).
- Amended (2026-12-13, on the same consumer's census of the VLE bodies in its image): one encoding of a ZInt, which
  takes no width, and one decode for each form a build asks for, the `optimize-for-size` feature naming the small
  one (section "Amendment, 2026-12-13").
- Amended (2026-12-22, on the same consumer's count of a get against the reference C implementation): in the fast
  form a field's ZInt read answers a ZInt of one or two bytes where the field is read, with no call, and only a
  longer one calls the one out-of-line read (section "Amendment, 2026-12-22"). Replaced 2026-12-26: only at a site its
  build names hot (section "Amendment, 2026-12-26").
- Amended (2026-12-25, on a downstream consumer's measurement of its images): the sixth amendment's premise, that
  `CodecError` has no fields, is a rule a test holds, and the one variant that had come to hold one holds none
  (section "Amendment, 2026-12-25").
- Amended (2026-12-26, on the same consumer's measurement of its images): a field answers a short ZInt in place only
  where its build names the site hot; every other field is one call again, in both forms (section "Amendment,
  2026-12-26").
- Related: ADR 0061 (a sink's VLE of one or two bytes stored in line, and `CountSink`'s length), ADR 0128 (a frame's
  reads are total and its verdict is read once), ADR 0136 (a chain is read by one routine, dispatched statically).
- Requested by: a downstream bare-metal consumer, 2026-11-26.

## Context

The consumer measured its release no_std image (fat LTO, `opt-level = 3`) at the pin `65288b0696a` against
`b616325c651`, attributing each byte of code by its DWARF line to the function of the forge runtime whose line it
is, wherever that function was inlined. The runtime's bytes grew from 4,020 to 8,052 (+4,032). The lines that moved:

| Lines of | Before | After |
|---|---:|---:|
| `codec.rs` `fill_vle` | 0 | 1,486 |
| `codec.rs` `vle_len` | 24 | 334 |
| `reader.rs` `read_vle_inner` | 0 | 826 |
| `codec.rs` `read_vle_inner` | 37 | 779 |
| `codec.rs` `read_zint_byte` | none | 87 |
| `reader.rs` `new` | 0 | 404 |
| `reader.rs` `read_frame` | 0 | 141 |
| `reader.rs` `settle` | 0 | 178 |
| `codec.rs` `note_capacity` | | -528 |

The reader's `take_array`, `take_slice`, `advance`, `remaining` and `rest` together come to about what the old
cursor's primitives were, and are not a cause.

The receive cost of an 8-byte put, per message, went from 4,843.0 to 4,848.4 instructions (+5.4): the code the
inlining added bought no speed.

Three shapes are behind the growth.

**W1: every sink and every call site held the VLE encoding.** The provided `SceSink::write_vle_inner` (`07d17351d20`)
built the encoding in a local array with `fill_vle` and `vle_len`, both `#[inline(always)]`, and handed it to
`write_bytes`. A provided method is compiled for each sink that uses it, and the consumer's own sinks use the
defaults, so the loop and the length were in each sink's VLE write, and, where that write was inlined, at each field
that writes a VLE.

**W2: every ZInt field held the one-byte read.** ADR 0130 R1 (`b6365060f0a`) read a ZInt of one byte in place at each
field, `#[inline(always)]`, a test of the flag, the store of the position and the value, and called the cold body
for a longer one. The cursor's and the reader's reads of every field of every codec held it: about 1.6 KB of the
image, for no instruction saved on the measured receive.

**W3: every decode held the reader's start.** `SceCursor::read_frame` is generic over the read it is handed and
inlined at each decode, and its start, `SceReader::new` over the bytes from where the cursor stands (the bounds of the
tail and the reader's four fields), was written out at each decode. ADR 0137 had moved the verdict out of line
(`end_frame`) and kept the start in line; the start is no more generic than the verdict.

`settle` (178) was examined and is not a cause of the same kind: its `Ok` arm is the value, its `Err` arm is a call
of the one out-of-line `fail` and the zero of the value's type; what is left at each site is the test of the
`Result`, whose layout is the value's type, and that zero, which no function generic over nothing can hold.

## Decision

### 1. A VLE is encoded by one function, out of line, for every sink

The encoding of a VLE is one function of the runtime, not generic and `#[inline(never)]`:

    pub(crate) fn encode_vle(value: u64, max_bits: u32, out: &mut [u8; VLE_MAX_BYTES]) -> &[u8];

It writes the VLE of `value` at `max_bits` into `out` and answers the bytes it occupies there, `vle_len` of them: each
byte but the last carries seven data bits with the continuation flag set, and the last what is left, a full eight in
a ZInt's ninth. It answers the bytes and not their count, so the slice is cut once, inside, under the bound the
function itself states, and no caller holds a bounds check of a length it was handed.

- The provided `SceSink::write_vle_inner` is a local array, a call of `encode_vle`, and one `write_bytes` of what it
  answers: a sink still sees one write of the exact length, and a sink of bounded room that refuses the write writes
  none of the VLE (ADR 0130 R5).
- `SliceSink` and `WindowSink` keep their VLE of one and two bytes stored in line (ADR 0061); a longer one is their
  `write_vle_long`, out of line, which is the same call of `encode_vle` and one `write_bytes` with its one capacity
  test. No sink has a copy of the loop.
- `fill_vle` is withdrawn: its loop is `encode_vle`'s. `vle_len` stays `#[inline(always)]` for the length a
  `CountSink` adds with a width the caller states as a constant (ADR 0061 section 4) and for the bounds a
  `BoundedWrite` states; the encoding reads it in one place.

### 2. A ZInt is read by one call of its reader's one read, which runs the one body

- The body of every ZInt, of every length and width, is one function, `codec::read_zint` (it was `zint_tail`):
  `(buf, pos, max_bits) -> (Result<u64, CodecError>, pos)`, not generic, `#[inline(never)]`, and no longer
  `#[cold]`, since every ZInt of every frame runs it. The cursor's and the frame reader's reads run it alike, so
  the grammar of a ZInt is written once (ADR 0130 R1).
- Each reader has one read of a ZInt, out of line: `SceCursor::read_vle_inner` stores the position the body answers
  and returns its `Result`; `SceReader::read_vle_inner` (which absorbs `read_vle_long`) consumes the ZInt or records
  its refusal through `fail`, and returns the value. A field of either reader, `read_vle_u16`, `read_vle_u32` or
  `read_vle_u64`, is a call of it and a cast.
- The one-byte read in place (`zint_byte`, `SceCursor::read_zint_byte`) is withdrawn. Measured: about +1.6 KB of
  image for +0 instructions on the receive.

The reader's read is a function of its own, and not the body called from each field, because the body answers a pair
through memory and the reader records the refusal: written at each field, that is ADR 0137's S3 again. The reader's
read answers a value in registers, and the field is the call.

### 3. Only the read of a frame is generic

`SceCursor::read_frame<T>` keeps generic the one thing that is: the call of the read it is handed.

    pub fn read_frame<T>(&mut self, read: impl FnOnce(&mut SceReader<'a>) -> T) -> Result<T, CodecError> {
        let mut reader = self.begin_frame();
        let value = read(&mut reader);
        self.end_frame(&reader).map(|()| value)
    }

`begin_frame`, the reader over the bytes from where the cursor stands, and `end_frame`, the verdict and the move of
the cursor, are each one function of the runtime, `#[inline(never)]` and generic over nothing a decode reads.
`SceReader::within`, the frame of the bytes a length says a body occupies, is bracketed the same way: `begin_within`
takes the bytes and starts the inner reader (failed, its input ended, where the outer one has failed), and
`end_within` makes the inner reader's refusal and capacity the outer one's.

`settle`, `hold` and their `_with` forms stay `#[inline]`: the `Ok` arm is the value, the `Err` arm a call of the
one cold `fail` or `refuse_held` and the zero of the type (section "Context").

## Consequences

- No byte written or read changes: every VLE is the encoding it was, every ZInt reads to the value, the refusal and
  the position it did, at every width, and every frame's verdict is ADR 0128's. The runtime's tests hold the encoding
  and each reader to a byte-by-byte reference at every boundary value, every length and every cut.
- ADR 0128's invariants hold: every read is total, a frame has one verdict, a read body has no `?` and no
  `return Err`, and no panic path is added. ADR 0136's chains keep their static dispatch. No indirect call is added.
- The generated code calls the same methods by the same names (`read_vle_u*`, `write_vle_u*`, `read_frame`,
  `within`), so no golden and no committed tree of generated code changes.
- No public declaration changes: `encode_vle` and `read_zint` are the crate's own; `SceSink`'s provided methods keep
  their signatures, so a consumer's sink compiles and writes as before.
- A ZInt read costs one call more than the read in place did for a ZInt of one byte, and the frame reader's two
  (its read and the body): a few instructions per ZInt field, against the code the in-place read cost at every field.

## Alternatives considered

- **Keep the one-byte read in place (ADR 0130 R1, ADR 0137 section 3).** Measured at about +1.6 KB for +0
  instructions. Refused.
- **Inline the body into each reader's read.** Two copies of the loop in a program that reads through both readers,
  and the grammar compiled twice. Refused: one body, as ADR 0130 decided.
- **Call the shared body from each field and record there.** The pair the body answers, matched and recorded at each
  field, is ADR 0137's S3. Refused: the field is a call of its reader's read.
- **Keep the bounded sinks' longer VLE encoded in place, with a loop of their own.** A copy of the loop for each sink
  type, which section 1 removes. Refused: the copy of at most ten bytes after the one encoding is paid only by a VLE of
  three bytes or more.
- **`encode_vle` answering a length.** Each caller would cut the slice, a bounds check at each sink. Refused.
- **The provided VLE as a loop of `write_u8`.** A test and a possible refusal at each byte, and a VLE half written
  where room runs out. Refused: a VLE is one write (ADR 0130 R5).
- **`settle` made non-generic, as a `Result<(), CodecError>` beside the value.** It would change the shape of every
  generated read for no byte saved: the test of the `Result` and the zero of the type remain at the site. Refused.
- **`read_frame` taking the read as a function pointer**, so one copy serves every codec. An indirect call per
  decode, which a stack bound cannot follow (ADR 0136). Refused, as ADR 0137 refused it.

## Measured

To be measured by the consumer at the landing, on the same image, by the same attribution. Expected direction:

- Section 1: `fill_vle` 1,486 and `vle_len` 334 fall to one `encode_vle` (the size of one loop and one length) and
  `vle_len`'s `CountSink` uses (about the 24 of the earlier pin); each sink's VLE write is a call and a `write_bytes`.
- Section 2: `reader.rs` `read_vle_inner` 826 and `codec.rs` `read_vle_inner` 779 fall to one small function each,
  `read_zint_byte` 87 to none, and one `read_zint` (the body ADR 0137 measured at 371 as `zint_tail`) stays; each
  ZInt field is a call. Receive instructions up by a few per ZInt field of the message.
- Section 3: `reader.rs` `new` 404 and `read_frame` 141 fall to one `begin_frame` and a call at each decode;
  `within`'s bracket likewise; `settle` unchanged.
- The runtime's bytes: back toward the 4,020 of `b616325c651`.

## Order of the changes

1. This ADR, with the amendment lines of ADRs 0130 and 0137.
2. The runtime: `read_zint` and each reader's one read; `encode_vle` and the sinks' VLE writes; `begin_frame`,
   `begin_within` and `end_within`.
3. The main session runs the runtime's tests, the Rust golden tests and conformance lane, and the codec clippy check;
   no golden is regenerated.
4. The consumer measures its image at the landing.

## Acceptance

Accepted on all of these: the runtime's unit tests pass, the encoding and every ZInt read held to the reference at
every boundary; the Rust goldens are unchanged and the conformance lane passes with every frame's bytes and verdict
as before; `scripts/check_clippy_codec.sh` passes; the nostd-mcu gate's worst-case stack finds no indirect call; the
consumer measures its runtime bytes at the landing.

## Amendment, 2026-11-26: a ZInt of one byte is the read's first branch

The consumer measured this ADR's landing (bedc527d480) against its baseline (b616325c651) with its corrected
harness: the codec area at +1,295 B (from +5,728 B), the whole image smaller, and the receive path of an 8-byte put
at 4,932.2 instructions a message against 4,855.9 (+76.3, +1.6 %), `codec::read_zint` taking 103 of them. Every
ZInt, a one-byte one included, made two calls: the reader's `read_vle_inner` and the shared `read_zint`.

Each reader's one out-of-line ZInt read now answers a byte below 0x80 in its first branch and calls `read_zint`
only for a longer ZInt. A one-byte field is one call, as the baseline's out-of-line cursor read was; the shared body
stays one copy, and no read site holds the test in place, so the size this ADR recovered is kept. The two readers'
reads each hold the same four-instruction test, which is the price of one call where there were two.

## Amendment, 2026-11-26 (second): a ZInt of two bytes is the read's second branch

Measured at 540f688ea2e with the same harness: the whole image still smaller (-571 B over the consumer's areas, the
codec area +1,353 B), the receive path of an 8-byte put at 4,887.5 instructions a message against the baseline's
4,856 (+31), with `codec::read_zint` at 65 of its own a message where the baseline's out-of-line cursor read took
57. The ZInts that still reached the shared body were the two-byte ones, a sequence number past 127 first among
them.

Each reader's ZInt read answers two bytes in its second branch as well, with no width test: fourteen bits are below
every width a field is read at (`vle_u16` the narrowest). Only a ZInt of three bytes or more calls `read_zint`. The
size cost is a few instructions in each of the two reads; no read site holds anything in place.

## Amendment, 2026-11-26 (third): a ZInt read whole where nine bytes remain

Measured at 089a04818c6: the receive path at 4,892.6 instructions a message against the baseline's 4,856, `read_zint`
still 65 of its own a message, the two-byte branch having changed nothing: the ZInt that reaches it in every frame
is the frame's sequence number, which starts at a random value and is a ZInt of four or five bytes.

`read_zint` now reads a ZInt with nine bytes after its start, the longest a ZInt is, straight from them: each
byte's flag a branch out with the value so far, every index a constant below the array's length, no loop and no test
of the input's end, as a varint is read where the buffer is known to hold it. The loop that tests each byte reads
only a tail shorter than nine bytes, the end of a frame. Still one copy in a program, out of line, called only for a
ZInt of three bytes or more.

## Amendment, 2026-11-26 (fourth): the decode is held inside each reader's read

Measured at b206975b22a on the consumer's main: the receive path at 4,375.2 instructions a message against 4,332.3
(+43), all of it in the frame step: the frame's sequence number read by the cursor's `read_vle_inner` (26 of its own)
calling `read_zint` (44 of its own), about 83 instructions a message with the call, where the baseline's one read
took 57 in one body. The shared body answered `(Result<u64, CodecError>, usize)` through memory and cost a second
call.

`read_zint` is now `#[inline(always)]`: the decode is written once in the source and held inside each reader's one
out-of-line ZInt read (the cursor's and the frame reader's), so a ZInt of any length is one call and its answer stays
in registers. The program holds two copies of the decode, one per reader, where the baseline held one larger read in
the cursor; no read site holds anything in place.

## Amendment, 2026-11-26 (fifth): the decode is held once, in the cursor's read

Measured at 1c8b51842e3 on the consumer's release image with every body read out of line: the codec area at +1,085
bytes against its baseline, with the decode held twice, `SceCursor::read_vle_inner` (477 bytes) and
`SceReader::read_vle_inner` (454 bytes); the receive path did not change when the hot set's reads were held in
place or not.

The frame reader's place in its input is a cursor (`SceReader::place`), and the cursor's one out-of-line ZInt read,
`SceCursor::read_vle_inner`, is the program's one copy of the decode: the two short branches
(`codec::read_zint_short`) and then `read_zint`, held there. The cursor's reads call it as before, so the frame's
sequence number, the ZInt of four or five bytes the cursor reads in every frame, is one call and its body is
unchanged. The frame reader keeps its own out-of-line read: it answers a ZInt of one or two bytes in
`read_zint_short` and calls the cursor's read over its place for a longer one, which is a second call only for a
ZInt of three bytes or more read by a generated body. The `_inline` reads hold only the two short branches and call
the reader's read for the rest.

Measured on a reproduction of the consumer's `pico-client-coop-nostd` library (fat LTO, one codegen unit,
`opt-level = 3`, x86-64) at its pin's tree: `.text` 320 bytes smaller, all of it
`SceReader::read_vle_inner` (463 to 143 bytes); no other body changed. A first form, a free function both readers
called with `(buf, &mut pos)`, also took the bytes off the reader but put a six-instruction tail call in front of
every cursor read and, with the cursor's read inlined as that call, moved 224 bytes of inlining into the receive
dispatch; it did not land.

## Amendment, 2026-11-26 (sixth): the cursor's ZInt read answers in two registers

The fourth amendment held the decode inside each reader's read so that "its answer stays in registers". The
cursor's read still answered `Result<u64, CodecError>`, which the calling convention of x86-64 hands back through
memory: the read stored the tag and the value through a hidden pointer and every caller loaded them back, and the
read saved and restored a register even on its one-byte branch. The frame's sequence number, read by the cursor
in every frame, paid that on the consumer's receive path.

`SceCursor::read_vle_inner` answers `(u64, Option<CodecError>)`: `CodecError` has no fields, so the option is one
byte and the pair comes back in two registers. `codec::vle_answer`, held where it is called, makes the pair the
`Result` the cursor's public reads answer; the frame reader matches the pair. No public declaration changes.
Measured on the reproduction of the consumer's library: the read's one-byte branch is eight instructions with no
stack traffic, each caller tests the refusal in its register, and `.text` is 292 bytes smaller.

## Amendment, 2026-12-13: one encoding, and one decode for each form a build asks for

### Context

The consumer counted the bodies of its bare-metal image that state the VLE, at its pin:
`SceCursor::read_vle_inner` 436 bytes (the unrolled decode of the third amendment and the loop over a tail, both held
there), `encode_vle` 327, `SceReader::read_vle_inner` 111, `SliceSink::write_vle_long` 92, `encode_quic_varint`
86 and `cold::put_vle` 67; in a build with its `api` feature, `SliceSink`'s `write_vle_inner` and its three widths,
about 120 bytes each, and `vle_width` 79 besides. Three statements of the one grammar remained:
the encoding at a width (`encode_vle`, a cap of `ceil((max_bits - 1) / 7)` bytes and an array of ten), the decode
unrolled over nine bytes, and the decode as a loop over a shorter tail.

### Decision

1. **One encoding, which takes no width.** `codec::encode_zint(out: &mut [u8; 9], v: u64) -> usize` writes the
   ZInt of `v` into `out` and answers its length: one loop that goes on while `(v > 0x7f) & (len < 8)`, so the ninth
   byte takes the last eight bits whole. It is public, out of line and generic over nothing. The provided
   `SceSink::write_vle_inner` and the bounded sinks' `write_vle_long` call it and write what it wrote in one
   `write_bytes`; `cold::put_vle` is the sink's `write_vle_inner` through its table. `encode_vle` and its array
   of ten are withdrawn, and `vle_len` is the length `encode_zint` writes.

   The width bounds the value and not the encoding. A width of `w` bits wrote at most `ceil((w - 1) / 7)` bytes, the
   last carrying what was left. That is the ZInt of the value at every width where `w - 1` is not a multiple of
   seven, and at sixty-four, whose ninth byte is the ZInt's ninth. It differs only at the widths `7k + 1` below
   sixty-four (8, 15, ..., 57), whose `k`-th byte held eight bits where a ZInt reader reads seven and a flag, and past
   sixty-four, whose tenth byte no ZInt has. A codec's VLE is sixteen, thirty-two or sixty-four bits: the parser
   takes `vle` only on `uint16`, `uint32` and `uint64`, and the table's rows refuse any other width. So no byte any
   codec writes changes. The runtime's tests hold `encode_zint` to the former encoding, kept in the test, at every
   boundary of the three widths, and hold the two to agree at every width up to sixty-four but the `7k + 1` ones, on
   the values of all `7k + 1` bits alone.

   Section 1 refused an encoding that answers a count ("each caller would cut the slice"). It answers one now: a
   caller outside the runtime encodes into an array it owns, and the runtime's two callers cut the slice by one
   `get` held where each is called, a comparison and a select with no panic path, in two functions of a program.

2. **One decode for each form, and the form is the build's.** The feature `optimize-for-size` asks for the small
   form of each runtime body that has a small and a fast one, as the standard library's `optimize_for_size` does.
   The runtime reads it as one constant, `codec::FOR_SIZE` (`cfg!`), which each such body tests, so both forms are
   compiled, linted and tested in every build and the optimizer keeps the one asked for.

   - The small form decodes a ZInt by one loop that tests each byte against the input's end and takes the ninth
     whole (`decode_zint`). The readers' one reads hold nothing before it: `SceCursor::read_vle_inner` is the loop
     and the width, and `SceReader::read_vle_inner` the call of it and the record of a refusal. A bounded sink stores
     in line only a VLE of one byte; a longer one is `write_vle_long`, since the two-byte store is larger than the
     call (ADR 0219, D4).
   - The fast form decodes by the unrolled body of the third amendment alone (`decode_zint_unrolled`): over the
     input's nine bytes where it holds them, and otherwise over a copy of the tail into nine zero bytes, where a zero
     byte ends the chain and a length past the tail is the input ending inside it. The loop over a tail is
     withdrawn from this form, which holds one decode as the small form does. The short answers of the first two
     amendments and the two-byte store stay.
   - In both forms the width is held after the decode, against `max_bits`, and the refusals and the place a read
     leaves are those of the reference (`VleWidthOverflow` past the width with the ZInt consumed, `NeedMoreBytes`
     at the end of the input). The forms a hot body holds in place (ADR 0140) are the same in both.

   One loop everywhere was weighed against the record. The fourth amendment measured `read_zint` at 44
   instructions a message on the consumer's receive path where the loop took 65, about half a percent of that path,
   for the unrolled body and the loop beside it in the image. The consumer measures both its image and its receive
   path, and which one an image is built for is the build's choice, so the runtime offers both forms and keeps the
   fast one by default, where it was.

3. **The widths of a VLE are no slot of a sink's table** (ADR 0061, amendment of 2026-12-13). A sink object writes a
   VLE through `write_vle_inner`, the one object-safe VLE write.

### Consequences

- No byte written or read changes, and no refusal: the runtime's tests hold each reader to the reference at every
  length, width, cut and tail, both decodes to the reference whatever the build asks for, and `encode_zint` to the
  former encoding.
- The generated code calls what it called: `write_vle_u16` to `write_vle_u64` on a sink of a known type,
  `cold::put_vle`, `vle_width`. No golden and no committed tree changes; nothing is regenerated.
- A consumer that calls a width of the VLE write on a `dyn SceSink` writes `write_vle_inner` instead
  (SCE_CODEC_CONSUMER_MIGRATION.md).

### The rule

One encoding of a ZInt in the runtime, and one decode for each form a build may ask for. A body that states the
grammar again is a call of one of them, and a short answer held before the decode is the fast form's, never a second
decode.

To be measured by the consumer at the landing, on the same image and attribution, in each form.

## Amendment, 2026-12-22: a short ZInt is answered where its field is read, in the fast form

### Context

The consumer counted one get of its asking side against the reference C implementation, by instructions (callgrind,
the difference of two runs of 400 and 1,200 gets): 11,327 against 10,550. The decode of the reply was its largest
loss, and in it the two out-of-line ZInt reads took 277 (`SceCursor::read_vle_inner`) and 140
(`SceReader::read_vle_inner`) of their own a get, against the reference's 384 and 210 for its ZInt and byte decodes
together. Nearly every ZInt a message holds is one or two bytes (an id, a length, a count), and each paid a call, its
prologue and its return for the four instructions of `read_zint_short`: the first two amendments moved those branches
into the one read, which kept every field a call.

Section 2 refused the one-byte read in place for its size (about 1.6 KB for no instruction saved on the receive that
was measured then). Since the amendment of 2026-12-13 a build that asks for its size says so (`optimize-for-size`),
and the fast form is the one an image built for speed takes, so the size is that build's to pay and the small form
keeps every field a call.

### Decision

- In the fast form each reader's ZInt read is held where a field reads it (`#[inline(always)]`): a ZInt of one or two
  bytes is answered by `read_zint_short` there, with no call, and a longer one is a call of the reader's one
  out-of-line read, `SceCursor::read_vle_long` and `SceReader::read_vle_long`. (Replaced by the amendment of
  2026-12-26: so held only at a site its build names hot.) The cursor's long read holds the decode (`read_zint`), the
  program's one copy of it, and the reader's calls it over its place and records the refusal, as the fifth amendment
  placed them.
- Both long reads stay out of line and not cold: the frame's sequence number, four or five bytes, is read by the
  cursor's in every frame, and a ZInt the input ends inside, of any length, is answered there.
- In the small form (`optimize-for-size`) the held read holds nothing before the call, so every field is a call of the
  long read as it was, and the long read's decode answers the short ZInts in its first turns.
- The reads a hot body holds in place (`read_vle_u16_inline` and its widths, ADR 0140) hold the short answer in both
  forms, as before; in the fast form they are the same read as the plain widths (until the amendment of 2026-12-26).

### Consequences

- No byte read changes, and no refusal: a ZInt of one or two bytes holds fourteen bits at most, below every width a
  field is read at, so the short answer tests no width; the long read answers every length, the bound and the refusals
  of the reference. The runtime's tests hold the held read and the long read alone to the reference at every length,
  width, cut and tail.
- The generated code calls what it called (`read_vle_u16` to `read_vle_u64`), so no golden and no committed tree
  changes.
- A fast-form image holds the short read at each ZInt field it reads, the size section 2 measured, and no call of an
  out-of-line read for such a field. The runtime's test `a_frames_zints_call_the_out_of_line_reads_this_many_times`
  counts the calls a header's five ZInts make (three of one byte, one of two, one of three): five calls of the reader's
  out-of-line read before, one after; five of the cursor's for its own reads before, one after. A count of calls, not
  of instructions.

To be measured by the consumer on the same get, by instructions, and on its images, by bytes.

## Amendment, 2026-12-25: a refusal is one byte, and what else it says is kept where the frame was read from

### Context

The sixth amendment made the cursor's ZInt read answer `(u64, Option<CodecError>)` in registers, on the premise that
"`CodecError` has no fields, so the option is one byte". Nothing held the premise. ADR 0100 then gave the refused tag
the ordinal of the rule that refused it (`TagRefused { rule: u8 }`), and wrote down that the error grew to two bytes
without naming what the byte undid: an `Option` of an error that holds a field is no scalar, so the pair is no pair of
two scalars, which the Rust calling convention answers in registers, but an aggregate of sixteen bytes, which it
answers through memory on a target whose registers hold four. The type is one for every document, so an image whose
documents state no refusal pays it too. No test refused it. A downstream consumer's images had grown over its pin, and
a reading of the commits between found it; what share of that growth it is has not been measured.

### Decision

- **No variant of `CodecError` holds a field.** `TagRefused` holds none, and `CodecError` and `Option<CodecError>`
  are one byte each.
- **What a refusal says besides its kind is kept where the frame was read from**, as the entry a chain's admission
  refused already is beside `ChainEntryRefused` (ADR 0229, D2): `SceCursor::refused` answers the entry and
  `SceCursor::refused_rule` the ordinal, each kept by the read of the frame and answered by its reader, its cursor and
  the records of a sequence. A frame has one refusal, so the two share the room the entry had, four words of a 32-bit
  target.
- **A test of the runtime holds the size** (`a_refusal_and_its_absence_are_one_byte`), its message naming the sixth
  amendment, so the next field is refused by the test that states why.

### Rejected

- **The ordinal in the error, and the ZInt read answering another way.** The read is one place of many: every
  `Result<T, CodecError>` of a `T` with no room for the refusal grows with it, and the verdict of a frame is one.
- **The field under a build feature.** The type of the error would differ between two builds of one runtime, and a
  consumer that reads the ordinal would match a variant of two shapes.
- **One variant for each ordinal.** Two hundred and fifty-six variants say what a number says, and leave the option no
  value to be `None` by.

### Consequences

- No byte read or written changes, and no refusal: which frames are refused, by which kind and in which order.
- `CodecError` is public, so a consumer that matched `TagRefused { rule }` reads `refused_rule()` instead
  (SCE_CODEC_CONSUMER_MIGRATION.md).
- To be measured by the consumer on the same images. The sixth amendment measured the same answer at 292 bytes of
  `.text` of an x86-64 library, when the cursor's read alone was changed.

## Amendment, 2026-12-26: a short ZInt is answered in place only where its build names the site hot

### Context

The amendment of 2026-12-22 meant the size it cost: it held the short answer at every ZInt field of the fast form and
said that the build that asks for speed pays for it. The consumer has since measured its images and read their growth
part by part (ADR 0225, D7, eleventh amendment), and the rule it and this repository agreed is another: code stands
more than once only at a site its build names. The fast form names no site. It is every image's that does not ask for
size, so the copies stood at reads nobody had called hot: thirteen of them in the first of the consumer's images, in
its extension entry's bodies, its timestamp, its encoding, its wire expression and the cold reads' own functions, about
1,000 bytes by an estimate off the listing.

What the build names was served already: a hot body reads its ZInts by the reads held in place (ADR 0140), which hold
the short answer in both forms.

### Decision

- **A field no hot body holds reads a ZInt by one call, in either form.** `read_vle_u16` and its widths, of either
  reader, are a call of `read_vle_inner`, which is a call and nothing more: in the fast form of `read_vle_shared`, one
  function out of line for each reader, which answers a ZInt of one or two bytes before the decode and hands a longer
  one on; in the small form of `read_vle_long`, whose decode answers every length, as before.
- **The reads held in place stay as they are** (`read_vle_u16_inline` and its widths): the short answer where the field
  is read, and a call of `read_vle_long` past it, which does not ask again whether the ZInt is short.
- **The decode stays the cursor's `read_vle_long` alone**, and the frame reader's `read_vle_long` its call and the
  record of a refusal. A program that reads no ZInt through a cursor's own fields, as an image whose frames are read by
  the frame reader alone, links no `read_vle_shared` of the cursor.
- **The cursor has no read held in place**: no generated body reads a ZInt by it at a hot site, so nothing names one.

### Rejected

- **Hold the short answer and the decode in one function, as before 2026-12-22.** The hot reads and the frame reader
  would hand a longer ZInt to a function that tests again whether it is short.
- **Leave it to the inliner** (no `inline` attribute on the shared read). The inliner judges one site at a time and
  counts no other copy (ADR 0219, amendment of 2026-12-12), so which fields hold a copy would be its choice and not the
  build's.

### Consequences

- No byte read changes, and no refusal: the same three functions of the read, placed otherwise. The runtime's tests hold
  each to the reference at every length, width, cut and tail.
- The generated code calls what it called, so no golden and no committed tree changes, and a consumer changes nothing.
- A ZInt of one byte was counted in the consumer's listings at 17 instructions by the call and 11 in place. So a field
  that is hot and not named so pays about six; the build names it.
- `a_frames_zints_call_the_out_of_line_reads_this_many_times` counts the calls a header's five ZInts make (three of one
  byte, one of two, one of three): in the fast form five of the shared read and one of the long one, by the frame
  reader as by the cursor, and by the reads held in place none and one.
  `every_zint_is_read_in_place_or_by_one_call_of_the_one_read` reads the source: no width of either reader holds a part
  of the read, and the shared reads are out of line.

To be measured by the consumer on its images, by bytes, and on its receive path, by instructions.
