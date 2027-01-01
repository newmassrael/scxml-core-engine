# ADR 0254 — A C++ machine is replayed by a header library that reads the product's replay scenario and refuses by name what it does not drive

- Status: Accepted (2027-01-01), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked.
- Related: ADR 0045 (the saved state a replay reads the machine through), ADR 0059 (a consumer compiles SCE's
  interface at C++17), ADR 0172 (inputs), ADR 0109 D12 (deployment), ADR 0206 (open values), ADR 0236 D3 (the saved
  unit).
- Requested by: a downstream consumer, whose scenario files run on the Rust engine through `sce-rust-scenarios` and
  must run, unedited, against generated C++ machines.

## Context

A replay scenario is data, and its format has one definition: `sce-build/crates/emit/src/scenario_replay.rs` (the
members, the rules between them, the codes a refusal carries, and the byte spelling), which `sce-codegen scenarios`
checks a file against. Each backend's driver replays the same files. A consumer on Rust has a library to do that. A
consumer on C++ has only the suite of this repository: its replay is written against googletest, reads its files
from `SCE_PROJECT_ROOT`, counts the allocations of its own gate, and lives under `tests/`, so it is in no install tree
and no Bazel repository.

## Decision

### D1. The library is headers under `sce/include/scenario/`

`scenario/Format.h` reads a scenario; `scenario/ChildSessions.h` holds what a machine's child sessions are given;
`scenario/Replay.h` drives one machine through one scenario. They are headers of `sce_core`, so an install tree
(`find_package(SCE)`) and the Bazel repository carry them with no new target, no new archive to cross-compile and no new
third-party dependency: the only one they use is nlohmann/json, which the saved unit a replay reads its machine
through already includes. They compile at C++17 with every warning an error, and use nothing of `<filesystem>`, so a
unit built with GCC 8.3 links no `stdc++fs`. The library takes the scenario's text; reading a file is the caller's.

### D2. No test framework

A replay answers a `Report`: each failure, with the step it is of. A caller turns it into the assertion of whatever it
tests with. A refusal of the scenario runs nothing; a mismatch of one step is recorded and the replay goes on, so one
run says every step that differs. The Rust replay stops at its first mismatch; the two judge the same files by the
same answer.

### D3. What the host gives is a type the caller writes

A host object has `make()`, which builds the machine, and may have `hostCalls()`, `childHosts()`,
`setInput(name, value)` and `deploy(deployment)`. What it has not, a scenario may not state: the step or the scenario
that does fails by name. A machine with no host is replayed with `MachineAlone<Machine>`. A probe type, empty by
default, is told where the machine runs and where its host records, so a caller that measures the machine (this
repository counts its allocations, ADR 0236 D6) does so without the library knowing.

### D4. One definition of the format, and the second reader held to it

The Rust module stays the definition. `Format.h` restates the members and implements every rule that needs no machine
document, under the same codes. Two things hold it:

- `sce-build/tests/the_cpp_scenario_reader_is_held_to_the_format.rs` reads the member and code lists of `Format.h` and
  compares them with the Rust constants, and runs the shared cases `sce-build/tests/fixtures/scenario_format/cases.json`
  through the Rust reader;
- `tests/integration/AScenarioFormatIsReadAsTheProductReadsItTest.cpp` runs the same cases through the C++ reader.

Every code of the product's list is either covered by a case and raised by both readers, or named as one that needs the
machine's document, which the replay does not hold. A name of the machine that a scenario misspells fails the step that
reads it; `sce-codegen scenarios --machine` remains the check that says so before a run.

### D5. What is replayed

The machine dialect, every member of it: `router`, `inputs` of the scenario and of a step, `deployment`, and of a step
`restore`, `event`, `data`, `dropped`, `invoke`, `advance_ms` and `advance_us` on a manual clock; and of `expect`,
`state`, `configuration`, `variables`, `ended`, `donedata`, `host_calls`, `child_hosts` and `sent`. A machine is read
through its saved state, so a machine with no saved unit has no replay.

### D6. What is refused by name

- A scenario of the standard host features (`host`, `host_invokes`, `host_state`): it replays against the reference
  host, which this library does not drive.
- A scenario that gives `open`: the C++ generator refuses a document that declares an open value (ADR 0206, D7), so no
  C++ machine can be opened with one. The refusal is lifted with that backend's entry in `OPEN_VALUE_BACKENDS`.
- `restore` of a machine whose host records calls, children or takes inputs, as the Rust replay refuses it: what a
  host recorded is the host's own.

### D7. One replay in the tree

The suite under `tests/integration/static_scenarios` is an adapter of the library: it reads the file, chooses the host
for the machine, counts allocations through the probe and turns the report into a googletest failure. The readers the
Interpreter's replays use are the library's `Format.h`.

### D8. Toolchains

`sce-build/tests/a_cpp_machine_replays_its_scenarios.rs` generates machines, compiles drivers that use the library
alone, and runs them; the gate `cpp-link-toolchains` runs it on GCC 8.3, GCC 9 and clang with libc++, the toolchains
ADR 0233 D3 names. QNX SDP 7.1's `q++` is GCC 8.3 for aarch64; no lane has it, and a consumer's build is its judge.

## Alternatives rejected

- **A C++ program generated from each scenario.** It removes the second reader, and makes every edit of a scenario a
  regeneration and a rebuild; the requirement is that the same files run unedited.
- **A C ABI over the Rust replay.** The Rust replay drives the Rust engine.
- **Generating `Format.h` from the Rust constants.** It would add a generated file and its action to hold a dozen short
  lists, while the rules between members would still be written twice. The test holds both.
- **A test-framework adapter in the library.** One per framework, and a consumer that uses none pays for all.

## Landing order

1. This record.
2. `Format.h`, the shared cases and both conformance tests; the Interpreter replays move to it.
3. `ChildSessions.h` and `Replay.h`, with the suite as their adapter.
4. The toolchain test and its gate.
