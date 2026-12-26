# A C++ algorithm returns its list or byte string in place, and an append past the bound fails (ADR 0086, section 16.12)

A generated C++ algorithm builds each list and byte string in its own frame and returns it in the type that states its
bound: `SCE::Forge::OwnedList<T, N, SCE::Forge::Inline>` where it returned a `std::vector<T>`, and
`SCE::Forge::OwnedBytes<N, SCE::Forge::Inline>` where it returned a `std::vector<std::uint8_t>`, `N` its
`returns-max-size`, in the same `AlgorithmResult` where it declares `may-fail`. A call allocates nothing. A byte string
that would pass its bound is the failure `CapacityExceeded`, as on Rust and C11; it used to grow. A text an algorithm
returns is still a `std::string`.

## Who it concerns

It concerns a C++ host that calls a generated algorithm which returns a list or a byte string, or that calls
`Checked::append` or `Checked::heldList` of `sce/forge/algorithm.h` itself. A statechart that takes such a result needs
nothing but its regeneration, and holds the same values as before.

## What to do

- **Read the result as the list it is**: `size()`, `empty()`, `data()`, `[index]`, `begin()`, `end()` and `==` with a
  `std::vector` read it, and it converts to a `SCE::Forge::Span<const T>`. It has no `front()`, `back()` or `at()`.
- **Copy it out where a `std::vector` is kept**: `std::vector<T>(result.begin(), result.end())`.
- **Expect `CapacityExceeded` of a `may-fail` algorithm that builds a byte string**, which answered more bytes than its
  bound before. Raise its `returns-max-size` where the longer answer was wanted.
- **Hand an algorithm that declares no `may-fail` what its parameters state.** Its appends are proven within the bounds of
  its parameters, so a longer text or list handed by a host breaks the proof, and the program stops there
  (`std::abort`) where the buffer grew before.
- **Give the caller the room**: the result lies in the frame of whoever calls, as large as its bound.
- **Drop the capacity of `Checked::append`**: it is `Checked::append(failure, list, value)`, whose `list` is a `Bounded`
  and states its own. `Checked::heldList<N, Storage>(failure, list)` takes any list of elements in a row.
- Regenerate with the runtime of the same commit: code generated before it does not compile against this header.
