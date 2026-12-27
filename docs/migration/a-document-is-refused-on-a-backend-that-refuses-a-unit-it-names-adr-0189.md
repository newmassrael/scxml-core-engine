# A document is refused on a backend that refuses a unit it names (ADR 0189)

The unit `sce-codegen generate` writes for a document names the units of the documents it imports: the record of an
event schema, a union, an enum, the function of an algorithm, the configuration a test case runs. Where the backend
refused one of those, the document that names it was generated all the same, and its unit named a type or a function
no file declares, which the compiler of the target language told. Such a document is now refused on that backend, with
the refusal of the unit it names, and the import that names it as a `reached-from` site.

## Who it concerns

It concerns a build that generates, for a backend, a document that names a unit the backend does not write: a union a
case of which holds a record with a `json_object` on any backend but Rust, an algorithm that calls one which reads a
byte of a text, a test case or a test suite whose configuration the backend refuses. The generated unit did not
compile, so no build that compiles what it generates is concerned. A run that lists its documents and leaves out the
ones a backend declines (exit status 7) writes fewer files.

## What to do

- **Generate the document for the backends that write what it names**, or leave the construct out of the document the
  record is about. The record's file and row are those of the construct, and its `reached-from` sites lead to it.
- **Take the document off the list of a build** that generated it and never compiled its unit.
