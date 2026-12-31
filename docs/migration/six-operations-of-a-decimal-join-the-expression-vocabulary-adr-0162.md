# Six operations of a decimal join the expression vocabulary, ADR 0162

`quantize`, `roundingMul`, `roundingDiv`, `toDecimal`, `toFloat64` and `toFloat32` are names of SCE's expression
vocabulary, beside `len` and `wrappingAdd` (docs/SCE_ACCEPTED_SUBSET.md, section 3.4.1). A call of one is the
vocabulary's, whatever the document declares. A value that would be rounded where no rounding is declared has a
diagnostic of its own, `expression/decimal-rounding-undeclared`, whose `expected` names the operation that declares one.

## Who it concerns

A document that imports an algorithm, a transform or another callable under one of the six names, or declares an
`<sce:helper>` of one: it is refused as `validation/duplicate-id` where the callable is declared. A value of such a name,
a parameter or a variable, is not refused. A reader that lists the diagnostic codes meets one more. No lane lowers a
decimal yet, so no document that generated before generates otherwise.

## What to do

Give the callable another name: change the `as` of the `<sce:import>`, or the name of the helper, and its calls.
