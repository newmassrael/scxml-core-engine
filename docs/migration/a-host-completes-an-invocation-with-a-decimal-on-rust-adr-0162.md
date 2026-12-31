# A host completes an invocation with a decimal on Rust, ADR 0162

The record `sce:result` names may hold a `decimal(P, S)`, or an optional one, in a `datamodel="sce-static"` machine
generated for Rust (docs/SCE_ACCEPTED_SUBSET.md, section 2.12, "A decimal of a result"). The generated result record
holds the field in its type of `sce_forge_runtime`, and `wire()` writes its canonical text, `"2.50"` of a
`decimal(9, 2)`.

## Who it concerns

A document whose `sce:result` schema declares a decimal, which every backend refused before; every backend but Rust, and
the Interpreter, refuses it still, naming the lane that serves one. A `sce:request` schema with a decimal is refused as
`validation/typed-invoke-schema`, where it was `generate/unsupported-feature`.

## What to do

Nothing. A host that writes the completion's JSON itself, rather than through the generated record, writes a decimal as
that text: another spelling, and a JSON number, refuse the completion whole.
