# A C11 algorithm writes every text it returns into its caller's storage, ADR 0184, amendment of 2026-12-26

A C11 algorithm that returned a `string[N]` it did not build in a text buffer handed back a `const char *` to a text of
any length: a pointer into its argument, or to a literal. Nothing held it to `N`, where Rust and C++ answer a longer one
as the failure `capacity-exceeded`. Every such algorithm writes its text into the caller's `<symbol>_text_t` now, as one
that builds it in a buffer does, and answers whether it was written, whether or not it declares `may-fail`.

## Who it concerns

It concerns a C11 host that calls a generated algorithm returning a text the algorithm does not build in a buffer, and a
transform, a condition or a validator that calls an algorithm returning a text or a byte string. An algorithm that
builds its text in a buffer, and one that returns a byte string, are called as before.

## What to do

- **Hold the text.** `const char *text = label_of(flag);` is `label_of_text_t text; if (!label_of(flag, &text)) { ...
  }`, and the text is read from `text.text`, of `text.len` bytes and terminated after them. An algorithm that declares
  `may-fail` took a `const char **` in that place and takes the `<symbol>_text_t *`, with the failure record after it as
  before.
- **Read the answer.** `false` says the text holds more than the `N` bytes the return declares, and the storage is as it
  was handed; an algorithm that declares no `may-fail` has no other failure. The storage may not be the one an argument
  points into: it is written through a `restrict` pointer.
- **Expect no `<symbol>_take` of a text.** The header of a `may-fail` algorithm that returns a text no longer declares
  one, which nothing called.
- **Make a document that called one an algorithm.** The generator refuses a transform, a condition or a validator whose
  expression calls an algorithm returning a text or a byte string (`expression/unsupported-construct`): none of them
  holds the storage either is written into. The call of one returning a byte string was generated without it and did not
  compile. Compute the value in an algorithm that the host calls.
