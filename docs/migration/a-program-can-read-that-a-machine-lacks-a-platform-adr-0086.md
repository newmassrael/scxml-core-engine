# A program can read that a machine lacks a platform (ADR 0086)

A Rust machine whose event is too large for a stack is refused as `codegen/inline-value-over-stack-budget`. Where the
machine is refused only because nothing states its platform, the record now carries a `fix`: `add_attribute`, with the
`element` `machines.<key>` and the `attr` `platform`. The text of the refusal is as it was, and so is what is refused.

The edit is of the deployment, while the record's `location` stays on the statechart, which is right as it is. A `fix`
whose `element` begins with `machines.` is always one of the deployment
([SCE_ERROR_CONTRACT.md](../../SCE_ERROR_CONTRACT.md), section 3.1.1). `<key>` is the machine's in the deployment, or its
document's name where the build was given none.

## Who it concerns

A tool that applies the `fix` of a record, and one that shows it to an author.

## What to do

A tool that opens `location.file` for every `add_attribute` opens the deployment for these instead. The value is not in
the record: `platform: { class: ap, os: linux }`, `os` being the system the machine runs on, keeps its collections on the
heap. A build without a deployment says the same with `--platform-class ap`.
