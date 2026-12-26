# A Kotlin algorithm that returns a text answers it in a result, ADR 0184, amendment of 2026-12-26

An algorithm that returns a `string[N]` handed back a text of any length on Kotlin: nothing held it to `N`, where Rust,
C11 and C++ answer a longer one as the failure `capacity-exceeded`. It is held at the return now, whether or not the
algorithm declares `may-fail`, so its Kotlin function returns `com.sce.forge.runtime.AlgorithmResult<String>`.

## Who it concerns

It concerns a Kotlin host that calls a generated algorithm returning a text, one that calls a `may-fail` algorithm
returning a byte string, code that calls the runtime's text buffer helpers itself, and a transform, a condition or a
validator that calls an algorithm returning a text.

## What to do

- **Read the text out of the result.** `val text = hex(tag)` is a `when` over `hex(tag)`: `AlgorithmResult.Ok` holds the
  text in `value`, and `AlgorithmResult.Failed` the failure in `error`, `AlgorithmError.CapacityExceeded` where the text
  holds more than the `N` bytes the return declares. An algorithm that declares no `may-fail` has no other failure. The
  unit names the forge runtime (`sce-forge-runtime-kotlin`), which the build therefore depends on.
- **Expect a full byte buffer to fail.** A `may-fail` algorithm that appends past the bound of the `bytes[N]` it returns
  answers `capacity-exceeded`, where its buffer grew before.
- **Append through `SceChecked`.** `SceByteBuf.addCodePoint(c)` is gone, and `SceChecked.addCodePoint(buf, c)` is
  `SceChecked.addCodePoint(buf, capacity, c)`: it fails `OutOfRange` for a code point that is no scalar value, where the
  buffer appended U+FFFD, and `CapacityExceeded` past `capacity`. `SceChecked.addText` and `addAll` append a text's and
  a byte string's bytes so. `SceByteBuf.add` and `addAll` still grow the buffer.
- **Make a document that called one an algorithm.** The generator refuses a transform, a condition or a validator whose
  expression calls an algorithm returning a text (`expression/unsupported-construct`): none of them has a failure to
  hand on. Compute the text in an algorithm that the host calls.
