# A C++ algorithm takes a text as a view and returns one in place, in a result (ADR 0086, section 16.12)

A generated C++ algorithm takes a text as a `std::string_view`, where it took a `const std::string &`, and an optional
one as a `std::optional<std::string_view>`. It holds each text local and the text it returns in
`SCE::Forge::OwnedText<N, SCE::Forge::Inline>`, `N` the bound of its type, and a call allocates nothing for one.

One that returns a text answers `SCE::Forge::AlgorithmResult<SCE::Forge::OwnedText<N, SCE::Forge::Inline>>` whether or
not it declares `may-fail`, where it returned a `std::string`: a text longer than `N` bytes is the failure
`CapacityExceeded`, as on Rust and C11, and was handed to the caller whole before. An optional text is returned as
`std::optional<SCE::Forge::OwnedText<N, SCE::Forge::Inline>>`.

## Who it concerns

It concerns a C++ host that calls a generated algorithm which takes or returns a text, or that uses
`SCE::Forge::TextBuffer` of `sce/forge/algorithm.h` itself, and a document that is no algorithm (a transform, a
condition, a validator) which calls an algorithm that returns a text and is generated for C++. A statechart that calls
one through the generator needs nothing but its regeneration, and holds the same values as before.

## What to do

- **Ask the result before reading it**: `ok()` says whether `value()` holds the text and `error()` why it does not. An
  algorithm that builds a text and declares no `may-fail` answers so too.
- **Read the text as the `std::string_view` it converts to**, or by `data()`, `size()` and the comparisons. Copy it out
  where a `std::string` is kept: `std::string(result.value())`.
- **Keep what a view is taken of until the call returns**: a `std::string`, a literal and an `OwnedText` are all taken
  as they are. The algorithm keeps no view past its return.
- **Hand well-formed UTF-8 within the parameter's bound.** An algorithm that returns a text or declares `may-fail`
  answers `CapacityExceeded` for a text it cannot hold, one that is no UTF-8 among them; any other was proven within
  the bounds of its parameters, and stops the program (`std::abort`) where a host breaks them.
- **Append through a `Bounded` where `TextBuffer::appendCodePoint` was used**: `OwnedText<N, Inline>` has
  `pushAll(text)` and `pushScalar(codePoint)`, each whole or not at all, and `Checked::appendText` and
  `Checked::appendCodePoint` record the failure of one.
- **Make the algorithm of a transform or a condition answer something other than a text**, or call it from a statechart:
  a call of one that returns a text is refused (`expression/unsupported-construct`), as it is on Rust, since such a
  document has no way to receive its failure.
- Regenerate with the runtime of the same commit: code generated before it does not compile against this header.
