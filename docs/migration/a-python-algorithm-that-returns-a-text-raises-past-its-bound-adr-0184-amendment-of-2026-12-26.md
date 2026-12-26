# A Python algorithm that returns a text raises past its bound, ADR 0184, amendment of 2026-12-26

An algorithm that returns a `string[N]` handed back a text of any length on Python: nothing held it to `N`, where Rust,
C11 and C++ answer a longer one as the failure `capacity-exceeded`. It is held at the return now, whether or not the
algorithm declares `may-fail`: its Python function raises `sce_forge_runtime.algorithm.AlgorithmFailure` in place of a
longer text.

## Who it concerns

It concerns a Python host that calls a generated algorithm returning a text, one that calls a `may-fail` algorithm
returning a byte string, code that calls the runtime's text buffer helpers itself, and a transform, a condition or a
validator that calls an algorithm returning a text.

## What to do

- **Expect the failure of a text.** The function still returns a `str`. Where the text holds more than the `N` UTF-8
  bytes the return declares it raises `AlgorithmFailure`, whose `error` is `AlgorithmError.CAPACITY_EXCEEDED`; an
  algorithm that declares no `may-fail` raises no other. The module imports `sce_forge_runtime`, which has to be
  installed beside it.
- **Expect a full byte buffer to fail.** A `may-fail` algorithm that appends past the bound of the `bytes[N]` it returns
  raises `CAPACITY_EXCEEDED`, where its `bytearray` grew before.
- **Hand the runtime's appends their bound.** `algorithm.append_code_point(text, c)` is
  `algorithm.append_code_point(text, capacity, c)`: it raises `OUT_OF_RANGE` for a code point that is no scalar value,
  where it appended U+FFFD, and `CAPACITY_EXCEEDED` past `capacity`. `algorithm.append_scalar` is gone; the same
  function replaces it. `algorithm.append_text` and `append_bytes` append a text's and a byte string's bytes so.
- **Make a document that called one an algorithm.** The generator refuses a transform, a condition or a validator whose
  expression calls an algorithm returning a text (`expression/unsupported-construct`): none of them has a failure to
  hand on. Compute the text in an algorithm that the host calls.
