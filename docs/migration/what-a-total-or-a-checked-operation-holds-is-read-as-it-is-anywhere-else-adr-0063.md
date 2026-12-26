# What a total or a checked operation holds is read as it is anywhere else (ADR 0063)

A total operation is a call of `max`, `min`, or a `wrapping` or `saturating` function of the vocabulary; a checked one
is an operation on integers where its failure is received, the body of a `may-fail` algorithm or a statement of a
`sce-static` statechart.

## Who it concerns

An author whose expression holds more than a name or a number inside one, such as a sibling output of a transform
(`max(scaled, 0)`), a `previous()`, a conditional, a call or a comparison. What the operation held was neither judged
nor lowered: it was printed as it was written.

## What to do

- A document that is wrong there is refused, in the words it is refused by outside the operation: a name nothing
  declares, a call that does not fit its function, a variant an enum does not declare, a text test on a language that
  has none, and outputs of a transform that read each other. Correct the document as the refusal says.
- Regenerate. A sibling output read there is a call of its function, `previous()` is the cell it names, a variant and an
  `eq()` are spelled for the language, and on Python and the Interpreter a comparison of 32-bit reals compares 32-bit
  reals, so a value may change to the one every other language already gave.
- A `previous()` that stood only inside one was refused for an initial value nothing reads. It is read now, so an output
  written apart to avoid the refusal can be taken back.
