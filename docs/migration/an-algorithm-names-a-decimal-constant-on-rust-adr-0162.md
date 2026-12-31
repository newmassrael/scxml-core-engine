# An algorithm names a decimal constant on Rust, ADR 0162

A `<sce:const>` of an algorithm may be a `decimal(P, S)` (docs/SCE_ACCEPTED_SUBSET.md, section 3.4.1): its `init=` is an
expression over literals and the modes of `sce:std/decimal/rounding.scxml`, which the build folds exactly by the
arithmetic of the runtime. The generated constant is a `pub const` of the type a decimal of the algorithm has,
`Decimal32<P, S>`, `Decimal64<P, S>` or `Decimal128<P, S>`.

## Who it concerns

A document that declares such a constant, which the parser refused before (`validation/attribute-rule-violated`). Every
other backend refuses it by name (`generate/unsupported-feature`). A reader of the forge AST sees a constant's type
written `{"decimal": {"precision": P, "scale": S}}`, the form a parameter's has.

## What to do

Nothing. A crate that holds such an algorithm needs the `sce-forge-runtime` of the same commit, whose decimals have the
constructor the constant calls (`constant`).
