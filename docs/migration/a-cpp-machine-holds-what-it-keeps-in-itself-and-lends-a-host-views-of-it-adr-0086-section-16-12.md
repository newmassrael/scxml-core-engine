# A C++ machine holds what it keeps in itself and lends a host views of it, ADR 0086, section 16.12

A generated C++ machine of a `sce-static` document holds each text, byte string and list, in a variable, a record's
field, a deployment's value or an event's payload, in the storage `SCE::Forge::Inline`: its elements lie in the machine
itself, in the room of the bound its type states, where they lay in a `std::string` or a `std::vector` of their own. A
machine that runs allocates none of them, and is as large as the bounds its document declares. What a host reads or is
handed is a view of what the machine holds, so a published value and an argument of an action are no longer the
`const std::string &` and the `const std::vector<T> &` of before.

## Who it concerns

It concerns a C++ host that reads a published text, byte string, list, record or a value that may be absent, one that
implements a `<Machine>Actions` interface whose method takes a text or a byte string, and code that names the type a
machine holds one in. A host that reads and is handed numbers, truth values and enums writes nothing new.

## What to do

- **A reader answers a view.** A `string[N]` is a `std::string_view`, a `bytes[N]` an `SCE::Forge::Bytes<N>` and a
  `list<T>[N]` an `SCE::Forge::List<T, N>`, which has `data()`, `size()`, an index and `begin()` and `end()`. A record,
  a union and a text or a byte string that may be absent are lent by `const` reference where they stand.
- **Copy what you keep.** A view reads the machine's own place, so it is good until the machine's next step: write
  `std::string(machine.label())` or `std::vector<std::uint8_t>(bytes.begin(), bytes.end())` for a value of your own.
- **A method of the actions interface** takes a text as a `std::string_view` and a byte string as an
  `SCE::Forge::Span<const std::uint8_t>`, and one that may be absent as the `std::optional` of that view. Change the
  parameters of the `override`; what is lent is good for the call.
- **A type you spell** names the storage it is in: a record's text is `SCE::Forge::OwnedText<N, SCE::Forge::Inline>`,
  and `SCE::Forge::grown(value)` answers a copy of a value in the storage that grows.
- **Place a machine by its size.** One whose document declares wide bounds belongs in static storage, on the heap or in
  another object, and not in a function's own variables; `sizeof` says how large it is.
- Generate the machine again with the runtime of the same commit.
