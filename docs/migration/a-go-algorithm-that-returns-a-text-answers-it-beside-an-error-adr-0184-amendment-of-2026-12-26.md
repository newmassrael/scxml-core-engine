# A Go algorithm that returns a text answers it beside an error, ADR 0184, amendment of 2026-12-26

An algorithm that returns a `string[N]` handed back a text of any length on Go: nothing held it to `N`, where Rust, C11
and C++ answer a longer one as the failure `capacity-exceeded`. It is held at the return now, whether or not the
algorithm declares `may-fail`, so its Go function returns `(sceValue string, sceErr error)`.

## Who it concerns

It concerns a Go host that calls a generated algorithm returning a text, one that calls a `may-fail` algorithm returning
a byte string, code that calls the runtime's text buffer helpers itself, and a transform, a condition or a validator
that calls an algorithm returning a text.

## What to do

- **Read the error of a text.** `text := pkg.Hex(tag)` is `text, err := pkg.Hex(tag)`. `err` is
  `algorithm.CapacityExceeded` where the text holds more than the `N` bytes the return declares, and `nil` in every
  other case of an algorithm that declares no `may-fail`; the text beside an error is empty. The unit imports
  `sce-forge-runtime/algorithm`, which the module therefore requires.
- **Expect a full byte buffer to fail.** A `may-fail` algorithm that appends past the bound of the `bytes[N]` it returns
  answers `capacity-exceeded`, where its slice grew before.
- **Hand the runtime's appends their bound.** `algorithm.AppendCodePoint(b, c)` is `algorithm.AppendCodePoint(&failure,
  b, capacity, c)`: it records `OutOfRange` for a code point that is no scalar value, where it appended U+FFFD, and
  `CapacityExceeded` past `capacity`. `algorithm.AppendScalar` is gone; the same function replaces it.
  `algorithm.AppendBytes` appends a text's or a byte string's bytes so.
- **Make a document that called one an algorithm.** The generator refuses a transform, a condition or a validator whose
  expression calls an algorithm returning a text (`expression/unsupported-construct`): none of them has a failure to
  hand on. Compute the text in an algorithm that the host calls.
