# A judge's record names the whole program, and what is generated the commands that generate (ADR 0245 D5)

`sce-codegen` was named by one digest of all its sources. A change of a formal judge therefore changed the key of every
generation, and a build system that keeps generated files by such a key generated each of them again. There are two
digests now:

- `GENERATOR_SOURCE_DIGEST`, in parentheses on the first line of `sce-codegen --version` as before, is of the sources
  that generate. It is the `generator` of a stdout manifest, of each other record of a command that generates and of its
  diagnostics, and part of the key of an action.
- `PROGRAM_SOURCE_DIGEST`, on a line `program <digest>` of its own after the interface line, is of the whole program.
  It is the `generator` of the records and the diagnostics of a command that stands on a generation (`formal`, `model`,
  `contract-module`, `diagram`, `export-ttcn3`, `check-trace`, `verify-generator`), and what `verify-generator` holds a
  checkout to.

A judge's record written before this carries the one digest there was, which neither of the two equals.

## Who it concerns

- Whoever holds the `generator` of a judge's record against `sce-codegen --version`.
- Whoever reads the lines of `sce-codegen --version` by their count.
- A Rust program that calls `sce_build::generator_witness::{witness_paths, digest_hex}`, or
  `sce_build::cli` for anything but its `main`.

Whoever only generates, from a shell, a build script or a build system, has nothing to do.

## What to do

- Hold a judge's record against the line `program`, and what is generated against the parentheses, as before.
- Hand `witness_paths` and `digest_hex` the scope they are asked of: `Scope::Program` where the call had none before,
  `Scope::Generation` for the sources behind a generated file.
- Write a judge's verdicts again where a cache keys them by `generator`: they are found by the new digest.
