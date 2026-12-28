# A seam's body that holds no bounded type is proved in a crate of no runtime (ADR 0170)

The Kani harness `sce-codegen formal seams` writes named the forge runtime's byte string and text whatever the seam
wrote, so a crate that does not depend on that runtime did not compile with it, and the judge said that a mutant "does
not build, so it shows nothing". The harness now names each of the two types only where the seam, or a seam below it,
writes a `bytes[N]` or a `string[N]`.

## Who it concerns

Whoever proves the Rust body of a seam that writes no byte string, no text and no list of a count. The seam's unit names
no runtime, and the crate of the body needs none for its proof either.

## What to do

Nothing. A dependency on `sce-forge-runtime` that a crate declared for the proof alone may go. The proof of a body whose
seam writes one of the two types and not the other is run once more, since its harness is another text.
