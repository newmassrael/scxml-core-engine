# ADR 0172 — A statechart reads what its host holds as inputs, sampled once per turn, and the turn's instant as `_x.now_ms`

- Status: Accepted (2026-12-21), every step of "Order of work" landed as the lines below record. Proposed 2026-11-30
  under the owner's standing rule (the most long-term correct, textbook structure, cost ignored; decided, not asked),
  by the session that holds ADR 0168. Written for ADR 0168's stage 2, at the request of a
  downstream bare-metal consumer whose merged transport chart re-arms a lease and a keep-alive lazily: a receipt
  stores one word in the host's row and touches neither the machine nor a timer, and the timer event, when it comes
  due, reads that word and either re-arms for the time left or expires.
- Landed: steps 2 to 4 of "Order of work". The parser, the checks and the manifest's list; Rust's table form
  (`StatePolicy::open_turn`); and the Interpreter, whose lowering reads `_x.now_ms` and each input from the sample
  the engine takes as each turn opens (`ActionExecutorImpl::openTurn`, the host asked by name through
  `INativeActionHost::inputValue`), with the scenario member `inputs` (a scenario's, as the machine starts, and a
  step's, from that step on). `scenarios/static_lease.json` holds the Interpreter and Rust to one answer. Step 6's
  reading is decided (D6, amended 2026-11-30), and the model generator names an input and `_x.now_ms` in its refusal
  of a `sce-static` document; their translation comes after ADR 0156's order steps 2a to 2c. Step 7 is built on
  every lane, C11, C++, Go, Python, Kotlin and Swift: each lane's host interface answers each input (C11 a member of
  its table of acts, `uint64_t (*heard_ms)(void *user_data)`; C++ a method, `virtual uint64_t heardMs() const`; Go
  `HeardMs() uint64`; Python `def heard_ms(self) -> int`; Kotlin `fun heardMs(): ULong`; Swift
  `func heardMs() -> UInt64`), an input that declares a range in a ranged type (C11 `<machine>_input_<id>_t`, made by
  its checked `_from` or, for a constant, its `_OF`; C++ the forge runtime's `SCE::Forge::Ranged`; Go
  `<Machine>Input<Id>` over the forge runtime's `ranged.Of`, made by its checked `New<Machine>Input<Id>`; Python a
  class of its own over `sce_forge_runtime.ranged.Ranged`; Kotlin a value class made by its companion's `of`, null
  outside the range; Swift a struct made by its failable `init?(_:)`, nil outside the range), and the machine samples
  the inputs and the clock once as each turn opens (C11 `begin_turn`, whose clock is the scheduler's, held by a
  machine that reads `_x.now_ms` whether or not it delays a send; C++ the policy's `openTurn`, which
  `StaticExecutionEngine::beginTurn` calls; Go the policy's `OpenTurn`, which the engine's `beginTurn` calls; Python
  the policy's `open_turn`, which the engine's `_begin_turn` calls; Kotlin the machine's `openTurn`, which
  `StateMachineEngine.startTurn` calls; Swift `StatePolicy.openTurn`, which `Engine.beginTurn` calls); every lane
  replays `scenarios/static_lease.json`, and no lane refuses an input or `_x.now_ms`. Step 5 is built too
  (ddaeb1a7854, 2026-11-30): the compiled form of `tests/integration/static_class/lease_keeper.scxml`, which reads an
  input and `_x.now_ms`, is held to its engine on a manual clock by `a_compiled_machine_runs_as_its_engine_does`.
- Amended 2026-11-30: D1a, an input's declared range, at the consumer's request.
- Amended 2026-11-30: D6, the values the model chooses an input and `_x.now_ms` from, and what is refused.
- Built 2026-12-08: step 6 for `_x.now_ms` in the module of a `sce-static` document (D6, "Built 2026-12-08"), and
  D3's one clock where a property is judged (D6, "Built 2026-12-08 (one clock)"). Built 2026-12-09: the same clock in
  the timed module (D6, "Built 2026-12-09 (one clock in the timed module)"), and the timed module written with an
  exploration and judged by TLC (D6, "Built 2026-12-09 (the timed module judged)").
- Date: 2026-11-30
- Amends (each gains an "Amended by: ADR 0172" line in the landing that moves it):
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15 (the `sce-static` data model): `sce:direction="in"` on a statechart's
    `<data>`, refused today, is an input (D1, D2);
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15, where it lists the platform's variables under `_x` (`_x.limits`,
    `_x.principal`): `_x.now_ms` (D3);
  - ADR 0168, decision 2 and "Order of the changes" step 6: stage 2's compiled form reads inputs and the instant as
    the table form does, and keeps the table form's host interface for time (D5, D6);
  - ADR 0084, D2 as amended at step 9 and D8: a delayed send the Interpreter's scheduler releases while a turn
    runs is no post of that turn; it is held and delivered by the next turn whose reading is past it (D3).
- Related: ADR 0109 D12 (a value the deployment supplies, read when the machine starts), ADR 0050 (`_x.limits`),
  ADR 0116 D3 (`_x.principal`), ADR 0108 D10 (a lane refuses by name what it does not yet lower), ADR 0156
  (the model generator), W3C SCXML §5.10 (system variables) and §6.2 (delayed delivery).

## Context

A `sce-static` statechart reads three kinds of value today: its own variables, which only its executable content
writes; an event's payload, `_event.data`, while the event is processed; and values the platform fixes, the
bounds (`_x.limits.<name>`, ADR 0050) and the configuration a deployment supplies (`sce:from="deployment"`,
ADR 0109 D12), read when the machine starts and never again.

A protocol's timers need a fourth: a value the host keeps changing between turns and the machine reads only when it
decides. The lease of a session is the example. Zenoh expires a peer exactly one lease after it was last heard; a
receipt is the hot path, so it must not re-arm a timer, and the consumer's ruling (2026-11-29) is a lazy re-arm: the
receipt stores the instant it was heard in the host's row, and the lease event, when it comes due, compares that
instant with now and either re-arms for the time left or expires. The machine therefore needs (a) the host's word,
read when the event is processed, and (b) the instant now, on the clock the delay is measured on.

Neither exists. `sce:direction="in"` on a statechart's `<data>` is refused, on the ground that "nothing lowers such a
write": the reading was the host writing into the machine's memory, which would change data outside a step and has
no place in Appendix D. A value carried on the event would put the word back on the timer path the ruling removes.
And no expression reads the clock: a relative `delayexpr` computed from the event's processing time drifts by however
late the host ran the tick, and the drifts add up over the re-arms, so the expiry is not one lease after the last
receipt but that plus every lateness since.

The engine already fixes what "now" means. `EngineCore::open_turn` reads the machine's `SceClock` once when a turn
opens (a call of the host into the machine: an event sent, a tick, the start) and judges every deadline and arms every
delay of the turn against that one reading, because reading it per statement was measured to reorder two sends of one
`<onentry>` and to let a slow tick chase its own deadlines. The instant a document needs is that reading.

## Decision

### D1. An input is a value the host provides, declared as `sce:direction="in"`

`<data id="heard_ms" sce:type="uint64" sce:direction="in"/>` declares an input: a value the host holds and the machine
reads. It is the word SCE already uses for a value a forge kind is given (a transform's or a condition's input), now
for a statechart as well.

- **It is read-only.** No `<assign>`, `<sce:append>`, map write or nested place writes it
  (`validation/input-assigned`), as a deployment value is not written (ADR 0109 D12).
- **It has no value of the document's.** An `expr`, content or a `<sce:set>` on it is refused
  (`validation/input-initialized`): the host's value is the only one.
- **Its type** is a fixed-width integer, `bool` or an imported enum. Any other type is refused
  (`validation/input-type`, naming the accepted ones). A text, a byte string, a record, a list or a map would need a
  borrow from the host for the length of a turn, which is a decision of its own; an amendment widens the list when a
  consumer needs one.
- **It is part of the machine's interface, not of its state.** The manifest lists each input with its type. A saved
  state holds no value of it, a snapshot shows none, and a restore reads the host's current value at its first turn.

### D1a. An input may declare its range, and a value outside it cannot be handed over (amended 2026-11-30)

`<data id="lease_ms" sce:type="uint64" sce:direction="in" sce:range-min="1000" sce:range-max="3600000"/>` declares
the range of an input's values with the vocabulary a validator's input field already uses (`sce:range-min`,
`sce:range-max`; either may be left out, for an open end). The range is part of the input's type:

- **The analyses read the input over its range** (D6): the interval analysis that proves a computed delay a time
  (ADR 0168, stage 2) proves `saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms))` one when the range's
  upper bound fits a delay, where the same input over its whole type could not be.
- **A value outside the range cannot be handed over.** The host's method for the input returns the runtime's ranged
  type (Rust: `Ranged<u64, 1000, 3600000>`), whose only constructors are a checked one that answers no value for a
  number outside the range and a `const` one for a literal, which fails to compile outside it. A host whose own
  configuration is out of range finds that where it reads its configuration. The machine has no error path for it,
  so a document with ranged inputs keeps the compiled class.
- **The range is held where it is declared.** A minimum above the maximum, a bound outside the input's type, or a
  range on a `bool` or an enum is refused (`validation/input-range`).
- Asked for by the consumer: a protocol's lease is per-session configuration, so a literal bound would be wrong,
  and an unbounded `uint64` makes the lease re-arm unprovable.

### D2. An input is sampled once per turn, when the turn opens

A turn reads each input the document declares once, when it opens, at the point where it reads the clock
(`open_turn`), and every read of the input in the turn's macrosteps sees that value. A host action the turn performs
cannot change what the turn reads, and two guards of one turn never see two values. This is the synchronous
hypothesis of the reactive languages (an instant's inputs are fixed for the instant), and the reading SCE already
makes of the clock. Reading lazily, at an input's first read in the turn, was considered and refused: a host action
run earlier in the same turn could then change what the document sees, and the value would depend on the order of the
document's own statements.

An input that the document declares and never reads is refused (`validation/input-unread`), so a sample is never a
host call for nothing.

### D3. `_x.now_ms` is the turn's instant

`_x.now_ms` is a `uint64`, the reading of the machine's `SceClock` the turn opened with, in milliseconds since that
clock's origin: the instant every `<send delay>` of the turn is measured from and every deadline of the turn is judged
against. It is the platform's variable under `_x`, beside `_x.limits` and `_x.principal`, which no document declares
and no statement writes. It is the same in every read of one turn and never lower in a later turn (an `SceClock` is
non-decreasing). So `delayexpr="(t - _x.now_ms) + 'ms'"` arms an event that comes due at the instant `t` exactly,
however late the turn ran, and the lease of the context is written:

```xml
<transition event="lease.check" cond="_x.now_ms &lt; heard_ms + lease_ms" type="internal">
  <send event="lease.check" id="lease" delayexpr="(heard_ms + lease_ms - _x.now_ms) + 'ms'"/>
</transition>
<transition event="lease.check" target="Closing"/>
```

### D4. The host interface

- **Rust**: the machine's actions trait (`<Machine>Actions`, §2.11, the one interface a host implements) has one method per
  input, `fn heard_ms(&self) -> u64`, named as the input is. An input whose name an action of the machine also takes
  is refused where the names are compared (`sce-build/src/forge/declared_names.rs`). The policy holds the turn's
  sample.
- **C11**: the actions vtable has one function pointer per input, `uint64_t (*heard_ms)(void *user_data)`.
- **The Interpreter**: the native action host answers an input by name, and a scenario sets inputs with a step
  `{"inputs": {"heard_ms": 1200}}`, which holds from the next turn on.
- **`_x.now_ms`** needs nothing of the host: it is the clock the host already installs (`set_clock`, a manual
  clock it advances, or the HAL's).

### D5. Both forms read them alike (ADR 0168)

The table form and the compiled form read an input and `_x.now_ms` through the same policy, sampled at the same
point, and ADR 0168's differential test drives both with the same host answers and the same clock. Stage 2 of ADR 0168
keeps the table form's host interface for time under the same names: `next_ready_at()` (the earliest pending delayed
send, on the machine's clock), `time_until_next_scheduled_ms()`, `tick()`, `advance_time_ms()` on a manual clock, and
`now_ms()`. A host that keeps the next deadline of a row in one word stores `next_ready_at()`. The pending delayed
sends are held in the `PullScheduler` whose capacity the generator already derives from the document.

### D6. Analyses read an input as any value of its type

The static checker and the interval analysis read an input as the whole range of its type, and `_x.now_ms` as the
whole range of `uint64`. The model generator (ADR 0156) gives each input a value of its type chosen anew at every
turn, and `_x.now_ms` a value chosen at every turn that is not lower than the last.

**Amended 2026-11-30: the values the model chooses from.** The model holds an input as ADR 0156 D17 holds every value
of its kind, and chooses it as ADR 0115 D7 and D15 have the environment choose a value it gives: when a turn opens (the
start, and an event's arrival or a delayed send's coming due to a settled machine, ADR 0115 D15's `Settled`; an
arrival to a machine not settled joins the turn under way, as a post does), one value every read of the turn sees
(D2), from the values the exploration names for the input. Each must lie in the input's range (D1a), or its type's
where none is declared, and one outside it is refused, as D17 refuses a field's value its type does not hold; a
`bool` or an enum the exploration names nothing for takes every value, which cuts nothing; an integer input it names
nothing for is refused by name for TLC, as `Construct::HostAnswer` refuses an answer the exploration does not name,
and is read over its whole range by Apalache (`CutToTLC` false). Values that are the whole range cut nothing, and any
other is a bound reached by the input's name (ADR 0115 D15, "A bound is not an assumption"), so D1a's range is how an
author has an input explored whole, and an input with no range is not refused: the rule the model already keeps
refuses no integer of a declared width, it bounds what TLC explores and names the bound. `_x.now_ms` is ADR 0115 D15's
time, a variable of the model that advances (Abadi and Lamport 1994), read as the turn opens in integer milliseconds
as the `SceClock` counts them: the digital-clock reading of Henzinger, Manna and Pnueli (1992), which approximates
nothing here, since the clock every lane reads is itself discrete. A turn takes any moment the exploration names that
is not below the last turn's, and a delayed send comes due against the same variable (D3: one clock); the
exploration's last moment is a bound, reached by name where a behaviour comes to it, so a model whose time ends there
is told apart from a machine that stops time. Rejected: the region abstraction of Alur and Dill (1994), exact for
clocks compared with constants, since a document compares `_x.now_ms` with its data (`heard_ms + lease_ms`), a
parametric constraint for which no finite quotient is given (Alur, Henzinger and Vardi 1993: the emptiness of
parametric timed automata is undecidable); and the refusal of an input with no range, which would make D1a a
condition of checking a document rather than a part of its type. The second encoding (ADR 0119 D2) writes the choice
as the environment's edges, one per value, as it writes an arrival, and refuses a `uint64` input and `_x.now_ms` by
the name of the kind, as D17 refuses every `uint64` there. The translation comes after ADR 0156's order steps 2a to
2c, which precede every step that reads a model of a `sce-static` document; until then the generator names an input
and `_x.now_ms` in its refusal of such a document (`INPUT` and `INSTANT`, `sce-build/src/formal/document_model.rs`).

**Built 2026-12-07** (ADR 0115 D15, its amendment of that day): an exploration names an input's values in
`<sce:sampled data="...">`, one `<sce:value>` each, and the model chooses one as each turn opens (`TurnOpened`); a
`bool` or an input of a declared range named nothing takes every value, and a value outside the range is a problem of
the exploration. An integer input of no declared range named nothing, and `_x.now_ms`, are still refused by name
(`INPUT` and `INSTANT`).

**Built 2026-12-08** (the instant): an exploration names the moments a turn may open at in
`<sce:sampled data="_x.now_ms">`, and the model holds the instant as a `uint64` field of the datamodel, `_x_now_ms`
(`static_terms::INSTANT_DATA`), 0 at the start and chosen as each turn opens (`TurnOpened`) from the moments named
that are not below it, so the last moment named is where time ends in the model, a bound named "the moments of
`_x.now_ms` the exploration names (N)". Every read of `_x.now_ms` reads the field; no `<data>` takes that id, since a
variable's id does not begin with `_` (ADR 0213) and a document that declares one is refused where it is read; moments
named for a document that reads no instant are a problem of the exploration; a document that reads it named no moment
is refused at each read by name (`INSTANT`), and an observer's read by `OBSERVER_GIVEN`. A scenario says the moment
each turn opened at among the inputs, by the name `_x.now_ms` (`run_trace::Sampled`).

**Built 2026-12-08 (one clock)**, where a property is judged. The properties module of a machine whose model holds
the instant and which makes a send with a delay keeps one history variable more, `dueAt`: by the mark of each send
pending (`Effects.tla`'s `FreeMark`), the instant it may come due from, which is the instant of the turn that made
it and its delay. The delay is read from the text the send was made with (`TimedMade`), in whole milliseconds
(`Values.tla`'s `MillisUpTo`): the microseconds every lane counts, the part of a millisecond dropped, since a clock
read in milliseconds that has reached a moment has passed no fewer of them since. Every step of the interpreter gives
`dueAt` the sends it leaves pending, and a send comes due only in a turn whose instant has reached its own
(`DueOnClock`). This is the lower-bound timer of Abadi and Lamport (1994), conjoined to the steps as their
"old-fashioned recipe" conjoins a timer, and no upper bound: a host may open a turn late, so a send that is due may
come at any later moment the exploration names, and nothing forces it at the first. An upper bound would be an
assumption about the host that no document writes.

A send whose instant no moment named reaches waits for ever (`TimeEnded`). That is where the model's time ends and no
machine that waits, so a progress guarantee is excused by it as it is by the most events (`BoundReached`), and the
verdict that holds names the moments as its bound. A `delayexpr` that reads `_x.now_ms` is a count like any other,
read as the build reads it (`delay_count`), so `(t - _x.now_ms) + 'ms'` is translated wherever moments are named and
refused by `INSTANT` only where none is, as every other read of the instant is: `sce-codegen model` refuses it where
it is given no exploration. A last moment past 214748362 is a problem of the exploration where a send waits,
since the delay is read up to the last moment within TLC's integers. The fixture is
`sce-build/tests/fixtures/formal_properties/watch.scxml`: a timer that never comes before its time, never once
cancelled, in the instant it was asked for only where its delay was computed as nothing, and in the end unless the
model's time ends first; built with either of its two defects it breaks one of them.

**Built 2026-12-09 (one clock in the timed module).** The timed module (ADR 0115 D15) of a machine whose model holds
the instant counts the clock's milliseconds, `clockNow`, beside the ticks `Clock.tla` leaves to each send: the instant
the start was given is the clock's origin, a tick moves it by `DelayUnit`, and every other step keeps it. A step that
opens a turn, an event from outside or a send coming due to the session, each of which leaves a settled machine
unsettled, opens it at the instant on the clock (`TurnOnClock`), so a turn opens only where the clock stands at a
moment the exploration names (`ClockOnAMoment`). Time passes whether or not a send waits, since the instant a later
turn opens at passes too, and never past the last moment (`ClockEnded`); where no tick may pass a send that is due
(`TickBounded`), one passes it only where the clock stands at no moment, where it cannot come due. A send left waiting
where the clock ends is excused the coming due each send is owed (`LeftAtClockEnd`), as the properties module excuses
it (`TimeEnded`). A machine whose model holds no instant has the timed module it had, word for word, so the committed
timed modules of the W3C corpus do not move. `sce-build/src/formal/document_model.rs` writes it
(`timed_operators`), held by `a_timed_module_reads_the_turns_instant_on_its_clock`. A machine that reads no instant has
no clock in its properties module either, and its sends come due at any moment, as before.

**Built 2026-12-09 (the timed module judged).** `sce-codegen model` takes the exploration of the machine
(`--exploration`, the flag and the reading of `formal properties`): the machine is read as the build the exploration
names, and each module, the timed one among them, is given what the exploration names, the moments of `_x.now_ms`
with the rest. An exploration of another machine, of a deployment, or that names no variant of a machine written
against a feature model is refused as `formal properties` refuses it (`formal/declaration`), and `--outside` and
`--features` beside it are a misuse of the command, since the exploration names both. That a turn opens at the
instant on the clock is a part of the timed module (`ClockOpensTurns`, ADR 0115 D5's part taken out in turn), written
only where the model holds the instant. The document is `docs/formal/documents/alarm_clock.scxml`, which keeps the
instant of its start and passes where the ring it sends itself a second later comes due in a turn a second later or
more; its exploration names the moments 0 and 1000. `docs/formal/models.json` judges its timed module,
`AlarmClockTimed`, written by `scripts/regen_all_committed_trees.sh formal-models`, and the formal-models gate runs
it under TLC: with every part in, the session never fails and the module refines Appendix D (`TimedRefines`), a
start at the last moment leaving the ring where the clock ends (`LeftAtClockEnd`); with `ClockOpensTurns` taken out
the ring may come due at the start's own instant and the session fails, the promise kept, since the untimed module
chooses the instant of each turn among the moments named; without the fairness of `TimedLiveSpec` the promise is
broken. `sce-build/tests/formal_judge.rs` holds the command to the exploration it is given
(`a_timed_module_that_reads_the_instant_is_written_with_its_exploration`,
`an_exploration_the_model_is_given_is_of_its_machine_alone`).

### D7. Lanes

Rust (the table form, then the compiled form) and the Interpreter first; C11 next; every other lane refuses an input
and `_x.now_ms` by name until its own landing (`generate/unsupported-feature`, naming this record), as ADR 0108 D10 has
each lane refuse a map.

## Alternatives considered

- **The host writes the machine's variable between turns.** Data would change outside a step, invisible to Appendix
  D, to the saved state (written or not?) and to both analyses. Refused; this is the reading the old refusal of
  `sce:direction="in"` was right to refuse.
- **The value on the timer's event.** The host would have to rewrite a pending event on every receipt, which is the
  timer work on the receive path the ruling removes. Refused.
- **A new attribute, `sce:source="host"`** (this record's first draft, sent to the consumer on 2026-11-29). SCE already
  has the word for a value a component is given. Refused for `sce:direction="in"`.
- **A declared clock datum** (`<data sce:source="clock">`, the same draft). A second declaration of time could be read
  differently from the clock the scheduler measures delays on. Refused for the platform's `_x.now_ms`.
- **A new due interface** (`next_due`, `fire_due`, the same draft). The table engine already answers the question by
  other names, and two forms of one machine keep one interface. Refused for D5.
- **Sampling at the first read in the turn.** Refused in D2.
- **A relative re-arm**, `delayexpr="(heard_ms - armed_heard_ms) + 'ms'"`, with no clock read. It is measured from
  when the event is processed, so each late tick adds its lateness to every later expiry. Refused for D3's absolute
  form.

## Order of work

1. This record, Proposed.
2. `sce-build`: the parser accepts `sce:direction="in"` on a `sce-static` statechart's `<data>` with D1's refusals,
   the type context reads inputs and `_x.now_ms`, D2's unread refusal, the manifest's list; each new code in the
   accepted subset's appendix.
3. Rust, the table form: the actions trait's methods, the sample in `open_turn`, `_x.now_ms` from the latched
   reading; a scenario driving a lease re-armed lazily under a manual clock.
4. The Interpreter, and the scenario step of D4, run against Rust's on the same scenarios.
5. Rust, the compiled form, in ADR 0168's stage 2, under its differential test.
6. The model generator (D6, as amended), after ADR 0156's order steps 2a to 2c.
7. C11; then each other lane, each removing its refusal.
