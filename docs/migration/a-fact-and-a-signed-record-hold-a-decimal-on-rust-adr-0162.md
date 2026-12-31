# A fact and a signed record hold a decimal on Rust, ADR 0162

A fact of the event journal (`<send type="sce:journal">`) and a record signed or sealed by name (`sce:payload`) may hold
a `decimal(P, S)`, at any depth, on Rust. The entry or the signed bytes hold the decimal fraction `4([-S, c])` a CBOR
codec writes for the type, and a machine that follows the journal, reads a page of it, is restored from it or verifies
the record is given the same number (docs/SCE_HOST_FEATURES.md, "Signing and sealing" and section 16).

## Who it concerns

Whoever keeps or signs a number people write in decimal. Such a record was refused on every lane. C++, which signs
records and serves no decimal, refuses the machine as `generate/unsupported-feature` at the `<invoke>`. A `float32` or a
`float64` in such a record is refused as before, and the refusal now names the type to declare.

## What to do

Declare the field `decimal(P, S)`. A field of a journal that already holds entries is not changed in place: add the
decimal as a field of a later revision with `sce:since` and `sce:default` (docs/adr/0044), since an entry that holds
the old type is no value of the new one.
