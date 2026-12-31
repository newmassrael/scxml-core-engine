# A test port type is refused on a backend that refuses a codec it carries (ADR 0189)

A document that imports a codec is generated only where the backend writes the codec. A codec refused for its encoding
was not asked: a map whose entry has a type the backend does not print yet, a text codec the backend serves no reader
of, and a codec only an MCU-class backend writes. A test port type that carries one, and a test component over that port
type, were generated on such a backend, and their units named one no file declares. Each is now refused there, as
`generate/unsupported-feature`, with the name of the import and the codec's own refusal.

## Who it concerns

It concerns a build that generates, on a backend that refuses the codec, a test port type of it, a test component over
that port type, or another document that imports the codec: a CBOR codec with an `int32` or a `record:` entry on Go,
Kotlin or Swift, for example. Python refused such a CBOR codec's importer before, and words it now as the others do. A
build that compiles what it generates is not concerned, since the unit named did not exist. A run that lists its
documents and leaves out the ones a backend declines (exit status 7) writes fewer files.

## What to do

- **Generate the document for the backends that write the codec**, which the refusal of the codec names or tells by
  what it does not print, or give the port type another message type.
- **Take the document off the list of a build** that generated it and never compiled its unit.
