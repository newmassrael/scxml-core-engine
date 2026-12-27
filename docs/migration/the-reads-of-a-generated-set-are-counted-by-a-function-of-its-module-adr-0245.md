# The reads of a generated set are counted by a function of its module (ADR 0245)

The count itself is what it was. Some of its answers are a printer's, so the method that asked for them stood below what
it called; the count is now handed them.

## Who it concerns

A build that generates its set through the library and counts it once with `BodyReadSites::of_documents` for the options
of its Rust codecs. A build that runs `sce-codegen` meets nothing.

## What to do

- Write `sce_build::forge::body_reads::of_documents(&documents, &include_dirs, views)` where you wrote
  `BodyReadSites::of_documents` with the same three. It returns the `BodyReadSites` it did.
- A type named only for that call need not be imported any more.
