# The engine's id constants are scoped in C++, and its procedures take the behaviour const (ADR 0236)

The constants of `sce/engine/tables.h` (`SCE_ENGINE_ABSENT`, `SCE_TARGET_NONE`, `SCE_ENGINE_ID_BITS` and the bits of
a row) are no longer macros that cast. In C++ they are `inline constexpr` objects of `SCE::Engine`; in C they are
macros of an unsigned literal. `sce_engine_select_transitions`, `sce_engine_microstep`,
`sce_engine_enter_initial_configuration`, `sce_engine_exit_interpreter` and the function types of the walk procedures
take a `const sce_behaviour_t *`.

## Who it concerns

A host whose C++ code names one of these constants, and a host that writes its own walk procedures. A caller of the
engine's functions is not concerned: a pointer that is not const converts.

## What to do

- **C++**: write `::SCE::Engine::SCE_ENGINE_ABSENT`, or bring the name in with a using-declaration, as for
  `SCE_STATE_ROW`.
- **C**: `SCE_ENGINE_ABSENT` has the type `unsigned int` where it had `uint16_t`. Its value is the same, and a
  comparison with an id reads as before.
- **A walk procedure of your own** takes `const sce_behaviour_t *behaviour`.
