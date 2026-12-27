# The words TTCN-3 reserves are a crate of their own (ADR 0245)

`sce-ttcn3-names`, at `sce-build/crates/ttcn3-names`, holds `RESERVED`, `is_reserved` and `is_identifier`: the words the
TTCN-3 export does not let a name of a document take, and the form of an identifier. It has no dependency.

## Who it concerns

A program that writes a TTCN-3 module of its own against the modules of the export and reads the words from
`sce_build::ttcn3_export::names`. Nothing it calls has moved: the three stand there under the names they had.

## What to do

Nothing has to change. A program that takes the generator for these words alone may depend on `sce-ttcn3-names` in its
place, `use sce_ttcn3_names::RESERVED;`, and compiles one file.
