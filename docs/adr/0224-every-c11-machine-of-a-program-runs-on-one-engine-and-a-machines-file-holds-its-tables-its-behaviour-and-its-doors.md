# ADR 0224 — Every C11 machine of a program runs on one engine, and a machine's file holds its tables, its behaviour and its doors

- Status: Accepted (2026-12-11), at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked. Steps 1 and 2 of the
  landing order below land with this record; steps 3 and 4 are decided here and land in changes of their own.
- Date: 2026-12-11
- Requested by: a downstream consumer, 2026-12-11, measuring C11 images on a microcontroller: one machine 3,174 B, two
  6,358 B, of which 1,618 B of the first machine were the second's again.
- Carries out: ADR 0064 decision 8 for the C11 backend, with what ADRs 0068, 0074, 0125, 0127, 0135 and 0142 later gave
  the Rust runtime.
- Amends: ADR 0110 D3 (what the gate weighs, and the pair of decision 7), which gains an "Amended by: ADR 0224" line in
  this landing; ARCHITECTURE.md "C11 Backend Layering".
- Scope: `backends/c/runtime` (the library `sce_c_engine`: `engine/*.c`, `include/sce/engine/*.h`, its CMake),
  the top-level install, `sce-build/src/generator.rs` (`c11_engine_tables`), `tools/codegen/templates/c/`, the
  suites that link a generated machine with `cc` (`sce-build/tests/common/c_engine.rs`), the gate `c11-mcu` and
  its budget, and the lanes that read the engine's sources.

## Context

ADR 0064 made Appendix D a procedure the Rust runtime runs once per program, over constant rows each machine
brings, and left the C11 and C++ backends the same direction (decision 8). The C11 backend still printed the
whole of Appendix D into each machine (`c/microstep.jinja2`): the sets, the walks, the entry and exit procedures,
over bitmaps and per-machine tables. Its numbers were the same for every machine; only the document differed. A
consumer that links two machines into one image measured the second machine's copy at about half of its cost.

The rows ADR 0064, 0067, 0125, 0127 and 0135 settled are already computed for every document by one function of the
generator (`sce_build::document_tables`), and the Rust runtime's procedures read only them. Nothing about the
procedures is Rust's; what is left to decide is the C spelling of the rows, where the procedures live and how a
machine reaches them.

## Decision

### 1. The rows are the Rust rows, in the same bits

`sce/engine/tables.h` declares the rows of a document as the Rust runtime does, field for field and bit for bit:

- a state is its position in document order (`sce_state_id_t`, 14 bits): its row holds its parent, the last id of its
  subtree and its kind in the two top bits of its initial transition (6 bytes); a state's children are not stored;
- a `<history>` is its position among the document's histories: its row holds its parent with the deep flag in the top
  bit, and its default transition;
- a transition is its row: written transitions by source in document order, then the initial transitions, the
  history defaults and the document's own initial transition; its row holds the source with the internal and
  has-content flags, and its only target or a list in the pool (`SCE_TARGET_LIST`), count first;
- the row walk's entry paths (ADR 0125), the selection rows (ADR 0127) and the candidate rows (ADR 0135), each a pool
  of lists with the count first, each distinct list once.

`SCE_ENGINE_ABSENT` (0x3FFF) stands for an absent id. The generator writes the rows with the macros of the header
(`SCE_STATE_ROW`, `SCE_TRANSITION_ROW`, ...), from `c11_engine_tables` in `generator.rs`, which reads
`DocumentTables::of`, the function the Rust machine's rows come from, so a document is one set of numbers in both
backends.

The machine's enumerations are the rows' numbering: a state's enumerator is its id (so the C11 state enumeration is
in document order, no longer alphabetical, and a state's bit in the configuration word is its id), a history's is its
id plus one (`_HIST_NONE` stays 0), and an event's is its number in `rust_numbered_events` plus one, with
`_EVENT_NONE`, 0, the null event that selects eventless transitions. The selection and candidate rows are
renumbered so, and name each event by its enumerator (`<MACHINE>_EVENT_GO`), so the compiler holds every row to the
enumeration the header declares; a state's candidate cells stay in ascending order of the event.

### 2. One library, compiled once: `sce_c_engine`

The procedures are C sources of the runtime, `backends/c/runtime/engine/`, built into the static library
`sce_c_engine` (alias `SCE::sce_c_engine`), C11, freestanding (only `<stdbool.h>`, `<stddef.h>` and `<stdint.h>`)
and allocation-free. Its public headers are `sce/engine/tables.h` and `sce/engine/engine.h`; `engine_internal.h`
stays beside the sources. The procedures are the Rust runtime's, procedure for procedure: selectTransitions over the
selection rows or the candidate rows, removeConflictingTransitions, computeExitSet, exitStates with the recording of
histories, computeEntrySet over an explicit walk stack (the Rust `WalkStep`), enterStates, exitInterpreter and
isInFinalState.

### 3. Each feature is a unit, reached only through the tables

What only some documents need is a unit of its own, reached only through a pointer of the tables, as the Rust runtime
reaches `HISTORY` and `PARALLEL`: `general_walk.c` (`sce_engine_general_walk`), `row_walk.c`
(`sce_engine_row_walk`), `history.c` (`sce_engine_history`) and `parallel.c` (`sce_engine_parallel`), over
`microstep.c`, which every machine uses. A document's tables name the walk it is served by and name the history and
parallel procedures exactly when it has a `<history>` or a `<parallel>`. Linked from an archive, an image therefore
takes no unit no machine of it names; the units are compiled with `-ffunction-sections -fdata-sections` where the
compiler has them, so a deployment that collects sections drops what no call reaches within a unit too. No feature is
a build flag: there is no form of the engine an image chooses.

### 4. A machine brings its tables, its behaviour and its run store

A machine reaches the engine as a `sce_behaviour_t`: a table of hooks (`sce_behaviour_ops_t`), the machine pointer
handed back to each, and its run store (`sce_run_store_t`). The hooks are what is the machine's own:

- `guard_holds`, asked of a written transition the event enables, in the order the state's transitions are written,
  until one holds (ADR 0127), so a guard runs exactly where Appendix D's selection runs it;
- `exit_state` and `enter_state` (onexit and the cancel of invocations; onentry, the late-bound data, the done
  events, and the initial transition's content when the state is entered by default);
- `execute_transition_content`, asked only of a row that has content;
- `execute_history_default_content`, NULL for a document with no `<history>`;
- `take_transition`, a test component's take before any exit (docs/SCE_TEST_PROFILE.md §4.4), NULL for a statechart;
- `first_enabled_transition`, asked only of tables that carry no selection rows, which a generated machine's always do.

The run store is numbers, the same for every machine, which the procedures read and write themselves: the
configuration (the machine's `active` word) and each history's record and recorded flag, by the history's id
(`policy.history_records`, `policy.history_recorded`). Whether a run ended is read from the tables, not from a hook:
a microstep answers the top-level `<final>` it entered (`sce_entered_t::ended_in`) and the atomic state the last
targeted transition brought the machine into (`current`, which a saved state names), as ADR 0123 has the Rust
engine answer them.

The generated machine prints its rows as `static const` data (`c/engine_tables.jinja2`), its hooks and the doors
the main event loop calls (`c/microstep.jinja2`: `select_transitions`, `microstep`,
`enter_initial_configuration`, `exit_interpreter`), which tell the trace port and the transition observer what the
engine did, by the source and position a transition has in its source (`sce_tables_position_in_source`). The
structural questions the rest of the machine asks (a state's parent, its kind, its children) read the same rows.

### 5. Storage is the document's size, and the caller's

The engine holds no state. Every buffer a call works in is a `sce_workspace_t` the caller hands it: the sets of
states (`SCE_ENGINE_STATE_SETS` sets of the store's words), the walk stack and the history default contents a
microstep owes, sized by the generator from the document (`MicrostepBounds::entry_walk` and `history_defaults`) and
declared by each door where it calls, and the selection's list (`MicrostepBounds::enabled`). A buffer a call
outgrows is a fault of the generator and stops the program (`sce_engine_fault`).

### 6. The ABI

The engine's interface is C: the five entry points of `engine.h`, the row and procedure types, and the four
procedure constants, all `extern "C"` under C++. A machine compiled against one release of the headers links the
library of the same release; the rows' encoding is the Rust runtime's and changes with it, under the same records.
The C11 machine keeps its configuration in one 32-bit word, so the configuration and each record are one word
(`words` = 1); the engine itself takes any number of words.

### 7. What a second machine costs, and how it is measured

The gate `c11-mcu` (ADR 0110 D3) compiles the engine once with D3's flags into an archive and links every image
against it. It weighs:

- each machine's own objects, its tables, its behaviour and its doors (`<MACHINE>_<FIGURE>`);
- the engine once, every unit of it (`SHARED_ENGINE_<FIGURE>`), held to the same budget and tolerance;
- one machine's share of an image, its objects and the engine's units its image links, which may exceed the code it
  had when it carried its engine inline (`<MACHINE>_INLINE_CODE`, the last pinned figures) by at most
  `ONE_MACHINE_GROWTH_BYTES`, 1,024 bytes: what a program of one machine may pay for an engine a second machine
  shares. A first measurement past it is a decision for the commit that pins the figures;
- the pair: the first machine of `PAIR` is linked again with the second's objects beside it, and what the image grows
  by is held to the second's own objects within the bytes of alignment (`PAIR_SLACK_BYTES`), with no engine unit the
  first did not already link. That is the probe of this record: a second machine costs its tables and its behaviour.

The figures of the machines and the engine are unmeasured in this landing (written where no ARM compiler could run);
the gate's first run reports them and fails as unmeasured until a commit pins them.

### 8. Migration, and what stays the same

Nothing a host calls changes: the doors, the structs, the accessors. What changes for a host is that a program that
compiles a generated machine itself links the engine: a CMake consumer does already, since `sce_c_runtime` links
`sce_c_engine` (so `sce_add_forge`, `sce_c_link_runtime` and `find_package(SCE COMPONENTS forge_runtime_c)`,
whose export set installs it, carry it); a program built without CMake adds the sources of
`backends/c/runtime/engine/`. The numeric values of the state and history enumerators change (document order); a
host that names states by their enumerators or by `_state_name` sees no change, and one that stored their numbers
stored them against a promise no header made. Where a refusal of a saved state scans the states in enumerator
order, the first state it names among several at fault is now the first in document order.

The W3C vectors and the recorded traces are unchanged: the procedures are Appendix D's, as before, and the order of
every exit, entry, content and guard is the appendix's.

## Landing order

1. The library `sce_c_engine`, its headers and a unit test over hand-written tables (`c11_unit_engine`).
2. The C11 templates switched to it, the generator's `c11_engine_tables`, the suites that link a machine with `cc`,
   the probe in the gate and the budget's unmeasured figures. The generated C11 trees are regenerated by the build;
   no committed tree holds a C11 machine.
3. The main event loop, the queues, start and stop moved into the engine over the same behaviour, so the doors left
   in a machine are its own (`_init`, `_step`, `_raise_external` and the accessors) over one loop of the runtime.
4. Each cold diagnostic (a refusal's text, a platform error's reason) written once in the runtime as one body over an
   offset into a machine's table of texts, so a machine brings the texts and not the code that writes them.

## Alternatives

- **Keep the procedures in the template, and have the linker fold identical code.** Identical-code folding is not
  portable, does not fold code specialised by constants, and leaves every machine's source a copy of Appendix D;
  Zero Duplication asks for one transcription.
- **A header-only engine of `static inline` functions.** Each translation unit compiles its own copy, which is the
  cost this record removes.
- **Build flags that remove features.** A program of two machines would have to be built for the union, and the
  flag would be a second source of truth beside the tables; a unit reached only through the tables is removed by the
  linker with no flag.
- **The C++ engine's shape (templates per policy).** C has no templates; the rows are data, read by one function.
