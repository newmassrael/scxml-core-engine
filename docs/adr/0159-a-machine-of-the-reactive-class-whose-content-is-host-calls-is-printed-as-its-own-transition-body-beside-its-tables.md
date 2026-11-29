# ADR 0159 — A machine of the reactive class whose content is host calls is printed as its own transition body beside its tables, and a proof over every pair binds the two

- Status: Rejected (2026-11-29), by its own rule: the consumer's measurement failed criterion 3 (section
  "Measurement and verdict"). The owner confirmed the rejection on 2026-11-29 and did not move the criterion after
  the data. Superseded by ADR 0168, which takes this record's prototype by cherry-pick and holds it to criteria fixed
  before its own measurement. The body below is the record as proposed and is not rewritten.
  (Proposed 2026-11-28: a prototype for the Rust backend landed with this record, to be accepted on the measurement of
  section "Acceptance" or rejected if that measurement failed a criterion.)
- Date: 2026-11-28
- Amends: ADR 0064 (decision 6, "there is one structure and no build mode": a document of the compiled class is
  printed in two forms of one structure, its tables with the shared interpreter and its own transition body, and the
  document's class, a fact of the document, decides which one the name a host uses stands for; no cargo feature,
  `cfg`, build option or image chooses).
- Related: ADR 0125 (decision 1, a document's fixed facts are computed when it is built; decision 2, the class whose
  exit and entry sets are fixed), ADR 0129 (its measurement, and decision 4, a differential test binds two forms),
  ADR 0135 (the candidate rows, the class walker and its test; its alternatives stand for the form they refused),
  ADR 0148 (the reactive class), ADR 0118 (Proposed: a document's cost computed from the plan its code is printed
  from), ADR 0064 decision 7 (the footprint probe), ADR 0089 (the transition observer), ADR 0084 (the inbox),
  SCE Accepted Subset §2.21 (the transition function, whose producer this one stands beside).
- Requested by: a downstream bare-metal consumer, 2026-11-27.

## Context

Every Rust machine today is its document's tables (`DocumentTables`) read by one interpreter for the program: one
main loop (`Turn`, ADR 0135), the row walk for a document of the static class (ADR 0125, ADR 0135), and the reactive
turn for a machine whose document leaves Appendix D's main loop one microstep per external event (ADR 0148). No
backend prints a machine's whole step, its selection, exits, content and entries, as straight code.

The consumer asked what its transport's three machines (the session machine of a build that only opens, the link
machine and the reassembly slot machine) would cost printed as a statechart compiler prints such machines: a `match`
on the current state and the event whose arms run the transition's actions in Appendix D's order and store the next
state, with no tables and no interpreter. Its estimate, which it marks as an estimate: about 1,150 to 1,300 bytes of
code for the three on x86-64 and about 950 to 1,100 on Thumb-2, against about 5,500 bytes of runtime that would leave
the image once no machine in it is in table form, the generated hooks (583 bytes) and about 1,800 bytes of tables.

ADR 0129 printed the static class as code once and lost to the measurement by 6,970 bytes (ADR 0135, "Context"). What
its arms carried was the general algorithm, copied: each arm asked `first_enabled` over the selection rows and called
the hooks with constant arguments, fat LTO inlined both into every arm, and the main loop was compiled once per
machine. For a machine of the reactive class none of that is left to copy, because Appendix D has nothing left to
decide at run time but the guards:

- one external event per call is one microstep, and nothing is raised internally (ADR 0148), so there is no loop and
  no queue;
- one atomic state fixes the configuration (no `<parallel>`, no `<history>`), so the state is one number and its
  ancestors are a constant of it: there is no run store;
- what a transition exits and enters from a given atomic state is fixed (ADR 0125), and so are the transitions a
  selection tries from it (ADR 0135's candidate rows): there is no walk;
- the content is host calls (`<sce:action>`): there is no engine for the content to need.

That is ADR 0125 decision 1 carried to its end for this class: the tables are folded into the code that reads them.

ADR 0129 was accepted on an estimate and refuted by a measurement. This record is therefore Proposed: the prototype
below is built first, the consumer's image is measured with it, and the record is accepted or rejected on that.

## Decision

### 1. The compiled class

A document is of the **compiled class** when:

- its tables' part of ADR 0148's reactive class holds: its tables carry the row walk (no `<history>`, no
  `<parallel>`, no transition of more than one target, every set one path down the tree), no state has a candidate
  cell of the null event (no eventless transition), and every `<final>` is a child of the `<scxml>` element;
- its policy's part holds: the generator proves its internal queue empty (`INTERNAL_QUEUE_BOUND == Some(0)`) and no
  state invokes;
- a printed body can run what it does with no engine: every executable content (onentry, onexit, a transition's
  content, an `<initial>` transition's content) is an `<sce:action>` call without arguments; every guard is one the
  policy evaluates with no engine and that cannot fail (a guard the backend lowered that cannot fail, or one decided
  at build time); and the document needs no script engine, asks `In()` of nothing, imports no event schema (whose
  payload a guard could read), holds no state data, `<donedata>` or sample callback, and is not a test component.

The class is judged once, by `sce_build::effect_plan::EffectPlan::of`, which answers the plan of a document of the
class and, for any other, why it is not (`OutsideClass`). The runtime still answers the reactive class for itself
(`StatePolicy::REACTIVE_TURN`), and every compiled machine asserts that answer when it is built, as a constant
evaluated where it is instantiated (`<Machine>Compiled::REACTIVE`), so the generator's class and the runtime's
cannot part in silence. The build-time proof of decision 5 holds the two to each other over the corpus as well.

### 2. One producer: the plan of the document's effects

`EffectPlan::of`, in `sce-build` beside `TransitionFunction::of`, is made from the rows the Rust template writes: the
document's `DocumentTables`, its entry paths and its candidate rows over the events the machine numbers. It holds:

- for each state the machine can be in (each atomic `<state>` and each `<final>`), one cell per event the state
  answers, and in each cell the candidates in the order the selection asks them: the candidate row up to the first
  transition with no guard, which holds and ends the selection, and no further;
- for each candidate its **effect** from that state, in Appendix D's order: the states it exits (every active state
  below the transition's domain, in exit order), the transition whose content runs, the states it enters (its entry
  path, each with whether it is entered by default), the atomic state the machine is in afterwards, and whether that
  state is a top-level `<final>` whose entry ends the run;
- the effect of the document's own initial transition, and, for each state, what stopping the machine there exits.

Cells whose effects are equal share one: the effects are the plan's **effect classes**. The template prints the plan
and derives nothing of it (`tools/codegen/templates/rust/compiled_machine.rs.jinja2`); the generator spells it for
the template (`rust_compiled_machine` in `sce-build/src/generator.rs`) and merges the effects whose printed calls are
the same, so two effects that differ only in states with nothing to run are one function.

### 3. The printed form

A document of the class is printed in both forms. Beside `Engine<<Machine>Policy<A>>`, the generated module holds
`<Machine>Compiled<A>`: the policy, and a `sce_rust_runtime::CompiledRun<<Machine>State, <Machine>Event>`, which keeps
what the run of such a machine keeps (the state, whether the run goes on, the top-level `<final>` it ended in, the
counts and last events of what was discarded and of what was never looked at, and the observer of ADR 0089 under the
same runtime feature, `transition-observer`).

- `new` (a `const fn`), `new_in_place`, `initialize`, `process_event`, `stop`, `policy` and `actions` have the
  meanings `Engine` gives them, and the machine dereferences to its `CompiledRun` as `Engine` does to `EngineState`,
  so `get_current_state`, `is_in_final_state`, `terminal_state`, `is_running`, `discarded_external_events`,
  `last_discarded_event`, `unseen_external_events`, `last_unseen_event` and `set_transition_observer` are read by
  the same names.
- `process_event` is one function per machine, out of line: a `match` on the state, a `match` on the event, the
  guards as `if`s in candidate order, the observer told, and the effect class taken; an event no transition takes is
  counted as discarded, and one told a machine that is not running as unseen, as `Engine` counts them.
- Each state's onentry, onexit and `<initial>` content, and each transition's guard and content, is one function of
  the policy, printed from the same action templates the hooks are printed from and from the same guard macro
  (`guard_macros.rs.jinja2`, which `guard_holds` now imports too). An effect class is a function that calls them in
  order and stores the next state. No inline attribute is written: the compiler decides where a copy of a block is
  the smaller, and a decision this record would need to override is one the measurement shows.
- It links nothing of `sce_rust_runtime::engine`, `helpers::microstep` or `helpers::event_queue`: only the state and
  event enums, the policy and `CompiledRun`.

`Engine<P>` is still printed for the same document, for a host that queues its events before it steps them, posts
them from other threads (ADR 0084), saves and restores the machine, or reads its configuration as a set.

### 4. The choice: a document of the class is compiled, and a host names one alias

Every Rust machine is printed with `pub const <MACHINE>_FORM: sce_rust_runtime::MachineForm` and
`pub type <Machine>Machine<A>`: `MachineForm::Compiled` and `<Machine>Compiled<A>` for a document of the class,
`MachineForm::Tables` and `Engine<<Machine>Policy<A>>` for any other. A host names the alias, and a form it does not
name is not linked, so printing both costs an image nothing. No cargo feature, `cfg`, build option or image chooses:
the class is a fact of the document. A product line's variants are generated each from its own rows (ADR 0057), so a
variant outside the class (one that keeps an eventless transition) names `Engine`, and the merge writes the two
aliases under the variants' selectors: that is the document's own feature, not a build mode.

The rule is "a document of the class is compiled", with no constant that weighs one form against the other
(section "Alternatives considered" gives why this and not the consumer's inequality).

### 5. The proof

- **At build time, exhaustively.** `sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs`: for every
  generatable document of the corpus of the class, every state it can be in and every event it numbers, the null event
  among them, the runtime's row walk (its selection and microstep, driven with the journal machine
  `the_class_walker_runs_as_the_general_interpreter_does.rs` uses, now `tests/common/journal_machine.rs`) and the
  plan agree on the guards asked and what each answered, the exits, the content, the entries in order, the
  configuration left and the end, under every answer the cell's guards can give. The entry into the initial
  configuration and the exit of a stopped run are held the same way, and the runtime's `reactive_class` is asserted
  for every document of the class. The states, events and answers are finite, so for each document this is a proof.
- **At run time, both printed forms.** `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs`
  drives `Engine<P>` and the compiled machine side by side over every pair of a reachable state (each by its shortest
  path) and an event, and over seeded sequences of events, stops and starts, and compares after every call the host
  calls made so far, the state, the end, the counts and their last events, and every transition the observer was
  told. The documents: `tests/integration/static_class/reactive_session.scxml` (every effect a host call, compound
  states entered by an `initial` attribute and by an `<initial>` with content, transitions held by a compound state,
  an external self-transition of a compound state, an internal one, targetless ones, a top-level `<final>` with an
  onexit) and the flat and nested lifecycles of `integration_resources`. A document outside the class is held to be
  printed over its tables.
- **The plan's rules**, one by one, in the unit tests of `sce-build/src/effect_plan.rs`.
- **The footprint gate's compiled probe** (an image of compiled machines links no core) is not part of the prototype;
  it is step 5 of the order below.

## Acceptance

Read on the consumer's transport image of its size ledger (x86-64, fat LTO), its three machines named by their
aliases, against the same image with the machines in table form:

1. the three compiled machines (their `process_event`, their effect classes, the policy functions those call, and
   what `CompiledRun` they link) take at most 1,600 bytes of text plus rodata;
2. the image holds no symbol of `sce_rust_runtime::engine`, `helpers::microstep` or `helpers::event_queue`;
3. the transport row is lower by at least 5,000 bytes;
4. the per-message receive callgrind is equal, and the callgrinds of a handshake and of a fragmented message are
   lower;
5. on the MCU probe (`thumbv7em`, `opt-level = "s"`), one compiled machine costs less than the probe's "one more
   machine" figure, and an image of compiled machines links no core.

If any criterion fails, the record is **Rejected**: the compiled form, the plan, the compiled branch of the alias and
`CompiledRun` are removed, the alias and the form constant stay or go with that removal's own judgement, and what was
wrong is the consumer's model. The differential tests passing is a precondition of the measurement, not acceptance.

What the consumer changes to measure, beside the pin: each of the three hosts names the alias where it named
`Engine<...Policy<...>>` (and builds it through the alias's `new` or `new_in_place`, which both forms answer); the
slot's door, which posts and then steps (`raise_external_typed` and `step`, which a compiled machine has no queue
for), becomes one `process_event`; and its machine-class tests read `<MACHINE>_FORM`. Every other call those hosts
make of the machines (`initialize`, `process_event`, `get_current_state`, `is_in_final_state`, `policy`) both forms
answer by the same name.

## Alternatives considered

- **The form chosen per document by the consumer's calibrated inequality.** The generator would compute, from the
  document's counts (states, transitions, cells, effect classes, hook cases and the calls duplicated across classes),
  the bytes of each form under a model with one set of constants per target class (64-bit, 32-bit Thumb-2),
  calibrated by the footprint gate, and print the compiled form only where it is no larger under every pinned target.
  It would pick the tables where a document whose effects sit on states that many classes reach (the Moore shape)
  is the smaller in table form: by the consumer's model, from about 10 states on x86-64 and about 25 on Thumb-2 at a
  fan-in of four. Not chosen, for the prototype and as the rule: the constants are a second model of the compiler's
  output kept in `sce-build` and recalibrated with every toolchain, which ADR 0118 (Proposed) has not yet given a
  home; the choice would follow modelled bytes that the image weighs differently (fat LTO folds identical arms and
  tails the model counts twice); a host's alias would change when a constant does; and the constants can only be
  calibrated from a measurement of both forms, which is what this prototype exists to produce.
- **Chosen: a document of the class is compiled, and each block is a function its effects call.** With each state's
  onentry and onexit as one function, a block that several effect classes run is held once and costs each further
  class a call (about 5 bytes on x86-64, 4 on Thumb-2) rather than its calls copied; the compiled form keeps per cell
  what the tables keep per cell, and has no fixed part where the tables have their `DocumentTables` value and the
  machine's shell. One rule, no constants, and the generated output is a function of the document alone. What it
  does not remove is the Moore shape's boundary for blocks of one call, whose copy is already one call: there the
  consumer's model still puts the boundary near 10 states on x86-64. The consumer's three machines are far from it
  (by its count the calls duplicated across classes are 9, 0 and -2). If a document of the class is measured larger
  compiled, the remedy belongs to the printed form (one function per distinct exit chain and per distinct entry path,
  the code twin of the entry rows' pool), measured on that image, and not to a constant that chooses the tables.
- **Each effect printed in full in every arm, with no functions** (the consumer's sketch, section 5 of its note).
  Equal to the chosen form where the compiler inlines every function, and larger where it would not: the chosen form
  leaves that to the compiler.
- **A cargo feature or a `cfg` that selects the form.** A feature is one for the whole build and the class is a
  document's, and ADR 0064 decision 6 and ADR 0148's alternatives refuse a build mode. Refused.
- **The class read at generation from the runtime's `const fn`.** The generator would build the runtime's tables to
  ask `DocumentTables::reactive_class`. The generator judges instead, from the same rows, and the compiled machine
  asserts the runtime's answer where it is built (decision 1), so a disagreement is a compile error.

## Order of the changes

1. This record, Proposed.
2. `EffectPlan` and its unit tests; the exhaustive build-time proof, with the journal machine the class walker's test
   used moved to `sce-build/tests/common`.
3. The Rust template's compiled machine, the alias and the form constant of every machine, `CompiledRun` and
   `MachineForm` in the runtime, the guard macro shared with `guard_holds`.
4. The run-time differential test and its document.
5. The footprint gate's compiled probe and its figures.
6. Every generated Rust tree generated again, the lanes, and the measurement of section "Acceptance".
7. On the measurement: Accepted, after which the C11 and C++ backends take the same plan, each in its own landing with
   its own measurement (the C11 backend already prints its selection as code); or Rejected.

## Measurement and verdict (2026-11-28)

The consumer measured the prototype on its transport image (x86-64, fat LTO, its pin 6a881c21dad1 for both builds,
one toolchain), with its three machines named by their aliases, against the same image with the machines in table
form.

| criterion | measured | verdict |
|---|---|---|
| 1. the three compiled machines at most 1,600 B of text plus rodata | 1,123 B of text, no named rodata | met |
| 2. no symbol of `engine`, `helpers::microstep`, `helpers::event_queue` | none | met |
| 3. the transport row lower by at least 5,000 B | lower by 4,860 B (the whole client image by 4,693 B) | **failed** |
| 4. receive callgrind equal, handshake and fragmented message lower | receive equal; open 53,400 to 46,083 Ir | receive and open met, fragmented message not measured |
| 5. the MCU probe | not measured | not reached |

Criterion 3 failed, so the record is Rejected. Criteria 4 and 5 could not change that verdict and were left
unmeasured.

Why the measurement fell short of the estimate (about 6,700 B; 6,658 B at the estimate's midpoints), read from the
consumer's two per-symbol explain runs of the client image. Each byte goes to the innermost source line the line
table gives it, so the split is exact over the text the row counts:

| part | the estimate | measured in the transport row | difference |
|---|---:|---:|---:|
| SCE runtime that leaves the image | -5,500 | -4,608, plus 297 of `CompiledRun` | +1,189 |
| the three machines' tables | -1,800 | 0 (rodata, which no row counts) | +1,800 |
| generated code: compiled bodies against the hooks they replace | +642 | -11 | -653 |
| the hand-written hosts and code with no source line | 0 | -538 | -538 |
| total | -6,658 | -4,860 | +1,798 |

The consumer's size ledger counts in each row the text symbols only (`nm` kinds t, T, w and W), so the tables'
read-only data was in the estimate and could not be in the row. The errors on the code side cancel to 2 bytes: the
runtime the image linked was 4,608 B where the estimate said 5,500, and the compiled bodies and the hosts came out
1,191 B smaller than the estimate assumed. Criterion 3 compared a text-only figure with an estimate that counted
rodata. ADR 0168 fixes its size criterion on the image's text plus rodata, and keeps a prediction separate from the
criteria that accept it.
