# ADR 0252 — A compiled Rust machine at rest is put down as a small value and taken up again, and the value holds what the next event is taken against and nothing else

- Status: Accepted (2026-12-31), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked. Rust carries it in this landing; the other lanes are owed (D8).
- Amends: ADR 0168 (the compiled form): a machine of the compiled class whose resting state is made of
  small values (D6) is printed with `<Machine>Held` beside `<Machine>Compiled`, whose API is unchanged. ADR 0045,
  "Questions the owner answered" 2: a session's id is bound when its machine is built and is never empty, but for a
  machine taken up at rest, which has none (D2).
- Related: ADR 0045 (the saved state, which this is not: D7), ADR 0057 and ADR 0234 (one output for every build),
  ADR 0064 (a machine brings what is its own), ADR 0235 (the run lent its host), ADR 0038 (a duty's host).
- Requested by: a downstream consumer, 2026-12-31, which keeps one machine in each row of a large table.

## Context

Appendix D takes an external event only once the internal queue is empty and no eventless transition is enabled. So
between two calls of a machine there stands the configuration, what each `<history>` recorded, the datamodel and the
delayed sends and invocations under way, and nothing of the macrostep. A compiled machine keeps the macrostep's
storage in itself for its whole life: a machine of two regions, nine `bool`s and two `uint8`s is 480 bytes on a
64-bit host, nearly all of it the internal queue, whose depth is the most one macrostep can raise. A host with one
machine a row pays that for every row, though at most one of them is taking an event.

The state of a transition system is what its next step depends on. What a row must hold is that state; the rest is the
working storage of one step, and belongs on the stack of the call that takes it.

## Decision

### D1. `<Machine>Held` is the resting state, in packed bits

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct <Machine>Held([u8; <MACHINE>_HELD_BYTES]);
```

It has no heap, no lifetime and an alignment of one byte. It holds, in this order: one number for each region of the
document (the `<scxml>` element and each child of a `<parallel>`), which of the region's atomic states and
`<parallel>`s is active; in a document with a `<parallel>`, which of the active atomic states
`get_current_state` answers; what each `<history>` recorded, by the same numbers; and each variable at the width of its
type, one bit for a `bool`, the fewest bits that number its variants for an enum, one bit more for an optional value.
A number of `n` cases takes ⌈log₂ n⌉ bits. Every value of the type is a legal configuration, since the last case of
each number is read for every number past it. Two machines at rest alike are put down as equal values.

Regions of three and four leaves, nine `bool`s and two `uint8`s are 2 + 2 + 1 + 9 + 16 = 30 bits: 4 bytes.

### D2. Two doors

```rust
impl<A: <Machine>Actions + 'static> <Machine>Compiled<A> {
    pub fn held(&self) -> Result<<Machine>Held, ::sce_rust_runtime::NotAtRest>;
    pub fn from_held(held: <Machine>Held, actions: A) -> Self;
}
```

- `held` leaves the machine as it is, so a host whose actions gathered what the event did reads `actions()` and then
  puts the machine down.
- `from_held` answers a running machine, which has run nothing: it is not a start. A document with no host has no
  `actions`. A machine printed with a run (ADR 0235) is taken up as one by `<Machine>Run::from_held(held, LentHost)`.
- A machine that states a duty is judged here as where it is built: a host that only simulates does not compile
  (`HOST_PERFORMS_DUTIES`), and `from_held_simulated` is the door that says it is meant (ADR 0038). ADR 0235 leaves a
  duty out of the run because the run has no host to judge; this door is given one, so a duty is covered.
- A document that samples its turn (ADR 0172) and arms nothing keeps time, and the clock is its host's:
  `from_held(held, clock: SceClock, actions)`. The sample itself is taken again as each turn opens.
- The machine has no session id. In the compiled form only a delayed `<send>` reads the id (its event's origin), and D6
  leaves out every document with one; `_sessionid` in an expression, a `#_scxml_` address, a child, an inbox and a saved
  state are `Engine`'s, and a machine taken up never becomes an `Engine`: its policy cannot be taken out of it. So the
  id would be asked for, or drawn anew at each event, for nobody. The row names the machine. `own_session_id` answers
  the empty text there, as its documentation says, and on `std` the policy's field is `None`.

### D3. The first value is a constant where the first entry does no work

`<Machine>Held::INITIAL` is what `initialize` leaves. It is printed where no state of the initial configuration has an
`<onentry>`, `<initial>` content, an eventless transition of its own or of an ancestor, or a done event to raise, none
ends the run, and every variable starts at a literal. Elsewhere the first entry does something, a constant would skip
it, and a host starts a machine and puts it down.

### D4. What cannot be put down is said by the type

`held` answers `Err(NotAtRest)`, one case for each way a machine is not between two events of its run:

- `NotRunning`: it was not started, or it was stopped. It has no configuration, and a value for it would be a second
  spelling of an absent row.
- `Ended`: its run ended in a top-level `<final>`. What it leaves (`terminal_state`, `donedata_at_final`) is read from
  the machine; no event is taken against it again.
- `CutOff`: its last macrostep was stopped at its budget, so events may wait on its queue and eventless transitions
  may be enabled. It is not at rest; a host keeps the machine and tells it its next event, or drops it.

A call from inside an action cannot be written: a call of the machine borrows it whole and exclusively, and `held`
needs a borrow. A host that shares the machine through a `RefCell` is refused by that cell, as for any other call.

### D5. Reports are not kept

What a machine only reports, and no transition reads, is not in the value: the counts of events discarded, unseen and
unhandled and of macrosteps stopped, with the last event of each, and the steps a document that samples its turn took
before any tick; the done data an earlier run left; the observer
(ADR 0089). A machine taken up starts them at nothing; a host that wants them reads them before it lets the machine go.
Its next macrostep has its whole budget, as after a start.

### D6. Which machines have one is decided in one place

`sce_build::effect_plan::held::HeldPlan::of` answers the layout, or `NoHeld`, and the template prints `NoHeld`'s
sentence in the machine's doc comment, so a reader learns why. A machine of the compiled class has no `Held` when:

- it invokes: a child is a machine of its own, on the heap;
- its content arms or cancels a delayed send: an instant waits between two calls;
- a variable is no `bool`, number or enum, or an optional one of these: a text, a byte string, a list, a map, a set,
  a record or a union is not `Copy`, or is as large as its bound;
- every child of the `<scxml>` element is a `<final>`, so its run ends as it starts and is never at rest;
- it is built from values its deployment supplies or its opener gives, holds a seed, a view or a graph's storage:
  each is handed over or drawn where the machine is built, and is not the machine's to put down.

An invocation, a delayed send and what is handed over are the environment's part of the state, not a size. A record of
small fields could join the class with no change of the API. A machine too large for a stack (ADR 0086, section 16.11)
has none either, since the call that takes it up would hold it there.

### D7. A held value is not a saved state

ADR 0045's saved state is a text with a schema, a format and digests: it crosses processes and versions, is refused by
name where it does not fit, and is a door of `Engine`. A `Held` never leaves the program that made it: its layout is
private, is another in another build, feature set or generation, and is checked by nothing. No conversion to or from
bytes is printed, so no host stores one by accident.

An output for every build (ADR 0057) holds each build's layout under its selectors, as it holds each build's
configuration masks; features only add, and a build has one layout.

### D8. Cost and the other lanes

A machine whose host never names the value pays nothing: the machine has no field for it, and the doors are functions
nothing calls. C11 and C++ are owed the same value, a struct of bytes beside the compiled machine, in a landing of their
own; Go, Kotlin, Python, Swift and the Interpreter print no compiled form and owe nothing until they do.

### D9. A published variable is read from the value itself

```rust
impl <Machine>Held {
    pub const fn <variable>(&self) -> <its type>;   // one for each sce:direction="out"
}
```

A host that asks a row whether there is anything to do need not build a machine to be told no. Each variable begins at
a bit the generator knows, so its reader reads its own bits and nothing else. It has the name and the type of the
policy's reader, by the same rule for names, and answers what that answers on the machine taken up from the value. A
variable the document does not publish has none here, as it has none there.

## Consequences

- A row holds 4 bytes where it held 480, and the machine stands on the stack for one event.
- Taking a machine up costs the writes of a machine that has not started; the queue's storage is reserved, not filled.
- Every generated Rust machine of the compiled class is generated again: it gains the value, or the sentence why not.

## What holds the decision

- `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs` drives each document of its walk that has
  a `Held` once more, put down and taken up after every call, against the engine, and holds each published reader
  against the policy's at every rest.
- `backends/rust/tests/tests/a_machine_at_rest_is_put_down_and_taken_up.rs` holds the size, `INITIAL` against what
  `initialize` leaves, each case of `NotAtRest`, and a duty's host.
- `sce-build/src/effect_plan/held.rs` holds each reason of `NoHeld`, and that every configuration has a number.
- `sce-build/tests/a_compiled_machine_at_rest_is_printed_as_a_small_value_or_says_why_not.rs` holds what is printed,
  hosted and `no_std`: the doors, the judgement of a duty's host, the readers, and the reason where there is no value.
- `backends/rust/feature-conformance` holds that the machine for every build of a product line (ADR 0057) is put down
  as each build's own.

## Rejected

- **The queue in a storage the call lends.** It moves the 448 bytes and leaves the machine a type with a hole in it: the
  counts, the flags and the policy still stand in the row, unpacked, and every call gains an argument.
- **A shallower queue.** Worth having for the stack, and another decision (ADR 0076). A queue of three is still larger
  than the state.
- **`Default` for the first value.** A default would exist for machines whose first entry does work, or be missing with
  no reason to read.
- **`held` panics, or answers a value, where the machine is not at rest.** The first makes a budget a crash; the second
  drops raised events in silence.
- **A `Held` of an ended machine.** It would need a case in every value, a bit in every row, to say what an empty row
  says.
- **One bit a state, as the run keeps its configuration.** It is larger than the choice it records, and admits values
  that are no configuration.
- **A public integer.** It invites storing it and comparing it across builds, which D7 excludes.
- **`from_held` takes a session id.** Every host would keep or invent one for a machine that shows it to nobody, and on
  `std` copy it to the heap for each event.
