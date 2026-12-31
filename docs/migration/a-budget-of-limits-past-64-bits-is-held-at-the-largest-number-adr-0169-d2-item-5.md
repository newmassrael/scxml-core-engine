# A budget of limits past 64 bits is held at the largest number (ADR 0169, D2 item 5)

A budget written as a term of limits, `<sce:budget ticks="8 * frame_max=64 * frame_max=64"/>`, takes the numbers a build
gives its limits. Where they took its value past 2^64 - 1, the document was refused as one with no budget in `ticks`.
The value is now 2^64 - 1 there, and the document is judged by it. That is less than the term says, so nothing is
allowed that the budget does not allow.

## Who it concerns

Whoever builds a document with such a budget at large limits.

## What to do

Nothing. A number written past 2^64 - 1 is refused as before, and so are a term that passes it with each limit at 1 and
one that passes it beside a bound parameter of a generic algorithm.
