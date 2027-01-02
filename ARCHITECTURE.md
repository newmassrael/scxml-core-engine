# Architecture: Static (AOT) + Dynamic (Interpreter) SCXML Engine

## Vision

**Goal**: W3C SCXML 1.0 100% compliance through intelligent code generation.

**Philosophy**: "You don't pay for what you don't use" — automatically choose optimal execution strategy (Pure AOT, Static Hybrid, or Interpreter) based on SCXML features.

**Hybrid Strategy**: Code generator analyzes SCXML and chooses execution approach per component:
- **Pure AOT (Static)**: When all features are compile-time known — generates optimized C++ code (8-100 bytes)
- **Static Hybrid**: Static state machine structure + runtime ECMAScript evaluation via JSEngine/LuaEngine
- **Interpreter (Dynamic)**: When core structure requires runtime resolution — uses proven Interpreter engine
- **Granular Decision**: Made per-component (parent vs child), not all-or-nothing for entire SCXML

---

## Scope & Composition

SCE is the trust boundary in the NL→SCXML→code pipeline. It consumes
SCXML and produces validated, typed, target-language source code. The
`sce:*` namespace is bounded by measured benefit — each primitive earns
its place through demonstrated use and layer fit.

**SCE owns:**
- W3C SCXML conformance — parser, IR, runtime semantics
- W3C XInclude — byte-identical fragment composition at parse time
- `sce:*` extensions:
  - **Runtime/semantic**: mesh, context, import, field
  - **Composition**: `sce:template` / `sce:use` / `sce:param` for
    parameterised XML expansion (RFC at
    `claudedocs/rfc-sce-template-sce-param.md`)
- Forge typed expression pipeline — data fields, inline-eligibility
- Cross-language byte-equivalence across N codegen backends

**Why SCE owns templating** (rather than delegating to producer-side
preprocessors):
- *Native source-mapping* — template diagnostics point at author intent
  (template file row/col), not at expanded bytes. External preprocessors
  require a sidecar convention that the ecosystem has not converged on.
- *Forge-typed parameters* — typed `<sce:param>` integrates with Forge
  inline-eligibility, allowing template instances to feed const-fold
  analysis directly. External expansion loses the template-instance
  semantic link.
- *Single toolchain UX* — `sce-build` performs expansion + parse + type
  + codegen + diagnostic in one stream. No external dependency for
  consumers to wire into their build pipelines.
- *Bounded marginal cost* — ~1000 LOC + 7 diagnostic codes, modelled on
  the existing XInclude pattern (sce-build expander + optional C++
  runtime parity per RFC §6.5).

**Producer-side preprocessing (still valid)** — producers MAY emit
canonical SCXML before SCE consumes it (LLM prompt layers, DSL→SCXML
compilers, Jinja2/m4 preprocessors). SCE's in-tree composition is
recommended when the source is human-authored SCXML; producer-side is
natural when SCXML is one of several formats the producer generates.

**Charter discipline:** further `sce:*` primitives must demonstrate
(a) a use case not covered by existing primitives, (b) layer fit (Stage 0
composition / Stage 2 typing / Stage 4 runtime), and (c) cross-language
portability. Turing-complete templating, conditional inclusion, computed
attributes, and parameter entities are NOT accepted by default —
`sce:template` is intentionally a *minimal* lexical substitution
primitive (see RFC §2 non-goals).

---

## 4-Tier Library Architecture

The engine is structured as four layered libraries with strict dependency hierarchy. Each tier adds capabilities while maintaining backward compatibility. Consumers link only the tier they need.

```
sce_core          (INTERFACE, header-only)
   ↓
sce_base          (STATIC, compiled utilities)
   ↓
sce_scripting     (STATIC, optional — requires QuickJS or Lua)
   ↓
sce_runtime       (STATIC, full interpreter — umbrella target)
```

### Tier 1: sce_core (Header-Only)

**Purpose**: Zero-dependency core for pure static AOT consumers.

**Contents**:
- `StaticExecutionEngine` — CRTP-based AOT execution engine
- `core/` — W3C algorithm helpers (state entry/exit, event processing, conflict resolution, parallel orchestration)
- `common/` — Header-only validators and shared computation (AssignHelper, SendHelper, ForeachValidator, etc.)
- `core/LogMacros.h` — Logging through the sink the program installs (`common/LogSink.h`); nothing is formatted until one is (ADR 0060)
- Interface contracts (`StatePolicyConcepts.h`, `EventQueueConcept.h`) — C++17 `void_t` traits checked by `static_assert`, the same in every language standard (ADR 0059 §3)

**Link target**: Pure static AOT generated code with no scripting needs.

**Dependency**: C++ stdlib only.

### Tier 2: sce_base (Compiled Utilities)

**Purpose**: Engine-agnostic compiled utilities needed by AOT generated code.

**Contents**:
- `Logger` + backends (spdlog optional) — Runtime logging infrastructure
- `UniqueIdGenerator` — Thread-safe unique ID generation
- `ScriptResultUtils`, `EventDataHelper`, `GuardUtils` — Value manipulation
- `XMLDOMWrapper`, `SessionRegistry` — DOM and session utilities
- `TypeRegistry`, `JsonUtils` — Runtime type and JSON support
- `UrlEncodingHelper` — RFC 3986 percent-encoding, which the Tier 1 headers `IOProcessorHelper.h` and `SendHelper.h` call inline for every generated machine

**Link target**: AOT consumers needing logging, ID generation, or value utilities.

**Dependency**: `sce_core` (transitive).

### Tier 3: sce_scripting (Script Engines, Optional)

**Purpose**: Script engine implementations and engine-dependent helpers.

**Contents**:
- `JSEngine` (QuickJS) — ECMAScript 2020 evaluation engine
- `LuaEngine` (Lua 5.4) — Lua evaluation engine with ECMAScript compatibility layer
- `ScriptEngineProvider` — Compile-time engine selection (`SCE_SCRIPT_ENGINE=lua|quickjs`)
- `DataModelInitHelper` — W3C SCXML 5.3 datamodel initialization
- `DataModelReadHelper` — W3C SCXML 5.3 typed reads back out of the session. A
  `<data>` with an initializer is owned by the script engine for the life of
  the session, so a generated machine reads it here rather than shadowing it in
  a member that `<assign>` would leave stale. Rust `helpers::datamodel_read`,
  Go `ReadDatamodel*`, Kotlin `DatamodelRead` and Python `datamodel_read` are
  the same three coercions, so every backend's accessor answers alike.
- `DOMBinding` / `LuaDOMBinding` — DOM access for script engines
- `PlatformExecutionHelper` — Execution-model abstraction (threaded vs host-driven, chosen by whether the build has threads; see Platform Support)
- `EventRaiserService` / `EventRaiserRegistry` — the session → `IEventRaiser` registry both engines route a script's raise through (headers under `events/`)

**Link target**: Static Hybrid AOT (JSEngine-embedded expressions) and Interpreter consumers.

**Dependency**: `sce_base` + `qjs` (QuickJS) and/or `lua54` (Lua 5.4) — and never `sce_runtime`. A symbol this tier calls but `sce_runtime` defines is a cycle between two static archives: lld resolves archive members in any order and hid three such edges (`EventRaiserService`, `Event`'s constructor, `StateMachine::isStateActive`), while GNU ld refused the first consumer that pulled no interpreter object before them. An engine reaches the interpreter only through what the interpreter registers with it, as `In()` reaches a state configuration through `setStateQueryCallback`.

**CMake options**:
- `SCE_ENABLE_QUICKJS` (default: ON)
- `SCE_ENABLE_LUA` (default: ON)
- `SCE_SCRIPT_ENGINE` (default: `quickjs`) — Selects default engine for `ScriptEngineProvider`

### Tier 4: sce_runtime (Full Interpreter)

**Purpose**: Complete SCXML interpreter with parser, state machine, actions, and events.

**Contents**:
- **Model**: `SCXMLModel`, `StateNode`, `TransitionNode`, `GuardNode`, `InvokeNode`
- **Runtime**: `StateMachine`, `InterpreterDocument`, `ActionExecutorImpl`, `StateMachineBuilder`
- **Actions**: `ScriptAction`, `AssignAction`, `SendAction`, `IfAction`, `ForeachAction`, `CancelAction`
- **Events**: `EventSchedulerImpl`, `EventDispatcherImpl`, `EventTargetFactoryImpl`, HTTP infrastructure
- **Parsing**: `SCXMLParser`, `StateNodeParser`, `TransitionParser`, `ActionParser`
- **History**: `HistoryManager`, `HistoryStateAutoRegistrar`, `HistoryValidator`

**Link target**: Interpreter consumers and test executables. Umbrella target — linking `sce_runtime` gives everything.

**Dependency**: `sce_scripting` (transitive — provides all lower tiers).

### Consumer Linkage Guide

| Use Case | Link Target | Gets You |
|----------|-------------|----------|
| Pure static AOT (no scripting) | `sce_base` | Headers + logging + utilities |
| Static Hybrid AOT (JSEngine expressions) | `sce_scripting` | + Script engines |
| Interpreter / Full runtime | `sce_runtime` | + Parser, StateMachine, everything |
| Header-only (embedded, minimal) | `sce_core` | Templates and concepts only |

### C11 Backend Layering

The C11 backend mirrors the 4-tier shape with a small adaptation. Every generated C11 machine of a program runs on one engine, the library `sce_c_engine` (docs/adr/0224): Appendix D's procedures over the same rows the Rust runtime reads (`sce/engine/tables.h`, `sce/engine/engine.h`), its main event loop with the start, the stop and the polling of delayed sends (`sce/engine/loop.h`), the one body every cold text of a machine (a state's name, an event's name in a trace, why a configuration was refused) is read through at its number (`sce/engine/texts.h`), and the one walk that finds how deep the JSON text of a delivery nests, with the sentence that refuses it (`sce/engine/payload_depth.h`), compiled once, freestanding and allocation-free, which the header tier links, so a machine's own file holds only its tables, its behaviour (the hooks the engine calls: a guard, a state's onentry and onexit, a transition's content, the taking of an event off each of its queues) and its doors. The queues themselves stay the machine's, sized by its document; the loop reads their counts through the machine's layout. It replaces the engine each machine used to carry inline, which printed the same procedures into every machine. The "tier 4" slot holds platform-specific implementations. Consumers compose tiers like cpp.

| C11 Tier | Library | Kind | Contents |
|----------|---------|------|----------|
| Tier 1 (Core) | `sce_c_runtime` | INTERFACE | Public headers (`sce/clock.h`, `sce/dom.h`, `sce/http_client.h`, `sce/lua_dom_binding.h`, `sce/engine/*.h`); links the engine below and nothing external |
| Tier 1 (Engine) | `sce_c_engine` | STATIC | The one engine every machine runs on (`engine/*.c`, docs/adr/0224): one unit per walk and per feature, so an image links only the units its tables, its doors and the reader of its events' data name (the polling of delayed sends only for a machine that schedules, the depth of a text only for one whose events carry typed data); freestanding, no allocation |
| Tier 2 (Base) | `sce_c_base` | STATIC | Freestanding-C helpers — DOM parser (`base/dom.c`); links only against `libc` |
| Tier 3 (Scripting) | `sce_c_scripting` | STATIC, optional | Lua-bound bridges over `sce_c_base` + platform impl; gated by `SCE_ENABLE_LUA` |
| Tier 4 (Platform) | `sce_c_runtime_posix` | STATIC, optional | POSIX reference impl (`posix/clock.c`, `posix/http_client.c`); gated by `SCE_C_RUNTIME_POSIX` (default ON for host) |

Bare-metal / RTOS consumers opt out of `sce_c_runtime_posix` and supply their own `sce_c_runtime_<target>` library providing the same symbol contract (`_sce_clock_now_ms` for the W3C 6.2 scheduler; HTTP impl optional). The interface contract in `backends/c/runtime/include/sce/` is the single source of truth — the test runner (`backends/c/tests`) is the contract-test consumer that pins the API against drift.

**Generated C11 code** consumes these tiers via stable headers (`#include <sce/clock.h>` etc.), never via host-relative paths — the headers and their impls are decoupled by the `sce_c_runtime` INTERFACE include path.

**What a machine links** is the generator's statement, not a list kept in the build. Each generated machine states what it needs beyond the header-only tier — `lua` (the Lua 5.4 engine its data model runs in), `dom` (the Lua binding of the XML DOM, `sce_c_scripting`), `http` (the BasicHTTP client a platform tier implements), `clock` (the link-time clock `_sce_clock_now_ms` a machine that schedules delayed events reads, which a platform tier or the host implements), `log` (the seams `_sce_log_write` and `_sce_log_real` a machine's `<log>` and the runtime's own diagnostics are written through, docs/adr/0110, which a platform tier or the host implements), `real` (the seams `_sce_real_text` and `_sce_real_read` a real number crosses text through, which the runtime's text unit or the host implements), `ownership` (the seam `_sce_ownership_trap` a machine that takes a sample reports a violation of the borrow to, `sce/sample.h`, which a platform tier or the host implements) — and includes each requirement's header exactly when it states it (`RuntimeRequirement`, `sce-build/crates/emit/src/generator.rs`). A build asks for the statement with the plan it already asks for (`sce-codegen --plan --plan-requires generate`, read into `<PREFIX>_REQUIRES` by `cmake/SCECodegenPlan.cmake`), or reads it after generating from the manifest's `runtime_requires` (SCE_ERROR_CONTRACT.md §10.1), and links each requirement with the library the runtime registers for it where that library is built (`sce_c_runtime_libraries`, `backends/c/runtime/CMakeLists.txt`); a requirement whose tier a configuration does not build leaves that machine unlinkable there, and one no tier implements is refused. The plan also records the statement against every file its run writes, so a program is linked by `sce_c_link_runtime(<target>)`, which reads at the end of the directory what each generated file among the target's sources requires — whichever route declared the generation (W3C, integration fixture, `sce_codegen_generations`), and however the target names the file — and links that union. A program states only what the generated files cannot: `REQUIRES` what its own code needs (the W3C harness reads the clock; the runner program of a generated test suite makes its log directory, `directory`, which no machine states and which the runtime keeps apart as a requirement only a program's code has, `SCE_C_RUNTIME_PROGRAM_REQUIREMENTS`), `PROVIDES` what it implements itself (a test clock, an HTTP client double), and `EXCLUDES` what its point is to do without (a machine proven to link no Lua fails the configure if its generation starts to require it). No generation of the C11 tests is declared by a command of its own: each is declared from its plan (`sce_codegen_generation`, or the W3C and integration routes), a document of a forge kind included, whose one output is the primary artefact its plan names first. Every C11 test program of a generated machine is linked this way, and `sce-repository-tests/tests/a_c11_program_links_what_its_machines_require.rs` refuses one that names `lua54`, `sce_c_scripting`, `sce_c_base` or `sce_c_runtime_posix` by hand. The W3C conformance runner (`backends/c/tests`) registers every fixture of the conformance registry (`tests/w3c/conformance/fixtures.json`, read through `cmake/SCEW3CRegistry.cmake` as the C++ route reads it), so a datamodel-less machine links neither Lua nor the DOM binding.

### C++ Standard Compatibility

`sce_core` and `sce_base` target C++17 minimum for cross-compilation to constrained toolchains (e.g., QNX GCC 8.3). A public header does not choose a definition by language standard, because a consumer's C++17 translation units and SCE's C++20 ones include it in one program (ADR 0059 §3). Logging is no exception: `SCE_LOG_*` has one definition, formats with SCE's own C++17 `{}` substitution, and reaches whatever sink the program installed (ADR 0060).

| Tier | C++ Minimum | C++20 Behavior | Compatibility Mechanism |
|------|-------------|----------------|------------------------|
| `sce_core` | C++17 | Same as C++17 | Contracts are `void_t` type traits checked by `static_assert`, never concepts |
| `sce_base` | C++17 | Same as C++17 | `SCE::source_location` is one SCE type (`SourceLocation.h`); log messages are formatted by `SCE::detail::formatLog` (`LogFormat.h`) |
| `sce_scripting` | C++20 | Full C++20 features | QuickJS/Lua engines require modern standard library |
| `sce_runtime` | C++20 | Full C++20 features | Interpreter infrastructure requires C++20 |

**Key shims**:
- `SCE::source_location` — one SCE struct in every standard, filled from `__builtin_FILE` / `__builtin_FUNCTION` / `__builtin_LINE`; `column()` is 0
- `LogFormat.h` — `SCE::detail::formatLog`: each `{}` takes the next argument through `operator<<`, `{{` / `}}` are a literal brace; the one formatter in every standard (ADR 0060)
- `LogSink.h` — the program's one log sink, an inline atomic pointer; `SCE::Logger` installs its own (`LogToLogger.h` in every SCE source file that logs)
- `SendHelper.h` — `SCE::detail::starts_with()`, an `rfind` anchored at 0
- `StatePolicyConcepts.h` — `void_t` type traits, asked through `::value`; the policy levels are checked by `static_assert`
- `CompilerHints.h` — `SCE_EXPECT_TRUE` / `SCE_EXPECT_FALSE` wrap a condition in `__builtin_expect`, chosen by compiler, not by standard

### Distribution Models

SCE ships in two independent distribution forms. Downstream consumers pick whichever matches their toolchain constraints; the two paths are isolated and neither depends on the other at runtime.

#### A. System install — `cmake --install` + `find_package(SCE)`

**Audience**: Consumers who can install SCE system-wide (Rust toolchain required at install time, no restriction at consumer build time).

**Producer**: `cmake --install build --component <Tier>` after a normal CMake build. Components mirror the 4-tier split (`Core`, `Scripting`, `Runtime`) plus `Codegen` for the codegen utilities and `ForgeRuntimeC` and `SeamRuntimeC` for the C runtimes. See the "Installation Configuration" block of `CMakeLists.txt`.

**Layout** (default `${CMAKE_INSTALL_PREFIX}`):
```
lib/libsce_base.a, libsce_scripting.a, libsce_runtime.a
lib/cmake/SCE/         — SCEConfig.cmake, SCECodegen.cmake, SCECodegenPlan.cmake, SCEFindCodegen.cmake, SCEClangFormat.cmake
bin/sce-codegen        — Codegen binary
share/sce/codegen/     — default.clang-format + templates/ tree
include/               — Headers partitioned by tier
include/sce/forge/     — Forge C++ runtime headers (SCE::sce_forge_runtime), with the Core component
include/sce-c/forge-runtime/  — C forge runtime headers, sce/c/forge/*.h (SCE::forge_runtime_c), ForgeRuntimeC
include/sce-c/runtime/        — C11 runtime header tier, sce/*.h (SCE::sce_c_runtime), ForgeRuntimeC
include/sce-c/seam-runtime/   — standard seams' C11 headers, seams/generated/*.h (SCE::seam_runtime_c), SeamRuntimeC
```

Each C runtime is installed under an include root of its own below `include/sce-c`, the one directory its target puts
on a consumer's include path (docs/adr/0111, the amendments of 2026-12-07). The C forge runtime's headers are
`sce/c/forge/*.h` and the C++ runtime's `sce/forge/*.h` (docs/adr/0111, order step 4), so a C++ target that includes
generated C11 headers links both forge runtimes and reads each header by its own name. A C project finds the C runtimes alone,
`find_package(SCE REQUIRED COMPONENTS seam_runtime_c)` (`forge_runtime_c` without the standard seams), and
`sce_add_forge(... LANGUAGE c11)` links both C targets to what it generates.

**Consumer integration**:
```cmake
find_package(SCE REQUIRED COMPONENTS base)
sce_add_state_machine(TARGET my_app SCXML_FILE state.scxml)
target_link_libraries(my_app PRIVATE SCE::sce_base)
```

`find_package` COMPONENTS name tiers (`base`, `scripting`, `runtime`); `SCECodegen.cmake` is loaded whenever the
Codegen install component is present. The tier linked is all the generated header needs: every tier carries
`SCE::sce_core`, which links `SCE::sce_forge_runtime`, the header-only runtime the generated C++ includes
(`<sce/forge/algorithm.h>`, `<sce/forge/optional.h>`, `<sce/forge/span.h>`). Both are C++17 interfaces
(docs/adr/0059), so the consumer may build at C++17. `scripts/gate install-consumer` installs a scratch tree and
builds and runs a machine generated by the installed `sce-codegen` against it (`tests/install_tree_consumer/`),
forge documents generated with what they import through `sce_add_forge`, and a C project's seams, one of a byte
string, against the C runtimes alone; and a C++ target that links both forge runtimes and includes headers of both.

A consumer's generation is declared as the tree's are (see "Build-Time Plans"): `sce_add_state_machine`,
`sce_add_state_machines_from_dir`, `sce_add_forge` and `sce_create_state_machine_library` each declare through
`sce_codegen_generation` (`SCECodegenPlan.cmake`, installed beside `SCECodegen.cmake`), so the files a document
writes (its machine, a child an inline `<invoke>` synthesizes, the header of a declared transition function, a
`src` or candidate child's generation) are the generator's plan and not names in the build, each file has one
command as its producer with a depfile, and what the machines link is recorded against each file. The
machine's name is the plan's too: `job-tester.scxml` adds `job_tester_sm.h`, whose machine is in
`namespace SCE::Generated::job_tester`. The custom target a generation of another language is waited on
through (`<target>_<name>_kt`, `<target>_<name>_<language>`) keeps the file's name as written, since it is
named when the call is made, before the plan is read. The
installed generator is run with the installed templates (`SCE_TEMPLATE_DIR`), a plan and a generation alike.
`sce_add_forge(TARGET <t> DOCUMENTS <files> LANGUAGE c11|cpp [WITH_IMPORTS] [LIMITS <name>=<N>...])` adds forge
documents of every kind (docs/adr/0111, D6): one generation of each document, or, `WITH_IMPORTS`, one
`generate --with-imports` run of the set and every document it imports, each run with the `--limit` of every `LIMITS`
entry. `sce_add_algorithm` is a call of it for one document in C++, and no longer takes
`HEADER`: the header is the generator's to name, and a call that gives it is refused. A Rust crate of another
repository generates through the `sce-codegen` command line from its build script with `sce-codegen-build`, the
crate whose steps this repository's own build scripts take (`tests/codegen_build_consumer/`).

#### B. Embed vendor — `scripts/package_embed.sh` + `add_subdirectory()`

**Audience**: Consumers who vendor SCE source into `third_party/` and build it in-tree alongside their own code (no Rust toolchain, no git, no network at consumer build time — only a C++17 compiler). Representative downstream: `tc8-harness`.

**Producer**: `./scripts/package_embed.sh [-o OUTPUT_DIR]` emits a self-contained tree. The in-tree `embed/` directory is a gitignored artifact (only `embed/MANIFEST.json` is checked in — `verify_embed_manifest.sh` diffs it as a drift guard).

**Layout** (`embed/` root):
```
CMakeLists.txt         — Consumer-facing entry (from scripts/embed_CMakeLists.txt)
BUILD.bazel            — Bazel entry (auto-generated; C++ rules loaded from rules_cc)
MODULE.bazel           — Bzlmod module `sce`, naming the rules_cc it needs
VERSION                — Git-describe of the source tree at packaging time
MANIFEST.json          — Public-header symbol surface (checked in for drift guard)
include/               — Headers (partitioned by SCE_BASE_INCLUDE_DIRS)
src/                   — sce_base sources (SCE_BASE_SOURCES SSOT)
third_party/           — nlohmann_json, pugixml, optional spdlog
sce_base_sources.cmake — SSOT copy for in-place builds
SCECodegen.cmake       — sce_add_state_machine() function
SCECodegenPlan.cmake   — the declaration of every generation from the generator's plan of it
SCEFindCodegen.cmake   — how the sce-codegen binary is found
SCEClangFormat.cmake   — how sce-codegen formats generated C++ (pinned clang-format 19)
tools/codegen/
  ├─ default.clang-format
  └─ templates/          — Jinja2 templates (cpp/rust/kotlin/go/python)
```

**Consumer integration**:
```cmake
add_subdirectory(third_party/sce)
include(${CMAKE_CURRENT_SOURCE_DIR}/third_party/sce/SCECodegen.cmake)
sce_add_state_machine(TARGET my_app SCXML_FILE state.scxml)
target_link_libraries(my_app PRIVATE sce_base)
```

**Bazel** (Bzlmod, Bazel 7 and later; Bazel 9 runs nothing else), in the consumer's `MODULE.bazel`:
```starlark
bazel_dep(name = "sce")
local_path_override(module_name = "sce", path = "third_party/sce")
```
and `deps = ["@sce//:sce_base"]` on the consumer's `cc_*` target. `@sce//:sce_core` carries the Forge C++
runtime headers the generated C++ includes. A consumer that builds from a checkout of this repository rather than a
packaged tree uses `scripts/sce_repo.bzl` instead (its docstring has both the Bzlmod and the WORKSPACE form).
Both channels compile `sce_base` with the options in the spelling of the compiler the consumer's toolchain selects
(`-include` for GCC and Clang; `/FI`, `/std:c++17` and `/utf-8` for MSVC and clang-cl), and the checkout's channel
also provides `@sce//:sce_host_cose`, the reference host's COSE operations, when the consumer names its libsodium
(`sodium = "@libsodium//:sodium"`; docs/adr/0107, D7). The Windows lane (`.github/workflows/windows-msvc.yml`) builds
both with MSVC. The checkout's channel also provides the header tiers generated C11 includes, each a target of its own
with the name and the boundary of its CMake target: `@sce//:sce_c_runtime` (`sce/*.h`), `@sce//:sce_forge_runtime_c`
(`sce/c/forge/*.h`) and `@sce//:sce_seam_runtime_c` (the standard seams' `seams/generated/*.h`).
The packaged tree holds no C runtime. The three are cc targets like any other: the C forge runtime's headers have
names of their own beside the C++ forge runtime's `sce/forge/*.h`, so one target may read both (docs/adr/0111, the
amendment of 2026-12-09 on order step 4), and `sce_generated_library` of `@sce//:sce_codegen.bzl` takes the two a
generated C11 library includes as its implementation dependencies, as `sce_add_forge` links them `PRIVATE`. A Bazel
build generates through the same channel (docs/adr/0111, the amendments of 2026-12-08): the repository rule
`sce_codegen_plan` of `scripts/sce_repo.bzl` asks `sce-codegen --plan generate` what the generations of a set of
documents write when its repository is fetched, as `cmake/SCECodegenPlan.cmake` asks it when a tree is configured, and
`sce_generated_library` declares one action for each generation from that answer and compiles the files it names:
generated C11 as the library's own, and generated C++ as its public headers. A BUILD file names a plan, never a
generated file.

The embed payload ships source + cmake utilities + codegen templates, but **not** the `sce-codegen` binary (platform-specific). Consumers place `sce-codegen` on `PATH`; `SCECodegen.cmake` resolves it via `find_program` and auto-detects `SCE_TEMPLATE_DIR` relative to the shipped `tools/codegen/templates/` — no manual configuration required.

#### Single source of truth: `sce/sce_codegen_assets.cmake`

Codegen-component files are declared once and consumed by both paths:

| Variable | Purpose |
|----------|---------|
| `SCE_CODEGEN_CMAKE_FILES` | CMake utility files (SCECodegen.cmake and the modules it includes: SCECodegenPlan.cmake, SCEFindCodegen.cmake, SCEClangFormat.cmake); also staged into the build tree for `find_package(SCE PATHS <build>)` |
| `SCE_CODEGEN_TEMPLATE_DIR` | Jinja2 template tree path |
| `SCE_CODEGEN_STYLE_FILE` | clang-format style file path |

Adding a new utility or template group means editing `sce_codegen_assets.cmake` only. `CMakeLists.txt` `install()` rules and `package_embed.sh` both parse this file — drift between the two paths is not possible by construction, and `scripts/smoke_embed_consumer.sh` exercises the full embed→consumer-build pipeline in CI as a secondary guard.

---

## Code Generator: sce-codegen (Rust + minijinja)

**Tool**: `sce-codegen` — Rust binary from `sce-build` crate (replaces legacy Python codegen).
**Build**: `cargo build --bin sce-codegen --features cli -p sce-build`

**Architecture**:
- **Parser**: `sce-build/crates/emit/src/lib.rs` — Parses SCXML files via roxmltree into intermediate model
- **Generator**: `sce-build/crates/emit/src/generator.rs` — Multi-language code generation engine
- **Filters**: `sce-build/crates/emit/src/filters.rs` — minijinja filters for all languages
- **Templates**: `tools/codegen/templates/`
  - `state_machine.jinja2` / `state_machine_inl.jinja2` — Main structure (the header, and the policy's methods it writes in the policy's class body)
  - `actions/*.jinja2` — Individual action handlers (send, assign, if, foreach, cancel, etc.)
  - `entry_exit_actions.jinja2` — State entry/exit action generation
  - `invoke_methods.jinja2` — W3C SCXML 6.4 invoke lifecycle (execute pending, tick children, autoforward, finalize)
  - `process_transition.jinja2` — Transition processing logic
  - `conflict_resolution.jinja2` — W3C D.2 optimal transition set
  - `scriptengine_helpers.jinja2` — Script engine lazy initialization
  - `utility_methods.jinja2` — Helper methods (getEventName, etc.)
  - `rust/*.rs.jinja2` — Rust backend (1:1 port of C++ templates)
  - `kotlin/*.kt.jinja2` — Kotlin backend (sealed interfaces + coroutine-based)
  - `go/*.go.jinja2` — Go backend (generics + iota const patterns)
- **Flow**: SCXML → Parser → Model → Jinja2 Templates → C++/Rust/Kotlin/Go output

**Key Properties**:
- Always generates working C++ code — never refuses generation
- Automatic optimization: simple features → static, complex → dynamic
- Transparent hybrid: user doesn't choose, generator decides
- Template-based: easy to modify and extend
- Template values are encoded for the comment they land in. Every template enters its environment through `generator::register_template`, which reads it in the language it emits (`sce-build/src/template_lexing.rs`) and routes each `{{ … }}` inside a comment through `comment_text` — `\`, CR, LF, the `/` of `*/` and the `*` of `/*` become `\xHH`, and every other character is unchanged. A template therefore writes `// cond="{{ trans.cond }}"`, never `| comment_text` and never a literal escaper (`escape_*`) inside a comment; `sce-build/tests/a_value_written_into_a_comment_is_encoded.rs` refuses both, refuses a template registered any other way, and renders hostile documents through all six backends. A value inside a string literal is not covered by this rule — its encoder is that language's escaper (`docs/SCE_ACCEPTED_SUBSET.md` §2.10). Nor is a value inside a Go `//line` directive: its reader is the Go toolchain, which decodes nothing, so `template_lexing` classifies it as a directive and the door passes the value through untouched, refusing only a line break (`comment_text::directive_guard`). What the encoder writes into a `SCE-MAP:` marker is read back by `forge::sourcemap::read_marker`, and a marker spelled in Rust rather than rendered from a template is written by `forge::sourcemap::marker_payload`.

### Build-Time Plans

A CMake route that generates at build time declares each generation's outputs from the
generator's own answer, `sce-codegen --plan [--plan-children] generate`, asked when the tree is
configured (`cmake/SCECodegenPlan.cmake`, the one module that asks it). A generation is any of
the three commands whose files a target compiles, and each has a plan and a depfile: one
document (`generate`, `DOCUMENT`), a document set compiled together (`orchestrate`,
`DOCUMENTS`; a broadcast log is sized from its element's document, which only the set's compile
reads) and a conformance harness (`generate-conformance`, `MANIFEST`); a set's or a harness's
step produces the first file its plan names, as a forge document's does. No CMake file of the
tree declares a generation by a command of its own, with no exception: the projects configured
on their own (`backends/<c|cpp>/forge-runtime/tests/<round_trip|conformance>`) include the
module, which resolves the generator through `cmake/SCEFindCodegen.cmake` and holds there one
an includer named to the sources of the checkout as it holds one found, and the public
functions of `cmake/SCECodegen.cmake` declare through it too (see the system install
above). The module gives every run of the generator, a plan and a generation, the templates
the build names (`SCE_TEMPLATE_DIR`), and keys a kept answer on them. A file the
build composes when it is configured (a queue document, a deploy, a runner source) is written
through `sce_codegen_write_input`, which leaves unchanged content as it is, date included: a
`file(WRITE)` on every configure made every plan that read the file stale, so a reconfigure that
changed nothing asked those plans again. The module asks every
plan with `--plan-requires` too, so the same answer states what the machines of each
generation need linked (`<PREFIX>_REQUIRES`; see "What a machine links" under C11 Backend
Layering), and with `--plan-machines`, so it states the machine name of the statechart each
generation writes (`\tmachine\t<generation>\t<name>`, `<PREFIX>_MACHINE_NAME`): the file stem
written as an identifier (`docs/SCE_ACCEPTED_SUBSET.md`), from which the module names the
machine's files (`job-tester.scxml` declares `job_tester_sm.h`). The module never spells a
machine's files from the stem itself; when it did, a hyphenated or camelCase stem made the plan
refuse its own generation as one that does not name its machine. A plan is the whole
generation run in memory, and the test tree with the Mesh fixtures asks several hundred: asked
one after another they took 207 s of an 8-core machine's configure. The module now asks each
plan once per state of its inputs, and many at once, without changing an answer:

- **Kept per input state.** Each answer is kept in the build tree
  (`<build>/sce-codegen-plans/entries/<key>.plan`), keyed on the SHA-256 of the generator's
  path, the environment it reads its installation and confinement from, and the arguments,
  beside the list of the files the plan read (`--reads`: the prerequisites the depfile
  of the same run names, less every file the plan produced, its child generations' included;
  one function, `depfile_prerequisites`, writes both; a file it looked for and did not find
  is listed as `?<path>`). An answer is reused only when neither the generator nor any listed
  file is newer than it (`IS_NEWER_THAN`, a tie is newer) and every absent file is still
  absent. A batch dates its answers when it begins, strictly after every file written before
  it, so a file changed while a plan ran is not older than the answer and a document staged
  just before the batch is.
- **Request first, declare after.** `sce-codegen plan-batch` answers a list of requests, a
  process each (a generation keeps its output mode, its in-memory tree and its held documents
  in process state, and a refusal ends the process), one per processor at a time
  (`SCE_CODEGEN_PLAN_JOBS`), so each answer is byte for byte the single plan's. A route that
  declares its own commands queues the plans of its fixtures (`sce_codegen_plan_request`) and
  sends them in one batch (`sce_codegen_plan_prefetch`) before it declares any: the
  conformance route for every registered fixture, the C11 conformance and C++ integration
  fixtures after their last registration (`sce_declare_registered_static_w3c_c_tests`,
  `sce_declare_registered_static_integration_tests`), and the C11 integration fixtures, whose
  targets compile each one's files right after it is registered, at the end of their directory
  (`cmake_language(DEFER)`). Every other generation is a `sce_codegen_generation` call, which
  queues its plan and declares nothing when it is called: every generation called in a
  directory is declared when the directory ends, after the batch, and the call hands its
  caller generator expressions for the headers and sources a target compiles. A generation
  asked with `CHILD_GENERATIONS` declares the child generations its plan holds in the same
  step, so no caller reads a plan's answer while the tree is configured. When the module is
  first included, every answer the last configure asked that is no longer current is asked
  again in one batch (every plan after the generator is rebuilt). A plan asked otherwise and
  not kept is sent alone; the tree asks none so, and
  `the_conformance_cmake_route_declares_what_the_generator_plans` refuses one in any tracked
  CMake file.
- **Settled at the end.** The answers no plan asked for are removed, the asked list is kept
  for the next configure, and one status line reports how many plans were asked, how many
  were answered from the cache, how many the generator was sent and in how many batches, and
  how many of those were sent alone, followed by why any kept answer was not current (every
  reason in `<build>/sce-codegen-plans/stale.txt`). A deferred declaration in the top-level
  directory moves the settle behind it, so it is counted and kept like any other.
- **CI.** The lanes that keep their CMake build state between runs keep
  `build/sce-codegen-plans` too. After a checkout every kept answer is older than the
  documents and is asked again, but the kept list of what was asked lets the configure ask
  all of it in one batch at the start.

What the cache cannot see is what a depfile cannot: a file put back older than the answer.
Removing `<build>/sce-codegen-plans` asks every plan again. `sce-build/tests/configure_plans_are_kept_and_asked_together.rs` holds the batch to
the single plan, `a_configure_asks_each_plan_once_per_input_state.rs` the module's reuse to its
inputs (through a real `cmake`), and
`the_conformance_cmake_route_declares_what_the_generator_plans.rs` every plan to coming from the
generator and every generation of every tracked CMake file to being declared from one, a command
assembled in a variable included. `generation_can_be_planned.rs` holds the plan of a set and of a
harness to the files the run writes and to the target of its depfile.

### Stability and Library Use

`sce-build` is published as an `rlib` (`sce-build/Cargo.toml`). Downstream Rust crates depend on it as a regular library — workspace runtime crates and `build.rs` helpers already do so, and `sce-codegen` is one binary that consumes the same library surface. WASM builds that need a `cdylib` form (gated on the `wasm` feature) must pass `--crate-type cdylib` on the `cargo build` invocation explicitly; unconditional `cdylib` in the default crate-type set produced no in-tree consumer but did trip cargo issue #6313 output-path collisions, so it was removed.

**Until SCE 1.0, every `pub` item in `sce-build` is unstable and may change between commits without notice or migration path.** This includes `forge::model`, `forge::parser`, `forge::provenance`, `forge::sourcemap`, `forge::diagnostic`, `forge::xsd_validator`, and `forge::target_plugin`. This is policy, not oversight: 5-backend codegen parity and the v1 diagnostic wire contract are still consolidating, and freezing the surface before they settle would force a back-compat shim later.

A public stability tier (stable / unstable / hidden) will be declared in a future SCE release alongside the 1.0 cut. Until then, downstream consumers should pin a specific SCE commit and treat the parser/IR surface as private-by-policy even though it is `pub` for workspace reasons. The `--error-format=json` NDJSON wire contract (`SCE_ERROR_CONTRACT.md` §8 "Evolution policy") and the `sce-codegen` CLI flags are the only surfaces with their own explicit pre-1.0 governance today.

**ECMAScript Expression Handling** (Static Hybrid):
- Detects ECMAScript features (`typeof`, `_event`, `In()`) automatically
- Generates JSEngine/LuaEngine-embedded code for expression evaluation
- Maintains static state machine structure (enums, switch statements)
- Lazy JSEngine initialization (RAII pattern)

**Automatic Child→Parent Event Collection**:
- W3C SCXML 6.2: Scans child state machines for `<send target="#_parent" event="xxx"/>`
- Auto-adds events to parent Event enum for compile-time type safety
- Implementation: child event collection in `sce-build/crates/emit/src/lib.rs`

### Code Generation Strategy

```
SCXML File
    ↓
Feature Detection (sce-build parser)
    ↓
Generate Hybrid C++ Code (always succeeds)
    ↓
    ├─ Static Components (compile-time)
    │  - State transitions → enum-based switch
    │  - Guards/actions → inline C++ code
    │  - Datamodel (basic types) → member variables
    │  - If/elseif/else → C++ conditionals
    │  - Raise events → internal queue
    │  - Parallel states → inline regions
    │  - History states → std::optional<State> tracking
    │  Performance: Zero-overhead, 8-100 bytes
    │
    └─ Dynamic Components (runtime, lazy-init)
       - ECMAScript expressions → JSEngine/LuaEngine
       - Send with delay → SendSchedulingHelper::SimpleScheduler
       - Invoke (static child) → Generated child classes
       - Invoke (hybrid) → AOT parent + Interpreter child
       - HTTP sends → External HttpEventTarget
       Memory: Only allocated if SCXML uses these features
    ↓
Generated code works for ALL SCXML (W3C 100%)
```

### Policy Generation

Generated state machine policies come in two modes:

1. **Pure Static Policy** — Zero stateful features:
   - All methods are static or template-based
   - No member variables except simple datamodel vars
   - Memory: 8-100 bytes, zero overhead

2. **Stateful Policy** — Any stateful feature present (JSEngine, Invoke, Send delay, Event data):
   - All methods become non-static member functions
   - Policy has member variables: `sessionId_`, `jsEngineInitialized_`, `eventDataMap_`, etc.
   - Memory: Policy size + session data (~1-10KB)

### Composed Values: One Walk, One Module per Backend

A composed value of a `sce-static` statechart (docs/adr/0086: a list, a record, an optional value of
either; docs/adr/0092: a union) is lowered by one walk of its type, one case per constructor, in
`sce-build/src/forge/composed_lowering.rs`. A backend supplies only the spelling of each case
(`ComposedSpelling`), and one table decides which positions each backend lowers
(`ComposedLowering::of`, `sce-build/src/forge/event_schema_check.rs`). The structure is open for a new
backend and closed for the others: **adding a backend's lowering (a lane) touches that lane's own files
and nothing another lane edits.** A lane adds or changes:

1. **Its own module**, `sce-build/src/forge/composed_lowering/<backend>.rs`: its `ComposedSpelling`
   impl, the helpers only it calls, its row of ADR 0086 section 7.1 in the module's doc, and its unit
   tests over the schemas every lane's tests share (`composed_lowering/test_support.rs`). The walks'
   file gains only the `mod` line and the re-export of the names the generator calls; the lane's
   `StaticTarget` returns its spelling from `composed_spelling` and `composed_send_spelling`, in that
   backend's own `impl` in `static_lowering.rs`. A case whose spelling needs more of the type than its
   parts' texts (C11, which has no closure and no generic to name a type by) is asked through a
   defaulted method of `ComposedSpelling` the walk calls for every spelling (`write_enum_of`,
   `copy_list_into`), so the other lanes' spellings do not change.
2. **Its row in the table**, one line of `ComposedLowering::of`, the rows a blank line apart so two lanes
   landed side by side touch no line in common. `each_backend_lowers_the_composed_positions_its_spelling_spells`
   holds every row to what the backend's target spells, so a row cannot land without its spelling or a
   spelling without its row.
3. **Its row of the document**: its line of docs/SCE_ACCEPTED_SUBSET.md ("Which backend lowers a
   composed value"), which `the_accepted_subset_states_what_each_backend_lowers_of_a_composed_value`
   renders from the table, and its harness line beside it.
4. **Its fixture harness**: the backend's own tests that compile and run `static_composed_payload` and
   `static_composed_send`, with their regeneration script or build target. The fixtures say what they
   hold and name no backend, so a lane moves neither their source hash nor any tree generated from them.
5. **Its own pin test**: the pin of its row beside its spelling (`the_<backend>_row_...` in its module),
   and `sce-build/tests/a_<backend>_machine_reads_a_composed_payload_at_any_depth.rs` with its `[[test]]`
   entry in `sce-build/Cargo.toml`.

No suite lists backends. One that asks which backends lower or refuse a position asks the table through
`sce-build/tests/common/composed_lowering.rs`, and one that shows a backend refusing picks each one the
table leaves and says on its output that it is skipped once none is left. A test asserts each backend's
actual answer against its row, never the table against itself, so a row flipped without the lowering
turns a suite red.

What the lanes still share: each backend's typed channel (the lift, the inject seam and the send of a
composed value) is a section of `sce-build/crates/emit/src/forge/generator.rs`, and each `StaticTarget` impl a
section of `sce-build/src/forge/static_lowering.rs`. A lane edits only its own section of each.

---

## Feature Handling Strategy

### Static vs Dynamic Decision

**Principle**: The decision is based on **logical implementability at compile-time** (Closed World Assumption).

- **Static (Closed World)**: Feature operates on SCXML document content only → all information available at parse time
- **Dynamic (Open World)**: Feature requires external world communication (file I/O, network, runtime data) → needs Interpreter

### Decision Matrix

| SCXML Feature | Static | Hybrid | Interpreter | Reason |
|---------------|--------|--------|-------------|--------|
| `<cancel sendid="foo"/>` | Yes | Yes | Yes | Literal string |
| `<cancel sendidexpr="var"/>` | — | Yes | Yes | JSEngine evaluates at runtime |
| `<send delay="1s"/>` | Yes | Yes | Yes | Literal delay |
| `<send delayexpr="var"/>` | — | Yes | Yes | JSEngine evaluates at runtime |
| `<send target="http://..."/>` | Yes | Yes | Yes | Static URL (W3C C.2) |
| `<send targetexpr="var"/>` | — | Yes | Yes | JSEngine evaluates at runtime |
| `<transition cond="x > 5"/>` | — | Yes | Yes | ECMAScript expression |
| `<invoke src="child.scxml"/>` | Yes | Yes | Yes | Static child, compile-time known |
| `<invoke><content>...</content></invoke>` | Yes | Yes | Yes | Inline SCXML, compile-time known |
| `<invoke contentExpr="expr"/>` | — | Yes | Yes | Runtime content with JSEngine |
| `<invoke srcexpr="pathVar"/>` | — | — | Yes | Dynamic file I/O at runtime |
| `_event.origintype` | — | — | Yes | Runtime metadata |
| `In('state1')` | — | Yes | Yes | W3C predicate, JSEngine evaluation |

### Static Hybrid: ECMAScript Expression Handling

**Philosophy**: ECMAScript expressions evaluated at runtime via embedded script engine, while maintaining static state machine structure.

- **Static Structure**: States, events, transitions compiled to C++ enums and switch statements
- **Dynamic Expressions**: Conditionals, guards, assignments evaluated via JSEngine or LuaEngine
- **Established at the start**: a session is made once, at the start (create it, load the shared library, bind the system variables), before any state is entered; a session that cannot be established refuses the start and the host is told the step that failed (docs/adr/0096). Every backend holds this: Rust, C++, Go, Kotlin, Python, Swift and C11
- **Zero Duplication**: Expression evaluation helpers shared between engines

**Detection**: Code generator automatically detects ECMAScript features:
- `typeof` operator, `_event` system variable, `In()` predicate → triggers hybrid generation

### Final-State Predicates — structural vs. session-ended

Two different W3C SCXML questions live at two different layers, and every backend draws the line in the same place.

| Predicate | Layer | Returns true when... | W3C reference | Used by |
|-----------|-------|---------------------|---------------|---------|
| `StatePolicy::isFinalState(s)` | Policy (generated) | `s` is a `<final>` element — including a region-level `<final>` nested inside a `<parallel>` or a compound state | Appendix D `isFinalState` — a structural question | `done.state.<parent>` emission, parallel-region completion checks |
| `isInFinalState()` | Engine | `currentState_` is a `<final>` **and** has no parent, i.e. its parent is the `<scxml>` element | §3.7 / §6.4 "this session has ended" | `tick()` short-circuit, `processEventQueues()` drain bail-out, `runUntilCompletion()`, `done.invoke` propagation |

**Why the parent check is load-bearing.** Appendix D `enterStates` sets `running = false` for a `<final>` only when `isSCXMLElement(s.parent)`; a nested one queues `done.state.<parent>` and the machine carries on. So when a `<parallel>` region reaches its regional `<final>` ahead of its siblings, `currentState_` transitions to that regional-final leaf while the `<parallel>` itself is still awaiting the other regions. A polling guard keyed on the bare structural predicate would misread this as "machine done" and skip the scheduler pump — starving any `<send delay="…">` scheduled elsewhere in the still-running configuration, including the §16.5 L3500 barrier timer that arms on **first** region completion.

**Do not add a second engine-level predicate.** The engine previously carried both `isInFinalState()` (structural) and `isGlobalFinalState()` (parent-checked). Nothing consumed the structural one — the policy already answers that question — while `runUntilCompletion()` bound to it by name and reported completion for a machine still resting in a nested `<final>`. The two names differed by a word that does not say which is which, and the Rust and Go engines reproduced the same defect by porting the name. One engine predicate, named `isInFinalState` across all six backends, meaning "this session has ended". Pinned by `integration_resources/nested_final_not_terminal/`.

### Static History States

W3C SCXML 3.11 history states implemented as hybrid: static structure with runtime history variables.

- **Recording on Exit**: `std::optional<State>` captures active state when exiting compound state
- **Restoration on Transition**: Check recorded value or follow default `<transition>`
- **Zero Overhead When Unused**: Optional variables only allocated when recorded
- Types: shallow (direct children) and deep (nested descendants)

### Invoke Strategy

| Invoke Pattern | Approach | Memory |
|----------------|----------|--------|
| `<invoke src="child.scxml"/>` | Both parent and child AOT | ~300 bytes |
| `<invoke><content><scxml>...</scxml></content></invoke>` | Both parent and child AOT | ~300 bytes |
| `<invoke contentExpr="expr"/>` | AOT parent + Interpreter child | ~100KB |
| `<invoke srcexpr="pathVar"/>` | Interpreter only | ~200KB |

**In-line children** (`<content><scxml>`, and a standard statechart named by `sce:std/...`):
the parser carries the child's document on its `<invoke>`, and the parent's machine names the
child's machine (`<parent>__sce_synth_invoke__<id>`, SCE_MESH.md §9.6.6), so a route that writes
the parent writes the child, at every depth, beside it. A child a deploy places on another
partition (SCE_MESH.md §9.6.6 rule 3) is the one exception: the parent reaches it through the
transport and names no file of it, so the parent's run writes its document and the run of its
partition writes its machine, each file with one producer
(`ScxmlInvokeInfo::carries_a_child_written_with_its_parent`). What that child carries in turn is
the run of its partition's to write, documents and machines alike
(`SCXMLModel::carried_documents_written`): the parent's run holds every carried document in memory
while its deploy reads them, and writes, once the deploy has said which children it placed, only
the ones it owns. The plan of the parent
(`sce-codegen --plan --plan-children`) plans that run too, `--deploy` and all, from the document
the parent's run would write, so a build declares it from the generator's answer as it declares
a child generated in its parent's process. The child is prepared once, by
`sce_build::carried_children` (analysed, given the host's declarations, bound to the run's
digest, and named where its author wrote it: `<document>#<invoke path>` in its `// From:`, and the
document's rows and `scxml_invoke_path` in the sourcemap, `sce_build::CarriedOrigin`), and emitted by `sce_build::emit_carried_children` (its artifacts, placed in the parent's
package): `generate`, `check` (which renders and writes nothing), the library entry points and
the document-set compile `orchestrate` calls all go through it, so a child is one machine
whichever route wrote it. `generate-w3c` takes the same prepared child and renders it through its
own backend, as it renders each fixture, because the suite packages every machine of a test
itself. A child the generator cannot generate is never left out, since its parent would name a
file nobody wrote: `analyzer::can_generate_static`, the gate every route asks of a document, asks
it of every child the document carries (`analyzer::can_generate_carried_children`), and refuses
the document with the child's own record, placed on the row its author wrote. One mechanism
places every record about a carried child, at every depth: the child's positions
(`model::AuthoredPositions`), which lead through the text of every machine above it and every
expansion of the document to the authored row, and put a refusal of the whole child on its root
element. Its parse refusal, its gate refusal, its declared function's findings, the refusal of
its digest or its host's declaration, and a backend's refusal to render it all leave through it
(`sce_build::CarriedOrigin::place`). Until placed, a record names the child by the label it was
parsed under, `<document>#<invoke path>` with the document as the caller named it (a standard
statechart: its library name), never a `<parent>__sce_synth_invoke__<id>.scxml` nobody wrote.
`generate-w3c`
skips such a fixture as it skips one whose own document cannot be generated, and stands no stub
in for any child of a fixture. The two library entry points that return one machine's source
(`compile_scxml_to_string`, `compile_from_string`, and their typed forms) have no place for the
child's file, so they refuse a document carrying a child with `generate/inline-child-unreturnable`
on its `<invoke>`, naming the entry that returns every file (`compile_scxml_lang`,
`compile_from_string_lang`).

**Hybrid Invoke** (`contentExpr`):
- AOT parent evaluates expression via JSEngine/LuaEngine
- Creates Interpreter child at runtime via `StateMachine::createFromSCXMLString()`
- ~50% memory reduction vs all-Interpreter (~100KB vs ~200KB)
- `done.invoke` event routing via completion callback

### Invoke Template Architecture (Cross-Backend)

Invoke lifecycle methods are extracted into dedicated templates in C++, Rust, and Go, while Kotlin uses a different pattern leveraging runtime lambda closures:

| Aspect | C++ | Rust | Kotlin | Go |
|--------|-----|------|--------|-----|
| Template | `invoke_methods.jinja2` | `rust/invoke_methods.rs.jinja2` | Inline in `entry_exit_actions.kt.jinja2` |
| Dispatch | Template-generated state switch | Template-generated match arms | Runtime `deferInvoke()` lambda closures |
| Lifecycle methods | `executePendingInvokes()`, `tickChildren()`, `forwardToAutoforwardChildren()`, `executeFinalizeForChildEvent()` | `do_execute_pending_invokes()`, `do_tick_children()`, `do_forward_to_autoforward_children()`, `do_execute_finalize_for_child_event()` | `StateMachineEngine` base class (runtime) |

**Why Kotlin differs**: Kotlin's first-class functions allow the invoke lifecycle to be handled at runtime via `deferInvoke(state, id) { ... }` closures. The `StateMachineEngine<S, E>` base class provides `executePendingInvokes()`, `cancelInvoke()`, `startInvoke()` etc. as runtime methods. This is intentionally different from C++/Rust where template-generated state-switch dispatch is required for compile-time type safety.

---

## Scripting Engine Architecture

⚠ **This section describes the present state, and Key Principle 9 (ADR 0003) is the decision to shrink it.** What follows is how SCE routes expressions it does not lower ahead of time; it is not the destination. Every cause in `script_engine_causes` that can be decided at build time is to move into the compiler — static `<param>` literals already did, and native `cpp:` / `kt:` conditions never raised a cause at all — leaving the engine for what genuinely exists only at run time. Read this section as the debt being worked down, not as the shape the pipeline is meant to keep.

### Dual Engine Support

The C++ backend emits the author's ECMAScript verbatim — a generated state
machine calls `safeEvaluateGuard(engine, session, "turns + 1 >= max_turns")`
— and the Interpreter does the same. So for C++, the selected engine *is* the
semantics of `datamodel="ecmascript"`, and the two selections are not
interchangeable.

| Engine | Standard | Selection | W3C IRP | ECMA-262 (`tests/ecmascript/ecma262_semantics.json`) |
|--------|----------|-----------|---------|------|
| QuickJS | ECMAScript 2020 | `SCE_SCRIPT_ENGINE=quickjs` (default) | 202/202 | **121/121** |
| Lua 5.4 | Lua 5.4 + ECMAScript compat | `SCE_SCRIPT_ENGINE=lua` | 202/202 | **121/121** |

⚠ **The Lua row is about the RUNTIME REWRITER, and since 2026-08-29 that is no
longer everything the `lua` selection runs.** `sce_add_state_machine` now
derives `--script-engine lua` for a `-DSCE_SCRIPT_ENGINE=lua` tree, so
**generated C++ in such a tree is lowered at build time and answers 121/121** —
it never reaches the rewriter. What still does is the **Interpreter**, which has
no build step, and any artifact generated with `--script-engine ecmascript`
explicitly. So read this row as the score for those, not for a C++ AOT build.

⚠⚠ **And since later the same day the rewriter is no longer everything THAT
path runs either.** The owner decided to link `sce-build`'s frontend into the
engine, so `LuaEngine::loweredTextOf` offers the author's ECMAScript to the
frontend's parser before the rewrite and falls back only when it refuses. The
scope it asked against was empty, which selects exactly the CLOSED expressions
— those naming no variable — so the row moved 75 → 86 without the rewriter
being touched.

⚠⚠⚠ **Then the scope stopped being empty, and the row moved again — 86 → 97.**
A `LuaEngine` session owns a `LoweringScope` and tells it what the session
holds: one `declare` per variable `setVariable` creates, one `declare_chunk`
per ECMAScript `<script>` that ran. An expression naming a declared variable is
therefore parsed rather than rewritten, so `a && b` yields its left operand and
`a == null` equates null with undefined. The rewriter was not touched for this
either — what changed is how much of the table it is still asked.

⚠⚠⚠⚠ **97 → 98, and `tests/ecmascript/lua_engine_divergences.json` is now
EMPTY.** The last case was not an expression: it diverged in a statement
sequence, which reaches the engine through `loweredScriptOf`. That path now
asks `sce_lower_script`, so `continue` reaches a real Lua label instead of the
rewriter's `_ = continue`.
**An empty list was not a retired rewriter**, and this cell still scores the
121-case shared table rather than every program a consumer can write.
Retirement was the separate claim, and it now has the separate witness it
needed: the seam doc's `retire-rewriter` row sweeps every tracked C++ file
for anything that reaches `EcmaScriptToLuaTransformer` and finds none — the
unit itself has since been deleted, so there is nothing left to reach. What
the frontend refuses is refused (§scxml-5.9.1); nothing answers it instead.

⚠ **This cell was the DIRECT route only, until the same day closed the other
one.** The engine reached through a generated `--script-engine ecmascript`
document is measured separately by `LoweredEcma262`, and it reported
`source-wrong=14` while this cell read 98/98. The gap was one entry point, not
one more path: a `<assign>` whose location is not a bare identifier was run as a
SCRIPT (`AssignmentExecutionHelper`'s complex path then; every `<assign>` runs
as one statement through `IScriptEngine::assign` now), and the seam was on
`loweredTextOf` only — so `5 ^ 3` came back 125, Lua's exponentiation. Putting
the seam on `loweredScriptOf` took that census to `source-wrong=0`. Ask the
lane's census line rather than this cell for the document route; it prints on
every run.
A second row for the lowered path is deliberately absent: it would be a cell
about an artifact shape rather than an engine, and this table is what a consumer
reads when choosing an ENGINE. `LoweredEcma262` is where the lowered path's
score lives, and it prints it on every green run.

The ECMA-262 column is derived, not typed. Its denominator is the length of
that table and the Lua row's numerator is that length minus the entries in
`tests/ecmascript/lua_engine_divergences.json` **declared on the
`runtime-rewriter` path**, which is the route this row's consumer takes: C++
codegen hands the engine the author's ECMAScript unless the run asked for
`--script-engine lua`. That list is what `ecmascript_semantics_test` holds the
`lua` selection to in both directions — an undeclared disagreement and a
declared one that has been repaired are both red.

Each entry's `diverges_on` names the paths, because there are two routes into
the same engine and they fail differently. The other one,
`build-time-lowering`, is `sce-build`'s frontend having emitted Lua already,
and `LoweredEcma262` is its contract — also both ways, which is what lets the
list empty rather than only grow. A cell for that path is deliberately absent
from this table: it would be a score for an artifact this repository does not
yet emit by default, and the row a consumer reads must describe the engine they
would actually get.

`sce-build/tests/ecma262_scoreboard_contract.rs` re-derives these two cells,
because the column had been typed once: it read **58/58** and **32/58** after
the shared table had grown to 98 cases, so both engines were being scored out
of a denominator that no longer existed.

The W3C column and the ECMA-262 column measure different things, and the gap
between them is why the second column exists. The IRP suite never writes
`0 && x`, `-7 % 3`, `1 == '1'` or a computed array index, so a full green
there says nothing about whether expressions mean what the language says they
mean. Selecting `lua` answers a whole class of them wrong — silently, with the
whole IRP suite passing — and the divergence list beside the table names every
one of them with the ECMA-262 clause it breaks. The count is whatever that
list holds; this paragraph deliberately does not repeat it, because the number
it used to carry ("26 of 58", measured 2026-08-14) outlived two growths of the
table.

**ScriptEngineProvider**: Compile-time engine selection via `SCE_SCRIPT_ENGINE` CMake option. Provides `IScriptEngine` interface for engine-agnostic consumers.

### EcmaScriptToLuaTransformer — DELETED, on BOTH backends

**It is gone: header, source, and the benchmark that priced its retirement.**
`LuaEngine` lowers the author's ECMAScript with `sce-build`'s frontend
(`LoweringScope` → `SceLowering.h`) and refuses what that frontend refuses;
the seam doc's `retire-rewriter` row is the gate that holds the tree to it,
and `sce-build/tests/mutations/the_rewriter_is_retired_not_merely_second.cases`
puts a caller back and requires the row to go red. The sweep reads every
tracked C++ file rather than the engine's own directories, because a directory
boundary does not exempt what lies outside it — it hides it; there is now no
exemption of any shape, since nothing may reach a unit that is not there.

⚠ **The name existed TWICE, and the second one left a day later.** The Kotlin
backend carried its own 1175-line port
(`backends/kotlin/lua/.../EcmaScriptToLuaTransformer.kt`), on its own path,
behind its own four call sites. It is deleted too:
`com.sce.scripting.lua.LuaScriptEngine` reaches the same frontend through the
same C surface (`lowering_jni.cpp` → `SceLowering.h`) and refuses what it
refuses. Its witness is a SEPARATE row, `kotlin-retire-rewriter`, over a
separate population of every tracked Kotlin file — one sweep over both
backends would have reported the Kotlin half retired from the day C++ deleted
its own, four rounds before any Kotlin file stopped reaching it. What the two
retirements do share is the shape of the seam: one branch that asks the
language, the frontend behind it, and a refusal behind that.

⚠ **Deleting it deleted the sweep's control, and that is worth knowing before
touching this row.** The unit's own files used to be the proof that the
predicate could still see the name at all; "no file names it" is otherwise
what a sweep answers when it read nothing. What replaces them is the prose —
the comments in this file, in `LuaEngine`, in the engine suites — which the
check requires to stay above a floor. Deleting that history is allowed and
turns the row red on purpose, because it takes the last evidence that the
sweep reads.

Why it was retired: it rewrote expression *text* rather than parsing it, so
the answers it got wrong were wrong by construction rather than by omission —
`0 && x` read as Lua truthiness, `-7 % 3` as Lua's flooring remainder,
`5 ^ 3` as Lua's exponentiation. Every entry
`tests/ecmascript/lua_engine_divergences.json` ever held was one of those, and
the list is empty because the parsing counterpart the other five backends
already used is now reachable at run time too.

What it did, while it did it — ECMAScript in W3C SCXML `datamodel="ecmascript"`
bridged to Lua evaluation:
- Operator translation: `===`→`==`, `!==`→`~=`, `!`→`not`, `&&`→`and`, `||`→`or`
- `typeof` operator, `null`/`undefined` handling, increment/decrement operators
- Object literals, array indexing (0-based JS → 1-based Lua), ternary operator
- Math builtins: `Math.sqrt`→`math.sqrt`, `Math.pow(a,b)`→`(a)^(b)`, `Math.PI`→`math.pi`
- For-in loops: `for (var k in obj) {...}` → `for k, _ in pairs(obj) do ... end`
- Three-layer expression cache + regex elimination for performance:
  - **Layer 1**: Transformer caches JS→Lua results
  - **Layer 2**: LuaSessionContext caches compiled Lua bytecode (registry refs)
  - **Layer 3**: Per-session direct expression→chunk ref mapping (skips Layer 1+2 on repeat)

### ECMAScript Semantics (Single Source of Truth)

`sce/include/scripting/ecma_semantics.lua` — the ECMAScript operators Lua
does not share, defined once and loaded by every engine:

| Operator | Why Lua's own is not it |
|----------|------------------------|
| `+` | concatenates when either operand is a string, adds otherwise |
| `==` / `!=` | compare across types after coercion; Lua's `==` is `===` |
| `%` | ECMAScript truncates toward zero, Lua floors |
| `& \| ^ ~ << >> >>>` | operate on ToInt32 of the operands, not on integers |
| `obj[k]` | an Array is stored one-based, an ECMAScript index is zero-based |

| Backend | Embedding Mechanism | When |
|---------|-------------------|------|
| C++ | CMake `EmbedText.cmake` → `ecma_semantics_lua.h` | Compile-time |
| Rust | `include_str!` in `sce-rust-lua` | Compile-time |
| Kotlin | Gradle `copyEcmaSemantics` → `/scripting/ecma_semantics.lua` | Runtime (lazy) |
| Go | `//go:embed ecma_semantics.lua` in `backends/go/lua/` | Compile-time |
| Python | read from the repository path | Runtime |
| C11 | emitted into the generated engine bootstrap by codegen | Generation-time |

The file is written to Lua 5.2 rules — go-lua has no bitwise operators and
no `string.match`/`string.gsub` — and carries no file-local functions,
because the C11 embed splits it across several `luaL_dostring` calls to stay
under the C99 string-literal limit. `sce-build/tests/shared_lua_assets.rs`
fails if the Go copy drifts or an engine stops loading it.

The producer is `sce-build/src/ecmascript/` — the ECMAScript parser and Lua
emitter that replaced a 25-pass string rewriter whose entry point could not
fail. Do NOT reintroduce per-engine copies of these operators.

### JSON Builtins (Single Source of Truth)

`sce/include/scripting/json_builtins.lua` — canonical `JSON.stringify()` / `JSON.parse()` implementation shared across every backend:

| Backend | Embedding Mechanism | When |
|---------|-------------------|------|
| C++ | CMake `EmbedText.cmake` → `json_builtins_lua.h` string literal | Compile-time |
| Rust | `include_str!("../../../../sce/include/scripting/json_builtins.lua")` | Compile-time |
| Kotlin | Gradle `copyJsonBuiltins` → classpath resource `/scripting/json_builtins.lua` | Runtime (lazy) |
| Go | `//go:embed json_builtins.lua` in `backends/go/lua/` | Compile-time |
| Python | read from the repository path, when the file is present | Runtime |
| C11 | emitted into the generated engine bootstrap by codegen | Generation-time |

Do NOT duplicate JSON logic in backend-specific code. All six backends load the same file.

### JSON Text (Single Source of Truth)

Amended by: ADR 0163 (D13; step 3 of its order of work): every Rust writer delegates to the one crate `sce-json-text`.

A string written into JSON text is written one way on every engine, so the
same value is the same bytes whichever engine — or which peer over Mesh —
wrote it:

| Character | Written as |
|-----------|-----------|
| `"` `\` | `\"` `\\` |
| U+0008 U+000C U+000A U+000D U+0009 | `\b` `\f` `\n` `\r` `\t` |
| every other U+0000–U+001F | `\u00xx`, lowercase hex |
| everything else (U+007F, all non-ASCII) | as it is, in UTF-8 |

It is the form nlohmann's writer produces, which the C++ core already used for
script values and `error.communication` data. RFC 8259 allows other spellings;
SCE allows this one. Measured 2026-09-28, eleven hand-written escapers across
six engines agreed on none of the control characters, five passed U+0001 raw —
which is not JSON — and no test pinned any of them.

`tests/json_text/string_escape.json` holds the cases, and every writer reads it
with its own engine's JSON parser:

| Engine | Writer | Reader of the table |
|--------|--------|---------------------|
| C++ | `SCE::JsonText` (`sce/include/common/JsonText.h`) — `DoneDataHelper`, `HttpEventTarget`, `EventPayloadFields` | `tests/common/JsonTextTest.cpp` |
| Lua (all engines) | `JSON.stringify` in `json_builtins.lua` | `tests/common/JsonTextTest.cpp`, through the engine this build selected |
| Rust | `sce_json_text::write_escaped` / `write_quoted` (the crate `sce-json-text`, `no_std` with no heap), which every Rust writer delegates to: `json::push_escaped` / `json::quote`, and `escape_json_string` through them | `backends/rust/json-text/tests/a_text_is_escaped_as_every_engine_escapes_it.rs`; `backends/rust/runtime/src/json.rs` |
| Go | `EscapeJSONString`; `PayloadJSON` writes its strings with it | `backends/go/runtime/json_text_test.go` |
| Python | `_json_string`; `json.dumps(..., separators=(",", ":"), ensure_ascii=False)` | `backends/python/tests/json_text/test_string_escape.py` |
| C11 | `sce_payload_quote_span` | `backends/c/tests/unit/json_text_test.c` |
| Kotlin | `Json.quote` | `backends/kotlin/tests/.../runtime/JsonTextTest.kt` |
| codegen | the `escape_json_string` filter | `sce-build/crates/emit/src/filters.rs` |

Do NOT write a new escaper; call the engine's writer above.

### JSON Text Depth (One Bound)

A JSON text is read to 64 containers, one inside another, by every reader of
every runtime, and refused as the next one opens (docs/adr/0087, "Amendment
(2026-12-25)"). The reader holds the bound, so no caller checks for it and no
value deeper than it exists to be dropped, copied or written by recursion. The
number is `sce_json_text::MAX_DEPTH`, which the Rust runtime's reader refuses
by (`json::MAX_DEPTH`) and the generator reads too (`forge::json_depth`), to
refuse a type whose values nest past it; each other runtime names its own, and
the shared cases at the bound and one past it hold them to one:

| Engine | Bound | Reader |
|--------|-------|--------|
| Rust | `json::MAX_DEPTH` | `json::parse`; `json::parse_around` for a text that stands inside another (a checkpoint, a trace) |
| Kotlin | `Json.MAX_DEPTH` | `Json.parse` |
| Swift | `jsonMaxDepth` | `parseJSON` |
| Go | `JSONMaxDepth` | `ParseJSON`, `ParseJSONAround` |
| Python | `JSON_MAX_DEPTH` | `parse_json`, `parse_json_around` |
| C++ | `SCE::JsonText::MAX_DEPTH` | `Saved::parseJson`, `Saved::parseJsonAround`; `EventPayloadFields::decode` and `JsonUtils` scan before their library reads |
| C11 | `SCE_JSON_MAX_DEPTH` (`sce/text.h`) | `sce_json_parse`, `sce_payload_decode` |
| Interpreter | `JSON_MAX_DEPTH` (`sce_static.js`) | `parseText`, `dataTooDeep` |
| Lua (all engines) | `JSON._MAX_DEPTH` | `JSON._parse_document` in `json_builtins.lua` |

A library's own reader is asked nothing past the bound: a scan of the text's
brackets (`lift_too_deep` and its siblings) comes first. The cases are in
`tests/json_text/payload_refusal.json` for a delivery an event schema types and in
`tests/ecmascript/event_data_readings.json` for one a script engine binds.

Two more crossings hold the number (docs/adr/0246), each in the one place every
value passes:

| Engine | An author's `JSON.parse` | A value that leaves the engine |
|--------|--------------------------|--------------------------------|
| QuickJS, C++ | `JSEngine` puts a scanning `parse` in each new session: `RangeError` | `JSEngine::quickJSToJSValue` |
| QuickJS, Kotlin | the JNI bridge, the same | `StateMachineEngine.carriedOut` |
| Rhino | `RhinoScriptEngine`, the same | `StateMachineEngine.carriedOut` |
| Lua, C++ | `JSON._parse_document` | `LuaEngine::luaToScriptValue` |
| Lua, Kotlin | `JSON._parse_document` | `LuaScriptEngine.luaToKotlin` |
| Lua, Rust / Go / Python | `JSON._parse_document` | `copied_out` / `luaToGo` / `_lua_to_script_value` |
| Lua, C11 and Swift | `JSON._parse_document` | `JSON._carried_out`, which the generated chunk asks before `JSON.stringify` writes the value |

A value past it fails the evaluation that gave it, which the document meets as
`error.execution`. Do NOT add a second way for a value to leave an engine: a new
element that reads one takes the crossing its engine has above.
`integration_resources/send_param_payload` (`depthPhase`) asks it of every channel.

### JSON Number Text (Single Source of Truth)

Amended by: ADR 0163 (D9 and D13; step 3 of its order of work): every Rust writer delegates to the one crate `sce-json-text`, which writes a `float32` from its own shortest digits (`write_f32`), as C11's `sce_number_text_float32` does; `tests/json_text/float32_text.json` holds the cases, and the payload writers move onto them in step 4.
Amended by: ADR 0162 (D9): a decimal is its canonical text, a JSON string and never a number.

A finite 64-bit float written into JSON text, or into the text of an untyped
`<param>`, is written the way ECMAScript's Number::toString writes it in radix
10 (ECMA-262), so the same value is the same bytes whichever engine — or which
peer over Mesh — wrote it:

| Rule | Example |
|------|---------|
| the fewest digits that read back as the same double; of that many, the nearest to the value | `0.1`, not `0.10000000000000001` |
| decimal notation when `1e-6 <= \|x\| < 1e21`, otherwise `d[.ddd]e[+-]n` | `1e21`, `1.5e-7`, `0.000001` |
| a whole value has no fraction, and no integer type is in between | `5`, not `5.0`; `9223372036854775808` for 2^63 |
| either zero is `0` | `-0` is `0` |
| a value that is not finite is `null` in JSON, and `NaN` / `Infinity` / `-Infinity` in the text of an untyped `<param>` | |

The nearest decimal of the fewest digits is not always one that reads back.
Below a power of two the neighbouring double is half as far, so the nearest
decimal can fall outside the interval that reads as the value while the one
unit above it lies inside: 2^-44 is `5.6843418860808014...e-14`, which reads
back as `5.684341886080802e-14` and not as `...801e-14`. An engine that
rounds to a precision and then checks it writes seventeen digits there.

Measured 2026-10-04, the engines disagreed on the same value. The C++ payload
writer used `%.17g` (`0.1` came out as `0.10000000000000001`), the C++ result
text used the stream's default precision (pi came out as `3.14159`), Kotlin
used `Double.toString` (`1.0E21`, `5.0`), Rust and Go wrote `1e21` as twenty-two
digits and `1e-7` as `0.0000001`, and a whole double went through an `int64`
cast, which is wrong above 2^63. Nothing pinned any of them.

`tests/json_text/real_text.json` holds the cases (each value is its IEEE 754
bits, so no engine's float parser is the one deciding), checked against Node's
`String(x)` and `JSON.stringify`, and every writer is held to it:

| Engine | Writer | Reader of the table |
|--------|--------|---------------------|
| C++ | `SCE::JsonText::numberText` (`sce/include/common/JsonText.h`) — `JsonUtils::toCompactString`, `ScriptResultUtils`, `EventPayloadFields::field` | `tests/common/JsonTextTest.cpp` |
| Lua (all engines) | `JSON._number_text` in `json_builtins.lua`: the first `%e` precision that `tonumber` reads back, or the decimal one unit above it | `tests/common/JsonTextTest.cpp`, through the C++ build's Lua engine |
| Rust | `sce_json_text::write_f64` (the crate `sce-json-text`), which `json::number_text` delegates to; `script_value_to_json` and `script_value_to_wire_string` use it | `backends/rust/json-text/tests/a_float64_is_printed_as_ecmascript_prints_it.rs`; `backends/rust/runtime/src/helpers/event_data.rs` |
| Go | `NumberText` (`number_text.go`); `ScriptValueToJSON`, `ToWireString`, `PayloadJSON` use it | `backends/go/runtime/json_text_test.go` |
| Python | `sce_runtime.number_text.number_text`; `ScriptValue.to_json_literal` and its wire text use it, and a generated machine writes `_event.data` through them | `backends/python/tests/json_text/test_real_text.py` |
| Kotlin | `Json.numberText` over `shortestDigits` (`expect`, `BigDecimal` on the JVM); `valueToJson`, `valueToWireString`, `EventPayload.literal` use it | `backends/kotlin/tests/.../runtime/RealTextTest.kt` |
| C11 | `sce_number_text` (`sce/number_text.h`, in the runtime's include directory so a machine with no `sce-static` datamodel reaches it): the typed payload a machine writes into an event's `data`, and in a `sce-static` machine the pair and the request's param text (`sce/c/forge/wire.h`); a script-engine machine's own values go through `JSON.stringify` of the shared Lua above | `backends/c/tests/unit/json_text_test.c`; `test_event_schema_real.c` for the payload's text; `test_static_host_params.c` for a machine's wire; the Lua half, loaded in chunks as C11 loads it, by `sce-build/tests/shared_lua_assets.rs` |

A 64-bit integer (`int64`, `uint64`) is not written as a JSON number at all: it
crosses as the text of its digits, a JSON string (`"9007199254740993"`), in a
`<param>`, a `<donedata>` pair, the `data` a typed `raise<Event>` writes and the
record a host completes a typed `<invoke>` with (`sce:result`; the generated
record's `wire()` of each backend, which share the spelling an inject seam
writes a payload field with). A
reader that takes a JSON number through a double carries one past 2^53 - 1 with
its low bits wrong and no error, so no number could be written for it that every
engine reads alike. A typed field of those widths is read from the digits, or from
a JSON number whose magnitude is at most 2^53 - 1; a number past that, digits that
are not canonical (`"007"`, `"-0"`, `"+3"`), a minus sign on an unsigned field and
a value past the width are refused on every engine. `scenarios/static_wire_wide.json`
holds all of it, and `backends/rust/runtime/tests/a_64_bit_payload_field_is_read_from_the_text_of_its_digits.rs`
the reader.

A decimal (`decimal(P, S)`, docs/adr/0162, D9) is not written as a JSON number
either, for the same reason: it crosses as its canonical text, a JSON string with
every digit its scale names (`"2.50"` of a `decimal(9, 2)`), in each of those
places and in the saved state. One module writes that text and reads it, and takes
no other spelling and no JSON number: `sce_decimal::text`, on Rust, the one
backend that holds a decimal. `backends/rust/decimal/tests/a_decimal_has_one_canonical_text.rs`
and `backends/rust/runtime/tests/a_decimal_payload_field_is_read_from_its_canonical_text.rs`
hold it.

A number of a JSON value whose shape no document knows (`json_object`,
docs/adr/0163, "Amendment (2026-12-25)") is no float, and goes through none: it
is written by the digits of its exact decimal value, all of them, in the
placement of the table above, so `9007199254740993` is `9007199254740993`,
`1.0` is `1` and `10e399` is `1e+400`. One module reads such a value and writes
that text, on Rust alone so far: `sce_json_text::object` (the crate
`sce-json-text`), whose placement is the float writers' own.
`tests/json_text/json_object.json` holds the cases, read by
`backends/rust/json-text/tests/a_json_object_is_held_as_its_one_canonical_text.rs`
and, on every way a value comes in, by
`backends/rust/runtime/tests/a_json_object_of_no_schema_is_read_one_way.rs`.
What one of its members reads as, and whether it holds the members of another,
is `tests/json_text/json_object_members.json`, which the reader's test and the
operators of the formal model (`docs/formal/JsonObjectLaws.tla`) both answer.

What the contract does not fix:

- A `float32` is written as its platform spells it; only the 64-bit form is pinned.
- A real held in a saved machine's state (Rust `saved_real!` in `saved_state.rs`, Kotlin `SavedState.kt`) is written with the platform's own round-trip form and is read back by the same backend.
- A value shown to a person (a log line, a debug message, `getValueAsString`) is not wire text and keeps its engine's spelling.
- A script engine's own `JSON.stringify` is not a writer of SCE's wire text. The C++ test still holds the engine this build selected to the table, with one measured exception: QuickJS writes 2^-44 as `5.6843418860808015e-14`, and a power of two it writes with one digit more is accepted when that text reads back as the same value.

Do NOT write a new float spelling, and do NOT cast a double to an integer type
to drop its fraction; call the engine's writer above.

### JSON Object Key Order (Single Source of Truth)

The members of a JSON object written into `_event.data` come in one order on
every engine: ascending by the key's UTF-8 bytes — which is ascending by
Unicode code point — at every depth. RFC 8259 leaves the order open and SCE
closes it, so the same `<send>` is the same bytes whichever engine wrote it,
and a saved machine's `event_data` (held as text) reads the same on every
backend. An array keeps its order; only an object's members are sorted. A
`<param>` name that repeats collects its values, in document order, into one
array (W3C SCXML test178).

| Order is | Example |
|----------|---------|
| by bytes, not by number | `10` before `2` before `9` |
| by bytes, not by case | `B` before `a` |
| by code point, not by UTF-16 unit | U+FF5E before U+1F600 (UTF-16 would put the surrogate pair first) |

Measured 2026-10-02, the Kotlin writer kept the order a document declared its
`<param>`s in while the C++, Rust, Go and Python writers sorted them, and
nothing pinned either: a document that declared `b` before `a` wrote
`{"b":..,"a":..}` on one backend and `{"a":..,"b":..}` on the rest. A value a
script engine keeps to itself (a QuickJS object) is written by that engine's
`JSON.stringify`, which orders integer-like keys first whatever the text; the
Kotlin runtime reads that text back and writes it again in this order.

`tests/json_text/object_key_order.json` holds the cases, and every writer is
held to it:

| Engine | Writer | Reader of the table |
|--------|--------|---------------------|
| C++ | `EventDataHelper::buildJsonFromTypedParams` (nlohmann's `json`, a sorted map); a typed record and list, `EventPayloadFields::record` and `list` (`common/EventPayloadLift.h`) | `tests/common/JsonTextTest.cpp` |
| Rust | `helpers::event_data::build_json_from_typed_params`, `script_value_to_json`; a typed record and list, `event_payload::record_json` and `list_json` | `backends/rust/runtime/src/helpers/event_data.rs`, `backends/rust/runtime/src/event_payload.rs` |
| Go | `BuildJSONFromTypedParams`, `ScriptValueToJSON`; a typed record and list, `RecordJSON` and `ListJSON` | `backends/go/runtime/event_data_key_order_test.go` |
| Python | `ScriptValue.to_json_literal` (no parameter builder yet); a typed record and list, `event_payload.record_json` and `list_json` | `backends/python/tests/json_text/test_object_key_order.py` |
| Kotlin | `buildJsonFromParams`, `valueToJson`, `Json.writeCanonical`; a typed record and list, `EventPayload.recordJson` and `listJson`; order is `Json.compareKeys` | `backends/kotlin/tests/.../runtime/EventDataKeyOrderTest.kt` |
| Swift | a typed record and list, `recordJSON` and `listJSON` (`SceRuntime/EventPayload.swift`) | `backends/swift/runtime/Tests/SceRuntimeTests/JsonTests.swift` |
| C11 | a script-engine machine reads a payload (`sce_payload_*`) and writes no parameter object; a `sce-static` machine writes a flat object of scalars through `sce_forge_wire_pair` (`sce/c/forge/wire.h`), whose pairs the generator lists sorted by name once, since a pair a failed value leaves out leaves the others' order as it was. A name that repeats is one array: the generator lists a name's pairs together in document order and the writer turns the second value of a key into the array it joins. A typed record or list inside a value is opened and closed at any depth (`sce_forge_wire_pair_open`, `_member_open`, `_element_open`, `sce_forge_wire_close`), and the generator lists a record's members sorted by name the same way | `sce-build/tests/a_c_machines_event_data_follows_the_shared_key_order.rs` (the table's flat cases, read from the generated source) and `backends/c/tests/unit/forge_wire_repeat_test.c` (the table's repeated-name case, written) |

Each typed writer (a record and a list, docs/adr/0086 section 5.3) is held to the
table's cases whose names do not repeat, every object of them written as a record
and every array as a list at every depth: a record holds each field once, and a
name that repeats is a `<send>`'s list of params, which only the parameter writer
collects.

Do NOT write a new object writer in a template or a backend; call the engine's
writer above, so a new engine arrives with the order already decided. A runtime
that has none writes one pair at a time and has its generator fix the order, as C11
does, and is added to the table above with the test that holds it to the cases.

### Durations (Single Source of Truth)

A `<send>` delay is read one way on every engine. W3C SCXML 6.2 names the
grammar — `delay` and the value of `delayexpr` must be a valid CSS2 time — and
SCE reads exactly that:

| Part | Rule |
|------|------|
| surroundings | ASCII whitespace before and after is ignored |
| number | digits with an optional fraction of at least one digit (`2`, `2.5`), or a leading `.` and digits (`.5`); no sign, no exponent |
| unit | `ms` or `s`, either case, directly after the number |
| value | exact decimal microseconds, held at the precision the text states; a digit past the microsecond that is not zero rounds up to the next one; at most 2^63−1 microseconds |

Anything else is not a time: a bare number (`5`), a space before the unit
(`2 s`), `min`/`h`, a negative. A static `delay` that is not one, and a
`delayexpr` value that is not one, are the argument error of W3C SCXML 6.2 —
`error.execution` with the send id, nothing scheduled, and the block ends —
on the Interpreter at run time and on every generated engine, where the build
decides the static case once (`Action::delay_invalid`) and the send refuses it
before evaluating anything. Measured 2026-09-28, nine readers across seven
channels disagreed on eleven of fifteen inputs: a bare `5` was 5000 ms on
three and 5 ms on four, `1min` was a minute on two and 0 elsewhere, `-1s` went
negative on three, and only the C++ reader had a test.

A delay is a minimum (§scxml-6.2: the processor delivers the event no earlier
than the delay), so no reading of one rounds it down. Every reader answers in
microseconds: `0.3ms` is 300, not 0, and `1.0005ms` is 1001. Every engine's
clock counts microseconds too (docs/adr/0134, amended 2026-12-08), so a
deadline is the reading of the turn that armed the send plus the delay's own
microseconds, an integer from the text to the deadline with no rounding and no
floating point between them, and held at the latest instant the clock carries
where the sum would pass it: `0.3ms` is due 300 microseconds after its turn.
Each runtime makes that sum at one place:

| Engine | Where a delay becomes a deadline |
|--------|----------------------------------|
| C++ (AOT) | `SendSchedulingHelper::deadlineUs` |
| Interpreter | `EventSchedulerImpl::scheduleEvent`: its logical clock under `SchedulerMode::MANUAL`, the steady clock otherwise |
| Rust | `helpers::send::delay_ticks_us` (`Engine::sched_now_plus`, the compiled body's `schedule_event_as`) |
| Go | `delayTicksUs` (`Engine.readyAtUs`) |
| Python | the engine's `_now_us + delay_us` at each `Scheduler.schedule` |
| C11 | `sce_clock_deadline` |
| Kotlin | `saturatingAdd(engineElapsedUs(), delayUs)` in `StateMachineEngine` |
| Swift | `delayTicksUs` (`Engine.readyAtUs`) |

A host moves and reads an engine's clock in microseconds (`advance_time_us`,
`now_us`, `time_until_next_scheduled_us`, each spelled by its language's
rule), and in milliseconds, which are derived and never a second clock: a move
of a millisecond is a thousand microseconds, a reading in milliseconds is
rounded down, and the wait until the next deadline is rounded UP, so a host
that sleeps whole milliseconds never wakes before one is due.

A clock source coarser than a microsecond answers in microseconds all the
same: C11's link-time `_sce_clock_now_ms`, a Rust `Hal` that answers only
`now_ticks_ms`, a platform timer. A deadline between two of its steps is
reached at the later one; none rounds down or truncates. A saved state writes
what a delayed send still waits as a wall-clock millisecond (`due`): the wait
is rounded up to the next whole millisecond where it is saved and is a thousand
microseconds each where it is restored, so a restored send is never due before
its delay.

`tests/durations/css2_time.json` holds the cases, and every reader is held to
it:

| Engine | Reader | Reader of the table |
|--------|--------|---------------------|
| C++ (Interpreter and AOT) | `SendSchedulingHelper::parseDelayString` | `tests/common/DurationTest.cpp` |
| Rust | `helpers::send::parse_delay_to_us` | `backends/rust/runtime/src/helpers/send.rs` |
| Rust, a count joined to its unit | `helpers::send::delay_of_count` | `backends/rust/runtime/src/helpers/send.rs` (equal to the reader's answer over `tests/durations/count_unit.json`) |
| Go | `ParseDelayToUs` | `backends/go/runtime/duration_test.go` |
| Python | `sce_runtime.parse_delay_us` | `backends/python/tests/durations/test_css2_time.py` |
| C11 | `sce_parse_delay_us` | `backends/c/tests/unit/duration_test.c` |
| Kotlin | `SendHelper.parseDelayUs` | `backends/kotlin/tests/.../runtime/DurationTest.kt` |
| Swift | `parseDelayToUs` | `backends/swift/runtime/Tests/SceRuntimeTests/SendTests.swift` |
| codegen (static `delay`) | `parser::parse_delay_to_us` | `sce-build/src/parser.rs` |
| codegen (a unit joined to a count) | `forge::delay_count::DelayUnit::after_count` | `sce-build/src/forge/delay_count.rs` (`tests/durations/count_unit.json`) |

Do NOT write a new delay parser; call the engine's reader above. A Rust
machine reads a `delayexpr` of the form `<integer> + '<unit>'` as the integer
times the unit, with no text (docs/adr/0134): that is not a second parser but
the one reader's answer for every text such a join can spell, held equal to it
over every value of every integer type, and the unit table is the reader's own
(`helpers::send::DelayUnit`).

### Document Stem (Single Source of Truth)

A hybrid `<invoke srcexpr>` that declares `sce:candidates` starts the document
its value names (docs/SCE_ACCEPTED_SUBSET.md §2.13), and the value is free to
spell one document many ways: `file:x.scxml`, `./x.scxml`, an absolute path, a
Windows one. So the value, and each declared candidate, is reduced to a STEM,
and the two are compared. One rule reduces both:

| Part | Rule |
|------|------|
| directory | the text after the last `/` or `\` |
| scheme | a leading `file:` is dropped |
| extension | the text from the last `.` is dropped, unless that `.` opens the name (`.hidden` is a name, not an extension) |

A value that names no document (nothing after the last separator) has the
empty stem, which no candidate has. The build derives each candidate's stem
this way, so a value and the candidate it names cannot disagree about the stem —
as they could when the build read it with the platform's `Path::file_stem`,
which does not split on `\` on a Unix host and keeps a `file:` scheme in the
stem.

`tests/document_stem/document_stem.json` holds the cases, and every reader is
held to it:

| Engine | Reader | Reader of the table |
|--------|--------|---------------------|
| codegen (each declared candidate) | `model::document_stem` | `sce-build/tests/a_candidates_stem_is_the_one_every_engine_reads.rs` |
| C++ (Interpreter and AOT) | `SCE::documentStem` | `tests/common/DocumentStemTest.cpp` |
| Rust | `helpers::invoke_processing::document_stem` | `backends/rust/runtime/src/helpers/invoke_processing.rs` |
| Go | `DocumentStem` | `backends/go/runtime/document_stem_test.go` |
| Python | `sce_runtime.document_stem` | `backends/python/tests/document_stem/test_document_stem.py` |
| C11 | `sce_document_stem` | `backends/c/tests/unit/document_stem_test.c` |
| Kotlin | `DocumentStem.of` | `backends/kotlin/tests/.../runtime/DocumentStemTest.kt` |
| Interpreter, lowered document (ECMAScript) | `$SceStatic.candidate` (`sce-build/crates/emit/src/forge/static_js/sce_static.js`) | `tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp` |

The last row is the one reader that is not a runtime's `DocumentStem`: a
`sce-static` document lowered for the Interpreter (docs/SCE_ACCEPTED_SUBSET.md
§2.15) keeps its hybrid `<invoke>` in the script engine's language, and the
Interpreter loads the document the `srcexpr` names at run time, so the
lowered `srcexpr` is a call of the library that reduces the value to its stem
and answers the file name the lowered candidate is written under.

Do NOT write a new stem reader; call the engine's reader above.

### External-Event Budget (Single Source of Truth)

A machine can answer an event by sending itself the next one, with no target,
which puts it on the external queue a host delivers to. Every macrostep of such
a machine ends, so `MAX_MACROSTEP_MICROSTEPS` (§scxml-3.13: Appendix D lets a
macrostep fail to end, and says nothing of a chain of macrosteps) never applies,
and the main event loop takes the next external event whenever the queue is not
empty. A host call that drains it does not return.

Measured 2026-10-02 on the Python runtime through the authoring driver, whose
only bound on such a design was its processor-time limit: it ran 25.5 s and was
judged the machine's doing ("another machine may differ"), when a design that
does this does it on every host. Every engine has the same loop shape and none
had a budget on it; the Python runtime is the first to hold the one below. A
budget on the host's side is not possible, since the loop is inside the engine
call and the host has no point to count from.

**The contract.** It is a ceiling this engine chooses and not a rule of W3C
SCXML, the way `MAX_MACROSTEP_MICROSTEPS` is, and so it has to be visible.

1. **What is counted.** The external events one invocation of the main event
   loop takes from the external queue and processes. The host's own event is
   the first of its invocation, whether the engine queues it first (Rust, Go,
   Kotlin, C, Python) or processes it directly (both C++ engines'
   `processEvent`, which handle the host's event and then run the loop: they
   start with one spent). So `spin` below leaves `links == B - 1`.
2. **The budget `B`.** 10,000 unless the host chooses another, settable at any
   time, and never below one: a value below one, or not a whole number, is
   refused and changes nothing, since a budget that takes no event is a machine
   that cannot run and not a stricter one.
3. **A cut.** When an invocation has taken `B` events and the queue still holds
   one, it stops taking events, leaves the queue exactly as it is, and counts
   the cut. The machine keeps running; the next invocation gets a budget of its
   own and goes on from where this one stopped. An invocation that takes exactly
   `B` and empties the queue refused nothing and counts nothing: a long chain
   that ends is not a runaway.
4. **The unit is the invocation, not the host call.** `send`, `process_event`,
   `step` and `initialize` run the loop once. `tick` and `advance_time` run it
   once per due scheduled entry and once more at the end, each invocation with a
   budget of its own. What is unbounded is a drain that refills itself; a clock
   the host moved is bounded by how far it moved, and a heartbeat every
   millisecond across a long jump must not be refused for taking many entries.
5. **A scheduler that can re-deliver at the instant it is popping.** A
   delivery due at the instant being processed (a `delay` of zero that goes
   through the scheduler rather than straight to the queue) can be re-armed by
   its own handler while the same `tick` or `advance_time` is still popping, and
   a budget on the drain alone never trips, since each pass takes one event. What
   can refill itself is only an entry due AT the clock reading the tick runs
   under: a handler arms relative to that reading, so what it arms is due at the
   reading or after it, and an entry due after it is not popped in this tick (a
   heartbeat across a long jump arms its next beat after the reading). An engine
   whose scheduler can do that bounds the pops of entries due at the reading by
   the same `B`, reset when the reading advances, and counts the cut the same
   way. It counts entries and not pops at a reading because an engine may hold
   ONE reading for the whole tick (Rust, Go): a jump over eight earlier instants
   pops eight entries at it, each due before it, and there are only as many of
   those as were armed when the tick began, so they are never the runaway and
   must not be cut by a small `B`. An engine that delivers a zero delay straight
   to the queue (Python, the C++ Interpreter) is already bounded by item 1, and one whose positive
   delays are dated after the instant being processed cannot re-arm into it.
6. **The default's basis.** 10,000 is above the longest invocation measured
   (6 external events, over every design the authoring suite plays) by three
   orders of magnitude, and is a margin and not a proof: the W3C corpus was
   measured on no engine. An engine that adopts the budget runs its own W3C
   lane under it before it lands, and a test that needs more fails there, which
   is the guard.
7. **A jump of a host-owned clock is one late tick, not a replay of the instants
   it jumped.** `advance_time(ms)` sets the reading `ms` later and ticks, so the
   entries due at or before the new reading are popped under that one reading
   (item 5), and what their handlers arm is dated from it. It is therefore NOT
   splitting-invariant: `advance_time(1000)` over a heartbeat that re-arms
   itself every 100 ms pops the beat armed before the jump and arms the next
   for 1100, where ten `advance_time(100)` pops ten beats. That is deliberate,
   and is what a machine on a real clock does when its host stalls and the next
   tick arrives late: one tick under the late reading. A simulation that must
   see every beat steps the clock as finely as the beats are spaced; a harness
   that wants the late tick jumps. Making the jump visit each due instant in
   order would make a simulated stall unlike a real one, and would move every
   engine's scheduler off the one reading item 5's bound is written against.
   What the host's step size must not change is the order entries are
   delivered in, nor whether a `<cancel>` reaches an entry that an earlier
   entry's macrostep runs before it has been delivered (§scxml-6.2): each due
   entry is delivered one macrostep apart.

**Accessors**, mirroring `truncated_macrosteps` and
`last_truncated_macrostep_state` in each runtime's own style, so a host written
for one reads the other:

| Engine | Count | Head of the queue at the last cut | Budget |
|--------|-------|-----------------------------------|--------|
| Python | `truncated_event_chains()` | `last_truncated_event()` | `max_external_events_per_call()`, `set_max_external_events_per_call(n)`, `MAX_EXTERNAL_EVENTS_PER_CALL` |
| Rust | `truncated_event_chains() -> u32` | `last_truncated_event() -> Option<P::Event>` | `max_external_events_per_call()`, `set_max_external_events_per_call(n)` |
| Go | `TruncatedEventChains() uint32` | `LastTruncatedEvent() (E, bool)` | `MaxExternalEventsPerCall()`, `SetMaxExternalEventsPerCall(n)` |
| Kotlin | `truncatedEventChains(): Int` | `lastTruncatedEvent(): E?` | `maxExternalEventsPerCall()`, `setMaxExternalEventsPerCall(n)` |
| C11 | `<prefix>_truncated_event_chains(sm)` | `<prefix>_last_truncated_event(sm, &out) -> bool` | `<prefix>_max_external_events_per_call(sm)`, `<prefix>_set_max_external_events_per_call(sm, n)`, `SCE_MAX_EXTERNAL_EVENTS_PER_CALL` |
| C++ AOT | `truncatedEventChains()` | `lastTruncatedEvent()` (`std::optional`) | `maxExternalEventsPerCall()`, `setMaxExternalEventsPerCall(n)` |
| C++ Interpreter | `Statistics::truncatedEventChains` | `Statistics::lastTruncatedEvent` (name) | `StateMachine::getMaxExternalEventsPerCall()`, `StateMachine::setMaxExternalEventsPerCall(n)` |

Both C++ engines hold one `Core::ExternalEventBudget` (`sce/include/core/ExternalEventBudget.h`),
which is the one place the default, the comparison, the count, the head and the
refusal of a budget below one are written; each engine asks it before it takes
an event and reports through its own accessors above. The Interpreter's loop asks
its raiser to name the head of the external queue without taking it
(`IEventRaiser::peekQueuedEventName`), because a refusal must leave the queue as
the host left it, and taking an event and putting it back would append it behind
everything queued after it.

Where the engine already keeps its truncation diagnostics out of a small build
(Rust's `macrostep-diagnostics` feature, in `default` and absent from a
bare-metal crate that asks for no features), the BOUND stays in and only the
count and the head wait for the feature, as with `truncated_macrosteps`: the flag that
enforces the ceiling is not a diagnostic. C11's external queue is a fixed ring
(`SCE_MAX_EVENTS`) that drops on overflow, which is a different bound and not
this one; it holds only one event at a time in a chain that sends the next.

**Out of scope, and why.** Kotlin's coroutine mode (`start(scope)`) never
returns to the host, so there is no call to hand back, and a cut there would
need a different signal. The C++ Interpreter has no `tick` or `advance_time`:
its scheduler delivers from a thread, so only `processEvent`, `start` and each
run an input from another thread starts on an idle machine are bound by it
("Engine Threading"). Measured 2026-10-02 on the Interpreter: a delay that is
zero, written out or evaluated from an expression, is delivered straight to the
external queue and never reaches that scheduler, so a chain through one is cut by
item 1 and the call returns (`zero` and `zero_expr` hold there); a chain that
bounces between a parent and the child it invoked is cut on the parent's budget,
since each session runs a loop of its own and the parent takes every event the
child sends it. What stays outside is a chain through a POSITIVE delay, on that
thread: it is the heartbeat item 5 describes, paced by the clock and not a call
that fails to return, and `timed` has no deterministic form on an engine whose
clock the host cannot move.

**Fixture.** `tests/integration/external_chain_is_bounded.scxml` holds the
outcomes every engine answers the same way: `spin` (cut at exactly `B`, the rest
left queued), `bounded` (six events: refused nothing at `B = 6`, cut with one
`lap` queued at `B = 5`), `resume` (a chain of thirty finished by the next call
at `B = 20`), `zero` (a chain through a static `delay="0ms"`: the call returns
and the cut is counted), `zero_expr` (the same through `delayexpr="'0ms'"`),
and `timed` (eight pulses at later instants: never refused, however small `B`
is). The two zero outcomes are not the same test: an engine may read a STATIC
zero delay as undelayed (the Rust template does), which sends it straight to the
queue where item 1 bounds it, while an expression has no value to read at
generation time, so an engine whose scheduler delivers a delay that evaluates to
zero reaches its same-instant bound (item 5) only through `zero_expr`. Another
engine hands even a static zero to its scheduler (the Go template reads a delay
as none only when the attribute is empty), and there both outcomes reach item 5.
The
document is an ecmascript one for that reason; `sce-static` refuses `delayexpr`.
It sits beside its drivers rather than under
`integration_resources/`, a stem there being a seven-channel contract, until each
engine has its driver; the Python one is
`backends/python/tests/integration/external_chain_is_bounded/`.

### Engine Threading (Single Source of Truth)

Decided by `docs/adr/0084-what-reaches-an-engine-from-outside-enters-through-one-inbox-and-one-processor-door.md`.
This section states the rule. Each runtime's own documentation names its
owner-thread operations and its inbox handle and points here; it does not
restate the rule.

**Status.** The rule is decided, and the runtimes are brought to it in the
ADR's order of work. Until a runtime's step lands, its existing contract stands
and is listed in the ADR's Context table. Kotlin follows the rule (its engine
checks the owner and has the inbox, `EngineInbox`). So does the generated C++
engine: its inbox is `inbox()`, unbounded on the forge LSCQ
(`core/EngineInbox.h`); SCE's own Mesh deliveries, deadlines and remote child
sessions' lifecycle post to it; and a debug build checks the owner, which is the
thread that drives it (`StaticExecutionEngine.h`). The invocation table an ending
is judged against is the shared layer's host-invoke ledger
(`core/HostInvokeLedger.h`), changed only by the owner's operations. So does the
Go engine: its
inbox is `Engine.Inbox`, unbounded, and its owner is the goroutine that drives
it, which its documentation names and nothing checks
(`backends/go/runtime/inbox.go`). So does the Python runtime: its inbox is
`Engine.inbox`, unbounded (`sce_runtime/inbox.py`), and its engine documents
the owner, the thread that drives it, without checking it. So does Swift: the
compiler confines the engine, and its inbox is `inbox` (`EngineInbox.swift`), a
`Sendable` handle offered when the machine's event type is `Sendable`. So does
the generated C11 machine: its inbox is `_inbox_post`, bounded on the forge SCQ
(`sce/inbox.h`), with the capacity its deployment declares (`SCE_MAX_INBOX`); a
machine driven from a superloop is owned by the superloop, and an interrupt
handler posts. So does Rust, whose
confinement is the type system's (`Engine<P>` is `Send`, not `Sync`, and
changed only through `&mut self`): the `std` profile's inbox is
`Engine::inbox`, unbounded on the standard library's channel, and the
bare-metal profile's is a `BoundedInbox` the deployment declares in a `static`
and hands to `Engine::attach_inbox`, which refuses a post when full
(`backends/rust/runtime/src/inbox.rs`; the runtime's `bounded-inbox` feature,
which `std` asks for, so a bare-metal program no one posts to carries no drain). A Rust session holds one of the
two, never both: each door refuses an engine that holds the other kind. Neither closes when a run ends: a post
taken after it is applied where the owner next reaches the end of its loop, as
the direct call would be, since a bare-metal owner sharing a core with its
posters cannot wait for a closing gate. The C++ Interpreter follows the rule
too, the last (ADR 0084, D8 as amended at step 8), and closes its inbox when a
run ends as the generated engine does. No thread loops on it, so its owner is the
thread running its macrosteps, for as long as it runs them, recorded in its
inbox (`core/EngineInbox.h`, the generated engine's). A call that finds no
thread running it runs it, the main event loop included; one from a thread
that finds another running it is posted, and a post that finds the machine
free by then runs it, which is how an engine with no loop of its own wakes
itself. Its raiser posts a raise from another thread rather than queue it
(`EventRaiserImpl::ForeignEntry`). Every door is safe from any thread, so it
hands a host no inbox handle and refuses no call; `start`, `stop` and the
destructor, which cannot be posted, wait for a drive another thread is running.
A host cannot know when its scheduler's thread drives it, so what a host reads of
it (where it is, where its run ended, what its drives recorded, which children it
has invoked) is answered on any thread, a copy taken under the lock the drive
writes it under (`StateMachine.h`).

**The invariant.** A macrostep runs to completion: no input is observed in the
middle of one (§scxml-C-1). Every engine holds it by the same mechanism.

1. **Owner thread.** An event loop has one owner thread, the thread that
   drives it. All of the state of the sessions it runs belongs to it: the
   configuration, the queues, the data model, the scheduled sends, the running
   invocations and the child sessions it drives. Where a parent drives its
   children, a session tree is one loop with one owner; where a child runs a
   loop of its own (Kotlin's coroutine mode), that loop has its own owner.
2. **Owner-thread operations.** Every call that changes that state is one:
   raising an external event, ending a host invocation (completion or failure,
   in the root or in a named session of the tree), applying a Mesh delivery,
   pulling the clock (`tick` and its spellings). Each keeps its synchronous
   outcome. The language enforces confinement where it can (Rust `!Sync`, Swift
   non-`Sendable`), checks it where it cannot (Kotlin always, C++ in debug
   builds), and documents it otherwise (Go, Python, C11).
3. **One inbox per session, one owner per loop.** The only part of an engine
   that is safe to use from any thread is its inbox: a multi-producer,
   single-consumer queue in front of the session's external queue. Every
   session has one, a child as well as the root. A tree keeps a directory from
   session id to inbox, safe to read from any thread, and an input that names
   a session is posted straight to that session's inbox, so its address is
   resolved when it is posted, not when it is drained; a post to any session of
   the tree wakes the tree's one owner (ADR 0084, D2 as amended at step 10). What
   may be posted is closed: an external event, a host-invoke ending, a Mesh
   delivery for a session. A post returns whether the inbox took it; a post
   naming a session the tree does not hold is refused. A bounded inbox (C11,
   `no_std` Rust) is held per session, each of the capacity the deployment
   declares (`SCE_MAX_INBOX` in C11), refuses when full and says so;
   nothing is dropped silently.
4. **Draining.** The owner drains the inbox at each macrostep boundary, before
   the external queue is consulted, in the order the posts linearised. It
   applies each input by the owner-thread operation of the same name, so a
   posted input and a direct call cannot differ. An ending for an invocation
   that was cancelled or started again is refused by the token check either way
   (§scxml-6.4). The external queue takes events in the order they arrived, so
   the owner also drains before it puts an event of its own on that queue (a
   `<send>` to itself, a host-run invocation's `done.invoke`, a delayed send
   released on the owner, a child's report to its parent, the host's own raise
   on the owner thread), and its event joins behind what was posted before it;
   an internal raise does not drain. A host's event handed straight to the
   machine (`processEvent` on the C++ engines) is an arrival as well: what is
   held is applied first, and when anything was, the event joins the queue
   behind it. Every engine does both. A generated
   runtime does the second at the one function its external enqueue goes
   through; applying a posted event reaches that function again and pushes it
   without draining, one drain at a time (ADR 0084, D2 as amended at step 9).
   Each session drains its own inbox, so a parent's `<send>` to a child takes
   its place behind what was posted for the child before it; a child its parent
   drives whose inbox holds posts is driven at the owner's next boundary.
5. **Waking.** A post wakes the owner through a waker the host installs, or
   through the runtime's own loop where it has one.
6. **Timers.** A clock pulled on the owner thread needs no inbox. A timer that
   fires on another thread posts.

A lock around the engine is not this rule: it makes a host wait for a whole
macrostep, and a reentrant one lets a handler's own call change the tree in the
middle of the step. Leaving serialisation to the host is not this rule either:
it is the Go and Python contract before their step, and SCE's own Mesh deadline
on the generated C++ engine does not keep it.

On the C++ Interpreter the owner of item 1 is not one thread for a run but the
thread running the macrosteps, and items 3 to 5 hold as follows. What enters
from another thread, and how:

| Input | Thread it comes from | How it enters |
|-------|----------------------|---------------|
| A host's event (`processEvent`, `raiseExternalEvent`, the raiser's `processQueuedEvents`) | the host's | a drive of the calling thread, or a post when another thread runs the machine |
| A delayed `<send>` to the session, its parent or a child | the scheduler's | through the target's raiser: a drive when the machine is idle, a post otherwise |
| A host-served send's reply after a delay | the scheduler's | the same |
| A host-run invocation's deadline | the scheduler's | `expireHostInvoke`: a drive, or a post |
| An ending (`completeHostInvoke`, `failHostInvoke`, `endHostInvokeIn`) | any | a drive, or a post to the session it names |
| A child's event to its parent, a child's `done.invoke` | the child's drive | through the parent's raiser: queued when the parent's own drive made it or the parent is idle (an event that is not `done.*` or `error.*` then runs it), a post when another thread runs the parent |
| A Mesh delivery (`IChildMeshRouter`'s raiser), an HTTP request | the transport's | through the raiser, as a delayed send |
| `advanceTime` in MANUAL mode | the caller's | the caller is the owner of each delivery it releases |
| `start`, `stop`, destruction | the host's | wait for a drive another thread runs; never posted |

The invocation table an ending is judged against is the shared ledger.

### Host Processor Door (Single Source of Truth)

Decided by `docs/adr/0084-what-reaches-an-engine-from-outside-enters-through-one-inbox-and-one-processor-door.md`
(D4-D6). Both C++ engines serve a type the host registers through one door:

| Part | Where | Generated engine | Interpreter |
|------|-------|------------------|-------------|
| Request, response and handler shapes | `core/HostProcessor.h` | `HostSendRequest`, `HostInvokeRequest`, ... | the same |
| Registration and the reserved prefix | `SendHelper::refuseReservedHostType`, held to `reserved_type_cases.json` | `registerEventProcessor`, `registerInvoker` | `StateMachine::registerEventProcessor`, `registerInvoker`, `registerMeshRpcInvoker` |
| Who serves a type | | the build's declaration and the registration | the platform's processor, then the registration, then `error.execution` (`InvokeHandlerFactory`, `ActionExecutorImpl`'s send) |
| Sessions served | | the tree (`TreeInvokers`) | the tree (`TreeInvokers`, `TreeEventProcessors`, `adoptHostProcessorsOf`) |
| A running invocation | `core/HostInvokeLedger.h` | one ledger per session, on `PullScheduler`, its deadlines moments of the clock it pops with | one ledger per `StateMachine`, on its scheduler through `StateMachine::HostInvokeDeadlines`, its deadlines moments of that scheduler's clock (`IEventScheduler::now`, the logical clock in MANUAL mode) |
| Endings | | `completeHostInvoke`, `failHostInvoke`, `endHostInvokeIn` | the same names, safe from any thread ("Engine Threading") |

The request is built by each engine from its own evaluation of the element (the
generated invoke and send sites; `HostRunInvokeHandler` and `ActionExecutorImpl`
on the Interpreter) through the shared helpers (`NamelistHelper`,
`EventDataHelper`, `AssignmentExecutionHelper`, `ScriptResultUtils`), and the
two are held field for field to one table,
`sce-build/tests/fixtures/host_processor/host_request_cases.json`. Its Mesh rows
are the requests the build lowers a Mesh request to for the backends that route
Mesh through the host (`host_processor_analyzer::lower_mesh`, `SCE_MESH.md`
section 19), which the Interpreter's router is handed; the generated C++ engine
keeps its own router. A `<param>` that cannot be evaluated is reported and left
out, and the invocation still starts, unless the request is typed by
`sce:request`: then a `<param>` that supplies one of its record's fields starts
nothing, on both engines, and which `<param>`s those are is stated once
(`typedRequestRequiresParam` in `core/TypedHostInvokeRequest.h`; the generated
site reads the same set off the record at build time, where it also holds each
value to its field's type with `requestFieldWire`).

An inline `<content>` is one text and one reading on both engines. Its text,
which a host is handed as `content`, is the body sce-build's `content_body`
gives the generated machines, and the Interpreter's parser reads it with
`XmlSerializationHelper::serializeContentBody`: the markup when it holds
elements, the characters otherwise, without the whitespace that lays it out.
A `<send>`'s event data is that text as the data model reads inline content
(`DataModelInitHelper::inlineContentEventData` on the Interpreter, the build's
`to_author_data_content` for a generated machine): an XML document as
written, otherwise the expression's value or the space-normalized string. The
null data model is not a second reading: it answers the expression step with
none for every text (`DataModelInitHelper::nullDataModelExpressionReading`,
the build's `inline_content_reading` under `Datamodel::Null`), so its text is
the space-normalized string.

A `datamodel="sce-static"` document reaches the Interpreter through `sce-codegen
lower` (`docs/SCE_ACCEPTED_SUBSET.md` §2.15), which keeps a host-run `<invoke>`
and a Mesh request as written and lowers their `<param>`s and `namelist` as a
`<send>`'s, and their `srcexpr` and `<content expr>` to the strings they compute
(ADR 0084, D7). The lowering refuses, of an `<invoke>`, only what the Interpreter
cannot carry: a `namelist` name that hands a child a string it bounds, and a
`src` that names a Mesh peer rather than a document.

### Event Names at the Door (Single Source of Truth)

An event that arrives BY NAME — a child's `<send target="#_parent">` or autoforward,
a completion `done.invoke.<id>`, a host's `sendEventByName` or its host-served
act's reply, an HTTP response, a Mesh peer — meets a machine whose generated
`Event` type holds only the names its document writes. W3C SCXML
3.12.1 matches a transition's `event` against an event's name by whole tokens, so
`request` matches `request.new` whether or not the document ever writes
`request.new`, and the names an event can arrive under are open. Every engine
delivers an arriving name as:

1. the document's own event of that name, when it writes it;
2. else the event of the longest token prefix of the name that it does write
   (the name cut at its last `.`, repeatedly);
3. else the wildcard event, when the document has a transition that listens
   with `event="*"`;
4. else none: no transition the document has could match the name, so it is
   dropped.

The longest prefix is the whole answer to the descriptors that name something,
because every one that matches an arriving name is a token prefix of it, so is
one of the document's names, so is a prefix of the longest of those, which
therefore matches exactly what the arriving name would. `*` is the one that names
nothing and matches every name, so it is the last resort and not a prefix at all:
`requesty` is not an extension of `request` (the cut is at a `.`, never at a
character) and `req` is a prefix of a descriptor, not an extension of one, so a
document that listens with `*` takes both there and a document that does not drops
both. The wildcard event is the member every engine declares for a document that
has such a transition, and its generated name table keeps it under the name `*`,
which no document can write as the name of an event, so the exact table the
generated code holds is the only thing the rule asks. The generated lookup stays
the exact table; the rule is written once per engine and every by-name door goes
through it:

| Engine | Rule | Held by |
|--------|------|---------|
| C++ AOT and Mesh dispatch | `SCE::Core::resolveArrivingEventName` | `tests/integration/static_scenarios/StaticScenarioReplay.h` |
| Rust | `StatePolicy::resolve_event_by_name` | `backends/rust/tests/tests/static_scenarios.rs` |
| Go | `Engine.ResolveEventByName` | `backends/go/tests/integration/static_datamodel/static_scenarios_test.go` |
| Kotlin | `StateMachineEngine.resolveArrivingEvent` | `backends/kotlin/tests/.../integration/StaticScenarioTest.kt` |
| Python | `StatePolicy.resolve_event_by_name` | `backends/python/tests/integration/static_datamodel/test_static_scenarios.py` |
| C11 | `<machine>_resolve_event_by_name`, emitted | `backends/c/tests/integration/test_static_scalars.c` |

The Interpreter matches descriptors against the arriving name itself
(`matchesEventDescriptor`) and needs no table. Measured 2026-10-04: every AOT
door looked a name up exactly, so a machine that listened for `request` and was
sent `request.new` dropped it in silence on every engine except Python, which
walked the prefixes in one door only (`send_external_by_name`); the Kotlin
generator emitted the lookup only for machines with an invoke, a parent, a script
engine, an HTTP send, a host processor or a typed payload, and now emits it for
every machine.

**The arrival name travels beside the member.** W3C SCXML 5.10 makes
`_event.name` the name the event was sent under, and an event delivered as the
member of a shorter descriptor has lost it. Every door therefore also records the
whole name in the event's metadata (`EventMetadata.name`,
`EventWithMetadata::name`, `event_with_meta_t.name`) when the member's own name
differs from it, and leaves it empty otherwise, so an event the document raises or
sends carries no copy of a name its member already holds. The generated `_event`
binding reads it before the member's name, an autoforward and a `<finalize>` read
it too, and a saved queued event is saved under it and restored through the same
rule. A completion `done.invoke.<id>` is told as the specific name whichever
descriptor (`done.invoke.<id>`, `done.invoke`, `done`) it was matched through. The
doors, with one constructor per engine (Rust `Engine::arriving_event`, Go
`Engine.arrivingEvent`, Kotlin `arrivalNameOf`, C++
`StaticExecutionEngine::arrivalNameOf`, C11 `<machine>_arrive`):

- a host or a parent delivering by name; an autoforwarded copy; a Mesh envelope;
- a child's `<send target="#_parent">`;
- a host-served act's reply, an HTTP response;
- a host-run invocation's completion, failure and deadline; an SCXML child's
  `done.invoke`.

Two documents hold two questions. `static_event_arrival.json` (over
`static_event_arrival.scxml`, both under
`sce-build/tests/fixtures/static_datamodel/`) holds WHICH event a name is delivered
as, and a step that expects the drop says `"dropped": true`; every harness but
Kotlin's asks the engine's own rule whether the name reaches the machine (Kotlin's
lookup is not public, so it holds the variables that did not move).
`static_event_wildcard.json` holds the same question for a document that also
listens with `event="*"`, where no name is dropped. The integration
stem `integration_resources/an_event_keeps_the_name_it_was_sent_under/` holds what
the machine is TOLD it is called, on every channel — a `sce-static` machine has no
`_event`, so a scenario cannot — and
`backends/c/tests/integration_resources/autoforward_keeps_the_arrival_name/` holds
that a parent's autoforwarded copy is told the whole name, whether the parent
delivered the event as the member of a shorter descriptor or as the wildcard member.
Rust, Go, Kotlin and C++ forward the name from the event's metadata; Python's and
C11's forwarded the member's own name (`request` for `request.new`, and now `*` for
the wildcard member) until 2026-10-04, and
`backends/python/tests/integration/static_datamodel/test_an_autoforwarded_copy_keeps_the_arrival_name.py`
holds Python's.

**A name the machine computes meets the same rule.** A `<send eventexpr>` names its
event at run time, so the document cannot have written the name, and every engine
used to look one up exactly in the table of the names its document writes and drop
one that was not in it, in silence, where the Interpreter takes it (measured
2026-10-04: `eventexpr="'request.' + 'new'"` beside a transition on `request`).
The send to this session's own queues now goes through the rule above and tells the
machine the whole name, over the external and the internal queue, now and after a
delay, so a scheduler entry carries the name through the wait (a saved state holds no
such entry: a computed name needs a script engine, and only a `sce-static` machine,
which has none, is saved):

| Engine | Where | Carried through the wait by |
|--------|-------|-----------------------------|
| Rust | `Engine::send_named_external` / `send_named_internal` | `ScheduledAct::{Raise, Routed}.name` |
| Go | `Engine.SendNamedExternal` / `SendNamedInternal` | `scheduledEntry.name`; the internal route's `EventName` |
| Kotlin | the generated send site (`resolveArrivingEvent`, `arrivalNameOf`) | the entry's `EventMetadata.name` |
| Python | the generated send site, `Engine.send_to_self` / `schedule_send` | `ScheduledEvent.name`; the internal route's `event_name` |
| C++ AOT | the generated send site, `engine.resolveEventByName` | `ScheduledRoute::Kind::ExternalQueue` (and the internal route's `eventName`) |
| C11 | the generated send site, `<machine>_arrive` | the scheduled entry's `name[]` |

`a_computed_event_name_is_matched_like_any_other` (`integration_resources/`, every
channel) holds it with six sends — the four of those queues, and two more whose
target is computed too (`targetexpr`), which every engine routes through its table
that classifies a target value. A name sent to `#_parent` or to an invoked child
is the receiver's to resolve, and crosses as the name.

### LuaDOMBinding

Provides JavaScript-compatible DOM API over shared `XMLDOMWrapper`:
- 0-based indexing for JS compatibility (`childNodes[0]`, `item(0)`)
- `getElementsByTagName`, `getAttribute`, `childNodes`, `data` property
- Shared with QuickJS `DOMBinding` via common `XMLDOMWrapper`

---

## Zero Duplication Architecture

### Principle

All W3C SCXML logic shared between AOT and Interpreter engines through helper functions. Bug fixes automatically benefit both engines.

### Shared Helper Organization

Helpers distributed across `sce/include/core/` and `sce/include/common/`:

**`core/`** — W3C algorithm helpers (header-only templates, no external dependencies):

| Helper | W3C Section | Purpose |
|--------|-------------|---------|
| `EventQueueManager` | 3.12.1 | Internal event queue (FIFO) |
| `HierarchicalStateHelper` | 3.13, D | Ancestry and descendancy, the domain-candidate filter |
| `ForeachHelper` | 4.6 | Loop variable declaration and type preservation |
| `InvokeHelper` | 6.4 | Invoke lifecycle (defer/cancel/execute pattern) |
| `HostInvokeLedger` | 6.4, 6.4.1 | The host-run invocations of one session: the started table and its tokens, the record made before the handler is asked, refusal, immediate completion, the deadline (armed and dropped through the engine's scheduler, `HostInvokeDeadlineSchedulerTrait`; the ledger owns no clock), the one ending, and what a save reads of a running invocation. Each operation answers what is left for the engine to do (`HostInvokeReport`, `HostInvokeEnded`), and the engine does it in its own spelling of an event (ADR 0084, D5). Both C++ engines hold it: the generated engine per session, the Interpreter per `StateMachine` (see "Host Processor Door") |
| `TransitionHelper` | 3.13 | Transition selection and execution |
| `ConflictResolutionHelper` | D.2 | Optimal transition set selection |
| `ParallelTransitionHelper` (`ExitSetAlgorithms`) | D.2 | `getTransitionDomain` + `computeExitSet` over the configuration, and the union of a microstep's exit sets in exit order |
| `EntrySetHelper` (`EntrySetAlgorithms`) | D.2, 3.10 | A transition a selection enabled, and `getEffectiveTargetStates`: what a target list stands for, each target a state or a `<history>` (`core/EntryTarget.h`). What a microstep enters is the one engine's (`sce/engine/procedures.h`) |
| `HistoryHelper` | 3.10 | History state recording/restoration |
| `EntryExitHelper` | 3.7, 3.8 | State entry/exit action execution |
| `EventMatchingHelper` | 5.9.3 | Event descriptor prefix matching |
| `ExternalEventBudget` | 3.13 | The external-event budget of one main-loop invocation: default, comparison, cut count and head, host-set limit (see "External-Event Budget") |

The C++ AOT engine runs Appendix D's microstep as the C11 machine does: the
one engine's procedures (`backends/c/runtime/include/sce/engine/procedures.h`,
read in C++ in the namespace `SCE::Engine`, docs/adr/0224 and docs/adr/0242)
walk the document's rows, which the generated policy holds as
`ENGINE_TABLES`, and ask the policy only what a row cannot state: a guard
(`guardHolds`), one state's entry or exit, one transition's content. The
tables name the walk, the row walk where the document's class allows it and
the general walk otherwise, chosen once in `DocumentTables::of` for C11 and
C++ alike; the configuration and the histories are the policy's run store
(`static/EngineRunStore.h`), which the procedures write themselves. A
machine's content reads the same store: `In()` is one bit of it, and the
`done.state` of a `<parallel>` asks the engine's own `isInFinalState` over it
(`EngineRunStore::isInFinalState`), as the Interpreter does. A generated
machine includes none of `TransitionHelper`, `ConflictResolutionHelper`,
`ParallelTransitionHelper`, `HierarchicalStateHelper`, `EntrySetHelper` and
`HistoryHelper`, and its policy answers no list of the document for one: they
are the Interpreter's, which matches event descriptors, describes a transition
it took and resolves a history over its string ids.

The Interpreter runs the same procedures over the same rows, built at load
time from its parsed model (docs/adr/0064, decision 8): `InterpreterDocument`
numbers the document as `DocumentTables::of` does and names the general walk,
and the machine keeps a run store sized by the document. Its hooks
(`StateMachine::EngineHooks`) answer which transition of a state an event
enables, since its rows carry no selection rows, and what one state's entry,
exit or transition content does. Everything Appendix D does with those answers
is the one engine, for a machine with a `<parallel>` and one without alike, and
for an interpreted document and a generated one alike.

The same rule holds between machines, not only between engines. In the Rust
runtime the procedures are compiled once for every program, whatever machines it
holds: a machine brings its tables and its behaviour, and nothing of the
algorithm (ADR 0064, "Rust AOT Backend" below).

Around the microstep, both engines run `mainEventLoop` in the same shape: a
macrostep completes on eventless transitions and internal events, the invokes
it armed start, and only then is the next external event taken — after a
macrostep stopped at `MAX_MACROSTEP_MICROSTEPS` too. The Interpreter's two
queues are its `IEventRaiser`'s, which keeps them in one structure, so the loop
names the one it takes from (`EventQueue::Internal` / `EventQueue::External`).
An event handed to a machine in the middle of its own macrostep is `enqueue`d
on the queue it belongs to and taken in turn, never processed where it lands.

**`common/`** — Action/data primitive helpers:

| Category | Helpers | Dependency |
|----------|---------|------------|
| Pure validators | AssignHelper, ForeachValidator | stdlib only |
| Shared computation | StringUtils, SCXMLConstants, EventTypeHelper, EventMetadataHelper, SendHelper, SendSchedulingHelper, NamelistHelper, LogicalTimeScheduler | stdlib + LogMacros |
| JSEngine-dependent | GuardHelper, DoneDataHelper, AssignmentExecutionHelper, FinalizeHelper, DataModelInitHelper, DataModelReadHelper | `scripting/IJSExecutionEngine` |
| Runtime infrastructure | UniqueIdGenerator, UrlEncodingHelper, EventDataHelper, FileLoadingHelper | compiled (.cpp in sce_base/sce_runtime) |
| Logging | Logger, ILoggerBackend, LogToLogger, DisableStdOut | compiled (.cpp in sce_base) |
| Log sink and format | LogSink, LogFormat (behind `core/LogMacros.h`) | stdlib only |

### Key Helper Patterns

**Error Handling Callback Pattern**: Helpers accept lambda callbacks for engine-specific error.execution raising:
```cpp
// Interpreter
helper.evaluate([this](const std::string& msg) { eventRaiser_->raiseEvent("error.execution", msg); });
// AOT
helper.evaluate([&engine](const std::string& msg) { engine.raise(Event::Error_execution); });
```

**Template + String Adapter Pattern**: an algorithm is written once over injected accessors — lambdas, or a `Doc`/`Host` object — so the AOT engine (enum states) and the Interpreter (string ids) instantiate the same template; a policy-bound wrapper binds it to the generated policy's static tables:
```cpp
ExitSetAlgorithms::computeExitSet(source, targets, isInternal, isTargetless,
                                  configuration, parentOf, isDomainCandidate);  // lambdas
EntrySetAlgorithms::getEffectiveTargetStates(targets, doc);                    // a Doc
ConflictResolutionHelper<StatePolicy>::removeConflictingTransitions(...);     // AOT wrapper
```

**Deferred Error Handling** (W3C SCXML 5.3): `datamodelInitFailed_` flag in AOT for deferred error.execution raising, maintaining correct event priority.

---

## HTTP Infrastructure (W3C SCXML C.2)

BasicHTTP Event I/O Processor support for `<send type="BasicHTTPEventProcessor">`:

- `StaticExecutionEngine.raiseExternal()` detects HTTP target URLs
- `HttpEventTarget` performs real HTTP POST operations
- `HttpAotTest` base class: starts `W3CHttpTestServer` in process on localhost, at `/test`, on the port `SCE_W3C_HTTP_PORT` names or else one the kernel assigns, and hands the machine the location the server bound (`tests/w3c/basic_http_test_endpoint.h` says why). The endpoint has no default port: an out-of-process listener (the Node server of the C11 ctest fixture, the gates, the `verify` action and the WASM host) binds port 0 unless told one, and the port its `[READY] port=<n>` line names reaches the runners through `SCE_W3C_HTTP_PORT`, or through the port file `SCE_W3C_HTTP_PORT_FILE` names when ctest fixed their environment first
- Zero Duplication: Reuses Interpreter's `HttpEventTarget`, `W3CHttpTestServer`
- Hybrid Strategy: Pure AOT structure + external HTTP server (not engine mixing)

**CMake**: `SCE_ENABLE_HTTP` option (default: ON), requires cpp-httplib (native only, not WASM).

---

## Platform Support

### Execution model: threaded or host-driven

The engine runs in one of two models, and which one a build gets is a fact about the build, not about the platform it targets: it has threads or it has not (`sce/include/common/ThreadSupport.h`, `SCE_HAS_THREADS`).

| | Threaded | Host-driven |
|---|---|---|
| Builds | native; Emscripten with `-pthread` (`__EMSCRIPTEN_PTHREADS__`) | Emscripten without `-pthread` |
| Delayed `<send>` (§scxml-6.2) | the scheduler's timer thread fires it when it falls due | fires when the machine's thread polls the scheduler, or when the host moves a MANUAL-mode clock on |
| Event processing | `QueuedEventRaiserHelper`, a worker thread | `SynchronousEventRaiserHelper`, immediate mode |
| Scripts | `QueuedExecutionHelper`, the QuickJS runtime on its worker | `SynchronousExecutionHelper`, on the calling thread |
| BasicHTTP send | on a thread of its own | on the thread that reads the result |

The three factories (`EventSchedulerImpl`, `createPlatformEventRaiserHelper()`, `createPlatformExecutor()`) and `HttpEventTarget::send` select at compile time on `SCE_HAS_THREADS`. They selected on `__EMSCRIPTEN__` before, which gave the Node programs of the emscripten tree, which have threads, the host-driven model: a delayed event could not fire while the machine's thread was held, and four integration cases that pass natively failed there.

The host-driven model is the one a target without threads has, as the Rust engine's thread-less targets are driven by their host's clock (see "Targets with no operating-system clock" below).

### Native (Linux, macOS, Windows)
- Threaded model
- pthread for `EventDispatcherImpl`

### WASM (Emscripten)
Two build trees, one per model, because `-pthread` is part of every object's ABI (shared memory and atomics) and so one setting of a whole tree (`SCE_WASM_THREADS`, root `CMakeLists.txt`):
- `build_wasm` (threads): the Node programs: the engine's suites (`cpp-suite-wasm`), and the W3C runner and the interactive suite on the threaded engine
- `build_wasm_web` (no threads): the browser visualizer (`visualizer-wasm`, deployed), which runs in a page without cross-origin isolation and so without SharedArrayBuffer, and the W3C runner and the interactive suite on the host-driven engine it runs
- `w3c-wasm` runs the W3C runner and the interactive suite in both trees, so each engine is held to the 404 cases and the interactive suite (`tests/w3c/W3CPrograms.cmake` declares them for both)
- Emscripten Fetch API for HTTP requests (`EmscriptenFetchClient`)
- Configurable memory: `WASM_INITIAL_MEMORY`, fixed allocation (no growth)

### Python Bindings (pybind11)

Python bindings wrap the C++ `ReadySCXMLEngine` interpreter via pybind11:

```
backends/python/bindings/
├── src/bindings.cpp          PyEngine wrapper (GIL management, context manager)
├── python/sce/__init__.py    Python package (Engine, Statistics exports)
├── tests/test_w3c.py         W3C conformance tests (202/202, HTTP included)
└── pyproject.toml            scikit-build-core wheel configuration
```

**Architecture**:
- **PyEngine**: RAII wrapper around `ReadySCXMLEngine` with `__enter__`/`__exit__` context manager
- **GIL Management**: `py::gil_scoped_release` for C++ multi-threaded operations (EventRaiser, EventScheduler)
- **Thread Safety**: Requires `SCE_THREAD_SAFE=ON` for external event queue (`send_external_event()`)
- **HTTP Support**: `W3CHttpTestServer` in Python for BasicHTTPEventProcessor tests (13 tests)
- **Error Propagation**: C++ parser/factory errors → Python `ValueError` with error chain

**API Surface**:
- `Engine.from_file(path)` / `Engine.from_string(scxml)` — Factory methods
- `start()` / `stop()` — Lifecycle management
- `send_event(name, data?)` — Internal event queue
- `send_external_event(name, data?)` — External event queue (W3C SCXML 5.10)
- `current_state` / `active_states` / `running` / `statistics` — Properties

**Build**: `cmake -DBUILD_PYTHON_BINDINGS=ON` (requires Python 3.9+, pybind11 v2.13.6 via FetchContent)

### Backend directory layout

Every per-language backend lives under `backends/<lang>/` — the single
source of truth for the runtime + tests + Forge runtime of each language.
The C++ reference implementation (`sce/`) and the code generator
(`sce-build/`) stay at the repo root; they are the compiler components, not
per-language backends.

```
backends/
  c/{runtime, tests, forge-runtime}
  cpp/{forge-runtime}                         # C++ core lives in sce/
  go/{runtime, lua, tests, forge-runtime}
  kotlin/{runtime, lua, quickjs, rhino, tests, scenarios, benchmark, spring-boot-starter, android-app, forge-runtime}
  python/{bindings, runtime, tests, forge-runtime}
  rust/{runtime, lua, tests, link-runtime, portable-bytes, forge-runtime, probes/*}
```

Package/module identities are stable across the move: Cargo crate names
(`sce-rust-runtime`), Gradle modules (`:sce-kotlin-runtime`), and Go module
paths (`github.com/newmassrael/sce-go-runtime`) are unchanged — only the
directory locations moved.

### Rust AOT Backend

Rust backend generates native Rust state machines from the same SCXML sources:

```
backends/rust/runtime/     Core engine (StaticExecutionEngine, event queue, policy traits)
backends/rust/lua/         Lua 5.4 script engine (mlua vendored build)
backends/rust/tests/       W3C conformance tests (202/202, linkme-based registration)
Cargo.toml            Workspace (Rust 1.75+, edition 2021)
```

**Architecture**:
- **Code Generator**: `sce-codegen generate -l rust` + `templates/rust/*.rs.jinja2`
- **The microstep, once per program** (ADR 0064): Appendix D's procedures are `backends/rust/runtime/src/helpers/microstep.rs`, a transcription of Appendix D read beside the one C and C++ engine (`backends/c/runtime/include/sce/engine/procedures.h`) and the C++ helpers `EntrySetAlgorithms` / `ExitSetAlgorithms` / `ConflictResolutionAlgorithms`. No function there is generic over a machine, so a program holding several machines holds one copy:
  - The document reaches them as its tables (`helpers::tables::DocumentTables`, one `const` per generated machine), with states numbered in document order. A subtree is a range of ids, entry order is ascending order and exit order descending.
  - A row is as small as its numbers (ADR 0067): ids are 14 bits, with flags and kinds in the two bits above them. A state row is 6 bytes, a transition row 4, and a transition holds its only target itself; the pool holds only lists of more than one target. A document names at most 16,383 states, histories or transitions.
  - The configuration, the history records and every set a microstep builds are bit vectors over those numbers (`helpers::state_set`, `helpers::run_store`). Nothing is sorted, and `get_active_states` lists the configuration in document order.
  - The running machine is one object-safe trait, `Behaviour`: the run store, `guard_holds` (with `first_enabled_transition` for tables written by hand), and what exiting, entering, a transition's content and a history's default content do. `EngineHost<P>` implements it once per machine.
  - What enables a transition is a row of the tables (ADR 0127): a generated machine's `DocumentTables::selection` holds each state's range of written transitions and, for each transition, the numbers of the events that enable it, made by the generator from the events the machine's enum numbers with the runtime's own descriptor match. `DocumentTables::first_enabled` walks the range for every machine and asks `guard_holds` only for a transition the event enables; the template writes `guard_holds` over exactly the guarded transitions.
  - The behaviour is indexed by the numbers the tables are (ADR 0123): the generated policy's hooks (`guard_holds`, `execute_entry_actions`, `execute_exit_actions`, `execute_history_default_content`, `bind_current_event`) take a `StateId`, an `EventId`, a `HistoryId` or a `TransitionId` and match on the `ID_<variant>` constants the template writes beside each enum from its discriminant, so `EngineHost<P>` converts nothing on the way in. The enums stay the machine's names in its typed API; a hook that needs one converts where it does (`StatePolicy::state_of`, `event_of`, `history_of`).
  - The data of the event being processed reaches every hook that runs a guard or executable content as an argument, `StatePolicy::EventData<'e>`, one value whether a queue owned it or the host lent it for one call (`Engine::process_event_with`; ADR 0124). The engine holds it beside the turn, in `EngineHost`, never in the policy or the engine a hook is handed: moved in when an event is taken and kept until the next one is (§scxml-5.10). A generated machine reads it as `<Machine>EventData<'e>`, one variant per event with a typed payload, each read through the schema's parts (`<Machine><Event>Ref<'e>`, a text and a byte string borrowed) or, for a schema that holds a composition, its record by reference. `Turn` and `helpers::microstep` never see it.
  - Where a run ends is the core's: enterStates in `helpers::microstep`, by either walk (ADR 0125), reads from the tables whether it entered a `<final>` child of the `<scxml>` element (`Entered::ended_in`), and `EngineCore::settle` records it as the terminal state. A machine's entry hook only runs its onentry.
  - What stays per machine, each for a stated reason (ADR 0123, decision 3): the views of the storage the document sizes (`store`, `queue`) and `core`, which a hook running executable content reaches through the `&mut EngineState<P>` it is handed, so no view outlives a hook call; `behaviour`, the coercion trait upcasting would replace past the crate's MSRV; the typed binding of a queued event (`bind_queued`) and the inbox drain; and the constructor, `run_turn` and `step`, which build the document's sized storage and workspace.
  - The main event loop is one copy too (`engine::Turn` over `&mut dyn MainLoop`), and it reads the loop's flags and budgets as data (`LoopState`). The queues, the scheduler and the typed diagnostics stay in the engine's `EngineState<P>`.
  - A hook is handed the engine's state apart from the policy (ADR 0131). `Engine<P>` is two fields, the policy and `EngineState<P>`, and `EngineHost` dispatches each hook with the two borrowed apart: the policy as `&mut self`, the state as `engine: &mut EngineState<Self>`, so no hook holds two references to the policy and the dispatch holds no `unsafe`. A method that needs the policy (a turn, the main loop, `policy()`) is `Engine`'s; every other is `EngineState`'s, written once, and `Engine` dereferences to its state as `Vec<T>` does to `[T]`. A generated site that needs a fact of the policy beside the state is handed both (`Engine::send_to_target`, `Engine::perform_host_invoke`).
  - A program pays for the features its documents use (ADR 0066). What only a `<history>` or a `<parallel>` reaches (the history dereference and records, the default regions, `removeConflictingTransitions`, isInFinalState of a `<parallel>`) is `HistoryProcedures` and `ParallelProcedures`, function pointers the tables carry as `history: Some(&HISTORY)` and `parallel: Some(&PARALLEL)` only for a document that has one. The core reaches them through those fields alone, so the link drops them from a program none of whose documents uses them. `DocumentTables::check` refuses tables that use a feature without its procedures.
  - A document that fixes its microsteps' sets is walked from rows (ADR 0125). With no `<history>`, no `<parallel>` and no transition of more than one target, what a transition enters depends on the transition alone and is one path down the tree, and what it exits is every active state below its domain, the parent of that path's first state. `sce_build::document_tables::DocumentTables::entry_paths` runs Appendix D's procedures for each transition when the document is built, and the tables carry the paths as entry rows with `walk: &ROW_WALK`; any other document's tables carry `walk: &GENERAL_WALK`, the procedures above. `helpers::microstep::microstep` and `enter_initial_configuration` reach exitStates and enterStates through that pointer alone and share executeTransitionContent and the main loop, so a program none of whose documents needs the general walk does not link it, and the workspace of a document walked from rows holds the enabled set alone. `DocumentTables::check` holds the rows to the rules of a path, and `tests/microstep_algorithms.rs` holds the row walk to the general walk and the reference recursion on random documents of the class.
  - A document of the static class is run by one walker, `ROW_WALK`, chosen by its tables (ADR 0135, which supersedes ADR 0129's printed step function). `WalkProcedures` holds three procedures: the selection, exitStates and enterStates; `GENERAL_WALK` holds the general ones (`select_transitions_on_tree` over the selection rows, the general walk) and `ROW_WALK` the class's: `select_transition_from_rows` reads the candidate rows (`DocumentTables::candidates`, compressed sparse rows: for each atomic state, one cell per event it answers, naming the transitions §scxml-D-selectTransitions tries in its order, the state's own then each ancestor's) and asks `guard_holds` for each until one holds, and the entry rows give what the transition exits and enters. The generator writes the candidate rows from ADR 0127's rows (`sce_build::document_tables::DocumentTables::candidates`) for every document that fixes its sets, in place of the selection rows. The main loop is one body, `engine::Turn` over `&mut dyn MainLoop`, reached by every path through `Engine::run_turn` and `exit_interpreter`, so no part of the loop or the walkers is instantiated per machine. `sce-build/tests/the_class_walker_runs_as_the_general_interpreter_does.rs` holds the walker to the general interpreter over every corpus document of the class, with seeded random events, comparing configurations and the journal of hook calls.
- **A document of the compiled class is also printed as its own transition body** (ADR 0159, Proposed: kept or removed on the consumer's measurement). A document whose tables carry the row walk, whose internal queue has a depth the generator proves (ADR 0076), whose every executable content a printed body runs with no engine and cannot fail (an `<sce:action>` call without arguments, the static data model's `<assign>`, `<if>` and `<log>`, a `<send>` to the machine itself after a written delay or a `delayexpr` the build proves a time wherever it runs, a `<cancel>`, and a `<raise>` or a `<send>` at once to `#_internal` of an event that is no error event; ADR 0168, stage 2) and whose every guard the policy evaluates with no engine has nothing of Appendix D left to decide at run time but its guards and the order of its macrostep. `sce_build::effect_plan::EffectPlan::of`, made from the same tables, entry paths and candidate rows, gives for each atomic state and event the candidates in selection order and each one's effect (exits in exit order, content, entries in entry order, the next atomic state, whether the run ends), and the template prints it beside `Engine<P>` as `<Machine>Compiled<A>`: one out-of-line `process_event` that matches the state and the event, and one function per effect class calling one function of the policy per state's onentry, onexit and `<initial>` content and per transition's guard and content. It keeps its run in a `CompiledRun` (`sce_rust_runtime::compiled`) and links none of the engine, the walks or the event queues. A document that arms or cancels a delayed send, or samples a turn (ADR 0172), keeps time in the run's `CompiledClock`: each host call is one turn opened with one reading of the clock and the policy's sample, and `tick` takes what came due one at a time, earliest first and in arming order at one instant, as `Engine::tick` does. Its delayed sends wait in slots the generator allocated as registers are (`sce_build::effect_plan::DelayedSends`, `DueSlots<N>`: one instant each, no queue and no id; two sends that never wait together share one), and the event a slot sends is a function of the slot and the active state; a document one of whose sends may be armed while it waits, or that names a send by a computed id, invokes, or has a `<parallel>` or a `<history>`, keeps the policy's own `Scheduler`, and its machine's documentation says which. An `In()` of a document with no `<parallel>`, no `<history>` and no `<invoke>` is answered when the machine is generated, for the configuration each guard and each block of content is asked in is its atomic state's, so no run is handed to a guard (ADR 0168, the amendment of 2026-12-17). A document that takes eventless transitions or raises events for itself completes Appendix D's macrostep in the printed body, as the engine's main loop does: after the entry and around each external event, the eventless transitions enabled (each state's cell of the null event) and then the internal queue's events, until neither is left, the run ends, or the engine's budget of microsteps (`MAX_MACROSTEP_MICROSTEPS`) is spent; the run keeps the policy's `InternalQueue`, filled by the engine's own internal enqueue, and the budget in its `CompiledQueue`. A `<final>` below a state raises its parent's `done.state` event there after its `<onentry>`, and a `<final>`'s `<donedata>` that cannot fail is evaluated as it is entered, by the one template the engine's entry hook includes (`rust/final_entry.rs.jinja2`): below a state it is the done event's data, and on a top-level `<final>` the run keeps it in the policy's `DoneData` slot and answers it as `donedata_at_final` (ADR 0168, stage 2, step 4). A state may invoke a child session whose start raises nothing (a local `<invoke type="scxml">` whose child runs no script engine and whose arguments the build proves computed; ADR 0168, stage 2, step 5): its entry defers the start and its exit cancels it by the policy's own bodies, which the engine's hooks call, and the printed body runs Appendix D's main event loop as the engine's does, starting the invocations once each macrostep is complete and taking what the children send, their `done.invoke` events and its host's events off the run's `CompiledInvokes` queue; each child is an `Engine` of its own document in both forms of its parent, and the policy's starts, ticks and drains are written once over `helpers::invoke_processing::InvokingSession`, which the engine's state and the run both answer. A document of the class but for a `<parallel>` or a `<history>` (ADR 0168, stage 3) is planned by `ConfiguredPlan::of` in its place: its run keeps the configuration as a set of bits, one per `StateId` in an integer the generator chooses, and what each `<history>` recorded as another (`Configured<S, H>`), and the printed body selects for every active atomic state, removes conflicting transitions by a relation the generator computed, and records, exits, runs content and enters by masks the generator computed, as Appendix D's microstep does. Every Rust machine names its form in `<MACHINE>_FORM` and a host names it by the alias `<Machine>Machine<A>`, the compiled machine for a document of the class and `Engine<P>` for any other. `sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs` holds the plan to the row walk over every pair of every document of the class, and the configured plan to the general walk over every configuration and record each such document reaches, and `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs` holds the printed body to `Engine<P>`.
- **Stack on bare metal**: a no_std machine runs on its host's main stack, so the call chain from `step` down to an entered state's `<onentry>` holds no buffer it does not need.
  - Every buffer of the microstep is the document's size and the runtime names none (ADR 0056). The generated policy spells one `Workspace` of the document's sizes and one `RunStore`. The workspace is a local of the call that runs the main loop, lent to every microstep it takes.
  - `removeConflictingTransitions` filters the enabled set in place.
  - Appendix D's recursions (the entry set, the effective targets, the completion check) run over an explicit stack of steps whose capacity is the document's, in the order the calls would have run. The worst-case stack is a sum of frames and no depth is assumed. A reference copy of the recursion in `tests/microstep_algorithms.rs` holds them to the same answers on random documents.
  - The engine is built where it will live by `Engine::new_in_place(&mut MaybeUninit<Engine<P>>, policy)`; `Engine::new` is that call and one move.
  - So is everything else of a machine (ADR 0175). A machine generated with no deployment keeps its collections at their bounds inside itself (ADR 0086, section 16.3), and a debug build gives every local and temporary a slot of its own, so each move of one is a copy of it on the stack. A generated policy's `build_in_place` writes each field through its own address in a call of its own (`sce_rust_runtime::place::put`), so no frame holds more of a machine than its largest field; every constructor reaches it, and each has an `_in_place` form. `Engine::new_in_place_with` hands an initializer the engine's own policy field, `Engine::new_boxed_with` builds the engine in its box, a restore writes each saved variable into the policy where it stands (`saved_state::enter_in_place`, `<Machine>Persist::restore_in_place` and `restore_boxed`), and a parent builds or resumes its child in the child's own box. `backends/rust/scenarios/tests/a_machine_is_replayed_on_a_stack_smaller_than_itself.rs` replays the record-list scenarios on a stack a page smaller than the machine.
  - `scripts/gates/nostd-mcu.sh` holds, on `thumbv7em-none-eabihf`, these to `backends/rust/probes/nostd-footprint/footprint.budget`: what one more machine costs an image, the shared core's size, and the worst-case stack, with a first machine that uses `<history>` and `<parallel>` and again with two that use neither (`plain-documents`), in which no feature procedure and no procedure of the general walk may be linked. A call through a trait object or a feature's procedure pointer is resolved to the implementations and procedures its caller's source calls may reach. `backends/rust/probes/nostd-queue-size` guards the sizes of the types, not the frames.
- **Template Parity**: mirrors the C++ AOT templates (`process_transition.jinja2`, `state_machine_inl.jinja2`, `entry_exit_actions.jinja2`) — the policy answers the same questions the C++ `MicrostepHost` asks
- **Scripting**: Lua 5.4 via `mlua` crate (vendored, same as C++ default engine)
- **JSON Builtins**: `include_str!("../../../../sce/include/scripting/json_builtins.lua")` — shared with C++/Kotlin
- **Test Registration**: `linkme` crate for compile-time test registration (equivalent to C++ `AotTestRegistrar`)
- **Targets with no operating-system clock** (`wasm32-unknown-unknown`): a browser module is handed no clock by its target, only by its host, so the engine does not read one it does not have. An engine starts on `SceClock::Manual(0)` there instead of `SceClock::Hal`; the host moves time with `advance_time_us` (or `advance_time_ms`, a thousand microseconds each), or installs its own reading with `SceClock::SourceUs`, which answers microseconds, before `initialize`. What would have read the system clock is absent from the build rather than left in to stop the module: `run_until_completion` (it blocks the thread), `saved_state::wall_clock_ms` and the generated `save()` / `restore()` that call it (the host passes the wall time to `save_at` / `restore_with`). Generated ids carry no timestamp there, as under `no_std`. `StdHal` still exists and says what is wrong if a host asks for `SceClock::Hal` anyway.

### Kotlin/JVM & Android

Kotlin/JVM modules provide the same W3C SCXML compliance (202/202) on JVM and Android:

```
backends/kotlin/runtime      ScxmlScriptEngine interface (Kotlin Multiplatform)
backends/kotlin/rhino        Rhino ECMAScript engine (pure JVM, fastest on server)
backends/kotlin/lua           Lua 5.4 engine via JNI (fastest on Android)
backends/kotlin/quickjs      QuickJS engine via JNI (full ES6, native)
backends/kotlin/spring-boot-starter Spring Boot auto-configuration (@AutoConfiguration)
backends/kotlin/tests        W3C conformance (202/202, all 3 engines)
backends/kotlin/scenarios    Replay of an engine-neutral scenario against any generated machine
backends/kotlin/benchmark    JMH benchmarks (3-engine comparison)
backends/kotlin/android-app         Android real-device benchmark (Compose UI)
```

**Engine selection per platform**:
- **JVM/Spring** (default: Rhino): Zero JNI overhead, JIT-optimized, pure Java
- **Android/AAOS** (default: Lua 5.4): Native C via JNI outperforms Rhino on ART (3-8x faster for guard evaluation)
- **C++** (default: QuickJS): `SCE_SCRIPT_ENGINE=quickjs` in CMake

**Kotlin code generator**: `sce-codegen generate -l kotlin` — generates sealed interface hierarchies + coroutine-based state machines from the same SCXML sources.

- **The microstep**: `backends/kotlin/runtime/.../Microstep.kt` is the runtime's one transcription of W3C SCXML Appendix D — selection, conflict removal, exit and entry sets with their `<history>` and `<initial>` defaults, `isInFinalState` — function for function with the Go runtime's `microstep.go` and held to the same hand-worked answers (`backends/kotlin/tests/.../runtime/MicrostepTest.kt`). `StateMachineEngine<S, E>` drives it through a `Run` over its own configuration and history store — generated code touches neither — and runs `mainEventLoop` in the same shape as the other engines, in both the synchronous and the coroutine mode. The generated machine supplies its document's tables — child states, initial and history targets as written, document order, each transition as the microstep reads it, built once in a companion object — and one-state hooks (`firstEnabledTransition`, `onEntry(state, isDefaultEntry)`, `onExit`, `executeTransitionContent`, `executeHistoryDefaultContent`), for a machine with a `<parallel>` and one without alike. A `<history>` is named by a `HistoryId` rather than by a third type parameter, as in Go.
- **No method grows with the document**: the code of one JVM method is at most 65,535 bytes (JVM Specification, section 4.7.3), and kotlinc refuses a longer one with `MethodTooLargeException`. Measured 2026-11-05, before the fix: a large `datamodel="sce-static"` statechart's machine did not compile, because `executeTransitionContent` held the content of every transition inline; the selection, the entry and exit hooks, the companion object's class initialiser (every transition's constant and every structure table) and the per-variable save, restore and data setup had the same shape. Each element's code is now a method of its own — `onEntryOf<State>`, `onExitOf<State>`, `firstEnabledTransitionOf<State>`, `transitionContentOf<State>At<index>`, `historyContentOf<History>`, `startInvokeOf<State>At<n>`, `savedChildOf<State>At<n>` — and every dispatch, table and per-variable sequence is written by `tools/codegen/templates/kotlin/dispatch.kt.jinja2` in parts of at most `sce_build::kotlin::METHOD_ITEMS` (256) items of a fixed shape, the transition constants in holder objects (`TransitionsPart<n>`, packed by `kotlin::transition_parts`). Why the bound holds is stated at the constants: an item compiles to at most `ITEM_CODE_BYTES`, so a part is at most half the limit, and since every item names a class-file constant of its own and a class holds at most 65,535 (JVM Specification, section 4.1), no dispatch has more than 256 parts. What stays one method is what one element writes (one `<onentry>` block, one transition's content, one state's own transitions) and the class's own property initialisers. `sce-build/tests/no_generated_kotlin_method_grows_with_the_document.rs` holds the bound without a JVM; `backends/kotlin/method-size/fixtures/` is a document the old shape could not compile, which the Kotlin lane compiles and runs (`JvmMethodSizeTest`, in the module `:sce-kotlin-method-size` of its own so that its 1.5 MB machine is compiled once rather than in every compile of `:sce-kotlin-tests`).

### Go Backend

Go backend generates native Go state machines with Go 1.22+ generics:

```
backends/go/runtime      StatePolicy[S,E] interface, Engine[S,E] generic execution engine
backends/go/lua          Lua script engine via Shopify/go-lua (pure Go, no CGo)
backends/go/tests        W3C conformance (202/202)
```

- **Templates**: `tools/codegen/templates/go/*.go.jinja2` — ported from the Rust templates, and answering the same questions (`process_transition` / `entry_exit_actions` / `state_machine`)
- **The microstep**: `backends/go/runtime/microstep.go` is the runtime's one transcription of W3C SCXML Appendix D — selection, conflict removal, exit and entry sets with their `<history>` and `<initial>` defaults, `isInFinalState` — function for function with the Rust runtime's `helpers/microstep.rs` and held to the same hand-worked answers (`microstep_test.go`). `Engine[S, E]` drives it through `engineHost` and runs `mainEventLoop` in the same shape as the C++ and Rust engines. The generated policy supplies its document's tables — child states, initial and history targets as written, document order — and one-state hooks (`FirstEnabledTransition`, `ExecuteEntryActions`, `ExecuteExitActions`, `ExecuteTransitionContent`, `ExecuteHistoryDefaultContent`), for a machine with a `<parallel>` and one without alike
- **Generics**: `Engine[S comparable, E comparable]` with `StatePolicy[S, E]` interface. A `<history>` is named by the policy's `sce.HistoryID` rather than by a third type parameter, so the type a host names does not change for a fact only the policy uses
- **State/Event**: `type State int` + `const ( StateXxx State = iota )` pattern
- **Scripting**: Lua via Shopify/go-lua (pure Go, no C compiler required)
- **JSON Builtins**: `//go:embed json_builtins.lua` — shared with C++/Rust/Kotlin
- **Test Generation**: `sce-codegen generate-w3c -l go` generates test files per W3C test

### Python AOT Backend

Python AOT generates native Python state machines from the same SCXML sources, mirroring Rust/Go/Kotlin/C11. Distinct from the **Python Bindings (pybind11)** channel above: that path runs the C++ Interpreter at runtime; this path runs Python code emitted at build time.

```
backends/python/runtime    Engine[S,E] generic execution + StatePolicy ABC + IScriptEngine
                      └── sce_runtime/scripting/lua_engine.py   Lua 5.4 via lupa
backends/python/tests      W3C conformance (202/202), pytest harness, in-process HTTP echo server
sce-forge-runtime/    Non-MCU Forge kinds: codec / filter / interpolation / lookup /
  python/             observer / procedure / timer (mirrors `backends/rust/forge-runtime/src/`)
```

**Channel separation (backends/python/runtime/README.md)**:

| Package | Mode | Mechanism |
|---|---|---|
| `sce` (`backends/python/bindings/`) | **Interpreter** | pybind11 → C++ Interpreter parses SCXML at runtime |
| `sce_runtime` (`backends/python/runtime/`) | **AOT** | Generated `*_sm.py` is the SM; this runtime is a generic driver |

**Architecture**:
- **Code Generator**: `sce-codegen generate-w3c -l python` + `tools/codegen/templates/python/*.py.jinja2`
- **The microstep**: `sce_runtime/microstep.py` is the runtime's one transcription of W3C SCXML Appendix D — selection, conflict removal, exit and entry sets with their `<history>` and `<initial>` defaults, `isInFinalState` — function for function with the Rust runtime's `helpers/microstep.rs` and held to the same hand-worked answers (`backends/python/tests/microstep/`). `Engine` drives it through `_MicrostepHost`; the generated policy supplies the document's structure as written (child states, initial targets, `<history>` elements), which of one state's transitions an event enables, and the executable content of states and transitions
- **Template Parity**: ported from the Rust templates (state_machine / entry_exit_actions / process_transition / scriptengine_helpers / invoke_methods). Per-action emission lives in `tools/codegen/templates/python/actions/{assign,cancel,log,raise,script,send}.py.jinja2`; recursive `<if>` / `<foreach>` stay in `_actions.py.jinja2` so nested children can recurse through `emit` without a circular Jinja2 macro import
- **Scripting**: Lua 5.4 via `lupa` (PyPI), same ECMAScript→Lua transformer (`to_lua_expr` / `to_lua_guard` / `to_lua_script`) every other Lua-family backend uses. DOM bridge (`getElementsByTagName` / `getAttribute`) uses `xml.etree.ElementTree` + a thin `_DomElement` wrapper in `lua_engine.py`, mirroring `backends/rust/lua::dom::XmlRef`
- **State/Event**: `IntEnum` members named in UPPER_SNAKE_CASE; identifiers normalised via `to_python_const` filter
- **HTTP**: `backends/python/tests/conftest.py` spawns an in-process `http.server.HTTPServer`, on the port `SCE_W3C_HTTP_PORT` names or one the kernel assigns, mirroring `tests/w3c/standalone_http_server.js` — no Node.js dependency in the AOT CI lane
- **Mesh**: Permanently rejected at codegen via `reject_python_unsupported_features` per C++-first mesh policy (same as Go / Kotlin)
- **Forge kinds**: Same admission as C++/Kotlin/Go — non-MCU kinds (Statechart / Transform / Lookup / Condition / Procedure / Aoi / Stream / BoundedCollection) ship; MCU-class kinds (Link / BufferPool / Worker) are rust+c11-only per `forge/codegen_matrix.rs::kind_class`

**Build & Test**:
- Codegen: `cargo build --bin sce-codegen --features cli -p sce-build && ./target/debug/sce-codegen generate-w3c -l python`
- Install runtime: `pip install -e backends/python/runtime/` (single hard dep: `lupa>=2.0`, for the `lupa.lua54` module the runtime imports; a distribution's `python3-lupa` 1.x has no such module and does not satisfy it)
- Test environment: `scripts/install_sce_python.sh` builds a venv at `~/.local/share/sce-python/<revision>/` with the runtime's dependencies read from its `pyproject.toml` plus pytest and the packages the suites import; the `w3c-python`, `authoring-core` and `targets` gates run on it where it exists and on `python3` otherwise. The build machines get it as the `[platform.linux.tools.sce-python]` tool of `bx.toml`
- Run W3C suite: `pytest backends/python/tests/generated/` — 202/202, ~1.5 s wall clock
- CI: `.github/workflows/w3c-tests.yml::test-python` (family-member AOT lane, sibling to `test-rust` / `test-kotlin` / `test-go`); the pybind channel rides `test-python-bindings`

---

## Key Principles

1. **W3C SCXML Compliance is Non-Negotiable**: every backend's W3C arm must be green — C++, Rust, Kotlin, Go, Python **and C11**, each with a job in `w3c-tests.yml`. The count is not written here because it is not one number: the five listed first run 202 cases, and the C11 arm runs 204 (its lane's own accounting, `test-c11`). This principle said "All 202 W3C tests ... on all backends (C++, Rust, Kotlin, Go, Python)", which omitted a backend that has had a lane since the round that added it and asserted a single total across arms that count differently.
2. **Always Generate Code**: Never refuse generation of W3C SCXML — always produce a working implementation rather than degrading to a runtime fallback. This principle is scoped to the W3C language, and the scoping is load-bearing: an `sce:`-namespace capability that the selected backend has no emission path for is a build-time refusal, not a generation SCE owes the author. Per Principle 8 such a gap is a scope rule rather than unfinished work, so the construct is an error that names the backends which serve it, never a declaration the generator accepts and silently does not service. `<invoke type="sce:mesh-rpc">` was the standing example until §mesh-19's host router gave every backend a route for it (`SCE_MESH.md` §9.5); a gate is retired when that happens, not when this principle is read unscoped — which is why the scope is written here rather than left to be inferred.
3. **Automatic Optimization**: Code generator decides AOT vs Interpreter internally per component
4. **Lazy Initialization**: Pay only for features actually used in SCXML
5. **Zero Duplication**: AOT and Interpreter share core W3C logic through Helper functions
6. **You Don't Pay for What You Don't Use**: 4-tier library structure — link only what you need
7. **Multi-Backend Parity**: Same SCXML sources, same codegen pipeline, same W3C compliance across C++/Rust/Kotlin/Go/Python/C11 — six backends that emit, the ones `forge::codegen_matrix::emitting` derives from the codegen matrix. `Language::ALL` also carries Swift, which is decided at every site that decides per backend and writes a statechart in part (`forge::codegen_matrix::ships_in_part`): a `datamodel="null"` machine is generated, every other construct is refused by name, and every Forge kind is refused for it with `codegen/generic-kind-backend-emit-missing`. `sce-build/tests/a_backend_with_no_emitter_is_refused.rs` holds each entry point to that. A check that holds every backend to what one of them writes iterates `emitting`, which leaves Swift out until nothing it refuses is left. Principle 8 scopes what parity does NOT cover.
8. **Parity Scope**: Multi-backend parity covers W3C SCXML codegen. Mesh (the SCE-specific distributed capability) is out of that parity obligation: per-backend mesh expansion is case-by-case, gated on explicit demand, and a backend without a mesh arm refuses the construct at build time rather than emitting a machine that ignores it (Principle 2's scoping). **Which** backends carry one is not stated here. This principle used to name the set by hand — "`tools/codegen/templates/mesh/` contains only `cpp/`" — which is a claim about the tree written somewhere the tree cannot correct, and the same hand-written set had already gone stale one layer down (`SCE_MESH.md` §1 listed five non-mesh backends and omitted C11). The set now lives in exactly one place: `SCE_MESH.md` §9.5's table, derived from `tools/codegen/templates/mesh/<dir>/` and held to both the template tree and the CLI's actual answer by `sce-build/tests/mesh_rpc_backend_contract.rs`. The first expansion made under this rule was not a second generated router but a host one (`SCE_MESH.md` §19): every other backend lowers Mesh sends and requests to host-served types and lets the host's router carry them, so the table now names a route per backend rather than a refusal. The clause that used to read "`SCE_MESH.md` stays agnostic to implementation count" is amended accordingly and deliberately: what it barred was a hand-written count drifting in the contract document, and a table a test regenerates the answer against is not that. The scope RULE still lives here; only the roster moved. The AOT `<parallel>`-final template stays partition-awareness-free for single-process machines; the partition-aware branch lives in `tools/codegen/templates/mesh/cpp/parallel_final.jinja2` (rule 12 designation in SCE_MESH.md §14 — root partition hosts tracker + local `done.state` raise, non-root partition emits wire 21 only) and is the sole coupling point between mesh deploy.yaml and AOT template shape, and lands atomically with the §16.5 `ParallelCompletionTracker` runtime and the rule 12 validator.
9. **One Portable Document, Compiled Per Target** (ADR 0003, `docs/adr/0003-one-portable-document-compiled-per-target.md`): a statechart is authored once and compiled into each backend's own language. A runtime script engine is the **fallback for what cannot be decided at build time**, not a stage of the pipeline — the generate manifest's `script_engine_causes` names every remaining reason with its location, and that population is measured corpus-wide and ratcheted so it cannot grow unremarked. Native prefixes (`cpp:`, `kt:`) stay an **escape hatch**: admitted where the rule around them is about data model languages, because native code is not one (`is_native_script` says so for `<script><cpp>` already), and **counted**, because a document that uses one is no longer portable. This is what protects Principle 7 — a dialect per backend would author the same machine six times and end parity rather than serve it.

## Traceability Ownership Boundary

§5.O traceability (sourcemap JSON + addr2sce + per-symbol SCE-MAP markers) and §6.2.6 generated-source drift detection cover the files SCE emits directly. Files produced by external meta-generators (protoc, bindgen, cbindgen, capnproto), build-system wrappers (CMake / Cargo `build.rs` / Bazel), and hand-authored sources are out-of-scope by design.

**In scope (SCE owns):**

- Every file `sce-codegen` writes: `*_sm.{rs,cpp,h,kt,go,py,c}`, `mod.rs`, per-machine `sce_sourcemap.json` sidecars.
- The §6.2.6 drift header is the canonical SCE-ownership marker. Files carrying a `// SCE-GENERATED — DO NOT EDIT` block with an embedded `source-hash` line are SCE-traced; files without that header are out-of-scope.

**Out of scope (SCE does not trace):**

- Output of external meta-generators (protoc-generated `.pb.go`, bindgen-generated FFI bindings, etc.).
- Hand-authored sources next to generated files (test harnesses, integration drivers).
- Build-system wrappers and shell scripts.

**The transitions of a machine** are one fact with two surfaces, the `sce-codegen transition-table` export and the constant table a document that declares `sce:transition-table="emit"` is generated with in every backend, both rendered from one list (`transition_records`); see `docs/SCE_TRANSITION_TABLE.md`.

**A statechart as a pure transition function** is a third reading of the same list. A document that declares `sce:transition-function="emit"` and keeps to the subset where every macrostep is one microstep and one leaf fixes the configuration (SCE Accepted Subset §2.21, refused otherwise by `scxml_transition_function`) is generated with a file beside its machine that depends on no SCE runtime: the next state for every (leaf, event) pair. The table is computed once at build time by `TransitionFunction::of` (`sce-build/src/transition_function.rs`) from `transition_records` and the `event_descriptor` matcher — the selection rule applied to one leaf, so no build-time executor exists or is needed — and each of the six backends' templates renders that value through one seam (`generator::transition_function_files`), in a namespace of its own beside the machine's. Every engine — the five generated runtimes, the C++ AOT engine and the Interpreter — is held to the generated function pair by pair, through the integration stems `flat_lifecycle` and `nested_lifecycle`; see `docs/SCE_TRANSITION_FUNCTION.md`.

**Why a boundary, not a recursive ownership chain.** A single-vendor traceability map for a multi-tool pipeline would couple SCE's release cadence to every upstream tool's output format. The textbook answer — established by the JavaScript source-maps spec over twenty years — is that each stage in a toolchain emits its own sourcemap, and integration happens via sourcemap chaining at the consumer side. Single-Responsibility Principle and Bounded Context (DDD) both point the same direction: SCE traces what SCE emits, external tools trace what they emit, and the consumer composes chains as needed.

**addr2sce semantics.** When `sce-codegen addr2sce` cannot find a symbol in the SCE sourcemap (or the embedded `// SCE-MAP:` marker), it returns an explicit not-found rather than silently degrading or guessing. The not-found is the correct answer for symbols that originate in code SCE did not emit; pretending to resolve them would be a silently-broken hook.

**PC resolution.** `--pc` / `--hardfault` add one hop in front of that lookup: an address is mapped to the function symbol containing it by reading the ELF **symbol table**, not a DWARF line program. The SCXML coordinates live in the sourcemap, so a line program would only re-derive the generated-language line the sourcemap supersedes — and `.symtab` survives `--strip-debug`, which is the shape an MCU image ships. Containment is `[st_value, st_value + st_size)`: an address in inter-function padding is a not-found for the same reason an unknown symbol is, because attributing a fault to the nearest preceding function names the wrong state. On ARM the Thumb bit is cleared from `st_value` so a function's own first instruction resolves. `--hardfault` applies this per stack frame and exits non-zero when any frame is unattributable — a triage narrative with a silent hole in it is worse than one that says where it stopped.

**Walker contract.** `forge::sourcemap::validate_emitted_files_have_markers` runs after every `cmd_generate` / `cmd_generate_w3c` success path. It walks `out_dir` recursively, identifies SCE-emitted files by the presence of a §6.2.6 drift header, and verifies each one contains at least one `SCE-MAP:` marker line. Files without a drift header are silently skipped (out-of-scope per this section). A drift-headered file with no `SCE-MAP:` marker fires `traceability/meta-generated-source-line-marker-missing` — a codegen-internal invariant violation indicating a template regressed (added a backend, removed a marker macro call) without anyone noticing.

**Future extension — external sourcemap chaining.** When an SCE consumer eventually wraps SCE output behind an external meta-generator that the consumer wants in one resolution chain, the textbook path is a `deploy.yaml` `external_sourcemaps:` field listing each upstream tool's sourcemap path. `addr2sce` chains them at lookup time rather than merging them at emit time, preserving the boundary above. Until a consumer surfaces with that requirement, the field stays unbuilt per `feedback_planned_not_yagni.md`.
