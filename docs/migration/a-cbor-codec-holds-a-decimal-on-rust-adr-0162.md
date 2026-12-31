# A CBOR codec holds a decimal on Rust, ADR 0162

An entry of a CBOR codec may be a `decimal(P, S)` or an optional one, and may hold decimals in a list, a record or a
union, on Rust. It is written as the decimal fraction `4([-S, c])` of RFC 8949, `c` its coefficient: 2.50 as a
`decimal(9, 2)` is `c4 82 21 18 fa`. A decode reads any decimal fraction whose value is a value of the type and refuses
every other, rounding none (SCE_FORGE.md, section 4.6.1).

## Who it concerns

Whoever writes a CBOR codec whose value is a decimal number. Such a codec was refused as
`generate/unsupported-feature` on Rust, and still is on every other backend, which now also names a decimal the codec
reaches only through a record or a union it imports.

## What to do

Declare the entry's type, `sce:type="decimal(9, 2)"`. The generated map holds it as the `Decimal32`, `Decimal64` or
`Decimal128` of `sce_forge_runtime::portable::decimal` its digits need. A peer of another system writes the number as a
decimal fraction of tag 4: a bare integer, a float and a text are refused.
