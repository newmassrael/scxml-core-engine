# A C++ text, byte string and list names the storage its elements lie in, ADR 0086, section 16.12

`SCE::Forge::OwnedText`, `OwnedBytes` and `OwnedList` take a storage after the bound and before the lower count:
`Heap`, a `std::string` or a `std::vector` that grows up to the bound, as every one of them held its elements before, or
`Inline`, room for the bound in the value itself, which allocates nothing. Neither is a default. Generated code names
`::SCE::Forge::Heap` everywhere, so no value it holds moves and no answer changes.

## Who it concerns

It concerns a C++ host that names one of the three types with its bound: to build a payload's or a record's field, to
hold a text, a byte string or a list a machine lends, or to instantiate a saved state's reader. A host that takes such a
value by `auto`, as the `std::string` or the `std::vector` it lends, or by its elements writes nothing new.

## What to do

- **Name the storage**: `OwnedText<N>` becomes `OwnedText<N, SCE::Forge::Heap>`, `OwnedBytes<N>` becomes
  `OwnedBytes<N, SCE::Forge::Heap>` and `OwnedList<T, N>` becomes `OwnedList<T, N, SCE::Forge::Heap>`. A lower count
  follows it: `OwnedList<T, Max, Min>` becomes `OwnedList<T, Max, SCE::Forge::Heap, Min>`.
- **The runtime's functions that name such a type take the storage where the type does**:
  `Checked::heldList<N, SCE::Forge::Heap>(failure, list)`, `widenedMap<T, SCE::Forge::Heap>(list, map)`, and of
  `saved/SavedValues.h` `savedReadOwnedText<N, SCE::Forge::Heap>`, `savedReadOwnedBytes`, `savedReadOwnedList`,
  `savedReadOwnedListWithin`, `savedOwnedText` and `savedOwnedBytes` alike, and
  `savedReadOwnedRegexp<N, SCE::Forge::Heap, States>` and `savedOwnedRegexp<N, SCE::Forge::Heap, States>`.
- **A function template that took `OwnedText<N>` as a parameter** takes `Bounded<L, Max, Min>`: a storage is not deduced
  from the list it chose.
- Regenerate with the runtime of the same commit: code generated before it does not compile against this header.
