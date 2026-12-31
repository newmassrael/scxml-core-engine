# A standard algorithm says whether a text is another in lower case (ADR 0238, step 8)

`sce:std/text/ascii_lower_is.scxml` answers whether a text is one already in lower case once its letters A-Z are,
without writing a text. `sce:std/text/ascii_lower.scxml` answers what it answered, and is counted at one pass for each
byte where it was counted at three (docs/adr/0169, D2 item 5).

## Who it concerns

A document of your own that imports `sce:std/text/ascii_lower.scxml`. An addition: every text is folded as it was.

## What to do

- Nothing for a document that folds a text and keeps it. Its cost is lower, so a budget you wrote for the higher one
  still holds.
- A document that folds each text of a walk only to compare it folds the one it looks for, and asks
  `sce:std/text/ascii_lower_is.scxml` of each text it meets, with the same `N` as bound argument.
