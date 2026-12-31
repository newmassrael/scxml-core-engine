# A Mesh envelope may quote a principal (ADR 0194, A1)

`sce:std/mesh/envelope` has two optional entries more: key 23, `quoted_subject`, a text of at most 256 bytes, and key
24, `quoted_issuer`, a text of at most 1024. They name whom the sending machine asks for, where it judged the caller's
credential itself. An envelope that quotes nobody is written as it was.

## Who it concerns

A consumer that generates the envelope's codec, or builds the generated value or the C++ `MeshEnvelope` by hand.

## What to do

- Regenerate the envelope's codec with the runtime. A C++ or Go value built by position, and a Rust `Envelope` that
  names every field, write the two fields more, absent; `..Envelope::new()` and a default argument need nothing.
- C++ `MeshEnvelope` has `quoted_subject` and `quoted_issuer`, both `std::optional<std::string>`, which take part in
  its comparison.
- A reader from before this entry skips both keys, as any key it does not know.
