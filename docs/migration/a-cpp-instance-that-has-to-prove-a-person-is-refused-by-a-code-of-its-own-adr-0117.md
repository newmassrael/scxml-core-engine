# A C++ instance that has to prove a person is refused by a code of its own, ADR 0117

An open machine whose deployment states `members.person.proof: required` is refused for C++ as
`mesh/codegen-person-proof-unsupported`, naming the machine: the C++ client core brings no proof of a person. Such a
machine was refused before as `mesh/codegen-durable-receipt-unsupported`, for the durable receipt it needs as well.

`CodegenError` has a variant `PersonProofUnsupported { machine, backend }` and `DiagnosticCode` has
`MeshCodegenPersonProofUnsupported`.

## Who it concerns

Whoever generates the client of such a server for C++, and a tool that reads the codes of refusals or matches either enum
whole.

## What to do

- Generate that machine with `--lang rust`.
- Take the new code where you match them all.
