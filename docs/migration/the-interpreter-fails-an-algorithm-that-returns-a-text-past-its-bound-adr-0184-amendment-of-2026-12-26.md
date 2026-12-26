# The Interpreter fails an algorithm that returns a text past its bound, ADR 0184, amendment of 2026-12-26

An algorithm whose signature returns `string[M]` answers a text of more than `M` UTF-8 bytes as the failure
`capacity-exceeded` on every generated lane. The Interpreter held so only a text built in a buffer; one the algorithm
returned whole, a parameter or a field read, went to the caller at any length.

## Who it concerns

It concerns whoever runs a `sce-static` document on the Interpreter that calls an algorithm returning a text, and gives
it a text longer than the bound its return states. A document whose texts keep their bounds answers as before.

## What to do

Nothing for a document that keeps its bounds. Where a text can be longer, the call fails as it does in a generated
machine: the statement that calls it is skipped or the guard is false, and `error.execution` is raised. State a return
of the bound the text needs, or have the algorithm test the length before it returns.
