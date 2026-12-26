# A Swift algorithm that returns a text throws past its bound, ADR 0184, amendment of 2026-12-26

An algorithm that returns a `string[N]` handed back a text of any length on Swift: nothing held it to `N`, where Rust,
C11 and C++ answer a longer one as the failure `capacity-exceeded`. It is held at the return now, whether or not the
algorithm declares `may-fail`, so its Swift function is `throws(AlgorithmError)`.

## Who it concerns

It concerns a Swift host that calls a generated algorithm returning a text, one that calls a `may-fail` algorithm
returning a byte string, code that calls the runtime's text buffer helpers itself, and a transform, a condition or a
validator that calls an algorithm returning a text.

## What to do

- **Call it with `try`.** `let text = Hex.hex(tag)` is `let text = try Hex.hex(tag)`. It throws
  `AlgorithmError.capacityExceeded` where the text holds more than the `N` UTF-8 bytes the return declares; an algorithm
  that declares no `may-fail` throws no other. The unit imports `SceForgeRuntime`, which the target therefore depends
  on.
- **Expect a full byte buffer to fail.** A `may-fail` algorithm that appends past the bound of the `bytes[N]` it returns
  throws `capacityExceeded`, where its array grew before.
- **Append through `Checked`.** The enum `TextBuffer` is gone. `Checked.appendCodePoint(&text, c)` is
  `Checked.appendCodePoint(&text, capacity, c)` and replaces `TextBuffer.appendCodePoint`: it throws `outOfRange` for a
  code point that is no scalar value, where that one appended U+FFFD, and `capacityExceeded` past `capacity`.
  `Checked.appendText` and `appendBytes` append a text's and a byte string's bytes so. `Unicode.Scalar(_:)` of the
  standard library answers what `TextBuffer.isScalar` did.
- **Make a document that called one an algorithm.** The generator refuses a transform, a condition or a validator whose
  expression calls an algorithm returning a text (`expression/unsupported-construct`): none of them has a failure to
  hand on. Compute the text in an algorithm that the host calls.
