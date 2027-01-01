# A generated C++ header defines no function-like macro (ADR 0256)

A statechart's header no longer defines `AOT_DEBUG`. Each debug log it wrote is an `SCE_LOG_DEBUG` statement under
`#if SCE_GENERATED_DEBUG_LOG`, which the header defines as `1` unless `NDEBUG` is set, so a release build compiles
none of them as before. Its policy's `engineRun()` answers only an lvalue policy, and the state and transition rows
are handed `SCE_ENGINE_ABSENT_VALUE`, which `sce/engine/tables.h` adds beside `SCE_ENGINE_ABSENT`.

## Who it concerns

- Host code that used `AOT_DEBUG` because a generated header defined it.
- Code that calls `engineRun()` on a temporary policy.
- A host that builds generated C++ or C11 with include paths of its own: the generated C11 rows name
  `SCE_ENGINE_ABSENT_VALUE`, so generated code and `backends/c/runtime/include` move together.

## What to do

Write `SCE_LOG_DEBUG` from `core/LogMacros.h` in your own code, under `#if SCE_GENERATED_DEBUG_LOG` or a switch of
your own. Regenerate and take the runtime headers of the same pin. A build that compiles generated C++ from a
source tree puts `backends/c/runtime/include` on its path (and `backends/c/forge-runtime/include` for a link), which
`README.md` states.
