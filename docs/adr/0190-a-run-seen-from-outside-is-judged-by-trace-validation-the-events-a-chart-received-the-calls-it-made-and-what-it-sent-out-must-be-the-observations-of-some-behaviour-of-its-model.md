# ADR 0190 — A run seen from outside is judged by trace validation: the events a chart received, the calls it made and what it sent out, each perhaps at a time, must be the observations of some behaviour of its model, the steps no one saw chosen by the checker

- Status: Accepted (2026-12-04), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked.
- Date: 2026-12-04
- Extends: docs/adr/0115 (D4 and D8, a run of the code read against the model; D15, the environment and time),
  docs/adr/0146 (D1, the traces manifest; D5, its status), docs/adr/0156 (D17, a call of the host is an output with
  no answer).
- Amended by: ADR 0214 (2026-12-08, the main session under the owner's standing rule): D4 is built on the model's
  side. A send out of the session is an output a step tells among its calls, and a `send` observation is held to
  it by its event and data.
- Scope:
  - `sce-build/src/observed_run.rs`: the reader of an observed run (D1, D7);
  - `schemas/sce-observed-run.v1.schema.json`: its wire schema, registered in `SCE_WIRE_CONTRACTS.md` (D7);
  - `sce-build/src/formal/traces.rs`: the judge, which reads a traces manifest's `observed` runs beside its
    recorded ones (D2 to D6), and `schemas/sce-formal-traces.v1.schema.json`, which declares them;
  - `sce-build/src/design_surface.rs`: the surface `generate` reports, which names the calls a chart makes (D8);
  - `docs/formal`: a document that calls its host, its model, and its observed runs (D9).
- Related: docs/formal/AppendixD.tla (`told.called`), docs/formal/AppendixDTimed.tla and docs/formal/Clock.tla (the
  digital clock D6 reads), docs/SCE_ACCEPTED_SUBSET.md section 2.19 (the observation trace of a scenario set, a
  different record, D7).

## Context

A run of the code is read against the model of its document by trace validation (docs/adr/0115, D4 and D8): a lane's
trace port writes each step the interpreter took, and `sce-codegen formal traces` asks TLC whether a behaviour of the
model is that sequence of steps. The run trace states every step and every field of it, so the judge never guesses,
and only the environment's steps (an event from outside, `Arrive`; a delayed send that comes due, `Due`) are left
for the checker to place.

That is a run seen from inside. The program that runs a chart, its host, does not see the interpreter's steps. It
sees the events it hands the chart, the calls the chart makes of it (an `<sce:action>`, which is how a chart calls an
operation of a seam it imports), and the events the chart sends out of its session; and it can stamp each with a time.
A log a host keeps, a recording of a device, a test that drives a deployed machine through its interface: each is such
a record, and none can be turned into a run trace, because the steps between two things seen are not in it. A run
trace also states no call: AppendixD tells a step's calls (`told.called`), and the judge of run traces holds a step
to its exits, rows and entries alone, since the format has no field for them.

The surface `generate` reports of a chart (`sce-build/src/design_surface.rs`) names the events it takes and the
events it sends out. It names no call, so a reader of the surface cannot tell what a chart asks of its host.

## Decision

### D1. An observed run is the sequence of what was seen at the chart's boundary

An observed run is a record of its own (D7): who observed it (`observer`) and its `observations`, in the order they
were seen, each one of three kinds.

- `receive`: an event the chart was given from outside, by its name (`event`) and the fields of its data
  (`data`, an object, absent where it carries none).
- `call`: a call the chart made of its host, an `<sce:action>` of a seam operation or of the host itself, by the
  operation's name (`name`), its arguments by their names (`arguments`, absent where it has none) and, for a call
  that answered, what it answered (`result`).
- `send`: an event the chart sent out of its session (§scxml-6.2.4: a target other than the session's own queues),
  by its name (`event`) and data (`data`).

Each may carry `at`, the milliseconds from the moment the session was started to the moment it was seen, a
non-negative integer; the times of one run never go back. An observation says every field its kind has and none of
another kind, and the reader refuses a field it does not know, so nothing a recorder adds is dropped unseen.
Interpreter steps, timers that come due and internal events are not observed: they are the steps no one saw. A run
of no observation shows nothing and is refused.

### D2. Judged by trace validation, the steps no one saw chosen by the checker

The judge writes a module that extends the model the manifest names and composes it with the observed run, the
construction of Cirstea, Kuppe, Loillier and Merz ("Validating traces of distributed programs against TLA+
specifications", SEFM 2024; and the trace validation of Kuppe, Cirstea and Merz at the TLA+ Conference 2024): the
observations are a sequence and a cursor into it; a step of the model that is observable moves the cursor past the
observations it is, and only if they are what it did; a step that is not observable leaves the cursor UNCHANGED. TLC
explores that module whole. The run is ACCEPTED where TLC reaches a state whose cursor is past the last observation
(the invariant that it is not is violated), so some behaviour of the model produces exactly these observations in
this order, the hidden steps between them being whichever the checker found. It is REFUSED where TLC finds the
invariant holds, and the furthest cursor of the state graph TLC writes names the first observation no behaviour
explains, as for a run trace.

- An interpreter step (`Step`: start, eventless, internal, external, stop) is observable by its calls: the calls it
  made (`told.called`, in the order made) wait to be shown (`tracePending`), and are shown one at a time, each the
  observation at the cursor, which moves past it, before any other step of the model or of its environment is taken.
  So a step's calls are consecutive observations, as one atomic step makes them, and a call that is not what was seen
  is refused at its very observation, not at the first call of its step (D5). A step that made none is hidden.
- An event from outside (`Arrive`) is the `receive` at the cursor, which it must be, and the cursor moves past it.
  Since every arrival is an observation, the environment of an observed run is its receives: the judge gives the
  model's `MaxOutside` the number of them, and the events `Outside` holds are the manifest's `outside`, as for a
  run trace. A model judged with the environment that waits (`ArriveSettled`, docs/adr/0115, D15) is judged again
  with arrivals at any moment where it refuses the run, as a run trace is.
- A delayed send that comes due (`Due`) is hidden.

A run whose observations end before the run did is a prefix of it, and is accepted where the prefix is one of a
behaviour: what a log has not yet seen it does not say; so a run whose last observation is a call that is not the
last its step made is accepted too. A call the run did not see made, between two it did, is refused at the second.

### D3. Why the search ends

The hidden steps between two observations are not bounded by a number the judge chooses. They are bounded by the
model: TLC explores the reachable states of the composed module once each, breadth first, and a sequence of hidden
steps that comes back to a state already reached adds nothing. The composed state is the model's state, the cursor
(at most one past the last observation), the calls of the last step not shown yet (a suffix of that step's calls,
which the model's state holds) and, with a clock (D6), the ticks passed (at most the last time stated, in
ticks). The model's states under its configuration are finite: every queue holds at most its capacity
(`QueueCapacity`, `DelayedCapacity`, and the invariant `NoOverflow` refuses a behaviour past them, docs/adr/0156,
D17), the datamodel's values are those of the document's finite domains (`CutToTLC`), and the arrivals are at most
the receives, since each is one. So the composed module is finite, TLC ends, and the most hidden steps between two
observations is the number of its states. A configuration the models manifest judges finite stays so here, its only
constant moved being `MaxOutside`, to a number no larger than the run.

### D4. What an observation is held to

An observation is compared with the model's value, which the judge writes from the observation by the type the model
gives it: the alias `$call` of the module's calls and `$event` of its events (a call or an event is a variant of
its name's tag, `Call_<name>` and `Ev_<name>`, carrying `UNIT` or the record of its arguments or data). An
integer is an integer, a boolean a boolean, a text a JSON string (the sequence of its code points, as `Values.tla`
holds it), a byte string a JSON array of integers, a list an array, a record an object of exactly its fields, an
optional value `null` or its value, and a value of an enumeration the name of its case. Where the observation names
a call or an event the model does not have, or its data is no value of the type, it is no observation any behaviour
makes and is refused there; where the model's type is one the judge cannot write, the manifest is refused as
`formal/declaration`, naming it.

- A call's `result` is refused as `formal/declaration`: a call of the host is an output with no answer in the model
  (docs/adr/0156, D17), so no behaviour says what it answered, and an observed answer the judge could not hold to
  anything would be accepted though it was wrong. A call with an answer is the model's to add first.
- A `send` is held to what a step sends out of the session. The model sends nothing out: a send to another session
  is refused by the generator (AppendixD, "not modelled"), and every send a model holds goes to the session's own
  queues. So an observed send is refused at its observation, and the report says why. When the model sends out of the
  session, the events it sends out join a step's calls as one sequence of outputs, in the order the blocks made them,
  and a `send` is held to it as a `call` is.

### D5. Every kind of observation has an altered run

A trace that says too little is accepted though the run was wrong (docs/adr/0115, D4). So the manifest declares, for
every kind of observation an observed run holds, an altered run: one field of one observation given another value,
which must be refused at that very observation. Refused later, it was explained where it was altered, and the
observation says less than the judge needs. Each is judged as the run is, and an alteration that changes nothing,
names a field its kind does not have, or leaves no observed run is refused as `formal/declaration`.

### D6. A time is judged by digital-clock sampling

A model with a clock is the timed module of a document: Appendix D with `Clock.tla`'s digital clock beside it
(`AppendixDTimed.tla`; Henzinger, Manna and Pnueli, "What good are digital clocks?", ICALP 1992), a tick
`DelayUnit` milliseconds. An observation at `at` milliseconds is made at tick `at \div DelayUnit`, the floor of
its time in ticks: the judge counts the ticks a behaviour has passed (`traceTicks`, from 0 at the start), and an
observation that states a time is taken only where the count is its tick. Between two observations at ticks `k`
and `m` there are therefore exactly `m - k` ticks, each one hidden: a `Tick` of the clock where a send waits, and
where none waits a tick that changes nothing of the model (time passing that no step of the model can see), each
only where the clock lets time pass (`TickSettled`: on a settled machine). The count never passes the tick of the
next observation that states one, and after the last one time passes uncounted, so the count is bounded (D3).

The trace module reads what a document's timed module exposes, as `AppendixDTimed.tla` does over Appendix D (the
module `sce-codegen model --timed` writes over the flat module, the clock an instance of `Clock.tla`):
`TimedInit`, `TimedStep`, `TimedArrive(e)`, `TimedDue(i)`, `Tick`, `timedVars`, `left`, `TickSettled`,
`TickBounded` and `DelayUnit`, with the flat module's `Settled`, `phase` and `DelayedCapacity`. A tick where no send
waits leaves `timedVars` unchanged, and is taken only on a running machine, settled where `TickSettled` holds, and
with no send due where `TickBounded` holds, as the clock's own tick is. A configuration that gives `DelayUnit` is of a
timed module (the judge refuses one whose module defines no `TimedInit`), and its observed runs are judged with the
clock; a run that states a time under a configuration that gives none is refused as
`formal/declaration`, since a time the judge cannot hold to anything would pass unjudged.

### D7. A record of its own, not version 2 of the run trace

The observed run is `schemas/sce-observed-run.v1.schema.json` (`record: "sce-observed-run"`, `v: 1`),
`pre-release`, registered in `SCE_WIRE_CONTRACTS.md` with `OBSERVED_RUN_SCHEMA_STATUS`
(`sce-build/src/observed_run.rs`). It is not version 2 of the run trace. A run trace is the interpreter's account of
itself, written by each lane's trace port, and its whole value is that it leaves nothing unsaid; an observed run is
the host's account of a chart, written by whatever stands at the boundary, and its value is that it needs no access
to the interpreter. They have different writers, different fields and different judgements (a step the judge
checks against the model's, against a step the checker chooses), and a version 2 would make every lane's trace
port and every reader of version 1 carry a second subject under one name. Nor is it the observation trace of a
scenario set (section 2.19 of the accepted subset): that one records what a driver saw of a design for a set of
examples, and its judge compares it with what the examples expect, not with a model.

The traces manifest gains `observed`, the observed runs, each with its module, its configuration, its `outside`,
its `symbolic` module and its altered runs, or, for a run declared to be no behaviour of the model, the observation
it must be refused at (`refused_at`) and no altered run; an addition, which a `pre-release` surface takes without a
`v` bump.
The observed runs of a manifest live in a directory of their own, and every file of it is declared.

### D8. The surface names the calls

The surface of a chart gains `calls`: the operations its `<sce:action>` elements call, by name, sorted, each once,
omitted where it calls none. A call is not an output: an output is an event the chart sends out, which a scenario's
interface names and compares; a call is an operation the host performs for the chart. Mixing them would make an
interface's output list hold names no event has. The list rides in the manifest's `surface` and in the
observation trace's, one definition in both schemas, an addition both `pre-release` surfaces take.

### D9. What shows it

- A document that calls its host and takes one event from outside, `docs/formal/documents/observed_calls.scxml`,
  modelled as the W3C documents are (`ObservedCalls`, `ObservedCallsFlat`, written by `sce-codegen model` with
  `--outside go`), declared in the models manifest with the runs that show its checks can fail.
- Its observed run, written by hand, which TLC must accept: the call made on entry, the event received, and the
  calls the transition and the entry it takes make, in order.
- An altered run of each kind of observation, each refused at the observation altered.
- A run whose observations are in an order no behaviour gives (the event received before the call the start makes:
  no event comes from outside before the chart has started), declared with `refused_at: 0`, a run that must be
  refused at that observation, as a run of the models manifest may expect a violation.

## Order of work

1. This record.
2. The observed run's reader and its schema, registered.
3. The judge of observed runs, the manifest's `observed`, and the timed trace module (D6) written against
   `AppendixDTimed.tla`'s interface.
4. The surface's `calls`.
5. The document, the regeneration that writes its model, and its observed runs in `docs/formal/traces.json`.

Next, each its own record or amendment of this one:

- The per-document timed module: `sce-codegen model --timed` writes it, a configuration of it gives `DelayUnit`,
  and an observed run with times is declared over it; the trace module of D6 is already written against the names it
  exposes.
- A send out of the session in the model (D4), so a `send` is held to a step's outputs.
- A call that answers (D4), so a `result` is held to the answer the model chose.
- Events from outside that carry data (the manifest's `outside` names events by name alone, so every event from
  outside carries `UNIT` today), so a `receive` with data can be accepted.

## Amended: an event's data is one value (2026-12-09)

A `<send>` of a `sce-static` document whose `<content>` is no record carries one value as its event's data
(docs/adr/0086, section 5.2), which docs/adr/0214 (order step 10) brings into the model. The form said data only as the
fields of a record, so a run that saw such a send could not say what it carried, and a model that carries it would
refuse every correct run of it. So `data`, of a `receive` and of a `send`, is one value: the object of a record's
fields where the model's type of the event's data is a record, as before, and otherwise the value that type reads, by
the rules of D4 (an integer, a boolean, a text, a byte string as an array of integers, the name of an enumeration's
case). `null` is still no value: an event that carries none leaves `data` out. A call's `arguments` stay the fields
of a record, since a call's arguments are named. The surface is `pre-release`, so its shape changes without a version
step (SCE_WIRE_CONTRACTS.md, policy item 1); a run written before reads as it did, since every object it held is still
a value.

## Alternatives rejected

- **Version 2 of the run trace, steps made optional.** A run trace with steps left out is not a run seen from
  outside: it would still be written in the interpreter's terms (rows, exits, entries), which a host does not see,
  and it would end the run trace's rule that nothing is left unsaid (D7).
- **A bound on the hidden steps chosen by the judge.** A constant number of hidden steps between two observations
  refuses a run the model has whenever the constant is too small, and says nothing more when it is large enough. The
  model's own finiteness bounds them exactly (D3).
- **A call observed as a step of its own.** A step's calls are one output of one atomic step of the model; making
  each its own step of the model would add states the model does not have, and order calls of one step against
  arrivals between them, which no behaviour can do. The trace module shows a step's calls one at a time (D2), but in
  steps of its own composition that move nothing of the model and admit no other step until the last is shown.
- **Dense time, a timestamp compared with a real-valued clock.** The model's clock is digital (`Clock.tla`), and a
  timestamp sampled to the tick it falls in is what a digital clock can say of it; a real-valued clock would be a
  second model of time that nothing else of the formal models reads.
- **Calls listed among the surface's outputs.** An interface's outputs are events; a call is not one (D8).
