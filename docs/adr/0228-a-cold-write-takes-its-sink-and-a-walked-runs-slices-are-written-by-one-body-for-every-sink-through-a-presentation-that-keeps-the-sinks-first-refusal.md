# ADR 0228 — A cold write takes its sink, and a walked run's slices are written by one body for every sink through a presentation that keeps the sink's first refusal

- Status: Accepted (2026-12-14), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked.
- Amends: ADR 0173 decision 3 (a cold body's writes): `cold::{put_u8, put_vle, put_quic_varint, put_slice, put_run}`
  take the sink itself, generic over it, where they took `&mut dyn SceSink<Error = E>` and were made once for each
  error (D1). ADR 0204 decision 8 (one function writes a walked run, one copy for each sink): the slices of a walked
  run are written by one function for every sink, `bounded::write_walked`, generic over nothing, and each sink is
  presented to it by one function of its own (D2); the reading of an encode's stack states one more call (D4).
- Related: ADR 0180 D3 (the sink presented to the one encoder, `table::ErasedSink`), ADR 0061 and its amendment of
  2026-12-13 (a sink's table holds only the writes a sink may write for itself; `SceSinkExt`), ADR 0138 (one ZInt
  encoding), ADR 0198 (the QUIC variable-length integer), ADR 0219 D4 (a helper is copied only where its copy is no
  larger than its call).
- Requested by: a downstream bare-metal consumer, 2026-12-14 (its codec lane's request R-A, "a cold write takes a
  narrow sink object").

## Context

ADR 0173 decision 3 made each cold write one function out of line, `#[inline(never)]`, taking the sink as
`&mut dyn SceSink<Error = E>`: one function for each error a program's sinks answer. A printed cold body calls it
with its own sink `w: &mut K`, so every sink type a program writes a cold body into is made a trait object.

A trait object's table holds a slot for every object-safe method of its trait, and the slot's body is linked with the
table whether a program calls it or not: `write_bytes`, `position`, `write_u8`, `write_vle_inner` and
`write_quic_varint_inner`, each instantiated for the sink. The consumer measured, at its pin, which still held the
fixed-width writes as slots, 139 to 277 bytes of fixed-width bodies and 155 to 267 bytes of QUIC bodies per sink type
made a trait object, in a set no codec of which writes either form. It also found the write of a run twice per error
(`put_run`, 150 and 143 bytes) and the write of a walked run once per error over the trait object and once more per
concrete sink a hot writer hands it (`bounded::write_walked::<K>`, 104 to 236 bytes each), with their closures and
call shims (about 350 bytes).

It asked for a narrow object-safe trait of what a cold body calls (a byte, bytes, a VLE of a width, the position; the
QUIC write only in a set that uses it), implemented for every sink by a blanket implementation, with the refusal kept
in the sink so each cold write is one body whatever the sink's error; and for a hot writer's run to go through the
same write, so the write of a walked run is one body.

## Decision

### D1. A cold scalar write takes the sink itself, one function for each sink

`cold::put_u8`, `put_vle`, `put_quic_varint` and `put_slice` are `#[inline(never)]` and generic over the sink
alone (`K: SceSink + ?Sized`); each is one call of the sink's own write (`write_u8`, `write_vle_inner`,
`write_quic_varint_inner`, `write_bytes`), as the write in place it replaces is. No sink is made a trait object, so
no sink's table is linked by a cold write, and a write is in an image only where a call names it: a generic function
is instantiated by its calls, where every slot of a table is linked with the table. The generator prints
`put_quic_varint` only for a `quic-varint` field, so an image whose codecs write none holds no sink's write of one;
no cold write asks a sink its position; the fixed-width writes are `SceSinkExt`'s (ADR 0061, amendment of
2026-12-13), made only where called. The generated text is unchanged: `cold::put_u8(w, ..)` names the generic
function as it named the one over a trait object.

This is narrower than the object the request asked for, which is why it is chosen over it:

- **A table per sink holds the same bodies.** A slot of a narrow table over a sink is that sink's write, out of line;
  a function generic over the sink is the same write, out of line. The table adds itself (data a library built
  position-independent relocates slot by slot as it loads) and, behind it, a function generic over nothing that only
  calls through it.
- **A refusal kept in an object costs every call site.** A body generic over nothing cannot return an error of the
  sink's type, so the error is kept in an object the caller owns, which the caller makes before the call (its sink
  and an empty error stored) and reads after it. That is three or four instructions at each site, where a call of a
  function generic over the sink is a call and a test of what it returns, one load fewer than the call through a table
  it replaces.
- **A cold body is made once for each sink already.** A printed encode is generic over its sink, so its sites are
  multiplied by the sinks a program writes into; a write made once per sink adds a constant per sink, and a cost at
  each site adds that cost times the sites times the sinks.

So the request's question of how a QUIC write appears only where it is used, a trait of its own the generator imports
for a set that uses it or a trait the generator prints for each set, has the answer neither: a table of one slot is
still a table, and the function the call names is instantiated by the call alone.

### D2. A walked run's slices are written by one body for every sink

`bounded::write_walked(walk, len, w: &mut dyn ByteSink) -> Result<(), SinkRefused>` is `#[inline(never)]` and generic
over nothing: one body, one closure, in every image. `ByteSink` is the runtime's own trait, crate-private, of one
method, `put_bytes`, which is all the write of a run's slices calls; it has one implementation,
`table::ErasedSink` over every `SceSink` (the presentation the encoder already writes through, ADR 0180 D3), so no
consumer writes one and none can. `bounded::write_walked_into::<K>(w, walk, len)`, out of line and one for each
sink, presents the sink, calls the body and answers the error the presentation kept: a few instructions, and a table
of one slot for each sink a walked run is written into.

Every walked run is written through it: the walked arm of `<FrameRun as ByteRun>::write_to` (the hot writer's run),
the provided `ByteRun::write_to`, and `cold::put_run`, which asks the run its length and calls it. A run laid out
keeps `write_laid::<K>`, one for each sink: its loop calls the sink's write directly, which is what a hot writer
holds it for (ADR 0219 D4, amendment of 2026-12-12). `cold::put_run` is one function for each sink, a call of the
run's length and of the presentation.

### D3. The refusal is kept by the presentation, sticky, and read once

The pattern is the standard library's `io::Write::write_fmt`: `fmt::write` is one function over `&mut dyn
fmt::Write`, its writer's refusal (`fmt::Error`) carries nothing, and the adapter it is handed keeps the I/O error,
which `write_fmt` reads once `fmt::write` has returned. Here `SinkRefused` carries nothing and `ErasedSink` keeps
the sink's error. It keeps the first, and refuses every write after it without handing it to the sink; the encoder's
face (`SceSink<Error = CodecError>`) does the same, one presentation having one rule.

What a write of a run answers is what it answered when `write_walked` was made for each sink:

1. **No write reaches the sink after one it refused.** `ErasedSink::refuses` hands a write to the sink only while no
   error is kept, and keeps the error of the write the sink refuses. This holds by the presentation alone, whatever the
   body does.
2. **The body makes the writes it made.** Its closure writes a slice only while no write was refused, and it answers a
   refusal before it holds the slices handed to the run's length, as before. So the sink is handed the slices up to and
   including the one it refused, the same writes in the same order, and the stop for a walk that hands other bytes than
   its length is reached exactly where it was: no refusal and another count.
3. **The answer is the sink's error of the first write it refused, or `Ok`.** `write_walked_into` answers what the
   presentation kept: an error exactly when the sink refused a write, and then the first, which by (2) is the one the
   body stopped at and the one the write over a trait object returned. The body's own answer only ended it.
4. **The bytes are the bytes.** Each scalar write calls the sink method it called, now named statically; each slice of
   a run is handed to the sink's `write_bytes` as it was. The wire output is byte-identical over every sink.

The encoder's answers do not move: it ends at its first `BufferOverflow` (ADR 0180 D3), so it is handed no refusal
after the first, and its entry points read the error kept as before.

### D4. The image is read for the writes it holds

`scripts/codec_frame_probe.sh` reads the frame instrument's image (`backends/rust/probes/nostd-codec-frame`), whose
codecs write no QUIC variable-length integer and no fixed-width integer, and which writes a walked run into two sinks:
the reply's window (`sce_codec_frame_reply_walked_encode`) and a counter, by the cold write of a run
(`sce_codec_frame_cold_run_count`). From its demangled function symbols it holds:

- no sink's write of a QUIC variable-length integer or of a fixed-width integer (`write_quic_varint`,
  `write_u{16,32,64}_{le,be}`);
- one `bounded::write_walked`, for both sinks;
- two `bounded::write_walked_into::<K>`, one for each sink, the reading's control that two sinks are written;
- one `cold::put_run::<K>`, for its one sink.

The stack reading states the call the body's closure makes through the presentation's slot (`--dyn`, from
`write_walked::{closure#N}` to each `<.. as ByteSink>::put_bytes`), beside the two calls through a walker decision 8 of
ADR 0204 states, so the walked encode's stack is read to the sink's write with no allowance for an unknown callee.

## Consequences

- No generated tree moves, and no byte any codec writes. The public signatures of the five cold writes change (the
  consumer guide's section of this record); a call that hands a sink of a known type or a sink object compiles as
  written.
- An image holds, for each sink type a cold body writes into, the cold writes its codecs call; for each sink a walked
  run is written into, one presentation and its table of one slot; and one write of a walked run's slices with one
  closure.
- `table::ErasedSink` takes a sink of any size (`K: SceSink + ?Sized`), so a sink object can be presented.
- Not decided here: the encoder of a table (ADR 0180) still takes `ErasedSink` as `dyn SceSink<Error = CodecError>`,
  whose table holds the position and the QUIC write as slots, so an image with a table codec holds the
  presentation's write of a QUIC variable-length integer for each sink it encodes a table into. The encoder is one
  body that writes every form a table may hold; giving it a face of its own changes how it writes each form, which is
  that record's to decide.

## Alternatives considered

- **The request's narrow object** (a byte, bytes, a VLE, the position as slots, and the QUIC write as a trait of its
  own for a set that uses it). Refused by D1's reasons: its slot bodies are the functions D1 makes, it adds a table per
  sink and a function generic over nothing per write, and it keeps the refusal in an object every call site makes and
  reads.
- **The refusal as a `bool`, the error made again by repeating the write on the sink.** A sink's refusal is not
  promised to be repeatable, and a repeated write is a write. Refused.
- **The VLE and the QUIC write encoded in a body generic over nothing and handed to the sink as bytes.** One slot fewer,
  but a sink may write either for itself (`CountSink` counts it, a consumer's layout lays it out), and the cold write
  is the write in place out of line, which calls the sink's own. Refused: D1 calls the sink's write and needs no slot.
- **A cold body generic over nothing**, the whole encode written over the presentation. A body refuses values with
  `CodecError` beside the sink's error, and calls the generic encodes of the codecs it holds, which take the sink; it
  is a change of the encode's shape, not of its writes, outside this record.

## Acceptance

- The runtime's unit tests: `cold::tests` (each cold write writes and refuses what its write in place does, into a
  window of every room and into a counter; a run refused part way answers the sink's own error of the first write it
  refused and is handed nothing after it, walked and laid out, cold and in place; a refusal answers before a run's
  length is held; a presented sink keeps its first refusal and is handed nothing after it, on both faces), and
  `codec::tests` (the presentation's face has one slot; a walked run's write is presented once for each sink and
  written by one function generic over nothing).
- The round trips and the byte cases of the codec conformance, unchanged.
- `scripts/codec_frame_probe.sh` holds D4 on the instrument's image, its stacks read as before.
- The consumer measures its images on the landing's SHA, its writer-against-builder tests unchanged.
