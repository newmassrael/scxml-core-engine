# A C++ list of truth values that grows holds each as a bool, ADR 0086, section 16.12

`SCE::Forge::OwnedList<bool, N, SCE::Forge::Heap>` holds its elements in a `SCE::Forge::FlagList`
(`sce/forge/flag_list.h`), a list that grows and holds each element as a `bool` in a row. It held them in a
`std::vector<bool>`, which packs them into bits, so the list lent no `Span<const bool>` and no reference to an element,
as every other list of the two storages does.

## Who it concerns

It concerns a C++ host that handles a `list<bool>` of a codec's value or of an event's payload by the name of the list it
is held in: one that takes `inner()` as a `const std::vector<bool> &`, or passes the place where one is expected.

## What to do

- **A place that is made** needs nothing: `OwnedList<bool, N, SCE::Forge::Heap>::make(...)` takes a `std::vector<bool>`
  as it did, and the braces that list the flags.
- **A place that is read** is indexed and walked as it was, and is now lent as a `SCE::Forge::List<bool, N>` or a
  `SCE::Forge::Span<const bool>`: take one of these where a `const std::vector<bool> &` was taken.
- **A `std::vector<bool>` of the elements** is made of them, `std::vector<bool>(flags.begin(), flags.end())`.
