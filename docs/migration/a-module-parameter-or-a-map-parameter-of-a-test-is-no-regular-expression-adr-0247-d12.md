# A module parameter or a map parameter of a test is no regular expression (ADR 0247, D12)

## Who it concerns

It concerns who wrote a `<sce:module-parameter>` of a `test-suite` or a `<sce:map-parameter>` of a `test-port-type`
with the type `regexp[N]`. The documentation never named that type for either: a module parameter's type is a scalar,
`string[N]` or `bytes[N]` type (docs/SCE_TEST_PROFILE.md §11.8), and a map parameter's is one a module parameter may
have (§11.3). No other document is read differently.

## What to do

- A document that declares one is refused (`validation/attribute-rule-violated`), at the `type`. Declare it
  `string[N]` instead, in the suite and in each `test-component` that reads it, or in the port type.
