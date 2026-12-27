# The witness of a TTCN-3 export names what an include brings by where it is written (ADR 0091, amendment of 2026-12-28)

A construct an `<xi:include>` brings is one of the document that includes it, and its `line` is the row its author wrote
it on. Where that row is not in the document, a new member `file` of the construct names the file it is in, by its path
from the suite's directory. A file that several components of a suite include is a construct of each of them.

Until now `line` was a row of the text the include had been expanded in, and the witness did not say so. The row of
every construct after an include was wrong too, though the document itself holds it.

## Who it concerns

- A consumer that exports a suite whose documents hold an `<xi:include>`.
- A consumer that reads the witness by a schema of its own that allows no other member of a construct.

The witness of a suite with no include does not change.

## What to do

- **Export a suite with an include again**, and throw the older witness away: its rows after an include are wrong.
- **Read `file` before `line`.** Where it is there, `line` is a row of that file and not of `document`.
- An export refused with "is no row of it or of a file it includes that the correspondence witness can name" met a
  position it could not lead back to where its author wrote it. That is a defect of the export: report the document.
