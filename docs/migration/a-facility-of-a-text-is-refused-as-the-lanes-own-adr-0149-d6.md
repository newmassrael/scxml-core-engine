# A facility of a text is refused as the lane's own (ADR 0149 D6)

An expression of an algorithm that uses a facility of a text on a lane that does not serve it is refused as
`codegen/text-facility-not-served`, of the stage `generate` and of exit status 7. It was
`expression/unsupported-construct`, of the stage `expression` and of exit status 4, which says that the document is
wrong on every backend. The facilities are `matches` and `search`, the normal forms of a text and their tests, a byte
of a text read at an index, and `regexp(t)` of a text that is no literal. What is refused, and on which lane, does not
change, and nor does the code of an expression of a statechart, `generate/unsupported-feature`.

## Who it concerns

It concerns a tool that branches on the code, the stage or the exit status of such a refusal, and a run of
`sce-codegen check` that names no `--language` over a document that uses one. A build for a lane that serves the
facility, Rust for each of them, is not concerned.

## What to do

- **Read the code as `codegen/text-facility-not-served`** where a tool looked for `expression/unsupported-construct`
  and the words "the lanes that serve it are". The other uses of the old code stay.
- **Read the lane's verdict in the manifest** of a `check` that names no `--language`: it now exits 0 and lists
  `rejected` with the code for each lane that does not serve the facility, where it stopped at the first of them.
