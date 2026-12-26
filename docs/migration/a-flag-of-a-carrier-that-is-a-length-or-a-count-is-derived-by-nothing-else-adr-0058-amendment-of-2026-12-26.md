# A flag of a carrier that is a length or a count is derived by nothing else (ADR 0058, amendment of 2026-12-26)

## Who it concerns

It concerns a codec that names a `<sce:flags>` carrier whole as a length or a count, and in which another declaration
derives one flag of it. No codec of the repository is one, and no generated code changes.

## What to do

- **`sce-codegen` refuses, for every language, a codec in which `sce:length-field="head"`, `count="head"` or
  `sce:length-from="head"` names a `<sce:flags>` carrier whole and another declaration derives one flag of `head`**: a
  `sce:present-if="head.K"` that reads it by itself, a `<sce:variant-dispatch flag="head.K"/>`, a `tag="head.K"` or the
  input a held codec says of it (`codec/constraint-on-derived-element`, at the row of the flag, naming both). The number
  is every bit of `head`, so the encode had two sources for that bit and wrote one of them.
- **Name the flag that holds the number** (`sce:length-field="head.len"`), which leaves the other flags to what derives
  them, or give the number a field of its own.
