# A module parameter of a suite may have no default (ADR 0247, D12)

## Who it concerns

It concerns who writes or runs a `test-suite` with such a parameter, and a
program that reads the `--emit-ast` output of one or calls `sce_build` itself. Every document accepted before is
accepted as before and generates the same units.

## What to do

- An `<sce:module-parameter>` may leave out its `value`, and may say `description="…"` and `secret="true"`. In the
  `--emit-ast` output of a `test-suite` the member `value` of a module parameter is then absent, so a reader of that
  output that counts on it takes its absence for "no default". `description` and `secret` stand there only where the
  document writes them (`secret` only as `true`), as `version` of a suite and `description` of a test case do.
- `SCE::Test::ModuleParameters` and its siblings hold a value for each parameter with a default and for each one the
  caller gives. A caller that runs a test case which reads another gives it one (`--module-parameter` on the runner's
  command line); without it the test case ends with `error`, as it did for any value that was missing.
- A library caller of `sce_build` reads `TestModuleParameter::value` as an `Option<String>`.
