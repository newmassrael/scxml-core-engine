# A statechart holds a decimal on Rust, ADR 0162

A `<data>` of a `datamodel="sce-static"` machine may be `decimal(P, S)` or `optional<decimal(P, S)>`
(docs/SCE_ACCEPTED_SUBSET.md, section 2.15, "A decimal variable"). The generated machine holds it in the types of
`sce_forge_runtime::portable::decimal`, hands it to an algorithm and takes one back as it is, and writes it to its saved
state as a text of its canonical spelling, `"2.50"` of a `decimal(9, 2)`. The `Debug` of a decimal is that text too, in
place of the coefficient in its type.

## Who it concerns

A document that declares such a variable, which Rust refused before; every other backend, and the Interpreter, refuses it
by name, as before. A reader of saved states meets a text where such a machine holds a decimal. A crate that prints a
`Decimal32`, `Decimal64` or `Decimal128` by `{:?}` reads its canonical text.

## What to do

Nothing. A crate that compiles such a machine needs the `sce-rust-runtime` of the same commit, which writes and reads
the text.
