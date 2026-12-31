# A payload holds a decimal on Rust, ADR 0162

An event schema's field may be a `decimal(P, S)`, an optional one or a list of them, on Rust: its unit holds each in the
types of `sce_forge_runtime::portable::decimal`, and a `datamodel="sce-static"` machine reads the field in its guards and
assignments, sends one in a `<param>` and ends with one in a `<donedata>` (docs/SCE_ACCEPTED_SUBSET.md, section 2.15,
"A decimal"). It crosses as a JSON string of its canonical text, `"2.50"` of a `decimal(9, 2)`.

## Who it concerns

A document whose event schema declares a decimal, or whose machine sends one, which Rust refused before; every other
backend, and the Interpreter, refuses it by name, as before. A host that writes such an event: another spelling of the
number (`"2.5"`, `"+2.50"`), a JSON number and a value past the type refuse the whole delivery.

## What to do

Nothing. A crate that compiles such a unit needs the `sce-forge-runtime` and the `sce-rust-runtime` of the same commit.
A host writes the amount with the `Display` of the decimal, or as every digit the type names after the point.
