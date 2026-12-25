# The depth a C11 delivery nests to is decided by the engine's library (ADR 0224, amendment of 2026-12-26)

## Who it concerns

It concerns a build that compiles the sources of the C11 engine from a list
of its own, a program that reads a payload with `sce/event_payload.h` and holds no machine, and code that calls
`sce_payload_past_depth`. A build that links `sce_c_engine`, as every one that links `sce_c_runtime` does, and holds
the machines `sce-codegen` writes changes nothing. No generated file changes, and no delivery is read or refused
otherwise.

## What to do

- **A build that compiles the engine's sources from a list of its own** adds
  `backends/c/runtime/engine/payload_depth.c`. Without it the link of a machine whose events carry typed data names
  `sce_engine_payload_past_depth` and `sce_payload_refuse_data_too_deep` as undefined; a machine whose events carry
  none links as before.
- **A program that reads a payload with `sce/event_payload.h` and holds no machine** (it calls `sce_payload_decode`,
  `sce_payload_decode_with_defaults`, `sce_payload_lift` or `sce_payload_lift_value` itself) links `sce_c_engine`
  too, where the header was enough.
- **`sce_payload_past_depth` is `sce_engine_payload_past_depth`** (`sce/engine/payload_depth.h`, which
  `sce/event_payload.h` includes), and `sce_payload_refuse_data_too_deep` is one array of the program in place of one
  in each unit that includes the header.
