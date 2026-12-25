# A content-line codec reads an enum of an unsigned type (ADR 0015, amendment of 2026-12-26)

## Who it concerns

It concerns a codec of the `content-line` encoding that reads an enum of a
signed `sce:underlying-type` by its text, on every backend. A content-line codec whose enums are all unsigned, and a
signed enum that no content-line codec reads, change nothing; no codec of the repository is concerned.

## What to do

- **An entry of a content-line codec whose enum has a signed `sce:underlying-type` is refused**
  (`validation/attribute-rule-violated`, at the entry that reads the enum first), on every backend: the codec holds a
  variant's number beside its text without a sign. Give the enum the unsigned type of its width, and each variant below
  zero another number: no line carries the number, so what the codec reads and writes stays the same. An enum that a
  codec of another encoding, a schema or a machine reads by its number keeps its type there, and a content-line codec
  takes a second enum of the same texts.
- Such a codec did not compile on Rust. On Go, Kotlin and Swift it did not compile where a variant was below zero, and
  on C and C++ its encode refused that variant (`line-bad-value`). Where every variant was zero or above, these five
  read and wrote it, and Python did with any.
