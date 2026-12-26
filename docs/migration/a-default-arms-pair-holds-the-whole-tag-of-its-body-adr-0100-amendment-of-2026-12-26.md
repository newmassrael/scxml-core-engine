# A default arm's pair holds the whole tag of its body (ADR 0100, amendment of 2026-12-26)

## Who it concerns

A codec changes only where the body of its `<sce:default>` takes its arm from a flag inside the variant's own tag: of
the repository's codecs, `codec_variant_tag_except`. The frames of a body whose tag its caller hands it are read as
before, and written as before of every value a frame holds.

## What to do

- **The constructor of the pair compares the whole tag of the arm the body holds with the flag's bits**, on C11, C++ and
  Kotlin as on Rust and Python. It compared the low bits, so a catch-all of the tag 7 beside a two-bit flag of 3 was a
  pair, and its frame read back as one of the tag 3. `{codec}_default_arm_make` now answers
  `SCE_FORGE_CODEC_INCONSISTENT_SOURCE` for it, and so does `{codec}_encode` of a value that holds it, before a byte is
  written; `{Codec}DefaultArm<B>::make` answers `std::nullopt` and `{Codec}Variant.Default.of` answers `null`.
- **The same holds of an arm whose `value` has a bit past the flag's**, on those three and on Go, whose
  `Make{Codec}VariantDefault` answers `false`: such an arm is one no tag of the parent names.
- **Make the body with the tag the flag has**: `(tag >> bit) & mask`, the number the decode hands it. A body made that
  way, as one a decode read, is the half of a pair as before.
- **A body that reads a tag of its own** (`tag=` on its `<sce:variant>`) is held alike at such a default arm. Of a frame
  whose two tags agree in the flag's bits and differ above them, C11 now reads a value its encode refuses, and Kotlin's
  decode throws, as both did of one whose tags differ in the bits.
- Rust and Python refused both pairs before. Swift does not print such a codec.
