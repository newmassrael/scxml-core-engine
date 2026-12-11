# ADR 0224 — Every C11 machine of a program runs on one engine, and a machine's file holds its tables, its behaviour and its doors

- Status: Accepted (2026-12-11), at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked. The four steps of the
  landing order below land with this record, each a change of its own.
- Date: 2026-12-11
- Requested by: a downstream consumer, 2026-12-11, measuring C11 images on a microcontroller: one machine 3,174 B, two
  6,358 B, of which 1,618 B of the first machine were the second's again.
- Carries out: ADR 0064 decision 8 for the C11 backend, with what ADRs 0068, 0074, 0125, 0127, 0135 and 0142 later gave
  the Rust runtime.
- Amends: ADR 0110 D3 (what the gate weighs, and the pair of decision 7), which gains an "Amended by: ADR 0224" line in
  this landing; ARCHITECTURE.md "C11 Backend Layering".
- Scope: `backends/c/runtime` (the library `sce_c_engine`: `engine/*.c`, `include/sce/engine/*.h`, its CMake, and
  its unit tests `c11_unit_engine` and `c11_unit_engine_loop`),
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
and allocation-free. Its public headers are `sce/engine/tables.h`, `sce/engine/engine.h`, `sce/engine/loop.h`
(section 9) and `sce/engine/texts.h` (section 10); `engine_internal.h` stays beside the sources. The procedures are the Rust runtime's, procedure for procedure: selectTransitions over the
selection rows or the candidate rows, removeConflictingTransitions, computeExitSet, exitStates with the recording of
histories, computeEntrySet over an explicit walk stack (the Rust `WalkStep`), enterStates, exitInterpreter and
isInFinalState.

### 3. Each feature is a unit, reached only through the tables

What only some documents need is a unit of its own, reached only through a pointer of the tables, as the Rust runtime
reaches `HISTORY` and `PARALLEL`: `general_walk.c` (`sce_engine_general_walk`), `row_walk.c`
(`sce_engine_row_walk`), `history.c` (`sce_engine_history`) and `parallel.c` (`sce_engine_parallel`), and
`tick.c`, reached only through the door of a machine that schedules a delayed send, over `microstep.c`,
`main_loop.c` and `texts.c`, which every machine uses. A document's tables name the walk it is served by and name the history and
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

The generated machine prints its rows as `static const` data (`c/engine_tables.jinja2`), its hooks and the
procedures its loop's hooks call (`c/microstep.jinja2`: `select_transitions`, `microstep`,
`enter_initial_configuration`, `exit_interpreter`; section 9), which tell the trace port and the transition observer what the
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
procedure constants; the loop's six entry points, its hook tables and its layout (`loop.h`, section 9); and the
reading of texts (`texts.h`, section 10); all `extern "C"` under C++. A machine compiled against one release of the headers links the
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

The pair is `plain_footprint_probe` and `static_counter`. Both are served by the row walk and neither has a
`<history>` or a `<parallel>`, so their tables name the same units; the first is the one that schedules a delayed
send, so it is the one whose image links `tick.c` (section 9), and every unit the second's doors reach is one the
first's image has linked already.

The figures of the machines and the engine are unmeasured in this landing (written where no ARM compiler could run);
the gate's first run reports them and fails as unmeasured until a commit pins them.

What that first run should show, with the four steps in:

- **The pair passes.** `static_counter` beside `plain_footprint_probe` links no engine unit the probe did not
  (`microstep.c`, `row_walk.c`, `main_loop.c`, `texts.c` and `tick.c` are all the probe's already; the second
  does not schedule, so it would not reach `tick.c` at all), and adds its
  own objects within `PAIR_SLACK_BYTES`: its rows, the hooks of its behaviour and of its loop, its doors, its
  packed names, and the two static loop tables (`sce_loop_ops_t` and `sce_loop_layout_t`). What it no longer adds
  is what the consumer measured as repeated: the selection, the exit and entry sets, the walk, the main event loop
  with its budgets, the start and the stop, the polling of delayed sends, and the switch statements that wrote each
  state's name and each refusal's text.
- **Each machine alone is within its 1,024 bytes.** A machine's share is its objects and the units its image
  links. Against the code it carried inline, it pays for the generality of one engine: the calls through the hook
  tables in place of direct calls, the tables themselves (one `sce_behaviour_ops_t`, one `sce_loop_ops_t` per form
  it prints, one layout and, for a machine that schedules, one `sce_tick_ops_t`), the hooks' entry and exit, and the
  procedures the row walk shares with the general walk that a single machine's inline code had specialised away. It
  saves the cases of its name and refusal switches, now packed bytes, and the warning text it repeated per door.
  The engine's own figures (`SHARED_ENGINE_*`) are every unit, `general_walk.c`, `history.c` and `parallel.c`
  among them, so they are larger than any one machine's share of them. The
  record expects the difference to be a few hundred bytes for `static_counter` and `plain_footprint_probe`, and well
  inside the bound for the larger machines, whose saved switches are longer. A first measurement past the bound is
  the decision section 7 names, never a widening of the bound in the commit that pins.
- **`TOLERANCE_BYTES` (64) holds for every figure from the second run on.** The figures are one pinned compiler's
  and reproduce byte for byte, so the first run pins them and the band then serves its purpose of letting a shared
  header move a figure by a few instructions.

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

### 9. The main event loop is the engine's, over the machine's queues

`main_loop.c` is Appendix D's mainEventLoop, once: the eventless microsteps of a macrostep, the draining of the
internal queue, the taking of the next external event, the bound of a macrostep and the external budget of a call,
and the doors over them, `sce_engine_start` (the initial entry and the first macrostep), `sce_engine_step` (one
external event), `sce_engine_run` (until the external queue is empty or the run ends) and `sce_engine_stop`.
`tick.c` is the polling of delayed sends (`sce_engine_tick`): the clock, the next due entry, the cut of a turn,
and the delivery of each due send before the loop runs. A machine reaches the loop as a `sce_loop_t`: its hook
table (`sce_loop_ops_t`) and its layout (`sce_loop_layout_t`), both `static const` in its file
(`c/loop_hooks.jinja2`, `c/main_event_loop.jinja2`).

- **The queues stay the machine's.** Their storage is sized by the document (ADRs 0076 and 0132) and their entries
  are the machine's event type, with its payload; the engine never reads an entry. It asks a hook to take the next
  event off each queue (`take_internal`, `take_external`), and the hook answers whether it took one, dropped one,
  found the queue empty, settled the run or ended it. What the loop reads itself is numbers: whether the machine runs,
  has ended or was cut, its microstep count, and how many events wait on each queue, at the offsets the layout gives
  (`offsetof` of the machine's struct), with the bound of a macrostep and the default budget of a turn.
- **The payload, the discard of an event no transition takes, and the platform errors are the machine's hooks**
  (`external_taken`, `internal_refused`, `event_chain_cut`), since what they write is the machine's fields; the
  loop calls each at the one place Appendix D reaches it.
- **The internal queue is always linked.** `_raise` is a door of every machine, so a document with no `<raise>`
  still has a queue a host may fill; what is not linked is the code that has nothing to do: `tick.c` is reached only
  from `_tick` and `_advance_time_us`, which a machine prints only when it schedules a delayed send, and the payload
  hooks are printed only for a machine whose events carry data.
- **The body of a platform error stays the machine's.** A platform error is raised onto the machine's internal queue
  with the machine's event type and its data, so its body is the machine's `_raise`; the loop asks for it through a
  hook rather than holding a second copy of the queue's code.
- **Construction stays the machine's.** `_init_construct` writes the document's fields (the data model, the
  clock, the queues' storage), which are the machine's alone; the engine's start is what follows it. A machine
  started by its parent (`_invoked_enter`, `_init_with_parent`) opens its turn and enters on its own side, since
  the parent's loop drives its macrosteps.
- **A section attribute.** A machine deployed with `platform.c11_section_attribute.class` keeps every function of
  its own in that section (`SCE_SM_FN`), its loop hooks among them; the loop itself, now the engine's, is where the
  engine's units are, the default section, as the procedures of section 2 already were.

A document of the compiled class prints its walk a second time (ADR 0168): that form names its own `step`, `exit_run`
and `enter_initial` hooks in a second `sce_loop_ops_t` and shares every other hook and the layout with the first.
`c11_unit_engine_loop` holds the loop to the order of the hooks Appendix D calls, over a machine written by hand.

### 10. A cold text is data a machine brings, read through one body

A text a host asks for but no macrostep reads (a state's name, an event's name in a trace, why a configuration was
refused, why a door was refused) is cold. A machine used to print one `switch` per kind, a case and a literal for
each text. Now a machine packs its texts into one array, each closed by a NUL (`k_state_names` in document order,
`k_event_names` in the order of the event enumeration, `_EVENT_NONE`'s empty name first), and reads the one it
wants at its number through `sce_engine_text_at`; `_state_from_name` finds a number back through
`sce_engine_text_index`, over the same array, so the pair ages together. The texts every machine shares are the
runtime's, written once in `texts.c`: the ten rejections of a configuration, at the numbers every machine's
`_configuration_rejection_t` gives them (a static assertion in each machine holds the numbering). The warning a
machine gives when its host moves a clock it does not own is written once too, in `tick.c` and declared beside the
polling in `loop.h`, since only a machine that schedules a delayed send has the door that gives it
(`_advance_time_us`); a machine prints it under the label of the door the host called. Every machine names
`texts.c` (its `_state_name` is a door), so what `texts.c` holds is what every machine needed anyway. A machine writes only the texts of its own rejections (the host's acts, the script session). What a
host reads does not change, text for text.

The trace port and a saved state name states through `_state_name`, so they read the packed names too. The event
names a saved state writes (`c/saved.c.jinja2`) keep their own `switch`: a saved state is a translation unit of its
own, compiled only for a machine whose host saves it, and reading the machine's packed event names would make the
names of every machine with a trace port or a saved state one array where today each has its own reader.

## Landing order

1. The library `sce_c_engine`, its headers and a unit test over hand-written tables (`c11_unit_engine`).
2. The C11 templates switched to it, the generator's `c11_engine_tables`, the suites that link a machine with `cc`,
   the probe in the gate and the budget's unmeasured figures. The generated C11 trees are regenerated by the build;
   no committed tree holds a C11 machine.
3. The main event loop (section 9): `loop.h`, `main_loop.c` and `tick.c` with `c11_unit_engine_loop`, then every
   machine's loop moved onto them, its doors (`_step`, `_tick`, `_run`, `_stop`, the initial entry) one call of
   the engine each, the tests and mutation cases that named the loop's printed lines re-aimed at the engine's
   sources and the hooks, and the pair of the gate set to two machines of the same units.
4. The cold texts (section 10): `texts.h` and `texts.c`, a case of `c11_unit_engine` over them, and every
   machine's name, rejection and warning texts read through them.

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
