# The payload schema of a decimal is the pattern of its text, ADR 0162

`sce-codegen payload-schema` prints an event schema that holds a `decimal(P, S)`: a JSON Schema whose field is a string
with a `pattern` of exactly the canonical texts of the type, `"2.50"` for a `decimal(9, 2)`, and in GBNF the same texts
as a rule of their own, `decimal-9-2` (docs/adr/0162, D9).

## Who it concerns

A document whose event schema holds a decimal, for which the command refused both forms before. A reader of a payload
schema that knew a `pattern` only on a 64-bit integer and on a byte string meets one on a decimal too, in the form of the
integer's (`schemas/sce-payload-schema.v1.schema.json`, `digits`).

## What to do

Nothing.
