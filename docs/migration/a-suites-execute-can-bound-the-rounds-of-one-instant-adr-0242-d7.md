# A suite's execute can bound the rounds of one instant (ADR 0242, D7)

## Who it concerns

Whoever builds the value of `Execute` of a test profile runtime by naming every
field, and whoever writes a tool over the forge AST of a `test-suite`.

`<sce:execute>` takes `max-rounds`, the most rounds one instant of the test case
takes. A run that takes one more ends with `error` at that instant. A suite that
states no bound runs as before.

## What to do

- Rust: a struct literal of `sce_rust_runtime::test::Execute` names
  `max_rounds`; `None` states no bound.
- C++, C11, Go, Kotlin, Python, Swift: the new member has a default that states no
  bound, so existing code builds as it did.
- Regenerate your suites together with the runtime: a suite generated now sets the
  member.
- A reader of the forge AST finds `max_rounds` on an execute that states one.
