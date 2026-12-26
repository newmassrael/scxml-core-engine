# A C++ schema's payload names its values' storage and holds a byte string to its bound, ADR 0086, section 16.12

The payload an event schema's unit declares is a template over a storage where the schema holds a text, a byte string or
a list, in a field of its own or in a record or a union it holds: `template <typename SceStorage> struct
OrderPayload`. So is the variant of a union one of whose cases holds such a record. A schema of numbers, `bool`s and
enums alone declares the plain struct it declared before. `SCE::Forge::Heap` names the values as they were held;
`SCE::Forge::Inline` holds each within the payload itself and allocates nothing. Generated machines, codecs and test
components name the payload in `Heap`, and generated algorithms name it in `Inline`. A `bytes` entry, which was a
`std::vector<uint8_t>` of any length, is the `OwnedBytes` of its bound.

## Who it concerns

It concerns a C++ host that names the payload of a schema with a text, a byte string or a list: to hand a codec a
record, to call an algorithm with one, or to read what either answers. It concerns a host that fills a payload's
`bytes` field from a vector whether or not it names the type.

## What to do

- **Name the storage**: `OrderPayload` becomes `OrderPayload<SCE::Forge::Heap>` where the value is a codec's or a test
  component's, and `OrderPayload<SCE::Forge::Inline>` where it is a parameter or the answer of an algorithm. The fields
  keep their names and their order. A record held in one storage is copied into the other field by field:
  `OwnedText<16, SCE::Forge::Inline>(other.title)` takes the text of either.
- **Build a `bytes` field to its bound**: `payload.digest = bytes` becomes
  `OwnedBytes<4, SCE::Forge::Heap>::make(std::move(bytes))`, an optional that is empty past the bound, or
  `OwnedBytes<4, SCE::Forge::Heap>::literal({0x01, 0x02})` for bytes known where the program is written. Read it by
  `data()`, `size()`, `begin()` and `end()`, or as the vector it holds in `Heap` by `inner()`.
- **A record whose byte string is past its bound** is no value any more: an encode that refused it as
  `CborOutOfRange` is not reached, for `make` answers no value first.
- An event schema, or a union, with a field, a case or an import named `SceStorage` is refused for C++ by name, as every
  other word its generated text uses is; rename it.
- Regenerate the schemas, the unions, and the codecs, algorithms and test components that import them together.
