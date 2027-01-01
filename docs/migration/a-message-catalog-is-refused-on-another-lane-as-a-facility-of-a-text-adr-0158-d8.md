# A message catalog is refused on another lane as a facility of a text (ADR 0158 D8)

A `message-catalog` document generated for a backend other than Rust is refused as `codegen/text-facility-not-served`,
on the row of its root element. It was `generate/unsupported-feature`, on no row. The refusal names the facility, the
lane and the lanes that serve it, as the refusal of every other facility of a text does (ADR 0149 D6). The stage,
`generate`, and the exit status, 7, are the same, and so is which backend refuses.

## Who it concerns

A tool that reads the code of such a refusal, or the code under `languages` in the manifest of a `check` that names no
`--language`. A build for Rust is not concerned.

## What to do

Read the code as `codegen/text-facility-not-served` where a tool looked for `generate/unsupported-feature` and the words
"this backend reads and checks a catalog". The other uses of the old code stay.
