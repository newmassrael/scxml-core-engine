# C++ reads the engine's names in SCE::Engine and C11 writes its rows from sce/engine/rows.h (ADR 0236, amendment of 2027-01-01)

The headers of the C11 runtime that C++ includes are held by the C++ rule set. In C++ every type, constant and
function of `sce/engine/tables.h`, `engine.h` and the procedures stands in the namespace `SCE::Engine`, and no name of
theirs is global. The row macros of `tables.h` are `constexpr` functions in C++, and macros of a header of their own
in C11. No behaviour of a machine changes, and no saved state reads differently.

## Who it concerns

A C++ host or test that names the engine's own types, constants or functions: one that writes the tables of a policy
by hand, or that calls a procedure itself. A C11 host or test that writes a table's rows with `SCE_STATE_ROW`,
`SCE_HISTORY_ROW`, `SCE_TRANSITION_ROW`, `SCE_TARGET_*` or `SCE_ENTRY_STEP`, and one of either language that uses
`SCE_ENGINE_CAST`, `SCE_ENGINE_WIDE` or `SCE_ENGINE_STATE_WORDS`. A host that only runs generated machines is changed
by nothing once it regenerates at this pin.

## What to do

- **C++:** name what you use in `SCE::Engine` (`::SCE::Engine::sce_state_id_t`), or bring it in with a
  `using` declaration. `InterpreterDocument.h` already brings the names it hands out into `SCE`.
- **C11 rows:** add `#include <sce/engine/rows.h>` where you write rows. A generated C11 machine includes it itself.
- **`SCE_ENGINE_STATE_WORDS(n)`** is the function `sce_state_words(n)`.
- **`SCE_ENGINE_CAST` and `SCE_ENGINE_WIDE`** are gone: convert with `sce_u8`, `sce_u16` or `sce_u32`, or with your
  language's own cast.
- Regenerate your machines at the new pin: a generated machine of an older pin names these headers' types globally.
