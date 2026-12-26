# A text an algorithm stores in a local is held to the local's bound, ADR 0192, amendment of 2026-12-26

A `string[N]`, `optional<string[N]>` or `optional<bytes[N]>` local took a longer value by its `init` or an
`<sce:assign>`, and nothing held it to `N`, while the proofs and the callers it was lent to read it as at most `N`
bytes: `len` of a `string[16]` that held 300 bytes answered 44 as a `uint8`.

## Who it concerns

It concerns an algorithm document that puts a value in such a local, or returns a value as an `optional<string[N]>` or
an `optional<bytes[N]>`, where nothing proves the value within `N` bytes: a parameter or a record's field of a wider
bound, a longer literal, a concatenation that can pass the bound. No document of the repository does, and the code
generated for one that proves each such value does not change. It concerns a Rust crate, too, that matches
`DiagnosticCode` or `ValidationError` without a wildcard arm.

## What to do

- **An algorithm that does not declare `may-fail` is refused** at the value (`algorithm/value-past-bound`), with the
  local, its bound and the most the value can hold. Guard the store by the value's `len`, widen the local's bound, or
  declare `<sce:return may-fail="true">`.
- **An algorithm that declares `may-fail` fails `capacity-exceeded`** where the value holds more bytes than the bound
  when the body runs, on every backend and in the Interpreter. Its callers meet a failure where they were handed an
  answer computed of the longer text.
- **An optional value returned past the return's bound is refused in both.** Return a local of the return's own type,
  which is held as every such local is, or guard the return by the value's `len`.
- **A match over the diagnostic codes** adds `DiagnosticCode::AlgorithmValuePastBound`, and one over the validation
  errors `ValidationError::AlgorithmValuePastBound`.
