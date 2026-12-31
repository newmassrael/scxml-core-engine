# A compiled Rust machine at rest is put down as a small value and taken up again, ADR 0252

A machine of the compiled form stands in memory with the storage of a macrostep, though between two calls that storage
is empty. `<Machine>Held` is what remains between two calls: the configuration, what each `<history>` recorded and the
variables, in packed bits. It is `Copy`, has no heap and no lifetime, and is a few bytes for a document of flags and
counters. It is printed beside `<Machine>Compiled`, whose calls are unchanged:

- `machine.held() -> Result<<Machine>Held, sce_rust_runtime::NotAtRest>` puts a machine down;
- `<Machine>Compiled::from_held(held, actions)` takes one up, for one event or for many. A document with no host has no
  `actions`, one that samples its turn has the `SceClock` before them, and one with a duty has `from_held_simulated`
  beside it for a host that only simulates;
- `<Machine>Held::INITIAL` is what `initialize` leaves, printed where the document's first entry does no work;
- `held.<variable>()` reads each variable of `sce:direction="out"` from the value, under the policy's name for it.

## Who it concerns

A host that keeps many machines, one in each row of a table, and gives an event to one at a time. A host that keeps
its machine pays nothing and changes nothing.

A document that invokes, that sends with a delay, that has a variable which is no `bool`, number, enum or optional one of
these, or that is built from values handed to it has no `<Machine>Held`, nor has one whose run ends as it starts or
whose machine is too large for a stack. The documentation of its generated machine says which of these it is.

## What to do

Nothing stops compiling. To keep the value in place of the machine:

```rust
let mut machine = GateCompiled::from_held(row.held, host);
machine.process_event(event);
row.held = machine.held()?;
```

- Read what the event did from `machine.actions()` and the counts of discarded events before the machine is dropped:
  the value holds none of them.
- Handle `NotAtRest`. It says that the machine was not running, that its run has ended, or that its last macrostep was
  stopped at its budget with events still on its queue. None of these is a state the next event can be taken against.
- Do not store the value outside the program that made it. Its layout is private and changes with the document, the
  features and the generator. A saved state (`<Machine>Persist`) is the text for that.
