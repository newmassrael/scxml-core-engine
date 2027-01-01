# A Bazel program links the libraries its BUILD file names, ADR 0238

A program of `sce_program` over machines, bodies and interfaces, and a library that imports another, failed the
analysis of a build: Bazel saw each label the BUILD file gave from that file, which no target of a symbolic macro is
visible to. The macros of `tools/bazel/generated_library.bzl` now name each library by an alias of their own.

## Who it concerns

A build that uses `sce_generated_library`, `sce_body_library` or `sce_program`. A library is still visible to these
macros alone, and a target written by hand still cannot depend on one.

## What to do

Nothing. Each library has a target `<name>_crate` beside it, so a BUILD file gives no target of its own that name.
