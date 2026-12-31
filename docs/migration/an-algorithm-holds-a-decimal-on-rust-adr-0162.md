# An algorithm holds a decimal on Rust, ADR 0162

A parameter, a local and the return of an algorithm may be `decimal(P, S)` or `optional<decimal(P, S)>`, and a body
computes with one (docs/SCE_ACCEPTED_SUBSET.md, section 3.4.1). The generated function takes and returns the types of
`sce_forge_runtime::portable::decimal`: `Decimal32<P, S>`, `Decimal64<P, S>` or `Decimal128<P, S>`, by the digits.

## Who it concerns

A document that declares such an algorithm, which Rust refused before. Every other backend refuses it by name
(`generate/unsupported-feature`), as before. No document that generated before generates otherwise.

## What to do

Nothing. A crate that calls such an algorithm needs the `sce-forge-runtime` of the same commit, which holds the
operations the unit calls (`algorithm::decimal` and `algorithm::proven::decimal`).
