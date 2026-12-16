# ADR 0235 — A compiled Rust machine is stepped by a run that holds none of its actions, and each call lends it the document's own actions for that call

- Status: Accepted (2026-12-16), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked. Rust carries it in this landing; every other lane is owed (D7).
- Amends: ADR 0159 and ADR 0168 (the compiled form): a machine of the compiled class whose host has an empty host (D5)
  is printed with its run apart from its host as well, `<Machine>Run`, beside `<Machine>Compiled<A>`, which keeps
  its API.
- Related: ADR 0124 (the data of the event being processed is lent by the call; its refused alternatives are answered
  in Rejected), ADR 0131 (the actions a machine calls are the document's own trait), ADR 0057 §6 (compilation
  commutes with derivation), ADR 0172 (the turn's sample of the inputs).

## Context

A compiled machine `<Machine>Compiled<A>` owns its policy `<Machine>Policy<A>`, and the policy owns `actions: A`,
the host that implements the document's `<Machine>Actions` trait (ADR 0131). Each call of the machine reaches the host
as `self.actions`. A host whose actions write state the program keeps elsewhere, beside the machine in a row of its
own table, cannot be an `A` the machine owns: the actions borrow fields of the row the machine is a field of. Owning
them leaves three ways out, each a cost the host pays for a property of the machine's signature and none of its own:
an `Rc<RefCell<_>>` shared by the row and the actions (a count and a runtime borrow check on every call, and no
`no_std` without `alloc`), a copy of the row's state into the actions and back around every call, or `unsafe`.
The owned form also binds `A: 'static`, so an `A` that borrows is refused outright.

ADR 0124 met the same shape for the event's data: the data is a value of the call, the call lends it, and the queue
owns only what outlives the call. The actions are the same kind of value for such a host: what the call reaches for
as long as the call runs.

## Decision

### D1. The run holds no host, and is named `<Machine>Run`

The runtime declares `sce_rust_runtime::compiled::LentHost`, a unit struct that holds no host. The machine is
printed, beside its owned form, with the alias

```rust
pub type <Machine>Run = <Machine>Compiled<::sce_rust_runtime::compiled::LentHost>;
```

A host builds it as `<Machine>Run::new(<Machine>Policy::new(LentHost))`, keeps it in any struct, and names no action
type to do so: the run's type is concrete.

### D2. Each call of the run lends it the document's own actions

The run's calls are the owned form's calls, each with `_in` and the actions as its last argument:

- `initialize_in(&mut self, actions: &mut L)`, `process_event_in(&mut self, event, actions: &mut L)`,
  `process_event_with_in(&mut self, event, data, actions: &mut L)`, each typed event's
  `process_<event>_with_in(&mut self, data, actions: &mut L)`, `stop_in(&mut self, actions: &mut L)`;
- for a machine that keeps time, `tick_in`, `advance_time_us_in` and `advance_time_ms_in`;

each generic over `L: <Machine>Actions + ?Sized`. What is lent is the document's own `<Machine>Actions`, as a
concrete type or as `dyn <Machine>Actions`, and only for the call: it is a borrow, so it may borrow in turn, and
`L` is bound by no `'static`. Two disjoint fields of a row can be lent in one call, through a host struct of two
`&mut` fields, with no `unsafe`.

### D3. One body serves both forms

Every function of the printed body, the policy's content functions (entry, exit, initial, transition content and
guards, history) and the machine's members (delivery, selection, effects, the exit and entry sets, the macrostep, the
turn's sample), takes `sce_lend: &mut L`, what the call lends, and reaches the host through the policy's slot:

```rust
pub trait <Machine>HostLend<L: ?Sized> {
    type Host: <Machine>Actions + ?Sized;
    fn sce_host<'h>(&'h mut self, lend: &'h mut L) -> &'h mut Self::Host;
}
impl<A: <Machine>Actions + 'static> <Machine>HostLend<()> for A { type Host = A; /* self */ }
impl<L: <Machine>Actions + ?Sized> <Machine>HostLend<L> for LentHost { type Host = L; /* lend */ }
```

The owned form's calls lend `&mut ()`, and the slot that holds the host answers itself; the run's calls lend the
actions, and `LentHost` answers them. The two impls do not overlap because `<Machine>Actions` is the machine's own
trait and `LentHost` does not implement it. The generator prints each body once, through one filter (`lent_host`)
that writes the receiver of every host call, `self.actions.`, as `self.actions.sce_host(sce_lend).`; the owned and
the lent form are two instances of that one body, chosen by the type of the slot.

The run's types (the clock, the queue, the configuration) are spelled over the policy of the empty host (D5),
`<Machine>Policy<::core::convert::Infallible>`, whose associated types are the ones the policy has over any host,
so the owned form and the run keep the same run whatever their slot.

### D4. The owned form keeps its API

`<Machine>Compiled<A>`, `<Machine>Machine<A>`, `<Machine>Policy<A>` and every call of them keep their names and
signatures. The struct and its shared members (`new`, `new_in_place`, `policy`, `Deref`) are declared over any
`A`; the calls that reach the host are declared over `A: <Machine>Actions + 'static` as before, and the run's `_in`
calls over `LentHost` alone. The generated `<Machine>Actions` trait is unchanged, and so is `StatePolicy`: the
engine form `Engine<<Machine>Policy<A>>` runs as it did. The turn's sample (ADR 0172) of a policy the engine runs
is taken from the host it owns (`open_turn` lends `&mut ()`); the run's is taken from the host its call lends.

### D5. Which machines are printed with a run

A machine is printed with a run when it is of the compiled class and its host has an empty host: Rust, a document with
at least one native action or input, and none of the following, each of which keeps the machine owning its host:

- a child's host: a machine that invokes holds its children typed by its host, and a child outlives a call;
- a seam or a seam member: the seam's unit is a value the host keeps;
- a duty (ADR 0038): the machine refuses, as it is built, a host that only simulates, which is a judgement of an
  owned host;
- a map over the runs its opener lends (`open_lifetime`), which carries their lifetime in the machine's type.

The empty host is `impl <Machine>Actions for ::core::convert::Infallible`, each member `match *self {}`: the trait
has an implementer no value inhabits, so the run's policy type exists and no call of it can be made. A machine with
no native action has no host to lend and is printed as before.

### D6. Variability, event data and the split of the host are unchanged

- ADR 0057 §6: the generator prints each configuration's machine by the same function, and the output for every build
  merges them; the run, the slot trait and the empty host are members of each configuration's output as the trait is,
  so the merge gates each of their members by the condition that gates the act it implements, and the square
  `select_c(gen(D)) ≅ gen(π_c(D))` holds as it held.
- ADR 0124: the event's data is lent by the call exactly as before; the run's `process_event_with_in` lends it beside
  the actions.
- ADR 0131: the document's actions are its own trait, which the host implements; the run moves only who owns the
  implementer, never which trait is called.

### D7. The other lanes

C11, C++, Go, Kotlin, Python, Swift and the Interpreter print their machines as they did. Each is owed the same
decision in its own idiom, a landing of its own, and is recorded here as owed until it lands:

- a run that holds none of the host, named so a host can keep it in a struct that names no host;
- the `_in` calls, each lending the document's own actions for the call;
- one printed body for both forms;
- the conformance walk driven through the run, as the Rust walk is (What holds the decision).

A lane whose host is shared by reference already, a garbage-collected one or C11's context pointer, may owe the
`_in` calls and the run's name more than a change of ownership; which it owes is that landing's to judge.

## Consequences

- A host keeps `<Machine>Run` in any struct, steps it with `_in` calls and lends the actions each call reaches: no
  `Rc`, no `RefCell`, no copy of the row, no `unsafe`, no `'static` actions.
- An owned machine's source changes (the lend argument and the slot trait), and its behaviour does not; its run's type
  is now spelled over `<Machine>Policy<Infallible>`. A hand-written host that names the run's type through the
  policy's associated types names the same types.
- Every committed generated Rust tree of a compiled machine with a native action is generated again.

## What holds the decision

- `backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs` drives every document of the conformance
  walk that is printed with a run a third time, as that run beside the host its calls lend, by the same walk and
  seeded runs, and holds what it shows (pairs, host calls, ends, discards, the turn's sample, the configuration) equal
  to what the owned form showed.
- `backends/rust/tests/tests/a_run_lent_its_host_is_kept_in_a_row_that_names_no_host.rs` keeps a run in a row that
  names no action type and steps it with a host that borrows two disjoint fields of the same row in one call, and
  lends a run its host as `&mut dyn <Machine>Actions`.
- `sce-build/tests/a_statechart_reads_its_inputs_and_the_turns_instant.rs` holds the turn's sample of a machine
  printed with a run to read its inputs through the slot.
- Byte identity of a machine whose host lends nothing. A machine with no native action is printed with no run, and its
  source is the same text as before: every addition is under the printing condition of D5, and every variable that
  threads the lend is empty without it. An owned machine with a host changes its source (D3), and the claim for it is
  a measurement: the `compiled-form` configuration of `backends/rust/probes/nostd-footprint` links the reactive
  session machine, which has a host, over its owned form, and its image and machine bytes are read against
  `IMAGE_BYTES_COMPILED_FORM` and `MACHINE_BYTES_COMPILED_FORM` of `footprint.budget` exactly, not within the
  gate's tolerance. The owned form inlines the slot's answer (`#[inline(always)]`) and passes `&mut ()`, which no
  body reads.

## Rejected

Each alternative ADR 0124 refused for the event's data, read again for the actions:

- **An opaque `Context<'e>` lent beside the actions.** Refused for the reason ADR 0124 gave, which holds here more
  strongly: what is lent is the document's own `<Machine>Actions`, a trait the document declares and the generator
  calls by name, not a type the generated code could only pass through.
- **A second trait, or `_in` hooks beside the actions' hooks.** The hooks are unchanged: the actions' trait is the
  one ADR 0131 prints, and no member is added or doubled. Only the owner of the implementer moves, from the policy to
  the call, through one slot trait the body reaches every host through.
- **A build option that chooses the owned form or the run.** Both forms are in every output of a machine D5 names, so
  a library compiled against one links the other and no test runs a dialect.
- **`EngineHost`, or the machine, generic over a hook carrier.** The lend is a value of the turn, a parameter of the
  call, and the run's type names no host; a carrier type parameter would put the host back in the run's type, which is
  what a row that names no action type cannot hold.
- **The actions in the policy, lent through it.** The reverse is decided: the policy outlives every call, so actions
  that borrow cannot be in it; the run's slot holds nothing, and the actions come out of the policy for the call.
- **Lend the actions to the engine form too.** The engine's hooks are `StatePolicy`'s, shared by every machine
  (ADR 0064); a lend there is a parameter of every hook of every machine. The engine form keeps owning its host, and
  a host that lends runs the compiled form, which is the form D5 prints the run for.
