# A parent's encode refuses a tag its flag has no bits for (ADR 0100, amendment of 2026-12-26)

## Who it concerns

A codec that dispatches an imported body on a flag of its own (`<sce:variant-dispatch flag="carrier.flag"/>`), where
all of these hold:

- the body's variant takes its tag from its caller: its `<sce:variant>` has no `tag=`;
- the body's variant has a `<sce:default>` arm;
- the flag has fewer than eight bits;
- the flag lies outside the tag of the importing codec's own variant, or that codec has none.

Of the repository's codecs these are `codec_variant_dispatch_at_arm` and `codec_variant_refuse`. The frames a decode
reads, and the bytes of every value a frame holds, are as before.

## What to do

- **State `sce:encode-may-fail="true"` on the root of the importing codec.** Until it does, `sce-codegen` refuses the
  document on every backend (`codec/undeclared-encode-refusal`), naming the arm, the flag and its width.
- **Handle the refusal of its encode**, as of every codec that states one. On Rust `encode` returns
  `Result<(), CodecError>` and `encode_to_vec` `Result<Vec<u8>, CodecError>`; Go's `EncodeToBytes` returns
  `([]byte, error)`; C++'s `encode_to_vec` a `std::optional` and Kotlin's `encodeToByteArray` a `ByteArray?`, both empty
  where the encode refuses. The signatures of C11, Python and Swift are as they were.
- A value whose body's `<sce:default>` arm holds a tag past the flag is refused before the first byte
  (`LengthOutOfRange`). It was written with the tag's low bits, which are another arm's tag or another value's. No
  decode of such a codec makes one, since the tag it hands the body is the flag's.
- C11, Go, Kotlin and Swift refuse the codec by name (`generate/unsupported-feature`) where it also holds a form their
  printers do not lower, a `float32` for one.
