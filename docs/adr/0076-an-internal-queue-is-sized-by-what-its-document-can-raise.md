# ADR 0076 — An internal queue is sized by what its document can raise

- Status: Accepted (2026-10-31), on the owner's instruction to optimise the footprint structurally
  until no optimisation point is left, and a downstream consumer's request.
- Amended by: ADR 0167 (accepted 2026-11-29), decision 2: under `sce-static` an `<sce:action>`'s failed argument and a
  `<send>`'s failed `<param>` each raise one `error.execution` and end their block, and the message is not sent
  (§scxml-4.9, §scxml-6.2), so a loop's count of such errors falls from its passes times its actions to one.
- Amended by: ADR 0168 (stage 2, step 3, 2026-11-30): a depth is proven too where every transition that takes an
  event the internal queue can hold starts a microstep that enqueues nothing (judged then over every state below the
  transition's domain, and since 2026-12-03 as the last amendment says), no eventless microstep enqueues anything and
  no guard of a transition with an event can fail, since a dequeued internal event then adds nothing to the queue.
- Amended by: ADR 0168 (stage 2, step 4, 2026-12-02): a `<final>`'s done events and `<donedata>` errors are counted
  only in a microstep that can enter it; and where a dequeued internal event's microstep enqueues at most `r` more,
  along chains of at most `L` internal events each raised by the one before that never lead back to an earlier one,
  under the same conditions on the eventless microsteps and the guards, the depth is `R x (1 + D) x r^L`.
- Amended by: ADR 0168 (stage 2, step 5, 2026-12-02): a local `<invoke type="scxml">` keeps no document from a proven
  depth. What it raises as it starts, at the end of the macrostep that entered its state (an `error.execution` for each
  argument the static lowering did not prove computed, and one when its child runs a script engine), is counted with
  what the start of a macrostep raises; what its child sends `#_parent`, its `done.invoke` and an `autoforward` copy
  reach an external queue and are not counted. Any other `<invoke>`, and a `<finalize>` body, still leaves the depth
  unproven.
- Amended (2026-12-03): a microstep is judged by the content Appendix D's microstep runs. Its transition's content
  and the `<onexit>` of every state below its domain, any of which can be active and exited, count as before; the
  `<onentry>`, `<initial>` and `<history>` default content counts only for the states it can enter, as the done
  events and `<donedata>` errors already did: its targets and the states up to the domain, every state below a
  target (a default entry, or what a `<history>`'s record holds: any child of its parent, shallow, or any state below
  it, deep) and every region of a `<parallel>` among them. A state it only exits runs no entry content, so a
  transition on a raised event that leaves the state whose `<onentry>` raised it no longer leads back to that event.
- Amended (2026-12-09): a chain of internal events is followed by the transitions that take them, each only where its
  state can be active when its event is dequeued. The states that can be active are carried along the chain: it
  starts at every state that can be active beside its first transition's; a microstep removes what lies below its
  transition's domain and adds what it can enter; before the next dequeue every state that a transition on an event
  the queue can hold, or an eventless one, can enter from them is added, and none is removed. Every configuration
  the macrostep can reach is among them, so the chains a macrostep runs are among those followed, and `L` is the
  longest of them in transitions that enqueue. A transition on an error that leaves the failing state for one that
  takes no error, which was read as raising it without end, raises it once (`sce-build/src/internal_queue_bound.rs`,
  `Chains`).
- Amended (2026-12-09, second): what the chains from one internal event hold is counted along each chain. A link's
  fan-out `f` is what the microstep its event starts enqueues (every transition that takes the event, summed); the
  queue is first in, first out, so of one event of the first generation it holds at any moment some of one generation
  not yet taken and the children of those taken, at most `H = max(1, f x max(1, H'))` along the chain that holds the
  most, `H'` what a transition that follows holds. The depth is `R x (1 + D) x H`, `H` never more than `r^L`, which
  it equals where every link of the longest chain fans out `r`. What is held to 65535 is that depth, what the queue
  holds at once, the count a bare-metal queue keeps in 16 bits (`helpers::event_queue`, `head` and `len`), and a
  push past it stops the program (`queue_full`); what a macrostep takes in all, every generation (ADR 0169, D2 item 5,
  `MacrostepLength`), is `R x (1 + D) x (1 + F)`, `F = f x (1 + F')` never more than `r + ... + r^L`, and is read only
  where the depth is proven (`sce-build/src/internal_queue_bound.rs`, `Chains::follow`).
- Amended (2026-12-09, third): the chains start only where a macrostep's internal events start, at the first
  generation (the events raised before its first dequeue), and read the queue's order. Every internal event of a
  macrostep is of the first generation or is raised by the microstep of a dequeued one, so the chains from the first
  generation hold every chain a macrostep runs, and a transition none of them reaches takes no internal event. An
  event is dequeued after the events queued ahead of it and only those: the events behind the one whose microstep
  raised it, and what that microstep raised before it. So the states that can be active when it is dequeued are
  those its microstep leaves, with what the other transitions on the same event can enter, and what a transition on
  an event ahead of it, or an eventless one, can enter from them, none removed; behind it then wait the rest of what
  its microstep raised and every event a transition on an event ahead of it can enqueue. An event of the first
  generation is read where it is raised: beside the state whose `<onentry>`, `<initial>` or `<history>` content
  raises it, from the states a transition whose content raises it leaves, or from every state for an `<onexit>` and
  for a `done.state` event or an error raised outside a block; ahead of it, the events of the statements before it in
  its block, what its own statement raises besides it, the events of every other block and those raised outside a
  block, or every event where an eventless transition can add microsteps before the first dequeue; behind it, every
  event. A link's fan-out is what the transitions on its event whose state can be active enqueue, and an eventless
  transition follows the microstep of an internal event only where its state can be active after it. A chain that
  returns to a transition from the same states with the same events behind it has no end. A region whose state
  raises `e` and then other events on entry, moves on `e` to a sibling, and is taken back by the sibling on `e`, was
  read as a cycle (the nostd-mcu gate's `parallel_history_probe`): the sibling is never active when an `e` is
  dequeued, so the depth is proven.
- Amended (2026-12-09, fourth): a bare-metal build takes only a proven depth. A machine generated `--no-std` whose
  internal depth is not proven is refused, `codegen/no-std-internal-queue-unbounded`, located on its `<scxml>`
  element and naming the reason; neither `sce:capacity`, which is the external queue's, nor `MAX_EVENT_QUEUE_DEPTH`
  sizes its internal queue, since a push past either stops the program while it runs. The hosted profile's queue
  grows, and keeps the external rule of decision 1.
- Amended (2026-12-09, fifth): two readings the third amendment left open. A delayed `<send>` to `#_internal`
  waits in the delayed-send queue (ADR 0132) and joins the internal queue only when it comes due, which the
  bare-metal drain (`Engine::tick`) and the hosted one (`deliver_routed`) do between macrosteps, one entry at a time,
  onto an empty internal queue: its event starts a macrostep of its own, as an external event does, whose first
  microstep is any transition that takes it. So it is not held in the macrostep that arms it, and is counted as the
  one slot it takes when it comes due; a timer that arms itself again from the transition that takes it is a chain of
  macrosteps, and its depth is proven. A delayed send to any other target is still not proven. And an event raised in
  the content of a transition with no target is read from the states beside that transition's state with every state
  a transition selected in the same microstep can enter: one with no target exits nothing, so no transition conflicts
  with it, and one selected for an atomic state in another region of a `<parallel>` (eventless where it is, with an
  event where it has one) can exit its state and enter what does not lie beside it
  (`sce-build/src/internal_queue_bound.rs`, `co_selected`).
- Amended (2026-12-09, sixth): the standard shared list (`stdlib/shared/record_list.scxml`, ADR 0046) is not built for
  bare metal, and its internal queue is one reason: its depth is not proven, and no telling that keeps the list's
  protocol can make it so. The list takes a change in by one `record_list.take` for each
  operation, all queued at once (ADR 0046, sections 1 and 3: no copy holds half a change), in four blocks (the close,
  the verdict, the delivery of a peer's or a recalled change, and a restore), each over `taking`, of `shared_parts`
  (64). So `R` holds at least `4 x 64`, and a close, which a command queues, is an event of the first generation whose
  fan-out is at least 64: `R x H` is at least `256 x 64 = 16384` before a take leads anywhere, which leaves a factor
  of four under 65535 for all a take leads to. What a take leads to is the telling: every register the change moved is
  told to the parent, `record_list.register` for each and `record_list.value` for each further value (ADR 0046,
  section 5), each a send that can fail onto the internal queue. As written that is `64 x (1 + 2 x 512)` sends in one
  block, past 65535 alone, and any telling of a message for each register, of which there are up to `shared_moved`
  (64), gives at least `(256 + 64) x 64 x 64`. Three tellings were weighed: gathering the values told into one list
  before sending, at most `shared_moved + merge_values` sends, still multiplies the close's 64 takes by them; telling
  one register for each event and raising the next is a chain that leads back to itself, which is never proven; and
  telling the whole change in one message is the only telling small enough, but it is another protocol for every
  parent and every lane that replays one, and the factor of four would still have to hold every error a take, its
  telling and a refusal raise. A run holds far fewer (ADR 0046, section 6, measured about four events for each
  operation), and no bare-metal statechart invokes the list (`codegen/no-std-invoke-not-supported`), so there its
  `announce` stays false and it tells no one; but the bound reads no condition, and a depth the author declares is
  what the fourth amendment refuses. So the queue alone refuses a `--no-std` build of the list, its bound naming the
  count past 65535 (`sce-build/tests/a_peer_macrostep_is_held_to_a_budget_of_its_limits.rs`). The command refuses the
  build before it reads that bound: the list tells its parent by `<send targetexpr>` chosen among a declared set
  (ADR 0005, decision 3), which the no_std runtime has no routing for, and the command's no_std check refuses the
  first such send, `generate/unsupported-feature`
  (`sce-build/tests/a_bare_metal_build_of_the_shared_list_is_refused.rs`). The bound reads the lowered model, which
  only the generator holds, so it does not run ahead of that check; a no_std lowering of decision 3 leaves the queue's
  refusal as the list's answer there. A document whose one bare-metal fault is its queue is refused
  `codegen/no-std-internal-queue-unbounded`
  (`sce-build/tests/a_bare_metal_build_with_no_proven_queue_depth_is_refused.rs`). The list's hosted builds, whose
  queues grow, are what they were. *Corrected 2026-12-13:* this amendment named
  `codegen/no-std-internal-queue-unbounded` as the refusal the command gives the list, which the command never
  reaches for it.
- Amended (2026-12-31): `R` is the most one microstep can enqueue, where it was the sum over the document. The sum
  counted transitions no microstep takes together, entries and exits of states no configuration holds together, and the
  `done.state` event of every `<parallel>`, one that can never complete among them. What replaces it and why it is
  never less than what a run holds is the section "Amended 2026-12-31" below
  (`sce-build/src/internal_queue_bound.rs`, `Analysis::most_in_one_microstep`).
- Amended (2026-12-31, second): what a microstep enters below a target is what the `<initial>` transitions lead to, and
  no longer every state below it, except below a `<history>` and where the document does not fix the default entry
  (the section "Amended 2026-12-31, second" below, `sce-build/src/bound_reading.rs`, `Tree::entered`).
- Amends: the per-document event-queue capacity (`<scxml sce:capacity>`, SCE Protocol-Synthesis
  RFC §synth-5-L item C3), ADR 0068 (the queues hold event numbers).
- Evidence: the consumer's T2G client image, where each queue of a document that declares no
  capacity is 272 bytes (64 slots of 4 bytes, the runtime default `MAX_EVENT_QUEUE_DEPTH`, and
  16 bytes of head, length and payload manager).

## Context

A machine without an allocator keeps two queues of one type, `P::EventQueue`, whose depth is the
document's `sce:capacity`, else the deploy file's, else 64. A push past the depth stops the program
(`helpers::event_queue::queue_full`): Appendix D processes every queued event, so the engine stops
rather than lose one. The depth is therefore a claim that the queue never holds more, and today
nobody proves it. The default 64 is a guess, and a declared depth is the author's guess.

The two queues are not alike. The external queue holds what the host and other sessions deliver,
whose rate no document can state. The internal queue holds only what this machine raises during a
macrostep (§scxml-C-1), and every source of those events is in the document or in what the engine
does for it:

- `<raise>`, and a `<send>` with no delay to `#_internal`;
- `error.*` events the engine raises for a statement that fails (§scxml-3.12.2), at most one per
  executable-content block run, because an error ends the block (§scxml-4.9);
- `done.state.*` events for a compound state whose `<final>` child is entered, and for a
  `<parallel>` whose regions have all completed (§scxml-3.7).

So the internal queue's depth can be derived from the document, and the external queue's cannot.

## Decision

### 1. Two queue types

`StatePolicy::EventQueue` is replaced by `type InternalQueue` and `type ExternalQueue`, each an
`EventQueue<Payload, N>` with its own depth. The external depth is what it is today: the document's
`sce:capacity`, else the deploy file's, else `MAX_EVENT_QUEUE_DEPTH`. The internal depth is the
bound of decision 2 when the document is in a class decision 2 proves, and the external rule
otherwise.

### 2. The bound the generator proves

The analyzer computes, for each executable-content block (an `<onentry>`, an `<onexit>`, a
transition's content, an initial or history default transition's content), how many internal
events one run of it can enqueue:

- each `<raise>`, and each `<send>` to `#_internal` without a delay, counts one;
- an `<if>` counts its largest branch; a `<foreach>` whose body counts more than zero is
  unbounded;
- a statement that can fail counts the errors it raises before the block ends: one for an
  `<assign>`, `<log>`, `<cancel>` or `<sce:append>` that fails, one per failing `<param>` of a
  `<send>` (the message still goes), one per failing condition of an `<if>` (the chain goes on);
- an `<sce:action>` with arguments counts one when the document names `error.execution`, and
  does not end its block, so each counts.

`R`, the most one microstep can enqueue, is the sum over all blocks (each block runs at most once
in a microstep, because the exit set, the transition set and the entry set are sets), plus:

- one `done.state.*` per compound state with a `<final>` child, and one plus its own `<final>`
  children per `<parallel>`;
- one error per `<param>` or content of a `<donedata>` that can fail;
- for the event that starts a microstep: each guard that can fail, times the most transitions a
  selection enables, and one error for a typed payload that does not decode.

These are read off the generated code's raise sites, and the analysis
(`sce-build/src/internal_queue_bound.rs`) lists each with the construct that causes it. A source
it cannot bound makes the bound not proven: a script engine, an `<invoke>`, a delayed `<send>`
whose delivery can reach the internal queue, an internal `<send>` whose event name is computed,
and a guard that can fail on an eventless transition. The bound is then:

- `0` when `R` is `0`: nothing in the document can reach the internal queue.
- `R × (1 + D)` when `R` is finite, no transition's event descriptor matches an event the internal
  queue can hold (so a dequeued internal event takes no microstep and raises nothing), every
  eventless transition has a target and a condition that does not read `_event`, and the graph
  of eventless transitions is acyclic with longest path `D` (so at most `1 + D` microsteps run
  between the event that starts a macrostep and the first internal dequeue). The graph has an
  edge from `t` to `u` when `u`'s source can be in the configuration with a target of `t`: an
  ancestor, a descendant, or a state of another region of a common `<parallel>`, so two regions
  that each take an eventless transition are a cycle.
- not proven otherwise, or when the bound exceeds 65,535: the internal depth follows the external
  rule, and the generated policy says so.

A proven bound is used even where the author declared a capacity, because a smaller declared
depth stops the program and a larger one is capacity nothing can fill.

### 3. A depth of zero

`EventQueue<Payload, 0>` is a queue of no slots: its push stops the program, which the bound
proves never happens. A machine whose internal bound is `0` keeps no internal slots at all.

`heapless::Deque` refuses a depth of zero when it is compiled, so the payloads a queue keeps
beside its events are a ring of the runtime's own, which takes any depth and drops what it holds
only when a payload has a drop to run, so a queue of a payload with none (`()`, a number) has no
drop code.

## Measured (2026-10-31)

- Of the 486 committed Rust machines, 111 have a proven internal depth (74 of them `0`); the rest
  are not proven, 242 of them because they run a script engine.
- The consumer's unicast session and peer connection documents are both proven `0`
  (nothing raises): each engine's internal queue loses its 64 or 2 slots. The external queue keeps
  the host's capacity.
- The footprint probe's machines raise events and are not proven; its six images are byte for
  byte what they were before this decision, so the code costs nothing where it saves nothing.

## Consequences

- A document that raises nothing internally pays nothing for its internal queue.
- The bound is a reason as well as a number: the generated policy states which case of decision 2
  gave it, so a change to the document that moves it is visible in the generated diff.
- Hand-written `StatePolicy` impls name two queue types where they named one.
- The external queue's depth stays the host's statement, written as `sce:capacity`.

## Amended 2026-12-09: what an invocation raises

Decision 2 left every `<invoke>` but a local child session not proven. Each kind is now counted by what it
puts on the internal queue, which is only what its start raises:

- **What it answers later is external.** What a child session sends `#_parent` and its `done.invoke` are raised
  on the invoking session's external queue (`drain_and_raise_child_events`, `raise_done_invoke` in the Rust
  runtime's `helpers/invoke_processing.rs`). A host-run invocation's completion, the `error.invoke` its
  deadline raises and a seam call's outcome are queued external (`complete_host_invoke`,
  `raise_host_invoke_failure`, `deliver_seam_call_outcome`). A Mesh peer's events, its `InvokeDone`, a Mesh
  request's reply and the `error.execution` an `InvokeError` carries are posted external
  (`sce/include/mesh/MeshDispatch.h`). None of them is on the internal queue when a macrostep starts.
- **What its start raises.** A local child session's start is counted as before. Any other start raises one
  `error.execution` for each `<param>` whose value cannot be computed, whose pair is left out while the start goes
  on, and at most one more: an attribute, a `srcexpr` or an `idlocation` that cannot be evaluated, a value that
  names no declared candidate, a child that cannot start, a type nothing serves, a host that refuses or was never
  registered, a deadline that is no number, or a Mesh transport that is absent. Each of those ends the start
  (`continue` at the generated site, `return` in `perform_host_invoke`), so no start raises two. A `<param>`
  can fail unless it is a literal or the static lowering proved its value computed.
- **Where it is counted.** The start's count is added to `R`, the sum every microstep is held to, as a local
  child session's is: an invocation starts once in the macrostep that entered its state (at its end, or as the
  state is entered for a Mesh request), so the sum over every `<invoke>` of the document is never less than what
  the starts of one macrostep raise. A document that names no `error.execution` has no member to raise, and counts
  none.

The cause `non-local-invoke` of ADR 0169's amendment of 2026-12-09 is gone with it: no `<invoke>` leaves the
bound unproven by its kind.

A `<finalize>` is executable content like any other block. It runs in the invoking session before an event its
child sent is processed, so once at the start of the macrostep that event starts, ahead of that event's
microstep: one more block of `R`, which the macrostep's `R × (1 + D)` covers as it covers the blocks of its
microsteps. The parser keeps the body as executable content beside its script text
(`ScxmlInvokeInfo::finalize_actions`): what the element holds and, where its script text is empty, the
`<assign>` of each name the automatic update stands for, each read as always run, which raises no less than one
that runs only where the event carries the name. The body is counted whichever of the two an engine runs, the
script text or the element. Only a model that holds the script text alone, one not built from the text of a
document, leaves the bound unproven (`finalize`).

## Amended 2026-12-31: `R` is the most one microstep can enqueue

Decision 2 took `R` as the sum over every block of the document. In a document whose fifty `<raise>`s stand in the
transitions of one region of a `<parallel>`, at most three in any one, that is 50, and one more for a `done.state` of
the `<parallel>`, whose regions have no `<final>`: a depth of 51 where no run holds more than 3. `R` is now what its
name says, with what the start of a macrostep raises (the errors of a selection, an invocation's start, a
`<finalize>`) added as before.

### What a microstep is

Content runs, and `done.state` events are raised, in four places, and `R` is the most over them:

1. the microstep of the transitions one event selects;
2. the microstep of the eventless transitions;
3. the entry of the first configuration;
4. the exit of the last one: `stop` between macrosteps, when the queue is empty, and the end of a run, whose microstep
   entered a `<final>` of the `<scxml>` element and which exits that `<final>` with the queue as it stands. That
   `<final>`'s `<onexit>` is therefore counted with its entry.

Any block runs in one of them, so what a delayed `<send>` to `#_internal` is counted for (the one slot its event takes
when it comes due) is still at least one.

### Why each count is never less than a run's

- **One event.** The event descriptors that match an event are token prefixes of its name (§scxml-3.12.1), and so of
  one another. The longest of them is an event itself, which every one of them matches. So an event selects no
  transition that the event named by that descriptor does not, and it is enough to try the token prefix of every
  descriptor of the document, and one name only a wildcard matches.
- **Which transitions together.** Appendix D asks each atomic state of the configuration for one transition, its own
  or one of a state above it, so the sources lie in one configuration: of the children of a compound state one counts,
  of a `<parallel>` all. Where a configuration has one atomic state at or below a state, one transition of that line
  is taken. `removeConflictingTransitions` keeps no two transitions whose exit sets meet. Two with a target whose
  domains are one state, or one above the other, always meet: the lower domain is active, being the source of one or
  above it, and is a compound state, so it has an active child, which both exit. One with no target exits nothing and
  is taken beside any.
- **Where the domain is not known.** The domain of a transition of `type="internal"` can be its source, and that of
  one to a `<history>` follows the record, which can lie below the state the history's parent gives. Both are read as
  having their source for domain, the lowest any domain can be. Two transitions whose real domains lie apart are then
  never read as in conflict: where the read domains are one above the other, the real ones, each at or above the read
  one and so on the line above the lower of the two, are as well.
- **Guards are not read.** A guard is asked again for each atomic state (ADR 0168), and one that calls the host can
  answer each differently, so where a configuration can hold more than one atomic state below a state, every
  transition of it without a target is counted.
- **Exits and entries.** What a microstep exits was one configuration, and what it enters is part of one, the
  configuration it leaves: targets, `initial` attributes and history defaults are held to legal state specifications
  (§scxml-3.11), and a record is a part of a configuration. So of the children of a compound state one is exited and
  one entered. A transition's exits are read among the states below its domain that can be active with its source, and
  its entries among those of the amendment of 2026-12-03; the domain is here the highest it can be, which only adds
  states.
- **The first configuration** is read as any one configuration of the document, so no reading of `initial` can leave a
  state out. That overcounts a document whose start enters less than its heaviest configuration, and is kept.
- **`done.state`.** A compound state is in a final state when a `<final>` child of it is active, and a `<parallel>`
  when each of its regions is; an atomic state never is. A `<parallel>` one of whose regions can never be raises no
  `done.state` event, and none is held for the chains. One that can raises it once in a microstep, with the last
  region to complete. Two transitions in two regions that each enter a `<final>` are each read as completing it, an
  overcount of one.
- **The document's sum** holds for every microstep, as decision 2 says, so `R` is the less of the two, and no
  document's depth rises.

### What is built on it

- **`R x (1 + D) x H`.** At most `1 + D` microsteps run before the first internal event is taken, each of them one of
  the four above, so at most `R x (1 + D)` events are queued then. `r`, and the fan-out `f` of a link of a chain (the
  second amendment of 2026-12-09), are the most one selection of the transitions that take the event enqueues, by the
  same reading, for each event a link's transition takes. The microstep that takes an event is such a selection, so an
  event still has at most `f` children, and the argument for `H` and `F` stands with the smaller `f`. The events a
  chain can meet and the states it can find active are gathered as they were, over every transition, not only those
  the largest count takes.
- **The length of a macrostep** (ADR 0169, D2 item 5), `(1 + D) x (1 + E)` with `E = R x (1 + D) x (1 + F)`, counts
  the same events and falls with them, and with it the cost every lane's budget is held to and what the obligation
  manifest and the cost listing state.
- **Errors of a selection and invocations** are added to `R` as they were, not weighed against a microstep: a
  selection's error is queued before its microstep, and an invocation's start or a `<finalize>` between microsteps.

The reasoning is one: `Configurations` (`sce-build/src/bound_reading.rs`) answers how much one configuration holds for
the microstep's buffers (ADR 0056) as well, and `Selection` (`internal_queue_bound.rs`) answers which transitions are
taken together for `R`, `r` and `f`. A test holds `Selection` to a search of every configuration and every choice of
its atomic states over 600 small documents (`a_selection_is_never_more_than_what_the_bound_reads`), and every raise of
a Rust machine built with debug assertions is still held to `INTERNAL_QUEUE_BOUND`.

### Measured

The bound before this amendment and the bound after it were read of every `.scxml` document of the tree the parser
reads from its file and the static lowering takes, 946 of 3402 (most of the others are no statechart). 626 have a
proven depth, the same ones before and after. For 179 of them the depth is smaller and with it the most microsteps of
a macrostep, and for none is either larger. Where events lead to one another the fall is the largest, since `r` and
the fan-outs of the chains fall with `R`: 12960 to 8 (`resources/404/test404.scxml`), 153 to 27
(`stdlib/scim/provider.scxml`), 135 to 65 (`todo_peer`), 84 to 9 (`sheet_peer`). The two peers declare the budget of a
macrostep by the microsteps it takes, and declare it anew.

## Amended 2026-12-31, second: a default entry is what the `<initial>` transitions name

The amendment of 2026-12-03 read every state below a target as one the microstep can enter, "a default entry, or what a
`<history>`'s record holds". For a `<history>` that is what the document says: the record can hold any of them. For a
default entry it is not: `computeEntrySet` enters the targets of the `<initial>` transition of each compound state it
comes to, and those are written in the document. A transition to a compound state of thirty children was read as
running the entry content of the heaviest of them, where it runs that of one.

`Tree::entered` is now `computeEntrySet` read of the document:

- a target that is a state is entered by default: the state, and below it what its `<initial>` transition targets with
  the states between, each entered by default in turn, and every region of a `<parallel>`;
- each state from the target up to the domain is entered, and of a `<parallel>` among them each region that holds no
  target, by default;
- a target that is a `<history>`, of a transition or of an `<initial>`, stands for every state below its parent, as
  before;
- every state below a compound state is read as entered, as before, where the document does not fix its default entry:
  the `<initial>` names no state below it, or names one that some build with the compound state leaves out (ADR 0057),
  where that build's first child is entered instead.

**Why the set is never less than a run's.** The recursion is Appendix D's own, over one transition. The one step of
`computeEntrySet` that looks at the other transitions of the microstep is that a region is not entered by default
where a state below it is entered already, and that only leaves states out. The domain read is the real one or a state
above it, which adds the states between. A `<history>` holds states below its parent and nothing else. A test holds
the set to `computeEntrySet` written out, over 600 small documents, with no record and with records drawn at random:
always within it, and the same set in a document with no `<history>`
(`an_entry_set_is_never_more_than_what_the_bounds_read`).

**What reads it.** The entry content a microstep is counted for, the states a chain of internal events can find active,
the states a delayed `<send>` is armed in again (ADR 0132, rule 4) and the states a macrostep enters more than once
(ADR 0169, D2 item 5) read this one answer, so each of them can fall and none rises. The start of the machine is still
read as any one configuration for `R`; the cost of a macrostep reads it as the default entry of the `<scxml>` element.

**Measured** over the 974 statecharts of the repository. One queue bound falls: that of
`stdlib/scim/provider.scxml`, from 27 to 18, and with it the microsteps its macrostep is counted at, from 495 to 333.
No scheduler bound moves. The cost of three small machines falls, by 1 tick, by 1 and from 141 to 90, and three machines
have fewer terms without a value. Nothing rises and nothing is newly refused. No golden and no committed generated tree
holds one of these numbers.
