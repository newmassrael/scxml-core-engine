# A C++ saved value is read into the place that holds it, ADR 0086, section 16.12

The reader of a value of a saved state writes the place it is handed, a machine's variable, an element of a list or a
field of a record, where it stands. No value as large as its bounds is made beside it, and a restore keeps none on its
stack: each variable is read apart from it, judged with the whole of the state, and copied into the machine. What a
saved state holds, what each reader refuses and the words it refuses with are unchanged.

## Who it concerns

It concerns a C++ host that calls the functions of `saved/SavedValues.h` or the `<Type>FromSaved` of a generated saved
unit by hand. One that saves a machine by `save` or `saveAt` and restores it by `restore` or `restoreAt` writes nothing
new, and a state saved before it is read as it was.

## What to do

- **A record's and a union's `<Type>FromSaved(value, what)`** becomes `<Type>FromSaved(value, what, out)`, which answers
  nothing. An enum's goes on answering its value.
- **`savedReadOwnedText<N>(value, what)`** and its siblings for a byte string, a regular expression, a list and a list
  with a lower count are gone. Declare the place and read into it with the reader of its type:
  `savedReadInto(value, what, place, savedOwnedText())`, `savedOwnedBytes()`, `savedOwnedRegexp(states)`,
  `savedOwnedList(element)` and `savedOwnedListWithin(least, element)`. The place's type states the bound and the
  storage, so neither is written at the call.
- **`savedReadOptional(value, what, present)`** becomes `savedReadInto(value, what, place, savedOptional(present))`.
- **`savedReadList(value, what, capacity, element)`**, which answered a `std::vector`, is gone: read into an
  `SCE::Forge::OwnedList<T, N, SCE::Forge::Heap>`.
- **`savedWriteBytes`** takes a view of the bytes: a call that wrote them in braces names the list,
  `savedWriteBytes(std::vector<std::uint8_t>{0, 1})`.
- Generate the machine and its saved unit again with the runtime of the same commit.
