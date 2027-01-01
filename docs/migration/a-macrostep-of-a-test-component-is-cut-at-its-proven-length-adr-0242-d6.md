# A macrostep of a test component is cut at its proven length (ADR 0242, D6)

## Who it concerns

Whoever writes a component machine of a test profile runtime by hand, or names
every member of one of its interfaces.

Each generated component now gives its engine the microsteps its document is
proven to take as the ceiling of its macrosteps, and tells the runtime when one
was cut, which ends the test case with `error`. No accepted document reaches it.
Every engine takes a ceiling of its own (a thousand where none is set):
`set_max_microsteps_per_macrostep` (Rust, Python),
`setMaxMicrostepsPerMacrostep` (C++, Kotlin, Swift),
`SetMaxMicrostepsPerMacrostep` (Go); C11 writes it into the machine's unit.

## What to do

- Go: a `ComponentMachine` implements `MacrostepCut() bool`.
- Python: a component machine implements `macrostep_cut()`.
- C11: `sce_test_component_machine_vtable_t` has the member `macrostep_cut`
  after `terminated`, NULL for none; a positional initializer names it.
- Regenerate your test units together with the runtime.
