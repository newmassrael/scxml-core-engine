# A text of a proven case or of a map is joined within its bound (ADR 0092 and ADR 0108)

## Who it concerns

An author of a `sce-static` statechart that joins a text a union's case holds, read where a test proves the case, or a
text a map holds at a key: `'[' + _event.data.one.text + ']'`, `labels[3] + 'ms'`.

## What to do

- C11 generates such a join. It refused one as a text of no declared size, though the case or the map declares it. A
  document that took the text into a variable first may join it where it is read.
- Regenerate a Rust machine whose `<send>` joins its delay of one: the delay is written into a buffer on the stack, as
  every other delay is, and allocates nothing.
- Regenerate a C11 machine that reads an element of a list a case or a map holds: the read tests the index against the
  extent of the array too, so one at a constant index past the bound compiles with every warning an error. What it
  answers when it runs does not change.
