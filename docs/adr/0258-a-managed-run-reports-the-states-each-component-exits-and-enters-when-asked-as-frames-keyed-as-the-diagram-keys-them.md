# ADR 0258 -- A managed run reports the states each component exits and enters when asked, as frames keyed as the diagram keys them, and nothing else of the run changes

- Status: Proposed
- Date: 2027-01-02
- Scope (when landed): `schemas/sce-test-run-request.v1.schema.json`, `schemas/sce-test-run-frame.v1.schema.json`,
  `schemas/sce-diagram.v1.schema.json` and their rows of `SCE_WIRE_CONTRACTS.md`; the exchanges
  `sce-build/tests/fixtures/test_run_exchanges/`; the test runtimes that speak the protocol and the build of a
  `test-component` unit. `schemas/sce-test-log.v1.schema.json` and `sce-test-trace.v1.schema.json` do not change.
- Amends, as the steps below land: ADR 0247 (D2, D3, D8, D9), ADR 0115 (D4, who may set the trace port).
- Related: ADR 0089, ADR 0091 (C3), ADR 0094, ADR 0247, ADR 0260 (the diagram document).
- Requested by: a downstream consumer whose test manager shows, on a drawing of a test component, where a running
  test case stands.

## Context

What is asked is an optional report during a run of state entry and exit: which component, which element of its
diagram, at which instant, with the mapping between the names of the trace and the keys of the diagram defined. With
it not turned on the frames are as today, and the test log, which is compared byte for byte, is not touched.

What the tree holds:

- The protocol `sce-test-run.v1` (ADR 0247) has no frame of a state. Its frame kinds are closed, and its request is
  closed, a member a program does not know being refused by name.
- Every runtime has the trace port of ADR 0115: each step of the algorithm tells the states it exited and entered, in
  order, by their document ids (`backends/rust/runtime/src/trace_port.rs`, `sce/include/core/TracePort.h`,
  `backends/go/runtime/trace_port.go` and the Kotlin, Python, Swift and C11 ones). It is off by default: a feature in
  Rust, a per machine constant in C++. The name it gives is the id the generator printed (`get_state_name`).
- The test log names a component by `mtc` or by the id of its PTC, and `component-created` holds its component type,
  the name of its `test-component` document.
- The diagram keys a box by `{"state_id": ...}` (`NodeKey`, `sce-build/crates/emit/src/annotation_overlay.rs`), the
  one key every drawing of a document shares. The diagram document does not say which document it was drawn from.
- A test component holds no `<parallel>` and no `<history>` (`docs/SCE_TEST_PROFILE.md`, section 8.2), so its states are
  states and final states.
- The lowering of a component for the runtime rewrites the events of its branches and adds no state, so the states
  and the transition positions of the machine are those of the document (`sce-build/src/test_component/snapshot.rs`).

## Decision

### D1. The report is asked for in the request and is a frame kind of its own

`describe` and `run` gain an optional member `states`, a boolean, `false` where it is left out. A program that predates
this record refuses it as an unknown member, so a manager learns that it has no report and asks again without.

Where a run asks, each step of a component that exits or enters at least one state writes one frame:

```json
{"at":"500","component":"mtc","entered":[{"state_id":"settling"}],"exited":[{"state_id":"requesting"}],"kind":"states"}
```

- `exited` and `entered` are the step's lists in the order the algorithm did them, each element the diagram's state
  key object. One of the two may be empty; a frame with both empty is not written. A transition without a target and a
  snapshot that takes no branch write none. A self transition writes the state in both.
- One frame per step, not per state, so a reader never sees the configuration between an exit and its entry.
- A step is told when it is over, so the frame stands after the records the step wrote and before those of the next.
  `at` is `NOW` of the round, as on a record.
- The first frame of a component is what its start entered. The exit of the interpreter writes none: a component that
  ended shows the state it ended in, and `component-done` or `component-killed` says that it ended. A reader drops
  the configuration of a killed component at that record.
- `end` of a run that asked holds `states`, the count of these frames, which a stream is checked against (D7 of ADR
  0247); `lost` counts those the run made after the last it wrote, and they count toward `buffer_bytes`.

Not chosen. **A record of the test log.** The log is the same bytes on every backend and on the TTCN-3 side, and a
TTCN-3 tool writes no state of an alt. **A flag on the command line**: the request is where what differs between runs
stands. **A diagram file written by the program**: the program would then lay out documents it does not hold.
**Transitions taken**: the trace port tells them too, by the same keys, and they can be added to this frame when a
consumer asks; nothing is asked of them now.

### D2. With it off, every byte is as today

A run that does not ask sets no trace port, writes no such frame and no `states` member, and builds the same log and
trace. With it on, the log and the trace are still those of the run without: the port is told and asks nothing
(ADR 0115 D4), and the frames are not records. The exchanges hold both: one case run with and without `states`, whose
streams differ only in the added frames and the count.

### D3. The names of a run are the keys of the diagram, by three steps that the protocol states

1. `component` of a frame is the component of the test log: `mtc` or a PTC id.
2. The component's type is the `test-component` document. A `suite` frame of a `describe` that asked gives each test
   case `components`: for each, `component`, `type` (the name `component-created` writes) and `source_hash`, the digest
   of that document's input closure (the value `transition-table --header` writes).
3. The diagram of that document is `sce-codegen diagram --format json`, which gains `source`: `name` and `source_hash`
   of the document it drew. A manager joins on `source_hash` and refuses a diagram of another content by name; then
   a `state_id` of a frame is the `key` of a box of that diagram.

Two PTCs of one type share a diagram and are told apart by `component`. A state without an id carries the id the
parser generates, the same in the machine and in the diagram since both read one model. A drawing of a document
generated under a feature model has the ids of the document as written; ids do not move with a variant.

`source_hash` is not added to `component-created`, which is a record of the log.

### D4. The runtime sets the port, per component

The test runtime sets a port on each component's engine only where the run asked, and converts each step into a
frame. The port is a build switch: the Rust runtime's `test-component` feature asks for `trace-port`, and the printed
C++ unit of a `test-component` sets its `TRACE_PORT`. ADR 0115's rule that no release path names the port holds for a
product; a test suite's program is the test system. With no port set a step asks one `Option` (one constant test in
C++). The port's data rendering of the step is done only when a port is set; if measurement shows it costs a real
clock run, a narrower state only port is cut from the same call sites, and not a second set of sites.

A host that runs a suite in its own process (ADR 0242) has the same through the library's run observer.

## Refused

- **State reporting of an SUT that SCE does not generate** (ADR 0259): it has no diagram of SCE's to key into.
- **A current configuration query** of a running program: one process serves one exchange, and the frames are the
  configuration's history.

## Landing order

1. The contract: both test run schemas, the rows, the exchanges (with and without `states`; a count that does not
   match; a program that does not know the member).
2. `source` on the diagram document and its schema.
3. The Rust runtime, then the C++ runtime, each held by the same exchanges.
4. Kotlin, Go, Python, Swift and C11 with their protocol, in the order of ADR 0247 step 6.

Acceptance: the same exchange gives the same state frames on Rust and C++; for every fixture run with the report on,
the test log equals the committed expected log byte for byte; every `state_id` of every frame is a box key of the
diagram of that component's document.
