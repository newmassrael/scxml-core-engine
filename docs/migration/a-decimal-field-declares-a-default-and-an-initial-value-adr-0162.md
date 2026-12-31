# A decimal field declares a default and an initial value, ADR 0162

An event schema's field of type `decimal(P, S)` or `optional<decimal(P, S)>` may declare `sce:default`, so a later
revision of a schema can add one, and `sce:retain` with `sce:initial` (docs/SCE_ACCEPTED_SUBSET.md, "An event schema
that grows" and "a value that outlives the program"). Each is the canonical text of a value of the type, `2.50` of a
`decimal(9, 2)`; `2.5`, `2.500` and a value past the type are refused as `validation/attribute-rule-violated`.

## Who it concerns

A document that declares a decimal field, where each of the three attributes was refused before.

## What to do

Nothing. To add a decimal to a schema whose events were already sent, declare `sce:since` and the text an older delivery
is read with, every digit the type names after the point written.
