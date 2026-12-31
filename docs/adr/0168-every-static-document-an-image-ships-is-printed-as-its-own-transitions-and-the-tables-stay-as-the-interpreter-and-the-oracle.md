# ADR 0168 — Every static document an image ships is printed as its own transitions; the tables stay as the interpreter and the oracle

- Status: Proposed (2026-11-29). Stage 1 accepted (2026-11-30) on its criteria: section "Stage 1: measurement and
  verdict". Accepted per stage on the criteria of section "Acceptance", which are fixed here,
  before any measurement of this record. The owner's ruling of 2026-11-29 (relayed by the consumer) makes a stage
  that passes them accepted with no further acceptance step; a stage that fails one is followed first by the record
  that repairs that axis.
- Date: 2026-11-29
- Amended by: ADR 0172 (D5 and D6, accepted 2026-12-21): decision 2 and "Order of the changes" step 6. Stage 2's
  compiled form reads a statechart's inputs and the turn's instant, `_x.now_ms`, from the sample the turn takes as it
  opens, as the table form does, and keeps the table form's host interface for time. ADR 0252 (accepted 2026-12-31): a
  Rust machine of the compiled class whose state at rest is made of small values is put down as `<Machine>Held`.
- Supersedes: ADR 0159 (Rejected 2026-11-29). Its prototype (the effect plan, `CompiledRun`, the compiled template,
  both differential tests) is taken by cherry-pick, so each change keeps its `Change-Id`.
- Amends: ADR 0064 decision 6 (as ADR 0159 proposed it: a document's class, a fact of the document, decides which
  form the name a host uses stands for; no feature, `cfg` or build option chooses), ADR 0125 decisions 1 and 2 (a
  document's fixed facts are computed when it is built: here every fact the tables hold, for every static document,
  not only the class whose exit and entry sets are fixed).
- Related: ADR 0129 and ADR 0135 (a printed step lost to a measurement, and why), ADR 0148 (the reactive class),
  ADR 0118 (Proposed: a document's cost from the plan its code is printed from), ADR 0089 (the transition observer),
  ADR 0084 (the inbox), W3C SCXML Appendix D (the algorithm both forms implement).
- Requested by: a downstream bare-metal consumer, 2026-11-28, and the owner's ruling of 2026-11-29.

## Context

ADR 0159 printed a document of the reactive class whose content is host calls as its own transition body, and the
consumer measured it on its transport image: three machines took 1,123 B of text and no named rodata, the image linked
no symbol of the engine, the open path fell from 53,400 to 46,083 Ir and receive stayed equal; the transport row fell by
4,860 B where the record asked for 5,000. ADR 0159 was rejected by that rule and the rule was not moved after the data.

The shortfall is explained (ADR 0159, "Measurement and verdict"): the estimate of about 6,700 B counted the three
machines' tables (about 1,800 B), which are read-only data, and the row counts text only. On the code side the estimate
and the measurement agree to 2 bytes. ADR 0159 measured a gain and threw it away because the gain missed a prediction;
ADR 0129 had made the opposite error, accepting a printed step on an estimate that a measurement then refuted. This
record keeps both apart: a prediction is written down to test the model, and only the measured dominance of section
"Acceptance" accepts.

And ADR 0159's scope could not reach what the consumer pays for. An image saves the runtime's engine only when no
machine in it is in table form: the consumer's peer image still links 80 symbols of `sce_rust_runtime` (6,125 B)
for its scouting, peer table, application link, clock standing, stream supervisor, replay publisher, multicast and
supervision machines. A form that only one class of document takes leaves the engine in every image that holds one
document outside the class.

## Decision

### 1. One source, one semantics, two forms

The document and Appendix D are the only source of what a machine does. Every static document (one the generator
prints for a backend, with its data model lowered at build time) is printed in its **compiled form**, which an image
ships, and its **table form**, which stays for two uses only:

- the interpreter of a document read at run time (the simulator, the analyser, a document injected into a running
  system), and
- the oracle of the differential proof of decision 6.

No shipped image links the table engine. A host names one alias per machine (ADR 0159 decision 4 as proposed:
`<Machine>Machine<A>` and `<MACHINE>_FORM`), and the alias of a static document is its compiled form. The table form
is still printed beside it, and a form a host does not name is not linked.

### 2. The compiled form is the interpreter specialised to the document

What the compiled form computes is what Appendix D computes on the document's tables, with every fact that depends
only on the document evaluated by the generator: in the textbook's terms, the interpreter partially evaluated on its
static input (the first Futamura projection), printed as code rather than left to the optimiser. ADR 0129 is the
evidence that it must be printed: its arms carried the general algorithm, copied, and fat LTO did not fold the
tables away. Each fact below is computed by one producer in `sce-build` (the effect plan, `EffectPlan::of`,
extended from ADR 0159), and each template prints the plan and derives nothing of it.

- **The configuration.** A document with no `<parallel>` has one atomic state active, and its configuration is that
  state and its ancestors, a constant of it: the configuration is one state number. A document with `<parallel>` has
  a configuration that is a set of states, held as a bit set of the document's states in document order (the runtime's
  `StateSet`). Both encodings are injective images of Appendix D's configuration. Which one a document takes is a
  fact of the document, decided by the generator.
- **Selection.** For each atomic state and each event the machine numbers, the candidates are the transitions of the
  state and its ancestors in the order Appendix D asks them, up to the first with no guard (ADR 0135's candidate rows).
  The compiled selection is a `match` on the state and the event whose arms ask the guards as `if`s in that order. In
  a document with `<parallel>`, each region's arm is reached by a test of its states' bits, and the regions are asked in
  document order.
- **Conflicts.** Appendix D removes a transition whose exit set meets that of one selected before it. For two enabled
  transitions both exit sets are taken from one configuration that holds both sources, and a targetless transition
  exits nothing. So whether two transitions conflict is a fixed relation over the document's transitions: they conflict
  when both have targets and their domains are the same state or one domain is a descendant of the other. The generator
  computes the relation. Which of two conflicting transitions is kept is fixed as well (the one whose source is a
  descendant of the other's, and otherwise the one selected first), and the compiled selection resolves conflicts by
  both with no set operation at run time. A document with no `<parallel>` selects at most one transition, so it
  has no conflict step.
- **Exits.** What a transition exits is every active state below its domain, in exit order. In a document with no
  `<parallel>` that is a fixed chain for each source state. In a document with `<parallel>`, the subtree under a state is
  exited by one function of that state: a compound state's exits its one active child's subtree and then that child,
  found by a `match` on the child's bits; a parallel state's exits each region in reverse document order. Before it exits
  any state, an exit chain records, for each state it will exit that has a `<history>` child, the configuration's
  bits under that state (its children for shallow history, its atomic descendants for deep), all read from the
  configuration as it stood before the first exit, as Appendix D's `exitStates` records every history before it
  exits a state. Which states of a chain carry a history child is fixed, so the records a chain makes are printed in it.
- **Entries.** What a transition enters is fixed by its targets, their default completions and the domain, except
  where a target is a `<history>` state with a record. The plan prints the fixed entry path of each such set once. A
  history target enters the states its record holds, and its default transition's targets when it holds none.
- **One function per distinct block.** Each state's onentry and onexit, each transition's content and guard, each
  distinct exit chain and each distinct entry path is one function (the code twin of the entry rows' pool, which ADR
  0159 named as the remedy for a document measured larger compiled). A transition's effect is the call of its exit
  chain, its content and its entry path, and the store of the next configuration. No inline attribute is written.
- **The macrostep.** A document of the reactive class (ADR 0148) has no macrostep: one call is one microstep, as ADR
  0159 printed it. Any other document runs Appendix D's macrostep: eventless transitions until none is enabled, then the
  internal queue, each a microstep of the compiled selection and effect. The loop is one generic function of the
  runtime's compiled module, written once over the machine's selection and effect, and it shares no code with the table
  engine's `Turn`.
- **What a body calls that is not the engine.** The executable content the backend already lowers (assignments, sends,
  raises, logs, host calls, the static data model's reads and writes), the scheduler of delayed sends, the invoke
  service and the observer of ADR 0089 are services a compiled body calls, as the hooks call them now. None of them is
  part of the table engine.

### 3. The order of the stages

The compiled form reaches documents in three stages, each landed and measured on its own:

1. **The reactive class with host-call content**, ADR 0159's class: the consumer's transport machines (the session
   machine, the link machine and the reassembly slot), with its open path through the session and link machines in
   every build it ships. ADR 0159's prototype is this stage's code, extended by decision 2's one function per distinct
   exit chain and entry path.
2. **Every static document with no `<parallel>` and no `<history>`**: eventless transitions, an internal queue,
   content of the static data model, guards over it, `<donedata>` and invokes. Its measure is the consumer's scouting
   machine and its merged transport chart. (Amended 2026-11-30: the consumer's other shipped machines, named here
   before, are of stage 1's class, read off its tree generated at stage 1's tip, and are compiled in stage 1.)
3. **`<parallel>` and `<history>`**: the bit-set configuration, the fixed conflict relation and the history records.

The table engine leaves the shipped images of a consumer when its last machine is compiled. The footprint probe
gains a compiled image (one that links no symbol of `engine`, `helpers::microstep`, `helpers::event_queue` or
`helpers::tables`), and the gate holds it.

#### Stage 2, as designed before its code (2026-11-30)

Recorded before any of stage 2's code, so its measurement judges a design fixed in advance. It amends this
decision's last paragraph and decision 2's "one generic loop in the runtime's compiled module", for the reason given
in "Why the shell is shared".

- **The compiled form of a stage-2 document is the engine's own turn with the printed transition function in place
  of the table walker.** `Turn` (the one loop body every machine's turn runs, ADR 0135) does two things that read
  the document's tables: it selects the enabled transitions for an event (`select_transitions` over
  `DocumentTables`), and it takes the microstep over them (`take_microstep`: the exit set, the content, the entry
  set, read from the rows). Everything else the turn does is the interpreter's shell and does not depend on which
  document runs: binding `_event` and its payload, the internal and external queues, completing the macrostep on
  eventless transitions and internal events, the macrostep's budget, starting invokes, the delayed-send scheduler and
  the clock, the done events, ADR 0172's sample, the observer and the trace port. A stage-2 document is printed as
  its policy's `printed_step`, reached through `MainLoop`: for the machine's atomic state and the event (the null
  event for eventless transitions), the candidates in the order the selection asks them, each guard by the policy's
  guard hook, and for the transition taken its effect, which is the exit chain, the content and the entry path,
  calling the same content hooks the table form calls with the same `EngineState`, and the state it leaves the
  machine in.
- **A policy constant chooses it, as `REACTIVE_TURN` chooses the reactive loop** (ADR 0148). `Turn::run` is
  handed `P::COMPILED` beside `P::REACTIVE_TURN`. A program whose every machine hands `true` has the table walker
  folded away by the compiler, with the walker's workspace, whose size the policy then declares empty.
- **The host interface is the engine's, by construction.** The machine a host names is `Engine<P>` in both forms,
  so `process_event`, `tick`, `next_ready_at`, `time_until_next_scheduled_ms`, `advance_time_ms`, `now_ms`,
  the saved state, the snapshot and the counters are one implementation (ADR 0172, D5).
- **The configuration** of a stage-2 document is its atomic state and that state's ancestors. The printed step keeps
  it in the representation the engine keeps it in, so `In()`, the saved state and the snapshot read it unchanged.
- **The reactive class.** Stage 1's `CompiledRun` is the turn partially evaluated for the reactive class, a second
  host of the same interface. Stage 2 measures the reactive class's machines on `Engine<P>` with the printed step.
  If no axis of "Acceptance" is worse than with `CompiledRun`, `CompiledRun` is removed and every compiled
  machine has one host. Otherwise it stays as the reactive class's specialisation, and the measurement that keeps it
  is recorded here.
- **The probe.** The footprint probe's compiled image links no symbol of the table walker
  (`helpers::tables`, and `helpers::microstep`'s selection and its exit and entry over rows). It links the shell it
  uses, as a residual program links its runtime library.
- **The class of stage 2** is every `sce-static` document with no `<parallel>` and no `<history>`. Its guards read
  the event's payload, the data model, ADR 0172's inputs and `_x.now_ms`. Its content is the whole executable
  content of the data model, `<raise>`, `<send>` (delayed or not) and `<cancel>` included. It also has eventless
  transitions, `<donedata>` and invokes, whose children are compiled in their own right.

##### What the first printed step measured, and the step it leads to (2026-11-30)

The first printed step was the row walk unrolled: each candidate's guard, the exit range, the content and each entry
asked through `dyn Behaviour`, with the rows it consumed left out of the shipped tables. On the footprint probe, built
for both forms from one commit each (the stage's base, and the printed step), the shared core fell by 630 to 1,076 B,
because the row walk left the image. But each machine cost more printed than as rows:

| configuration | one more machine, rows | printed | shared core, rows | printed |
|---|---|---|---|---|
| a `<parallel>` and `<history>` machine beside a flat one | 1,736 B | 1,354 B | 8,758 B | 8,128 B |
| flat documents only | 948 B | 1,234 B | 2,664 B | 1,588 B |

The flat machine's symbols, one image against the other: the printed functions add 254 B of code, and the read-only
data is the same to within a few bytes (283 against 280). A small flat document's rows are a few dozen bytes, and most
of its tables are the states and transitions the shell keeps. So removing the rows saves about nothing per machine,
and the unrolled walk is code where the rows were data. Criterion 5 ("each machine figure not higher in the compiled
form") would fail on the flat configuration.

The measurement shows what this step had left uninterpreted. Each entry and exit it printed still asks the policy for
the state's content through a hook that matches on the state's number (`execute_entry_actions`,
`execute_exit_actions`, `execute_transition_content`, `guard_holds`). That dispatch is interpretation on a value the
generator knows. Stage 1's bodies call each state's and transition's content function by name, which is why the
reactive class came out smaller per machine. So the printed step is amended before its next measurement:

- **It calls the content functions directly**: each exit, the content, each entry and each guard of a transition, by
  the function the policy has for that state or transition, through the concrete host (`EngineHost<P>`, statically
  dispatched), and not through a hook that matches on a number. The bookkeeping the hooks do around the content (the
  configuration, the trace port, the event's data) is one small function of the shell each.
- **The dispatching hooks are then reached by the walker alone**, so an image whose every machine is printed links
  none of them. That is the per-machine saving the rows could not give.
- **Each distinct exit range and entry path is one function**, called from every transition that has it, as decision 2
  has for stage 1.
- The criteria are not changed. This is the design measured next. If its machines still cost more printed than as
  rows, the record says so and stage 2 is not accepted on that configuration.

##### The second printed step measured, and the form stage 2 takes instead (2026-11-30)

The amended step called each state's and transition's content by its own function, through the concrete host, with
each distinct exit range and entry path one function. The probe's flat machine came out 1,168 B against 878 B as rows
(+290): the printed functions are about 280 B, and the dispatch and the hook wrappers they made dead were about 80 B,
since a small machine has little content to dispatch. Criterion 5 fails again, and the symbols say why it must. Both
forms carry the same per-machine host, the monomorphised `Engine<P>` (its construction, `initialize`,
`process_event`, `run_turn`, `step` and the loop's hooks, about 540 B on the probe), so the transition function
alone decides the per-machine figure, and rows are a denser encoding of a transition function than code is. A
printed step inside the engine cannot beat rows per machine. It only pays once, in the walker it removes.

The compiled form that has beaten rows per machine is stage 1's, 386 B against 952 B, and the symbols say why: its
host is `CompiledRun`, and its printed body is the whole turn, so it drops the engine's per-machine host as well as
the walker. That is the first Futamura projection done whole: the interpreter specialised to the document is its loop
specialised too, carrying only the parts of the loop the document uses. Stage 2 therefore takes that form:

- **The compiled form of a document of stage 2's class is stage 1's host with the whole turn printed.** The generator
  prints each document's macrostep with the parts it needs and no others: payload guards, the data model's content,
  delayed sends over the runtime's scheduler type, internal events over the runtime's queue type, eventless
  transitions, `<donedata>`, invokes. The state those parts keep (the queues, the scheduler, the clock) is held in
  the runtime's own types. Its host interface is the engine's names, as stage 1's alias already answers them.
- **This is not a second implementation of the loop.** No loop is written twice by hand. The printed macrostep is the
  generator's specialisation of Appendix D's loop to one document, printed from one producer and held to the
  interpreter over every reachable configuration by decision 6's oracle. That is how stage 1's body already stands
  beside the engine. "Why the shell is shared", below, holds for the engine-hosted step it was written for, which
  the measurement has now rejected.
- **The class grows one feature at a time, each step measured on the six criteria**: payload guards first (the
  consumer's scouting machine), then the data model's content and delayed sends (its transport chart), then internal
  events and eventless transitions, then a `<final>` below the `<scxml>` element with `<donedata>` (step 4), then
  invokes (step 5). (Amended 2026-12-02: "then `<donedata>` and invokes" was one step, and is two, so that each
  feature is measured alone. The done events are what `<donedata>` rides on; invokes add a child's lifecycle.)
- **The engine-hosted printed step is not continued.** Parts of it serve the new form and are taken by cherry-pick
  where they do: content called by name, the shipped tables without the walker's rows beside the oracle's, and the
  MCU gate's checks of which walk an image links. The rest is abandoned on the record.
- The criteria are not changed.

##### Step 1, payload guards: measurement and verdict (2026-11-30)

The class gained guards that read the event's typed payload, and a compiled machine takes a delivery through the
engine's own door (`door.rs`, shared by both forms). Measured by the consumer on the amended pair: SCE at the step's
merge base against the step's tip, each fully regenerated, with the scouting machine named through its alias.

**Accepted (2026-11-30)** on the step's repaired tip:

| criterion | figure | verdict |
|---|---|---|
| 1 size, sum of every allocated section with contents | client 228,100 -> 227,908 B (-192); API 673,063 -> 667,911 B (-5,152) | met |
| 1 static RAM | client .data 7,120 and .bss 5,896 equal; API .data 13,576 -> 13,120, .bss 9,352 equal | met |
| 1 size, six bare-metal images (text / data / bss) | five images' text 72 to 128 B lower, the admin image's equal; data and bss equal on all six | met |
| 2 receive, 64 B (inside the entry that takes a batch) | 1,928.0 = 1,928.0 Ir per message | met |
| 4 fragmented, 3,072 B | 1,924.0 = 1,924.0 Ir per message | met |
| 3 open (the session machine's `process_event`, inclusive) | 49,594 = 49,594 Ir over 20 opens; 298,115 = 298,115 over 120 | met |
| 3 the step's own machine, scouting, per call (100 rounds, 400 calls each side) | `process_event` 966.0 -> 61.3 Ir; the data event 1,158.9 -> 199.2 Ir; the loop 532,299 -> 161,725 Ir | met |
| 5 MCU probe | compiled form one machine 200,666 -> 200,326 B, one more 386 = 386 B, stack 32 -> 16 B | met |
| 6 stack bound, six bare-metal images | worst chain and bound equal on each (client-fixed 2,208 / 2,496 B; admin-fixed-tls 9,832 / 11,020 B) | met |

**A failed axis, repaired before acceptance.** The step's first tip made the admin image 24 B larger: one symbol, the
compiled peer machine's `process_event`, grew by 20 B. The selection had answered whether it took the event, and
with the door inlined the compiler merged its arms' returns into one tail per dispatch. The selection now returns
nothing. Each arm returns as stage 1's did, and the fall-through counts the event by a constant its caller states
(`compiled::Untaken`). The admin image is equal again, and the step was measured anew on every axis.

**Two figures read as the amended measure reads them.** Under criterion 3, an earlier run of the 120-open arm read
298,094 against 298,115 Ir with equal call counts. The per-instruction comparison showed the compiled body identical,
and the difference inside one host action of the consumer's that encodes a clock reading and a cookie. A second run
of one build moved by 25 Ir, so that figure was a defect of the measure. On the probe, the compiled image's 340 B
fall is the effects inlined into `process_event` behind one jump table with merged call tails. The disassembly
showed every host operation still called.

##### Step 2, the data model's content and delayed sends: measurement and verdict (2026-11-30)

The class gained the data model's executable content that cannot fail, and `<send>` delayed to the machine itself by a
delay always a time, a written one or a `delayexpr` the interval analysis proves one (with ADR 0172's inputs read over
their declared range, D1a), armed on the runtime's scheduler type under the machine's clock. Measured by the consumer on
the amended pair: SCE at the step's merge base (3d6f8896ce1) against the step's tip (4d62add87aa), each fully
regenerated, one host.

**Accepted (2026-11-30)**:

| criterion | figure | verdict |
|---|---|---|
| 1 size, sum of every allocated section with contents | client 228,890 B, API 657,726 B, equal | met |
| 1 static RAM | client .data 6,352 and .bss 7,176, API 11,976 and 10,632, equal | met |
| 1 size, six bare-metal images (text / data / bss) | equal on all six | met |
| 2 receive, 64 B (inside the entry that takes a batch) | 2,008.0 = 2,008.0 Ir per message | met |
| 4 fragmented, 3,072 B | 2,004.0 = 2,004.0 Ir per message | met |
| 3 open (the session machine's `process_event`, inclusive) | 20 opens 50,654 against 50,650 and 50,679; 120 opens 304,454 against 304,500 and 304,442 | met |
| 3 the scouting machine, per call | `process_event` 87.7 Ir, `process_event_with` 19,917 over 100 calls, equal | met |
| 5 MCU probe | compiled form one machine 200,326 = 200,326 B, one more 386 = 386 B, stack 16 = 16 B | met |
| 6 stack bound, six bare-metal images | worst chain 2,312 B and bound 2,664 B (client images), 4,312 and 5,036 B (TLS), equal | met |

**The open, read as the amended measure reads it.** The first run of the 120-open arm read 304,454 against 304,500 Ir.
The step's build moved by 29 and 58 Ir between two runs of itself, and the base build did not, so the difference is the
run's and not the build's. The per-function inclusive comparison puts all of it in the host's handshake sends (the
encodings of a time and a cookie, as in step 1), with no SCE function whose own count differs, and the compiled session
machine's `process_event` is the same 154 instructions on both sides.

**What the step changes for the consumer's images: nothing yet.** The consumer's machines that arm delayed sends are not
in these images in the compiled form, so the step is held to "no axis worse" and meets it; the gain it was built for is
the transport chart's, measured when that chart ships compiled.

##### Step 3, internal events and eventless transitions, as built (2026-11-30)

Recorded as built, before its measurement; it states no verdict.

- **Entered the class.** Eventless transitions (each state's cell of the null event), `<raise>`, and a `<send>` at once
  to `#_internal` with no data and no computed argument, of an event that is no error event; and a document whose
  internal queue has a depth the generator proves (ADR 0076), whatever that depth is. The printed body completes
  Appendix D's macrostep as `Engine`'s main loop does: after the entry into the initial configuration and around each
  external event a host call or a tick takes, the eventless transitions enabled and then the internal queue's events,
  each through the door and the selection, until neither is left, the run ends, or `MAX_MACROSTEP_MICROSTEPS` is spent.
  The run keeps the policy's `InternalQueue`, filled by the engine's own internal enqueue, and the budget, in
  `CompiledQueue`; a reactive machine keeps `Unqueued`, of no size. Each content function of a machine that keeps
  time or completes a macrostep is handed the run as `engine`, which step 2 handed the clock alone.
- **The engine's answers mirrored.** The budget is one count for both branches, cleared where an external event is
  taken, and a macrostep stopped at it stays stopped, its events queued, until then. A start empties the internal queue
  and clears the budget, as `Engine::initialize` does: what an ended run raised is that run's own, as its delayed sends
  are (ADR 0132), and the counts of macrosteps stopped are kept over the machine's life. The macrostep is completed
  before an external event is taken as well as after, so a run that ends there counts the event as never looked at. A
  raise past a proven depth stops a build with debug assertions and a bare-metal queue, as `Engine::raise` does.
- **Still refused, by name.** Content that can fail (`error.execution`), `<foreach>`, a raise or send of an error
  event, a send at once with no target (it reaches the external queue), a send carrying data, a guard of an eventless
  transition that reads a payload, a `<final>` below the `<scxml>` element, invocations, `<donedata>`, and a document
  whose internal queue has no proven depth.
- **The analysis widened.** ADR 0076 proved a depth only where no transition takes an event the internal queue can
  hold. It now proves one too where every transition that takes one starts a microstep that enqueues nothing (judged
  then over every state below the transition's domain; see step 4's depth analysis for the entry content), no
  eventless microstep enqueues anything and no guard of a transition with an event can fail: the queue then holds
  what the microsteps before the first dequeue raised.

##### Step 3, internal events and eventless transitions: measurement and verdict (2026-12-01)

Measured by the consumer on the pair SCE 66b93e4ec07 (the step's tip as built) against df6927e1b1e (step 2's tip, its
base), each regenerated whole on one consumer main, one host. The two trees differ in 13 generated machine files alone:
comments, the name of the class constant and one doc line. Two figures differ in content where they agree in size: the
two images' `.text` bytes, because those differences move code, so the instruction counts were judged by measurement
and not read off the bytes.

**Accepted (2026-12-02)**:

| criterion | figure | verdict |
|---|---|---|
| 1 size, sum of every allocated section with contents | client 236,810 B, API 685,563 B, equal | met |
| 1 static RAM (writable sections) | equal on both images | met |
| 1 host `.text` | client 229,794 B, API 671,579 B, equal | met |
| 1 size, six bare-metal images | every column +0, no symbol changed | met |
| 2 receive, 64 B | 4,315.3 against 4,305.1 Ir per message (one run each) | met |
| 4 fragmented, 3,072 B | 8,115.5, 8,138.7 and 8,144.1 against 8,138.0, 8,139.8 and 8,148.2 Ir per message | met, inside one build's movement |
| 3 open, 20 and 120 | 50,103.8, 49,928.2 and 50,146.5 against 50,102.3, 50,739.3 and 49,945.6 Ir per open | met, inside one build's movement |
| 3 the scouting machine | `process_event` 26,300 Ir, `process_event_with` 19,917 Ir, equal on all four runs | met |
| 6 stack, six bare-metal images | stack objects +0, no symbol changed; the bound's number not taken | met by the symbols |
| 5 MCU probe, and 6 the probe's stack | compiled form one machine 200,326 = 200,326 B, one more 386 = 386 B, stack 16 = 16 B | met |

**The instruction counts, read as the amended measure reads them.** The fragmented message and the open move between
runs of one build by more than they differ between the two builds: a base run spans 28.6 Ir on the fragmented message
and a step run 10.2, and the 120-open arm moves 218 and 794 Ir between runs of one build, its timers coming due late on
119 of the 120 opens. The 64 B receive read lower on the step. Neither side is higher by more than its own build moves,
so no difference is the build's. The per-message figures are not comparable with step 2's table: they were taken over a
different extent of the receive path, and a comparison is made only within a pair.

**What the step changes for the consumer's images: nothing.** None of the consumer's machines that raise, send to
`#_internal` or take an eventless transition is in these images in the compiled form, so the step is held to "no axis
worse", which the rows above meet. The two rows the consumer cannot take are SCE's own probe, `thumbv7em-none-eabihf`:
its compiled form's image of one machine, of one more and its worst-case stack, each against the budget the lane pins
(step 2's 200,326, 386 and 16 B). The `nostd-mcu` lane of the commit that landed the step (3c2b0a85920) read all three
unchanged, so the step meets every criterion.

##### Step 4, done events and `<donedata>`, as built (2026-12-02)

Recorded as built, before its measurement; it states no verdict.

- **The split.** The step list's "then `<donedata>` and invokes" is two steps: step 4 is a `<final>` below the `<scxml>`
  element and `<donedata>`, step 5 is invokes. Each feature is measured alone. The done events are what `<donedata>`
  rides on, and they are of the macrostep step 3 printed. An invoke adds a child's lifecycle: its start after the
  macrostep, its `<finalize>`, the events it forwards and its `done.invoke`.
- **Entered the class.** A `<final>` below a state: entering it raises its parent's `done.state` event on the
  internal queue after its `<onentry>`, as Appendix D's enterStates does and as the engine's entry hook does.
  `<parallel>` stays outside by stage 2's rule (the row walk), so the parent is always a compound state, and no
  `<parallel>` completes. `<donedata>` that cannot fail: `<param>`s the static lowering wrote as native code and
  proved computed, a `<content expr>` it wrote as one value and proved computed, and inline `<content>` (the text the
  build finished, or, in a data model that evaluates no expression, the text as written). Below a state it is the
  done event's data. On a top-level `<final>` it is kept as the run's done data, in the policy's `DoneData` slot,
  which `CompiledRun` holds as a fifth parameter (`NoDoneData`, of no size, for any other document) and answers as
  `donedata_at_final`, as `EngineState` does. A new start keeps it, as `Engine::initialize` keeps it.
- **One body for both forms.** What a `<final>`'s entry does after its `<onentry>` is one template,
  `rust/final_entry.rs.jinja2`, which the engine's entry hook includes and the compiled form's entry function of the
  `<final>` includes. Its `engine` is the `EngineState` in the one and the run in the other, which answers `raise`
  and `stash_donedata_at_final` by the engine's names. So the done event's place is the engine's by construction:
  after what the transition's content raised and after what the `<final>`'s `<onentry>` raised. The effect plan
  says which `<final>` raises which state's done event (`EffectPlan::finals`), and decision 6's proof at build time
  holds the done events each step raises, in order, to the class walker's. The runtime's
  `DocumentTables::compiled_class` admits a `<final>` below a state; `reactive_class` does not.
- **A guard that reads a done event's data.** The static data model types no done event's data: an event schema
  cannot name `done.state.*`, so `_event.data` of a done event is no value a guard of `sce-static` reads, in the
  engine or in the printed body, and the step has nothing of it to mirror. A guard of a transition on a done event
  reads the data model, which the `<final>`'s `<onentry>` may have written before the event was raised. Typing a
  done event's data is a change of the static data model and of every backend's lowering, not of this step.
- **The depth analysis.** ADR 0076's bound counts a `<final>`'s done events and `<donedata>` errors only in a
  microstep that can enter it (the states from a target up to the domain, every state below a target, and the
  regions of a `<parallel>` among them), so the transition that takes a done event and leaves its `<final>` enqueues
  nothing. Since 2026-12-03 the `<onentry>`, `<initial>` and `<history>` default content of a microstep is counted
  over the same states, and only the `<onexit>` over every state below the domain, as Appendix D's microstep runs
  them: a transition on a raised event that leaves the state whose `<onentry>` raised it enqueues nothing. Where the
  microstep a dequeued internal event starts enqueues more, the queue is still bounded when what those microsteps
  raise cannot lead back to an event before it: with `r` the most one dequeued event's microstep enqueues (summed
  over every transition that takes it) and `L` the longest chain of internal events each raised by the one before,
  the depth is `R x (1 + D) x r^L`, which for a chain of done events is `R x (1 + D)`. A chain that can lead back is
  not proven. The eventless microsteps and the guards keep step 3's conditions.
- **Still refused, by name.** `<donedata>` that can fail (`OutsideClass::DoneData`), content that can fail
  (`error.execution`), `<foreach>`, a raise or send of an error event, a send at once with no target, a send
  carrying data, a guard of an eventless transition that reads a payload, invocations (step 5), `<parallel>` and
  `<history>` (stage 3), and a document whose internal queue has no proven depth: one whose internal events lead back
  to themselves, or one with an eventless transition that raises beside a transition that takes an internal event,
  an eventless transition into a `<final>` below a state among them.
- **The documents.** `tests/integration/static_class/{done_in_order,done_chain,done_nested_data,done_top_data}` are
  driven in both forms, and `done_data_fails` is held to be printed over its tables. `raise_unproven` now raises an
  event that leads back to itself: the raise that led nowhere further is proven by the widened bound. (Since ADR 0169's
  D2 item 4 refuses a chain that leads back with no condition, its re-entry passes one, which ends the chain and which
  the bound does not read; ADR 0169's amendment of 2026-12-09 on a machine's unbounded state records it.)

##### Step 5, invokes, as built (2026-12-02)

Recorded as built, before its measurement; it states no verdict.

- **What the Rust static backend lowers.** Under `sce-static`, `<invoke type="scxml">` whose child is named by `src`
  (a document beside it) or written in `<content>`, each child generated into the same program as a machine of its
  own and built in its own box (ADR 0175, D5); its `<param>`s and `namelist` as typed values of the child's top-level
  `<data>` (ADR 0098); its `idlocation` as a write to a string variable the build proves holds the id of every start
  (ADR 0045); and `autoforward`. A `<finalize>` body is refused by the static data model, which runs none, so an empty
  `<finalize>` is the only one it admits. Beside these it lowers hybrid invokes (`srcexpr` among declared
  candidates), host-run invokes, Mesh requests and peers, and an invoke of an unsupported type (one `error.execution`
  as it would start).
- **Entered the class.** A local `<invoke type="scxml">` whose start can raise nothing on the internal queue: its child
  runs no script engine, every argument it hands the child is one the static lowering proved computed, its
  `idlocation`, if it has one, is the statement the static lowering wrote, and it has no `<finalize>` body; with or
  without `autoforward`. And a `<send>` at once of a named event, carrying no data and computing no argument, to
  `#_<id>` of such an invocation: delivered to the child, or, where the child is not running, `error.communication` on
  the internal queue. Its done data rides on `done.invoke.<id>` as the engine lifts it, from the child's
  `donedata_at_final`; the static data model types no done event's data, so no guard or content of the parent reads
  it, in either form.
- **The host of a child.** A child is an `Engine` of its own document in both forms of its parent, whatever its own
  class. The policy holds the child, and the policy is shared by the parent's two forms, so the child's host is one
  type for both. And the child's side of the boundary is the engine's: it takes its parent's sends and the copies
  `autoforward` makes by name onto its external queue (a copy waits there until its parent next drives it, at a tick
  or a delivery), it is ticked on its parent's clock and moved to it as each turn opens, and Mesh routers, host
  invokers, inboxes and saved state reach it through `Engine`. A compiled child would need its run to keep that
  external queue and those drives, a second implementation of that part of the engine, so none is printed: a child
  document of the class is printed compiled for a host that runs it at the top, by its alias, and runs as its engine
  when a parent invokes it. Mixing the forms is sound because the two sessions meet by name and nowhere else: the
  child reaches its parent through the buffer its policy drains and by `done.invoke`, the parent reaches the child by
  `deliver_by_name` and the `autoforward` copy, and neither reads the other's form. So the parent's two forms are held
  to each other over one child host, and the child's two forms, where it is of the class, to each other by its own
  oracle. A compiled parent holds no factory of children's Mesh routers, no host invokers and no inbox, so a child it
  starts is given none, as an engine whose host registered none gives none.
- **One body for both forms.** The deferral of a start (`defer_invoke_*`), the start (`do_execute_pending_invokes`),
  the drain of what a child sent (`settle_child_*`), the tick of the children (`do_tick_children`) and the
  `autoforward` copy (`do_forward_to_autoforward_children`) are the policy's methods, written over
  `helpers::invoke_processing::InvokingSession`, which `EngineState` and the run of an invoking compiled machine answer
  by the engine's names, as the content templates are written over the engine's names since step 3; so are the
  runtime's `drain_and_raise_child_events` and `raise_done_invoke`. The start stays written over `EngineState` alone
  for a document a host-run invocation of which the engine starts, which is outside the class. The cancel at a
  state's exit is one template, `rust/invoke_cancel.rs.jinja2`, which the engine's exit hook includes after the
  state's `<onexit>` and the compiled exit function of the state includes after its `<onexit>` blocks. The compiled
  entry path defers a state's invocations after its `<onentry>` and its `<initial>` content, where the engine's entry
  hook defers them. The effect plan names the states that invoke (`EffectPlan::invoking`), and whether an invocation
  forwards (`EffectPlan::autoforward`).
- **The run.** `CompiledRun` gains a sixth parameter, `I`: `Uninvoked`, of no size, or, on a `std` build,
  `CompiledInvokes`, the external queue of the engine's `EventWithMetadata` and the engine's account of the error
  events the machine answers. A document that invokes keeps time (`CompiledClock`: a child reads its parent's clock,
  is ticked by it and is moved to a host-owned clock's reading as each turn opens, and the parent's
  `time_until_next_scheduled_ms` counts its children's deadlines) and completes macrosteps (`CompiledQueue`: the
  starts follow the macrostep, and what they raise is taken before the external queue). A start keeps the external
  queue and clears the error chain under way, as `Engine::initialize` does.
- **The engine's main loop, mirrored.** The printed body runs Appendix D's main event loop as `Turn` runs it for a
  machine that invokes: the macrostep completed; once the run has ended, every external event still waiting counted as
  never looked at and dropped; the pending invocations started, in the order their states were entered and in document
  order within a state, those not exited again; what the starts raised taken unless the macrostep was stopped at its
  budget; then one external event off the run's queue, within the engine's budget of one call
  (`MAX_EXTERNAL_EVENTS_PER_CALL`), through the door with the data lent for it or the data it carries on the wire,
  forwarded to an `autoforward` child once the door admits it and before its transitions are selected, under the name
  it arrived under and with its metadata; and again. A host's delivery joins the queue behind what waits, with the
  metadata the engine queues it with (`EngineState::external_arrived_as`), and data lent with it is lent to it when
  the events ahead of it have been taken. A tick queues each delayed event that came due with the metadata its send
  armed it with (`EngineState::delayed_arrival`, one body with `Engine::tick`), runs the loop over it, then ticks the
  children and runs the loop once more, as `Engine::tick` ends with `step`.
- **Error events.** A send to an invocation that is not running is the first content of the class that raises an
  error event. The run answers it as the engine does: an error event taken off the internal queue is answered by an
  error handler and counted as unhandled where no transition takes it, as is the `error.execution` a door takes in a
  refused external delivery's place; an error raised while an error is answered lengthens the chain, which is refused
  at `MAX_ERROR_CASCADE_DEPTH` and counted (`error_cascade_events`, `last_error_cascade_event`), and the chain ends
  where the internal queue empties. The depth analysis does not prove a document whose error handler raises an error
  that can lead back to itself, so no document of the class reaches the refusal; it is kept so the run answers what
  the engine answers.
- **The depth analysis.** A local `<invoke type="scxml">` no longer leaves the depth unproven. What it raises as it
  starts, at the end of the macrostep that entered its state (an `error.execution` for each argument the static
  lowering did not prove computed, and one when its child runs a script engine), is counted with what the start of a
  macrostep raises before its first microstep, since the main loop takes it before it looks at the external queue; an
  `idlocation` a script engine writes is counted as its state is entered. What a child sends `#_parent`, its
  `done.invoke` and an `autoforward` copy reach an external queue and are not counted. A send to an invocation was
  counted before, as a send whose delivery nothing may answer. Any other `<invoke>` and a `<finalize>` body still
  leave the depth unproven. ADR 0076 records the amendment.
- **What a document that invokes nothing pays.** Nothing, by construction: `I` defaults to `Uninvoked`, of no size;
  `RunInvokes::ANSWERS_ERRORS` is a constant `false` for it, so the question `raise` asks of an error event is folded
  away; `CompiledInvokes`, its answers to `InvokingSession`, `door_from_wire` and `pop_due_arrival` are `std` only and
  generic, instantiated only by a machine that names them; and the template prints the main loop, the external take
  and the child deadlines only for a document that invokes. `<invoke>` is refused on `no_std`, and the probe's
  documents invoke nothing, so the probe's compiled image is expected unchanged; the one change its code shares is
  `CompiledClock::pop_due`'s due budget moved into a private inlined function, `due_reading`, which
  `pop_due_arrival` shares. The measurement gives the figure.
- **Still refused, by name.** An `<invoke>` (`OutsideClass::Invocation`, naming the state, the invoke and the form,
  `RefusedInvocation`) that a host runs or that is a Mesh request (`HostRun`), of an unsupported type
  (`Unsupported`), whose child a value computed as it starts chooses (`Computed`), whose child is a Mesh peer
  (`MeshPeer`), whose child runs a script engine (`ScriptChild`), with an argument that can fail
  (`FailingArgument`), with an `idlocation` a script engine writes (`UnloweredIdlocation`), or with a `<finalize>`
  body (`Finalize`); a delayed send to an invocation, a send to one that carries data or computes an argument, and a
  send to `#_parent` (`OutsideClass::Content`); and what step 4 refused: `<donedata>` that can fail, content that can
  fail with `error.execution`, `<foreach>`, a raise or send of an error event, a send at once with no target, a send
  carrying data, a guard of an eventless transition that reads a payload, `<parallel>` and `<history>` (stage 3), and a
  document whose internal queue has no proven depth.
- **The proof.** At build time the plan's invoking states are held to be exactly the states that invoke, and the
  journal already holds that every step that leaves one exits it; the starts happen once the macrostep is complete,
  outside the one step that proof takes. At run time
  `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs` drives both forms of
  `tests/integration/static_class/{invoke_done,invoke_cancel,invoke_talk,invoke_order}` on a manual clock from 0
  (children heard from as they start and as they end, handed an argument and named by the id their start writes;
  cancelled by the exit of their state, after they started and before; talked to, forwarded a copy of every external
  event and ticked, with sends to an ended child raising `error.communication`, answered in one state and unhandled in
  another, and a child's word ending its parent's run while another of its words waits, counted as never looked at;
  started in the order their states were entered), and holds `invoke_argument_fails` to be printed over its tables.

##### Why the shell is shared

Partial evaluation removes what depends on the program, and the residual program calls what does not. The table
walker depends on the document, and the shell does not: a second macrostep loop in a compiled module would be a second
implementation of Appendix D's outer loop, its queues and its scheduler. It would duplicate code, and two semantics
could part where only one is tested against the other. The record's earlier text ("one generic loop in the runtime's
compiled module", and an image linking no symbol of `engine` or `helpers::event_queue`) was written for the
reactive class, whose loop is empty. It does not hold for a class that needs the loop.

#### Stage 3, as designed before its code (2026-12-02)

Recorded before any of stage 3's code, as stage 2's design was, so the record of what was built is read against a
design fixed in advance. It amends decision 2's "Exits" bullet (exits are not one function per subtree: see the exit
set below) and keeps the form stage 2 took: the run of `CompiledRun` and the whole turn printed.

- **The class.** Every document stage 2 admits on its model (the content, the guards, `<donedata>`, invokes and the
  proven depth of the internal queue) that has a `<parallel>` or a `<history>`, with these refused by name
  (`OutsideClass::Configuration`): more states or `<history>` elements than the widest bit set holds (128); a
  transition that targets a `<history>` of a state its source lies below, whose domain depends on what the history
  recorded; a transition that names a `<history>` among other targets; and an initial transition, a history's
  default transition or the document's own initial transition that targets a `<history>` or a state outside the
  subtree it enters. `In()` stays refused (`OutsideClass::InPredicate`): a guard is handed no run. A document with
  neither a `<parallel>` nor a `<history>` is judged exactly as before: its plan is stage 2's, made by the same
  code, and its printed text does not change.
- **One producer, two plans.** `EffectPlan::of` is unchanged. A document with a `<parallel>` or a `<history>` is
  planned by `ConfiguredPlan::of` beside it, which judges the model by the same function; `Plan::of` chooses
  between them by that one fact of the tables, and the generator asks `Plan::of`.
- **The configuration** is a bit set of the document's states, one bit per `StateId` (document order), in the
  smallest unsigned integer that holds max(states, histories) bits, a type the generator chooses (`u8` to `u128`).
  It is held by the run, `CompiledRun`'s seventh parameter `C`: `Unconfigured`, of no size, for every other
  document, or `Configured<S, H>`, the bit set and one record per `<history>`, each a bit set too. A start empties
  the bit set and keeps the records, as `Engine::initialize` empties the configuration and keeps the histories.
  The bit set is kept as the engine keeps its configuration at every point a body runs: a state's bit is set before
  its `<onentry>` and cleared after its `<onexit>`. The run answers `is_active` and `is_state_in_final_state`
  by the engine's names from it, the machine answers `get_active_states` and the snapshot from it, and the
  `<final>` entry body both forms include (`rust/final_entry.rs.jinja2`) asks the run, as it asks the engine,
  whether the `<parallel>` it may complete is in a final state. The saved state stays the engine's.
- **Selection.** For each event, each atomic state in document order whose bit is set asks its candidates (its own
  transitions, then its ancestors', outward, up to the first with no guard), and the first whose guard holds joins
  the enabled set once. Guards are asked again for each atomic state, as Appendix D asks them.
- **Conflicts.** Two transitions conflict when both have targets and their domains are the same state, one domain
  lies below the other, or one is the `<scxml>` element: the exit sets read off one configuration that holds both
  sources meet exactly then. The generator computes the relation over every pair of transitions two atomic states
  that can be active together (their nearest common ancestor is a `<parallel>`) can select for one event, and with
  it which of the two wins (the one whose source lies below the other's, else the one selected first). It prints the
  relation as a `match` on the pair, and the run's `Enabled` set removes conflicting transitions by Appendix D's
  removeConflictingTransitions over it, with no set operation on states.
- **The microstep**, one printed function of the enabled set: the observer told each transition and the microstep
  counted, as before; the exit set, the configuration masked by the union of each transition's exit scope (the
  states below its domain, every state for the `<scxml>` element, none for a transition with no target); each
  `<history>` whose parent is in the exit set records, from the configuration before the first exit, its parent's
  active children (shallow) or active atomic descendants (deep); the exit set exited in reverse document order;
  each transition's content in selection order; the entry set, the union of each transition's entry, entered in
  document order, each state's `<onentry>`, then its `<initial>` content when entered by default, then its
  invocations deferred, then the default content of a `<history>` of it that was taken with nothing recorded; the
  atomic state the machine is in, the first active atomic state below the first effective target of the last
  transition that has targets, as the engine reads it; and the end of the run when a top-level `<final>` was
  entered, every active state then exited as Appendix D's exitInterpreter exits them.
- **Entries.** What a transition enters is fixed by the document but for a `<history>` target. For one with a
  record the entry is fixed above the history's parent and read from the record below it (a deep record's states and
  every state between them and the parent; a shallow record's children each with its default entry); for one with
  none it is the default transition's entry, fixed, and its default content is owed. A transition with targets
  enters at least its targets, and the regions of two transitions that do not conflict are apart, so the entry set
  is the union of each transition's own entry, as Appendix D's computeEntrySet makes it.
- **One function per distinct block** stays: each state's `<onentry>` and `<onexit>`, each initial content,
  each history default content and each transition's guard and content is one function of the policy, reached
  from the exit set and entry set functions by the state's bit. The exit set and the entry set are each one function
  of the machine, which every microstep, the stop and the end of the run call.
- **The shell is shared.** The turn, the queues, the clock, the macrostep and the main event loop of stage 2 are
  printed unchanged around the new selection and microstep.
- **The probe.** Its `<parallel>` and `<history>` document sends to `#_parent`, which keeps it outside the
  class, so the probe's compiled image is expected unchanged: 200,326 B, one more machine 386 B, stack 16 B.
- **The proof.** At build time the configured plan, run over the plan's facts by the suite, is held to the general
  walk (the runtime's own procedures over the document's tables with selection rows) for every reachable pair of a
  configuration and the histories' records, every event and every answer of the guards asked, on the journal, the
  done events raised, the configuration and records left and the end. At run time both forms of fixtures for each
  part (two regions taking one event, a region's transition against one leaving the `<parallel>`, a `<parallel>`
  completing, shallow and deep history restored, a default history transition, a history inside a region) are
  driven side by side. ADR 0076's bound already counts every transition a microstep takes, and a test holds it for
  two regions that raise on one event.

##### Stage 3, as built (2026-12-02)

Recorded as built, before its measurement; it states no verdict. It departs from the design above in nothing it
fixes, and adds what the design left to the code.

- **The plan.** `ConfiguredPlan::of` (`sce-build/src/effect_plan/configured.rs`) computes over the document's
  tables, by Appendix D's procedures and each set a `u128`: what each atomic state asks for each event, in the order
  asked and cut after the first candidate with no guard; every transition a selection can enable, with its exit
  scope and its entry (`TransitionEntry`: nothing, fixed, or a `<history>`'s, its default and its part above the
  parent); the ordered pairs of transitions two atomic states active together can enable for one event whose
  domains meet, and which of the two wins; each `<history>`'s record mask and its restore steps; and
  isInFinalState of each compound state and `<parallel>` as groups of bits, every group met. It refuses by name
  (`RefusedConfiguration`, through `OutsideClass::Configuration`): `TooWide`, `HistoryBelowSource`,
  `HistoryAmongTargets` and `UnfixedDefault`. A `<history>`'s default content is judged as content of its
  parent's, by the function that judges the rest.
- **One walk of the content.** Every pass of the generator that asks which actions a document carries reads one
  walk, `SCXMLModel::content_blocks` (`sce-build/src/model.rs`): state by state, each state's `<onentry>`s, its
  `<onexit>`s, its `<initial>` content, the default transition of each `<history>` it holds, then its
  transitions. A default transition is held once, in the history's record, whatever enters the history. Before
  it, the parser copied a default transition's content onto the parent only when the parent's `initial` named
  the history, and most passes read the copy: the content of a history a transition targets was in no host
  interface and was lowered to no call, so `history_in_region`'s machine had no
  `HistoryInRegionActionsCall::LeftRememberedNothing` to make. Both Rust forms already ran the content where
  Appendix D runs it; the passes that missed it were the generator's.
- **Masks.** The generator prints each set as a literal of the integer it chose. An empty set prints nothing, so no
  value is ever tested against a mask of zero.
- **Selection.** One `match` on the event; each atomic state that answers it is one test of its bit and a labelled
  block of its candidates, the first whose guard holds joining the run's `Enabled` set. The conflict relation is
  printed as a `match` on the pair only when it has a pair.
- **Exit and entry sets.** `sce_exit_set` tests the bit of each state with something to run, last first; before a
  state's function runs, the states of the set after it are cleared, so the bit set is the engine's configuration at
  that point, and the set is cleared whole after the last. `sce_enter_set` tests them first first; before a state's
  function runs, the states of the set up to it are set. So a `<final>`'s entry asks `is_state_in_final_state` of
  the `<parallel>` it may complete over the configuration the engine has there. The function a state's entry runs is
  its `<onentry>`, its `<initial>` content when its bit is in the default set, its invocations deferred, and then,
  when the `<history>`'s bit is owed, each history's default content (`sce_history_N`), as Appendix D's
  enterStates orders them.
- **History.** `sce_record` sets each record whose parent's bit is in the exit set from the configuration before the
  first exit. A transition to a `<history>` whose record is empty takes its default entry and owes its content; one
  with a record enters what `sce_restore_N` reads from it below the parent and the fixed part above.
- **The current state** is the first active atomic state of the subtree of the first effective target of the last
  transition with targets: the lowest bit of the configuration masked by that subtree and the atomic states. For a
  restored `<history>` the mask is every state below its parent, whose first active atomic state lies in the subtree
  of the first state recorded. A top-level `<final>` entered ends the run there and exits every active state.
- **The snapshot** of a static data model's machine, `get_active_states` and the run's `is_active` and
  `is_state_in_final_state` read the one bit set. The state type answers its bit by its discriminant and
  isInFinalState by the plan's groups (`ConfiguredStates`).
- **What does not change.** A document with neither a `<parallel>` nor a `<history>` is planned by
  `EffectPlan::of`, unchanged, and every addition to the templates is under `configured`, so its printed text is
  the same. No committed tree holds a document of the configured class.
- **The proof.** `sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs` runs the plan as the printed
  body runs it and holds it to the general walk for every configuration and records reachable from the start (up to
  512 of them for one document), every event and every answer of the guards asked (a sample past ten guards), on
  the journal, the done events raised (a `<parallel>`'s among them), the configuration, the records, the current
  state and the end. `tests/integration/static_class/{regions_step_together,region_preempts_leaving,
  parallel_completes,history_restores,history_in_region}` are driven in both forms, compared after every call on
  their active states besides what stage 2 compares. ADR 0076's bound already sums every transition of a microstep;
  two tests hold it for two regions raising on one event and for an internal event both regions take.

### 4. Backends

The Rust backend is first, where the consumer measures. The C11 backend, which already prints its selection as code,
takes the same plan next, then C++ and the others, each in a landing of its own with its own differential test and its
own measurement on the footprint probe. The plan is one producer for all of them (decision 2), so a backend prints and
does not decide.

#### C11, as built (2026-12-02)

Recorded as built, before its measurement; it states no verdict. It is step 8's C11 part: the class the plan was first
built for (ADR 0159, decision 1) is printed as a machine of its own, and every other document of the class, stage 2's
and stage 3's, as a walk over the struct of its tables' machine.

- **The lean class.** `c11_compiled_machine` (`sce-build/src/generator.rs`) prints a document as a machine of its
  own (`c11_reactive_machine`, `lean`) when its plan is one of rows (`Plan::Rows`) whose machine keeps no time,
  completes no macrostep, raises no done event, keeps no done data and starts nothing; every `<final>` of it is a
  child of the `<scxml>`; every statement of its content is an `<sce:action>` call and every guard one the build
  decided (`c11_runs_host_calls_alone`); and it reads no typed payload and holds no variable of the static data
  model. A guard the build did not decide and a
  variable are read from the struct of the tables' machine, which the lean machine keeps none of, so a document that
  needs one is walked.
- **The walk.** Every other document of the class (`CompiledPlan::of` answers a plan) is printed as a walk of the
  transitions its plan names over the struct of its tables' machine (`tools/codegen/templates/c/compiled_walk.jinja2`):
  a plan of rows by `c11_rows_walk` (stage 2: raised and internal events, eventless transitions and the macrostep's
  budget, the static data model's content and guards, typed payloads, delayed sends and time, done events and
  `<donedata>`, invokes), and a plan of a configuration by `c11_configured_walk` (stage 3: the configuration as the
  tables' bitmap, the conflict relation, the history records and `<parallel>`). The walk prints what the tables'
  walk computes at run time: which transition each atomic state's cell enables, the conflicts the plan names, which
  states each transition exits and enters, in which order, what each `<history>` records and restores, and the
  atomic state the machine stands in after (SCE Accepted Subset §2.15). A set of states is printed as a mask of the
  tables' bitmap, whose bits follow the machine's own numbering, so a document of more than 32 states or
  `<history>` elements stays its tables alone. Each state's entry and exit, each transition's content, each
  `<initial>` content and each history default run through the tables' machine's own hooks
  (`execute_entry_actions` and the others), which own the late binding, the deferral and cancel of invocations and
  a `<final>`'s done events and `<donedata>`; a guard is written by the `guard_condition` the tables ask.
- **One loop.** The main event loop (`c/main_event_loop.jinja2`, the queues, the macrostep's budget, `_step`,
  `_tick`, `_advance_time_ms`, `_run`, `_stop`) and the starts (`c/initial_entry.jinja2`) are written once and
  included twice, for the walk over the tables and for the printed walk (`walk`: the functions' and the doors'
  names, the selected record and its capacity), so the walked form is `<machine>_compiled_t`, a name of
  `<machine>_t`, with doors `<machine>_compiled_<door>` and the tables' readers. The printed walk tells the
  tables' observer, `<machine>_observe_transition`; a host that observes both forms tells them apart by the machine
  it is handed. Thirteen mutation casefiles whose anchors stood in the loop's text were re-aimed at the new template.
- **One plan.** `CompiledPlan::of` makes the tables, the numbered events and the plan once, for the Rust and the C11
  backends; `rows_machine` spells a plan of rows for either template and lists for each state the states active
  while it is the atomic one (`active`), from which C11's `_in_state` answers. The Rust template does not read the
  added key, so its printed text is the same.
- **The printed machine.** `tools/codegen/templates/c/compiled_machine.c.jinja2` and `compiled_machine.h.jinja2`,
  included by the machine's templates, print `<machine>_compiled_t` beside `<machine>_t`: the host's act table and a
  run (`sce_compiled_run_t`, `backends/c/runtime/include/sce/compiled.h`) of the atomic state, whether it runs, the
  top-level `<final>` it ended in and the counts of discarded and unseen events. There is a function per
  `<onentry>`, `<onexit>`, `<initial>` content, transition content and guard, one per distinct exit chain and entry
  path and one per effect class, and `_compiled_process_event` is one `switch` on the atomic state and the event.
  The content is written by the `emit_action` that writes the tables' hooks, a guard by `guard_condition`
  (`c/guard_macros.jinja2`), which `first_enabled_transition` now asks too, and the act table is judged by
  `host_actions_accepted`, which every start of the tables' machine now calls: the two forms share every
  statement, guard and judgement. The printed machine's observer is `<machine>_compiled_observe_transition`, under
  `<MACHINE>_COMPILED_TRANSITION_OBSERVER`, whose default is the tables' machine's switch.
- **The one name** (ADR 0159, decision 4). Every machine defines `<MACHINE>_FORM` (`SCE_MACHINE_FORM_COMPILED` or
  `SCE_MACHINE_FORM_TABLES`) and `<machine>_machine_t` with its functions, as macros onto the form the class
  decides. The tables' form's `_machine_process_event` is a `static inline` of the header that raises the event and
  steps, so a machine outside the class gains no function an image links unless its host names it; inside the class
  the printed functions are `SCE_C_UNUSED` statics.
- **A defect found on the way.** The C11 tables' machine took an event handed to a run its host had stopped off its
  queue and counted it as discarded, where the Rust engine counts it as unseen. Its main loop now ends a stopped run
  as it ends one at a top-level `<final>` (`test_unseen_event_is_reported.c`, with a mutation case).
- **A second defect found on the way.** The C11 lowering kept every `delayexpr` as its text, so the plan, judged on
  the model C11 renders, could prove no computed delay a time, and the two leases of the class (`lease_keeper`,
  `lease_ranged`) were printed over their tables on C11 alone. The C11 target now computes the milliseconds of a count
  joined to its unit as ADR 0134's first decision does (amended there), so the class and the plan are the Rust
  backend's, and `sce-build/tests/a_c11_delay_is_computed_from_its_count.rs` holds both leases to it.
- **The proof.** `backends/c/tests/integration/test_a_compiled_machine_runs_as_its_engine_does.c` drives both forms of
  `reactive_session`, `flat_lifecycle` and `nested_lifecycle` (lean), and of the walked documents of
  `tests/integration/static_class` (each of the class but `invoke_talk`), side by side, the tables'
  machine as the oracle: every input from every configuration the tables' machine reaches, then eight seeded runs
  of inputs, stops and new starts, compared after every call on the host calls in order, the transitions observed,
  the active states, the end and the discarded and unseen counts with their last events. An input is an event, an
  event delivered with a typed payload as JSON, a word the host's row holds for an input the machine reads as a
  turn opens, or, on a clock the host owns, moving that clock on. The observer is switched on per document
  (`<MACHINE>_TRANSITION_OBSERVER`), so a child a document invokes observes nothing. The build-time proof is the
  plan's, which the Rust backend shares (`sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs`).
- **Not held yet.** `invoke_talk`: its child keeps time on a clock of its own, which the host of the parent does
  not own, so the two forms cannot be held to the same instants. The C11 measurement on the footprint probe is
  owed.

### 5. What is not a form of its own

The interpreter keeps its shell per machine as it is now. Making the table engine smaller is not on any axis of a
shipped image once no shipped image links it (section "Alternatives considered").

### 6. The proof

- **At build time, exhaustively.** For every generatable document of the corpus in a stage's scope, every
  configuration reachable from its initial one, every event it numbers (the null event among them) and every answer
  its guards can give, the effect plan and the table interpreter (the journal machine of
  `sce-build/tests/common/journal_machine.rs`) agree on the guards asked, the transitions selected, the exits with
  their history records, the content, the entries in order, the configuration left and the end. Configurations,
  events and answers are finite, so for each document this is a proof. ADR 0159's test of the reactive class is its
  first case.
- **At run time, both printed forms.** `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs`
  drives the table form and the compiled form side by side over every pair of a reachable configuration and an event
  and over seeded sequences, and compares, after every call, the host calls, the configuration, the end, the counts and
  their last events and every transition the observer was told. Each stage adds the documents of its scope.
- **The class.** The generator decides a document's stage from its rows, and the compiled machine asserts the
  runtime's answer where it is built (ADR 0159 decision 1), so the two cannot part in silence.

## Acceptance

### Criteria (fixed before any measurement of this record)

A stage is accepted when its compiled form **dominates** the table form on the consumer's image, measured as ADR 0159
was measured: the consumer's main and a temporary pin branch, one toolchain, one build, the same case.

1. **Size.** In the stripped file a deployer receives, the bytes of every allocated section that holds contents
   (`SHF_ALLOC` and not `SHT_NOBITS`: `.text`, `.rodata` and `.rodata.*`, `.data.rel.ro`, where a table that
   holds pointers goes, `.data`, `.eh_frame` and the rest) are lower in total, and the static RAM (`.data` plus
   `.bss`) is not higher. No section is left out by a judgement of what counts as read-only data, and the figure is
   not the size ledger's rows, which count text symbols only.
2. **Receive.** The callgrind of one received message is not higher.
3. **Open.** The callgrind of the open (the handshake) is not higher.
4. **Fragmented message.** The callgrind of one fragmented message is not higher.
5. **MCU.** On the footprint probe (`thumbv7em-none-eabihf`, `opt-level = "s"`), each of its machine figures
   (`MACHINE_BYTES`, each variant) is not higher in the compiled form than in the table form, and the compiled image
   links no symbol of the table engine (decision 3).
6. **Stack.** The image's stack bound is not higher.

No axis may be worse, and the size of criterion 1 must fall. The differential proofs of decision 6 passing is a
precondition of the measurement, not a criterion. The callgrind and size figures of a fat-LTO build are deterministic,
so "not higher" has no tolerance.

#### The callgrind measure, amended before stage 1's verdict (2026-11-30)

Criteria 2 to 4 rest on the sentence above: the figures are deterministic, so "not higher" has no tolerance. The
consumer's measure did not meet it. It counted the instructions of a timed window divided by the messages received in
it, and that window holds the wait between messages: the readiness wait, the clock reads and the computation of the
next due instant, which run as many times as the scheduler's timing makes them run. Stage 1's receive cell was reported
as 3,198 Ir against 3,199. Measured again on the same two trees in two runs on one host, it gave +0.4 and -13.5 Ir, and
the same tree moved by 38 Ir between runs. In both runs every function that runs a whole number of times per message
(the message's read, its walk and its delivery) counted the same on both sides to the instruction. Only the waiting
functions, at fractional counts, differed.

A figure that changes between two runs of one build cannot be held to "not higher" with no tolerance, and widening the
tolerance would answer a defect of the instrument with a change of the threshold. So the instrument is amended and the
threshold is not:

- **Criteria 2, 3 and 4 count the instructions of the message's processing alone**: callgrind collects only inside
  the entry that takes one received message (one handshake for criterion 3), by `--toggle-collect` on that entry,
  divided by the number of messages. The wait between messages is not collected. Its figure is reported beside
  the criterion and judges nothing.
- **Both sides are measured in one run of the harness**, on one host, with one toolchain, as before.
- **"Not higher" keeps no tolerance.** A figure under the amended measure that differs between two runs of one build
  is itself a defect of the measure, reported as such. It is not a verdict.
- **The amendment is made before the measurement it governs.** Stage 1's figures for criteria 2 to 4 are taken anew
  under it, on stage 1's code as it would land, and those figures are the ones judged.

#### The two sides, amended before stage 1's verdict (2026-11-30)

Under the amended measure, the open came out 27.6 Ir per open higher, and the function-level difference showed what
the comparison had been measuring. All of it was inside one host action of the consumer's, the one that encodes and
sends a handshake message. It was a whole number per open on one side and fractional on the other, so a cost that
depends on a value had come in with the SCE version. And the open ran the table form on both sides: the consumer names
its session machine as `Engine<Policy>`, not through the alias, so stage 1's compiled form was not on that path at all.
Two defects of the comparison, neither of the code:

- **The baseline is SCE at the stage's merge base, not the consumer's pin.** "The consumer's main and a temporary pin
  branch" compared the stage together with every change SCE's main had taken since the consumer last moved its pin.
  The two sides differ in the stage alone: the consumer's tree with SCE at the commit the stage's branch is based on,
  and the same tree with SCE at the stage's tip. Each side is fully regenerated from its SCE.
- **The treatment names every machine of the stage's class through its alias** (`<Machine>Machine`), which names the
  compiled form (decision 1), wherever the consumer's code names the machine. A machine named as `Engine<Policy>`
  measures the table form, and its figures say nothing of the stage.
- All six criteria are taken anew on these two sides, the sizes included. Criterion 1's earlier figures were taken on
  the confounded pair, even where they favoured the stage.

### Prediction (to test the model; it accepts nothing and rejects nothing)

The model is the one ADR 0159's measurement confirmed on the code side: a stage removes the runtime the image linked
only for the machines it compiles (read from the explain run's `sce_rust_runtime` owners), and those machines' tables
(read-only data); it adds `CompiledRun` and the compiled module's macrostep once per image; and the compiled bodies
replace the hooks at about no net cost (-11 B measured for three machines).

| stage | text | read-only data |
|---|---|---|
| 1, on the client image | -4,300 to -4,900 B | minus the three machines' tables |
| 2, on the peer image | -5,500 to -6,500 B (the 6,125 B of runtime left, less the macrostep) | minus its machines' tables |
| 3 | measured on the documents it reaches; no consumer figure yet | |

A stage whose measurement leaves this band is followed by a correction of the model, recorded beside this table. It
does not change the verdict of the criteria.

## Stage 1: measurement and verdict (2026-11-30)

Measured by the consumer under the two amendments recorded above before the figures were taken: the baseline is the
consumer's tree with SCE at the stage's merge base (`ba43409e42a`), the treatment the same tree with SCE at the
stage's tip (`70a582c262d`) and every machine of the class named through its alias. Each side was fully regenerated
from its own SCE, and each was measured in one run on one host.

| criterion | figure | verdict |
|---|---|---|
| 1 size, client image (sum of every allocated section with contents) | 231,542 -> 224,142 B (-7,400); `.data` and the like 7,784 -> 6,512, `.bss` 5,896 = | met |
| 1 size, API image | 710,976 -> 704,152 B (-6,824); `.data` and the like 15,264 -> 13,224, `.bss` 9,352 = | met |
| 1 size, six bare-metal images (text / data / bss) | every text and data lower, every bss equal (client-fixed 139,660/8,372 -> 135,712/8,100) | met |
| 2 receive, 64 B (inside the entry that takes a message) | 3,747 = 3,747 Ir | met |
| 3 open (one handshake) | 35,271.8 -> 27,139.8 Ir; the machine's path 10,192 -> 2,586 | met |
| 4 fragmented message, 3,072 B | 14,198 -> 9,334 Ir | met |
| 5 MCU probe (SCE's gate) | one machine 203,245 -> 200,666 B, one more 952 -> 386 B, stack 496 -> 32 B, engine absent | met |
| 6 stack bound, six bare-metal images | every bound equal or lower (client-fixed 2,928 -> 2,496) | met |

Under criterion 3, three host functions on the open's path are higher on the treatment: the control read (+101.78),
the record of the established instant (+65) and the handshake send (+18.46). Every line of decoding inside them is
identical on both sides, so the host does the same work the same number of times. The differences sit in the host's
own drive and critical-section lines, at fractional counts per open: a timed wait inside the open, which the open's
whole figure, lower by 8,132, includes.

**Prediction.** The band for stage 1 was -4,300 to -4,900 B of text, plus the three machines' tables. The client's
text symbols fell by 4,938 B, 38 B past the band's larger end. The band was set from ADR 0159's prototype, before
decision 2's one function per distinct exit chain and entry path; that is the model's correction. Read-only data and
`.data` together fell by about 2,460 B, the tables the prediction named.

**Defects of the stage found by the measurement, closed by stage 2.** The alias lacks two of the engine's entries:
`raise_external_by_name`, which only a test of the consumer's calls, and `raise_external_typed` with `step`, which for
the reactive class is `process_event`. Stage 2's compiled form is the engine itself, so both are the alias's by
construction there.

**For the consumer's move to this SCE:** each tree is regenerated whole. Generated schemas of an older SCE name
`KeyFeed`, which this SCE no longer has.

### A reactive machine's printed body, asked again (2026-12-17)

A downstream consumer measured one machine of the reactive class (three states, no `<history>`, no `<parallel>`,
`REACTIVE_TURN`) in its compiled form on its embedded image: 110 B of code counted to the lines of
`sce_rust_runtime::compiled`, 17 B to those of `sce_rust_runtime::place`, 92 B to the lines of `process_event` (224 B
with what it inlines) and 111 B over four generated bodies, the entry and the effects, where a loop written by hand
that does the same is 100 to 150 B. It asked that such a machine be printed as one `match` on the state and the event,
called without a wrapper, so that `compiled` and `place` are not linked, and, as an option of the generation, that the
effects be inlined into that `match`. The records already decide both, and nothing is built for the request:

- **The form is the one asked for.** A flat state-event table compiled to a `match` is the standard lowering of a flat
  Mealy machine, and it is ADR 0159's decision 3 as stage 1 of this record accepted it: `process_event` is one
  function, out of line, whose body is the door, one `match` on the atomic state and in each arm one on the event, the
  guards as `if`s in candidate order, the observer told and the effect taken. The template spells it as three
  functions (`process_event`, `sce_deliver`, `sce_select`), one body for the deliveries with data and without, and
  the compiler makes them one: the 224 B the consumer read are that body. No turn is in it.
- **The class, exactly.** The run is `CompiledRun<State, Event>` and nothing more, and the printed body names nothing
  of a turn, for a document of the compiled class (ADR 0159's decision 1, as stages 2 and 3 widen it) whose content
  arms and cancels no delayed send and samples no turn, that takes no eventless transition and raises nothing for
  itself, whose every `<final>` is a child of the `<scxml>` element and carries no `<donedata>`, that invokes nothing
  and that has no `<parallel>` and no `<history>`: ADR 0148's reactive class, printed. A document of the compiled
  class outside it is printed with the parts of the turn it uses and no others (stage 2: the clock of a turn, the
  macrostep and its queue, the done data, the main loop of a machine that invokes; stage 3: the configuration). A
  document outside the compiled class is `Engine` over its tables, whose `Turn` runs Appendix D's main loop (ADR 0135),
  or its reactive turn where ADR 0148 proves the class from the tables.
- **What the figures are.** Such an image links no symbol of the engine or of its turn, which the footprint probe holds
  of its compiled form (`ENGINE_SYMBOL_PATTERN`, absent). The bytes counted to `compiled` are lines of the run inlined
  into `process_event` and the effects: the run's flag, the atomic state, and the counts with their last events of the
  events told a machine that does not run and of those no transition takes. A host reads them by the names `Engine`
  answers and the differential tests hold them, so they are the machine's behaviour and not a wrapper's: a loop
  written by hand that keeps none of them does less than the machine. The bytes counted to `place` are the policy's
  fields written as the machine is built (`place::put`, inlined), paid once and not per event.
- **The option is refused.** Every effect printed into every arm is ADR 0159's refused alternative, and decision 2
  writes no inline attribute. An option of the generation would make the printed text a function of the option and not
  of the document alone, the build mode ADR 0064's decision 6 refuses. The compiler inlines an effect where that is the
  smaller: on the footprint probe every effect of the session is inside `process_event` (stage 2, step 1). The four
  bodies the consumer's compiler kept are the blocks `initialize` and `process_event` both reach, which a copy printed
  in each would hold twice.
- **Held by** `sce-build/tests/a_reactive_machine_is_printed_as_one_match.rs`: the Rust machine of such a document,
  hosted and bare-metal, is the compiled form with a run of no other part, `process_event` reaches the selection
  through the door alone, the selection is one `match` on the state whose arms each match the event and call only
  guards, the observer, effects and the count of an event no transition takes, and the printed machine names no part
  of a turn. A document with an eventless transition is read beside it as the control. The C11 backend prints the same
  class as one `switch` (section "C11, as built"), and no backend changes.

### The delayed sends of a compiled machine as slots, and `In()` (2026-12-17)

A downstream consumer asked for two things of stage 2's timed machines: a `<send delayexpr>` over words its host
writes (two `uint64` instants, stored with no event and no timer call), and the machine's earliest pending send as one
value with one entry that fires what has passed, in place of a scheduler. Every send of its document waits in one state
and is cancelled as that state is exited, so the instant that comes due next is a function of the state and its data,
and the queue stage 2 gives the run (`CompiledClock`, over the policy's own `Scheduler`) holds more than such a
document can use: an identifier for each entry, an event for each, the machinery of a removal by identifier. It also
asked whether the class admits `In()`.

**What the class admits today**, judged by `EffectPlan::of` over documents of these shapes, each a timer armed as its
state is entered, armed again by a transition on its own event, and cancelled as the state is exited
(`sce-build/tests/the_compiled_class_judges_the_timers_a_chart_keeps.rs`):

| shape of the `delayexpr` | verdict | why |
|---|---|---|
| `saturatingSub(lease, saturatingSub(_x.now_ms, heard)) + 'ms'`, the lease an input of a declared range | admitted | every value is a time: the range is the lease's (ADR 0172, D1a), up to 9,223,372,036,854,775 ms |
| the same, the lease a `uint64` of no declared range, or of one past that bound | refused, `Content` | a value past 2^63 - 1 microseconds is no time |
| `(saturatingSub(lease, ...) + 1) + 'ms'`, the lease an input of a declared range: a lease that expires strictly after it | refused, `Content` | a defect, below |
| two such timers in one state, or one armed by a compound parent and ended by each child under the opposite guard | as their delays are | nothing in the class is about how many timers a state holds or where they are armed |
| a `uint32` variable, or an input of a declared range, joined to its unit | admitted | every value of the type, or of the range, is a time |
| a `uint64` variable the machine or its host writes | refused, `Content` | its type holds values that are no time, and a variable declares no range |
| `(heard - armed) + 'ms'`, two `uint64` words, behind `heard !== armed` or behind `heard > armed` | refused, `Content` | the difference is judged by the types of what it reads and the conditions of its own expression (ADR 0133, D1), so a guard of the transition proves nothing in its content, and the analysis relates no two words: not under the second guard, and not under `heard > armed ? heard - armed : 0` |
| `saturatingSub(heard, armed) + 'ms'` | refused, `Content` | it cannot fail, and its range is `uint64`'s |
| `(lease + 1) + 'ms'` over a `uint64` variable | refused, `Content` | the sum can pass its type, and its values the largest delay |
| an `<sce:action>` with an `<sce:arg>`, in the content beside the timer | refused, `Content` | an action of the class hands its host no argument (stage 2, step 1) |

So the words a host writes are declared as inputs (ADR 0172), the length of a lease as one of a declared range, and the
delay as what is left of it. The difference of two words is not the shape to write: nothing in a document can say which
is the later, and the form that holds both in their types is the saturating one.

**The defect.** The rule that judges an operation reads the expression after the target's names have replaced the
author's, and looked an input's declared range up by the author's. So an operation over a ranged input was judged at the
whole range of its type, and `lease + 1` kept its check, though the delay around it was read at the declared range and
proven. ADR 0172's D1a gives one range to both readings; the lookup is repaired, and the strict lease is of the class
where its declared range ends one millisecond below the bound.

**The slots.** The pending sends of a document of the class are allocated when it is generated, as a compiler allocates
registers (Chaitin et al., "Register Allocation via Coloring", Computer Languages 1981):

- **What is allocated** is a send's name: its id, written or given by the parser, and its event. Two `<send>` elements
  of one id and one event are one name, armed at two places.
- **Where it waits** is a forward analysis over the plan of rows: for each atomic state, the names that may be waiting
  when the machine rests in it, from the entry into the initial configuration and through every candidate of every cell,
  the exits, the content and the entries of its effect in Appendix D's order. A send adds its name, a `<cancel>` takes
  every name of its id away, and the branches of an `<if>` are joined. An event being taken takes no name away: a host
  may tell a machine any event of it, the one its timer sends among them, while the timer still waits.
- **Who shares** is the interference graph: two names that may wait together at any point have two slots, and any other
  two may have one. A `<cancel>` empties the slots of its id wherever it stands, so every name of its id interferes with
  each name of another that may be waiting where it runs. The names are coloured in the order the document arms them,
  each with the lowest slot its neighbours leave.
- **What the machine holds** is, for each slot, one instant, whether it is armed, and its rank in arming order: no
  queue, no heap, no identifier and no event. A `<send>` is one store into a slot the generator names, a `<cancel>` one
  flag cleared, and the event a slot fires is a function the generator prints of the slot and the active atomic state.
  Two names of one slot never wait in one state, so the function is one.
- **What the host sees** is ADR 0172's D5 unchanged: `next_ready_at`, the earliest instant of the armed slots or none,
  with the readings in microseconds and milliseconds made of it, and `tick` (`tick_in` of a machine lent its host),
  which opens one turn, one reading of the clock and one sample of the inputs, and takes every send whose instant has
  passed, earliest first and at equal instants in arming order, one at a time through the door and the selection, within
  the engine's budget of events due at the reading itself. §scxml-6.2 and §scxml-6.3 are the engine's, and the
  comparison of the two forms is the oracle.

**What keeps the runtime's scheduler.** The choice is the document's and not a send's: the entries of one machine have
one arming order, and a machine that kept both would link both. A timed document keeps the scheduler, and its printed
machine says which of these is why:

- a name that may be armed while it is already waiting. An id is not a slot: the second `<send>` is a second entry and
  both fire (ADR 0132), which one slot would lose. A transition on a timer's own event that arms the timer again is this
  case, since a host may have told the event with the timer still waiting. Written with a `<cancel>` of the id before
  the `<send>`, it is not: on the timer's own path the `<cancel>` finds nothing, and on the host's it is what the author
  means, one timer. It is the one line a document adds to have its sends in slots;
- a `<cancel sendidexpr>`, or a `<send idlocation>`, whose id is known only as it runs;
- a document that invokes, whose delayed events are queued with the metadata their send armed them with and handed to
  its children, and a document with a `<parallel>` or a `<history>`, whose configuration the analysis does not walk.

A send to another target, a delayed one to `#_internal` and one that carries data are refused by the class already
(`Content`), so their document is `Engine` over its tables, which keeps its scheduler.

**`In()` is a constant of each printed walk.** With no `<parallel>` and no `<history>`, the configuration is the active
atomic state and its ancestors, and the printed body already chooses its rows by that state:

- **a guard** is asked only while a selection runs, for an event a host told, for an internal one or for none, and each
  selection of a macrostep is made in the configuration its state names. So `In('s')` is true where `s` is the state of
  the arm or one of its ancestors, and false elsewhere. A guard whose value that decides is decided when the document is
  generated: a candidate that can never hold is not printed, and one that always holds ends the candidates of its cell.
  Any other is printed once for each answer its arms give, with the constants in place of the question;
- **content** runs in a configuration as fixed: the entry of a state, its initial content and its `<donedata>` with the
  state and its ancestors active and nothing below it yet; the exit of a state with the same, its descendants having
  left; the content of a transition with a target with the transition's domain and its ancestors; and that of a
  transition with none in the atomic state it is taken in, so it is printed once for each answer that state gives.

It holds during a macrostep as between two, and the run is handed to no guard. `In()` in a document with a
`<parallel>` or a `<history>` stays refused (`InPredicate`), where a state names no configuration, and so does one in a
document that invokes, whose arguments are read at the end of a macrostep in whichever state it left.

**Backends.** Both are built for the Rust compiled form. The C11 form of a timed document is the walk over the tables'
own structure and keeps its scheduler, and its walk does not fold `In()`: such a document is outside the C11 compiled
class, by name.

**As built.** The allocation is `sce_build::effect_plan::DelayedSends`, a part of the plan of rows, and the slots are
`sce_rust_runtime::DueSlots<N>`, what `CompiledClock` keeps in the scheduler's place; the choice is a type, so an image
whose timed machines all keep slots links no scheduler. `<MACHINE>_DUE_SLOTS` states the number. Of the documents the
comparison drives, the keep-alive keeps one slot, a lease beside a keep-alive over four inputs two, and one of four
sends three, two of them sharing one; the settle timer and the two leases written before this amendment arm a send
that may still be waiting, and keep the scheduler. Not done here: the slots as the proven depth of a machine's
scheduler (`sce_build::scheduler_bound`). The engine's form of a document is printed beside the compiled one, so a
bare-metal document whose timer re-arms itself still declares `sce:scheduler-capacity`, though its machine keeps no
queue.

### An effect's content selected in one body, and a chain or a path of one hook called as that hook (2026-12-19)

A downstream consumer measured the compiled Rust form of a session machine of the class in its release image: three
effect functions of 87 B each are "call the exit chain X, run one content, call the entry path Y", with the same X and
Y and only the content different; a fourth calls the same X and another path (85 B); a fifth (96 B) runs one content
and then a path whose one call is a state's `<onentry>`, whose function (`sce_enter_N`, 68 B) the image holds
already. Decision 2 makes each distinct chain and path one function, but an effect is one function for each distinct
tuple of its exits, its content, its entries, the state after and whether the run ends, so the calls around a content
are printed again for each content, and a path of one hook is a function that only calls it.

**The textbook.** Printing a repeated sequence once and calling it is procedural abstraction, the code compaction of
Fraser, Myers and Wendt ("Analyzing and compressing assembly code", SIGPLAN '84) and of Debray et al. ("Compiler
techniques for code compaction", TOPLAS 22(2), 2000), where sequences that differ in an operand are abstracted with the
operand as a parameter. The operand here is code, the content run between the exits and the entries, so the shared
body is of a higher order. ADR 0136 bounds how such a parameter is passed: a function pointer, or a `dyn` call, is a
call with no callee, and an image whose call graph holds one has no stack bound a tool proves (its amendment of
2026-11-26, where the chain walker took its rule as a type and called each part of it by name). A type parameter would
print one body for each content, which is what is to be removed. So the parameter is defunctionalised (Reynolds,
"Definitional interpreters for higher-order programming languages", 1972): each content a body is called with is a
variant of a first-order type of that body's own, and the body's `match` on it is the apply function, which calls each
content by name. Every call keeps its callee.

**The two forms, measured by reasoning** on a 32-bit Thumb-2 image, where a call with its arguments moved is about
8 B and an immediate into a free argument register 2 B, for the consumer's three effects of 261 B:

- *The caller runs the content between two shared calls*: each call site holds the chain, the content and a shared
  rest (the path, the store of the state, the end): three calls where it held one, about 16 B more a site, and the rest
  one function of about 70 B. About 70 + 3 x 16 = 118 B with one site each. A candidate of the null event has two
  sites, the selection a host's null event reaches and the macrostep's, and a transition of an ancestor one in each
  atomic state below it, so the cost grows with the sites. They are in the selection and the macrostep, which the
  compiler inlines into `process_event`, and a candidate there is no longer one call (stage 1; the note of
  2026-12-17 on a reactive machine).
- *A selector*: one body of the shared calls, whose `match` holds a compare and a branch for each content and a call of
  each where the effect held one call: about 87 + 30 = 117 B, and one immediate at each site, 6 B. About 123 B, and each
  further site 2 B. At run time, one compare for each arm passed before the content runs; where the compiler inlines
  the body at a site, the selector is a constant there and the `match` folds.

The two are alike on these three effects, and the selector is chosen: its cost is a function of the contents of one
body, which the document fixes, and not of the sites that call it; a candidate stays one call; and an effect that
shares its calls with no other takes no selector and is printed as before, so a document with nothing to share pays
nothing, and the call that takes such an effect is the call it was.

**The rule.** The effects whose calls are equal but for the content (the hooks their exits run, the hooks their
entries run, the state after, whether the run ends there, and the exits of that end) are one shell,
`sce_effect_<name>`, and their contents are its arms, none among them where a transition has no content, in the order
of the contents' functions. A shell of one arm is called with nothing more. A shell of more takes
`<Machine>Content<name>`, an enum of a variant for each arm (`T<n>` for `sce_content_<n>`, a content printed for its
`In()` answers among them, and `Nothing`), and runs between its exits and its entries the arm it is told, in Appendix
D's order as before. The lean C11 machine (step 8) takes an unsigned selector and a `switch` whose last arm is
`default`.

**A chain or a path of one hook is that hook.** Where the exits of an effect, or of a stop, run one state's
`<onexit>` alone, or its entries run one state's `<onentry>` alone or one state's `<initial>` content alone, the
effect calls the policy's `sce_exit_N`, `sce_enter_N` or `sce_initial_N` itself, and no function of the chain or
the path is printed: a function of one call holds nothing but the call. Decision 2's one function for each distinct
chain and path stands for each that runs two hooks or more, and for a path whose state defers an invocation.

**One producer.** `sce_build::effect_plan::Shells::of` decides both, from the plan and the hooks each state runs
(`StateHooks`, the reading the generator kept to itself until now), and `rows_machine` spells it; the Rust template
and the C11 template of the lean machine print it and derive nothing. A shell is named by the digest of its
description, as ADR 0234's D7 names every function of a compiled machine: a shell of one arm is described, and so
named, as its effect was, and one of more by each arm's content. The plan of a configuration (stage 3) prints its
effects by its own producer and is not changed here, and neither is the C11 walk over a machine's tables.

**Held by** the unit tests of the plan: a document whose three transitions share their exits and their entries and
differ in their content is one shell of three arms, and a transition whose entry path is one state's `<onentry>` and
the entry into the initial configuration call that hook, one shell of one arm; each is red where the sharing is
removed. The differential test of the compiled form against its engine
(`backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs`) holds the printed bodies to the tables.

### A configured machine's selection and microstep as tables it walks (2027-01-01)

A downstream consumer measured the compiled Rust form of a parallel session statechart (11 states, about 140
transitions) in its release image: its selection and microstep were 17 kB of the machine's 20 kB. Stage 3's body
prints one block of code for each atomic state and event, one arm of a `match` for each transition in each of the exit,
content and entry passes, and one function for each transition's content, so its code grows with the transitions
although most of them say the same: 117 contents of which 84 differed, and 94 guards of which 66 did.

**The textbook.** A state machine of many transitions over few distinct actions is compiled to tables walked by one
body (the table-driven parser of Aho, Lam, Sethi and Ullman, "Compilers", 4.7, and the table-driven scanner of 3.8),
and its repeated actions are abstracted once and named by number (procedural abstraction, as the amendment of
2026-12-19). What is a fact of the document becomes data; what is computed stays code.

**The build chooses, per generation.** `sce-codegen generate --transition-tables`, or
`StatechartCodegenOptions::transition_tables`, prints the tables. The default is stage 3's body, unchanged. The choice is
of the build and not of the document, as `--printed` and `--inline-decode-for` are (docs/adr/0180): which of size and
instructions an image cares about is a fact of the image, and no element of the document says it. A machine with no
`<parallel>` and no `<history>` has no tables to walk and is printed the same with the option.

**What is printed with it**, decided by one producer (`ConfiguredTables::of` in the Rust generator, over
`ConfiguredPlan`):

- **Selection.** Each event's `match` arm is a range of the asks, one per atomic state: its bit and the number of its
  candidate list. `sce_pick` is one `match` with an arm for each distinct list, which tests the list's guards in order and
  answers the row of the first that holds. It is never inlined: the guards read only the event's data and the
  datamodel, which a selection does not write, so an inlined walk has every guard of the document moved ahead of it and
  evaluated for every event.
- **The microstep.** Each transition is a row (its source and position, for the observer; its move; the range of its
  content's statements). A move is each distinct exit scope and fixed entry. A `<history>`'s entry is read from its
  record, and stays code.
- **Content.** Each distinct statement is one arm of one function (`sce_statement`), and a content is a run of
  statement numbers, so a host call is printed once however many transitions make it.

No indexing and no unchecked arithmetic is printed (each table is read by `get`). The plan of rows (stage 2) and the C11
walk are not changed. The exit and entry sets, each state's content, the history records and the shell are as stage 3
printed them.

**Measured on the consumer's document** (callgrind, x86-64, `opt-level = 3`, fat LTO, one codegen unit, host calls left
out of line; the instructions of one delivery, the default form against the tables):

| Event | default | tables |
|---|---:|---:|
| join of a node not held | 1,051 | 1,224 |
| second join of the same life | 1,058 | 1,161 |
| frame of the same life | 316 | 386 |
| declaration (`word.token`) | 322 | 413 |
| lease timeout | 343 | 391 |
| ask timeout | 351 | 430 |

The selection and microstep, with what the compiler inlines into them, are 9,876 bytes by default and 4,879 with tables
(`sce_select` 2,326 and `sce_pick` 2,553); the whole machine's symbols are 20,511 and 15,514 bytes, and `.rodata` is 504
bytes larger. A walk over one arm per transition takes more instructions than a chain the compiler folds into the
`match` of the atomic state, so the tables are a choice of size over speed, which is why they are not the default.

**Refused on measurement:** one `sce_guard` function chosen by a guard's number, called once for each candidate. The
frame event then took 535 instructions and the second join 1,518, against 386 and 1,161 for a function per list.

**Held by** `sce-build/tests/a_configured_machine_is_printed_as_tables.rs`: a transition more is a row more and no
function or host call more; the default form of a rig document is a copy of what was printed before the tables existed;
and the two forms of the rig, built into one program, run alike over random events.

## Alternatives considered

- **Accept on a predicted saving** (ADR 0159's criterion 3). A prediction tests the model and can only reject a gain
  the model failed to foresee. ADR 0159 did that. Refused: the criteria are dominance, and the prediction is kept apart.
- **Accept on an estimate** (ADR 0129). Refused: every criterion is a measurement.
- **Compile only the reactive class** (ADR 0159's scope). The engine stays in every image that holds one document
  outside the class, and the consumer's images all hold one. Refused.
- **Flatten a document with `<parallel>` into its product automaton** (each configuration one state). The states
  multiply with the regions, and so does the code. Refused: the bit-set configuration with one exit function per state
  keeps the code linear in the document, which is how hierarchical machines are compiled without that explosion.
- **Leave the specialisation to the optimiser** (the tables as constants and fat LTO to fold them). ADR 0129 and
  ADR 0135 measured that it does not fold the general algorithm out of the arms. Refused: the generator evaluates the
  document's facts and prints the result.
- **Choose the form per document by a cost model** (ADR 0159's alternative, the consumer's calibrated inequality).
  Refused for ADR 0159's reasons, and because a shipped image holding both forms keeps the engine.
- **Make the table engine's shells one body over a constant description of the machine** (a draft of 2026-11-28:
  `EngineShape`, the offsets, lengths and zero ranges each shell reads, with one shell body for every machine; about
  590 B a machine on the probe). It makes the table form smaller and leaves it in the image. Under decision 1 no
  shipped image links the table engine, so the saving reaches no axis a consumer ships. Refused for shipped images; the
  interpreter may take it later on its own measurement.
- **A cargo feature or `cfg` that selects the form.** Refused, as ADR 0064 decision 6 and ADR 0148 refuse a build
  mode: the form is a fact of the document.

## Order of the changes

1. This record, Proposed; ADR 0159 marked Rejected with its measurement and the explanation of its shortfall.
2. ADR 0159's prototype, by cherry-pick (stage 1's code).
3. One function per distinct exit chain and entry path in the effect plan and the template.
4. The footprint probe's compiled image and its figures (criterion 5's baseline, before the measurement).
5. Stage 1 measured by the consumer on the criteria; the verdict recorded here (accepted 2026-11-30).
6. Stage 2: the macrostep, eventless transitions, the internal queue, the static data model's content and guards,
   `<donedata>`, invokes; the proof over every reachable configuration; measured on the consumer's peer image.
7. Stage 3: the bit-set configuration, the conflict relation and the history records; the proof; measured.
8. C11, then C++ and the other backends, each with its own differential test and probe measurement.
