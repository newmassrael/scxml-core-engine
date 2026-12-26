# The fields before a peeked tag are read, and an arm follows a counted byte string (ADR 0095)

A codec lays its fields out by byte where every field before the last is of fixed size and none is gated. Two forms of
such a codec with a `<sce:variant>` after those fields were generated wrong:

- a variant that peeks its tag (`<sce:peek-byte>`) after fields that are all of fixed size. The decode read none of
  them: the code did not compile, or in Python did not run, and in C11 it compiled, left the fields as they were and
  peeked the tag off the first of them;
- a variant after a `sce:type="bytes"` field of `sce:bit-size="length-ref"` that follows fields of fixed size. The code
  did not compile, or in Python did not run. In Rust it compiled, and its decode, of the value and of the view alike,
  refused every good frame whose byte string holds a byte with `CodecError::NeedMoreBytes`, as if the frame were short.

Swift read both, and a Rust codec read by its table the second. Every backend reads both now.

## Who it concerns

It concerns a consumer that declares a codec of either form, or that reordered or gated a field to avoid one. A codec
whose fields before the variant hold a variable-length integer, a gate, a text, a list, a chain or an embedded body
reads and writes as it did.

## What to do

- Regenerate. In C11, a frame of the first form that was decoded before is decoded otherwise now: the fields hold what
  the frame says, and the tag is the bit of the byte after them. In Rust, a frame of the second form that was refused
  with `CodecError::NeedMoreBytes` is read.
