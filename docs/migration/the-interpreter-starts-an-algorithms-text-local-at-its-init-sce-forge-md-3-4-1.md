# The Interpreter starts an algorithm's text local at its init (SCE_FORGE.md 3.4.1)

The Interpreter took every local of `string[N]` or `regexp[N]` for a buffer, which starts empty. One that states an
`init` is a value, and starts at it, as it does in the code of every backend.

## Who it concerns

It concerns a statechart the Interpreter runs that calls an algorithm with such a local. The Interpreter answered as if
the `init` were `''` where the body read the local before it assigned it. No generated code changes.

## What to do

Nothing is written another way. Where a test of yours holds what the Interpreter answered from such an algorithm, hold
it to what the generated code answers.
