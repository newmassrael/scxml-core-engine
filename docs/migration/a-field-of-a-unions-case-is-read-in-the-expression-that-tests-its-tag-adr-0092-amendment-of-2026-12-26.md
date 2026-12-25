# A field of a union's case is read in the expression that tests its tag (ADR 0092, amendment of 2026-12-26)

## Who it concerns

An author whose document tests the tag of a union and reads a field of the
case in one expression, on the right of `&&` or `||` or in a branch of `? :`.

## What to do

- Such a read is lowered on every lane that writes code. It was accepted where the document is read and refused there,
  "read where it may be in the cases …", so a document kept the test and the read apart, one around the other. They may
  be written as one expression: `shape.kind === Kind.circle && shape.radius > 3`.
- The read is of the type its own case declares, also where two cases give one name two types. A use a block under the
  same test is refused for is now refused in the expression too, in the same words: an argument past the bound of the
  parameter that takes it, a list compared, a part read of a value that has none. Write it as the block has it.
