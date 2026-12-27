# ADR 0084 — What reaches an engine from outside enters through one inbox, and every host type through one processor door

- Status: Accepted (2026-11-03). The owner asked for the most long-term correct, textbook structure with cost ignored,
  took the recommendation of that day (one processor door shared by both engines, the Mesh request as one row of it,
  one threading rule for every engine) and ordered the work started.
  Step 7 done (2026-11-04): `sce-codegen lower` lowers a host-run `<invoke>` and a Mesh request, and the four
  `static_host_*` scenarios replay on the Interpreter with the standard host registered through the door. The
  replay found two gaps in the door, both closed in step 7 (see D7).
  Step 8 done (2026-11-05), the last: the Interpreter's `processEventMutex_` is gone. Its owner is the thread
  running its macrosteps, and an input from a thread that finds another one running them is posted to its inbox
  (`core/EngineInbox.h`) and applied at the next macrostep boundary. How the rule is held on an engine with no
  loop of a thread of its own is recorded in D8. W3C test 201 showed the boundary drain of D2 left the external queue
  out of arrival order; D2 is amended, the Interpreter follows it, and the generated runtimes owe step 9.
  Step 9 done (2026-11-05): every generated runtime applies what its inbox holds before its owner puts an event of
  its own on the external queue, at the one function that queue's enqueue goes through, and each runtime's inbox
  conformance test holds it to W3C test 201's shape. The generated C++ engine's W3C HTTP harness posts the
  listener's event to the inbox as a host would, instead of raising it on the owner. Recorded in D2 as amended at
  step 9.
  Step 10 opened (2026-11-05): the step-9 rule left a child session's external queue out of arrival order against
  an input posted for it. The owner chose, with cost ignored, that an input's address is resolved when it is posted:
  every session has its own inbox and the tree a directory of them (D2 as amended at step 10). A processor of the
  tree owning every session's queue was the first recommendation and was set aside (Alternatives rejected).
  Step 10 done (2026-11-05): every runtime that posts an input naming a child session posts it to that session's
  own inbox, found through a directory the tree keeps, and a test on `static_invoke_ending_order.scxml` in each such
  runtime's inbox conformance test holds a child's queue to arrival order. Recorded, with each runtime's directory,
  in D2 as amended at step 10.
  Follow-ups closed (2026-11-16). The work this ADR's record carried as owed after step 10 is done: a child
  session's queue against the root's inbox is step 10; the C++ W3C runner reports a listener that cannot bind as an
  error and fails the run; no in-process W3C listener is told a port (the C++ runner's, the Kotlin harness's and the
  Python conftest's bind one the kernel assigns unless `SCE_W3C_HTTP_PORT` names one), and the Node echo server the
  gates and the `verify` action start takes a port the kernel assigns and hands it on through `SCE_W3C_HTTP_PORT`; the
  content readings are one reading per data model, and an event's origin is ADR 0090's pair. Kotlin's coroutine mode
  now runs the synchronous loop's steps, recorded in D2 (the bullet on the end of a run, as amended on this date).
  The W3C BasicHTTP endpoint then lost its default port altogether: an out-of-process listener (the C11 ctest
  fixture's, the gates', the `verify` action's, the WASM host's) binds port 0 unless told one and hands the port its
  `[READY] port=<n>` line names to its consumers, through `SCE_W3C_HTTP_PORT` or, where ctest fixed their
  environment first, through the port file `SCE_W3C_HTTP_PORT_FILE` names (`tests/w3c/basic_http_test_endpoint.h`);
  a consumer told neither refuses. And a BasicHTTP send the transport could not deliver is now error.communication on
  every engine (D4, as amended on this date). One fixed port is left in a fixture rather than a harness: the
  documents of `a_delayed_http_send_is_posted_when_due` name `127.0.0.1:18081`, which the C11 channel's listener
  binds.
- Date: 2026-11-03
- Amended by: ADR 0086 section 16 (2026-11-28, accepted 2026-11-29), D2: every lane's inbox has a capacity,
  `machines.<m>.inbox.capacity`, a declared large bound over grown storage on an `ap` machine, and a post past it is
  refused as `full` (ADR 0147 D1); the hosted lanes' inbox is served by the locked ring until an LSCQ held to the
  capacity is promoted (section 16.7).
- Amended by: ADR 0172 (D3, step 4 of its order of work, 2026-11-30): D2 as amended at step 9 and D8 counted a
  delayed send the Interpreter's scheduler releases while a macrostep runs as one more post, applied before an
  event the macrostep queues after it. A turn now takes only what was due at the reading it opened with, as the
  generated engines' turns do (Rust's `Engine::tick_in_turn` judges due against the turn's reading): a delayed
  send, to whichever target, that comes due while a turn of the session that armed it runs is held at that session
  (`EventRaiserImpl::holdUntilItsTurn`) and delivered by its next turn, which the machine opens when the drive
  ends, so the macrostep's own later event comes first. The arrival-order rule of D2 is unchanged for every input
  that does arrive while a macrostep runs.
- Number: written as 0083 on its branch, and given 0084 when ADR 0083 (a host records what a change made) reached
  `main` first.
- Amends:
  - `SCE_MESH.md` §1 and §19, which say the Interpreter has no Mesh route. It has one for a send (the target factory
    under `SendHelper::MESH_TARGET_SCHEME`, and `IChildMeshRouter` for a child) and gains one for a request.
  - ARCHITECTURE.md, which gains a single-source section "Engine Threading" (§D1-§D3 below) that every runtime's
    thread contract points to instead of stating its own.
  - ADR 0005, decision 5, which keeps the Interpreter refused by name for a Mesh request: from step 7 it is
    lowered and served by the router the host registers (D6, D7).
- Scope:
  - `sce/include/core/` (the shared layer): a host-invoke ledger lifted out of `StaticExecutionEngine.h`, and the
    inbox contract;
  - the C++ Interpreter (`sce/src/runtime/`, `sce/include/runtime/`): `InvokeHandlerFactory`, `ActionExecutorImpl`'s
    send, `StateMachine`'s registration calls and its threading;
  - the generated C++ engine (`sce/include/static/StaticExecutionEngine.h`) and every other runtime (Rust, Kotlin,
    Go, Python, C11, Swift): each gains the inbox and states its thread contract by reference;
  - the Interpreter lowering (`sce-build/src/forge/static_js.rs`), which stops refusing a host-run `<invoke>` and a
    Mesh request;
  - `docs/SCE_ACCEPTED_SUBSET.md`, `SCE_MESH.md`, ARCHITECTURE.md.
- Related:
  - ADR 0043 (child sessions in Mesh, the child router);
  - ADR 0045 (a saved tree holds its running host invocations; `TreeInvokers`, `completeHostInvokeIn`);
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15 (the Interpreter runs a `sce-static` document after `sce-codegen lower`);
  - ADR 0079 (a device's peer core does no I/O itself; the host drives it).

## Context

Two gaps were measured on origin/main `3f6ad3413a` (2026-11-03). They are one question asked twice: by which door,
and on which thread, does something that happens outside a machine enter it?

### The Interpreter has no host processor door

- `InvokeHandlerFactory::isSupportedType` (`sce/src/runtime/InvokeExecutor.cpp:952`) accepts `scxml` and the SCXML
  processor URI and nothing else. Any other `type` raises `error.execution` (`:1070-1093`). There is no registration
  through which a host could serve a type.
- `SendHelper::isSupportedSendType` (`sce/include/common/SendHelper.h:512`) accepts the SCXML Event I/O Processor and
  BasicHTTP and nothing else.
- `sce/include/core/HostProcessor.h` (the request, response, event and handler types of a host-served send and
  invoke) sits in the shared layer, but nothing under `sce/src` includes it. Its users are the generated engine,
  `StandardHost.h`, `SavedEngine.h` and the AOT tests. The bookkeeping of a running host invocation (the started
  table keyed by type and id, the token, the deadline, the refusal, the one ending) is written inside
  `StaticExecutionEngine.h` (`startedHostInvokes_` at `:878`, `startHostInvoke` at `:3693`, `endHostInvoke` at
  `:3786`). The Go, C11 and Python runtimes carry their own copies of the same shapes.
- `sce-codegen lower` therefore refuses, by name, a host-run `<invoke>` and an `<invoke type="sce:mesh-rpc">` in a
  `sce-static` document (`static_js.rs`, `unsupported_invoke`): the Interpreter would raise `error.execution` where
  every generated backend starts the invocation.
- A Mesh request on the Interpreter degrades to `error.execution` (SCE_MESH.md §9.5). On the five backends that
  route Mesh through the host, the same request is a host-served invoke of type `sce:mesh-rpc` that the router
  registers for (§19). The Interpreter cannot take that route because it has no host-invoke door at all.

§scxml-6.4.1 and §scxml-6.2.5 leave the set of invocable types and Event I/O Processors to the platform. Every
generated backend already lets the host widen that set. The Interpreter is the one engine where it cannot.

### Each runtime answers the threading question differently, and two of them answer it wrongly

| Runtime | Stated contract | Enforced by | A host-invoke ending from another thread |
|---|---|---|---|
| Rust | `Engine<P>` is `Send`, not `Sync` (`engine.rs:12-16`) | the type system: every entry is `&mut self` | cannot compile |
| Swift | not `Sendable` (`Engine.swift:136-141`) | the compiler (tools 6.0) | cannot compile |
| Go | "NOT safe for concurrent use" (`engine.go:41-43`) | documentation | unguarded |
| Python | "Single-threaded" (`engine.py:243`) | documentation | unguarded |
| C11 | none (one line in `clock.h:22`) | nothing | unguarded |
| Kotlin | macrosteps on one coroutine; `send` is a non-suspending `Channel` (`StateMachineEngine.kt:235-238`) | `macrostepLock` around the coroutine's macrosteps | **mutates `startedHostInvokes` and `scheduledSends` without the lock** (`endHostInvoke`, `:1581`) |
| C++ AOT | "single-threaded" (`StaticExecutionEngine.h:3159`); `SCE_THREAD_SAFE` (default off) guards the queue only | the queue mutex, when built with it | **unguarded token check and table erase**, and SCE's own Mesh deadline already arrives on the scheduler thread (`tests/CMakeLists.txt:5349-5351`) |
| C++ Interpreter | multi-threaded: the scheduler delivers on a thread of its own (`StateMachine.h:546`) | `processEventMutex_` | (no door) |

The failures are already real. Kotlin's lock exists because a host thread's `stop` emptied `scheduledSends` while a
macrostep was sorting it (`StateMachineEngine.kt:1962-1974`, a `NullPointerException` in a hosted run). The generated
C++ engine is built with `SCE_THREAD_SAFE` in its Mesh deadline test because the deadline is raised from another
thread, and the option protects the queue push but not the invocation table the same ending erases. Neither runtime
documents which thread may end a host invocation. The Go and Python hosts are each told to build the serialisation
themselves, and that is the arrangement Kotlin and C++ show breaking.

Every runtime already holds one of the parts the answer needs. A forge SCQ multi-producer, single-consumer queue
(`sce/include/mesh/EventQueueBridge.h`) is used by the shared-memory channel only. Rust has `Hal::wake` and
`Hal::irq_save` (`hal.rs:72-106`), which no queue of the engine uses. Kotlin has its `Channel`. The Mesh child
routers hold what arrives and the parent pulls it before the child's macrostep (`applyMeshCalls`), which is an inbox
whose thread safety is left to each router.

## Decision

### D1. Run-to-completion is the invariant, and an engine is confined to its owner thread

A statechart's macrostep runs to completion: no input is observed in the middle of one (§scxml-C-1, the external
queue; the UML and Harel run-to-completion step). Every engine of SCE holds that invariant by one mechanism.

- An **event loop** has one **owner thread**: the thread that drives it. Every state of the sessions that loop runs
  belongs to it: the configuration, the queues, the data model, the scheduled sends, the running invocations, the
  child sessions it drives. In most runtimes a session tree (a root and every child it started, ADR 0045) is one loop,
  because the parent drives its children; there the tree has one owner. A runtime whose child sessions run loops of
  their own (Kotlin's coroutine mode) has one owner per such loop, and the rule applies to each.
- Every operation that changes that state is an **owner-thread operation**. The existing synchronous calls
  (`raiseExternal`, `completeHostInvoke`, `failHostInvoke`, `completeHostInvokeIn`, `applyMeshCalls`, `tick` and their
  spellings) keep their signatures and their synchronous outcome, and become owner-thread operations by contract.
- The language enforces confinement where it can. Rust (`!Sync`, `&mut self`) and Swift (non-`Sendable`) already do,
  and keep doing so. Kotlin records the owner when the loop starts and checks it on each owner-thread operation; a
  call from another thread fails with an error naming the inbox. C++ (both engines) checks it in debug builds. Go,
  Python and C11 document it and point to D2.

The alternatives are rejected below. A lock per engine ("monitor") makes the host block on a running macrostep, and a
reentrant one lets a handler's own completion mutate the tree in the middle of the step. Leaving serialisation to the
host is the arrangement measured above to fail.

### D2. One inbox per session tree carries everything that comes from another thread

- Each event loop has one **inbox**: a multi-producer, single-consumer queue. It is the only part of an engine that
  is safe to use from any thread. An input addressed to a session (a host-invoke ending that names a session of the
  tree) is applied by the loop that runs that session: a loop that reaches a child running a loop of its own forwards
  the input to that child's inbox, and a direct owner-thread call that does so answers whether the child's inbox took
  it. A host obtains a handle to it (`inbox()` and its spellings). The handle is
  `Send + Sync` in Rust, `Sendable` in Swift, and documented as thread-safe elsewhere.
- What may be posted is closed and typed. It is the inputs that today have a cross-thread caller:
  - an external event (what `raiseExternal` takes);
  - a host-invoke ending (`HostInvokeEnding`, the struct the shared layer already has, naming the session in the tree);
  - a Mesh delivery for a session (what a router holds today for `applyMeshCalls`).
- The owner drains the inbox at each macrostep boundary, before the external queue is consulted, in the order the
  posts linearised. It applies each input **by the owner-thread operation of the same name**: one body per operation.
  A posted ending and a direct one therefore cannot differ in what they do. An ending posted after its invocation was
  cancelled or restarted is refused by the token check as a direct one is (§scxml-6.4: what a cancelled process sends
  is ignored).
  Amended at step 8: the boundary is not the only drain point. The external queue takes events in the order they
  arrived, so before the owner puts an event of its own on it (a `<send>` to itself, a host-run invocation's
  `done.invoke`), it applies what the inbox holds, and its event joins the queue behind those. Otherwise a post that
  caused the owner's later send is taken after it: W3C test 201 sends BasicHTTP `event1` to itself, the listener's
  thread posts it while the send waits for the answer, and the `timeout` the document sends next must come second.
  The rule holds for every engine. An internal raise does not drain: the internal queue is the running macrostep's
  own, and arrival order is the external queue's.
  Amended at step 9: an event of the owner's own is any event the owner puts on its own external queue: a `<send>`
  to itself, a host-run invocation's `done.invoke` or report, a delayed send or timer released on the owner (`tick`,
  `advance_time` and their spellings), a child the same owner runs reporting to its parent, and a host's direct
  owner-thread raise. An event the owner routes elsewhere (a peer, another session) is not put on its queue and
  does not drain. Each runtime applies its inbox at one chokepoint, the one function its external enqueue goes
  through, by the operation the boundary drain uses. Applying a posted event reaches that function again and pushes
  the event without draining: one drain applies at a time, and a drain asked for inside it applies nothing, since
  the outer one takes what it held in order. A bounded inbox (C11, `no_std` Rust) drains the same way, as an owner
  operation, and the external queue's own bound and refusal do not change. A host's call that hands its event
  straight to the machine rather than queue it (`processEvent` on the C++ engines) is an arrival too: it applies
  what the inbox holds first, and when that applied anything, its event joins the external queue behind it and the
  main event loop takes them in order (on the Interpreter, in auto mode; an interactive host steps the queue
  itself); when it applied nothing, the event is processed directly, as before.
  The chokepoints:
  - the Interpreter: `StateMachine::applyHeldBeforeExternalEnqueue`, which the raiser asks before an external raise
    (`EventRaiserImpl::ForeignEntry`'s `beforeExternalEnqueue`), as do a host-run invocation's `done.invoke` and an
    event handed over inside a running macrostep (step 8);
  - the generated C++ engine: `StaticExecutionEngine::raiseExternal(const EventWithMetadata &)`, just before its
    push onto the external queue, while a run is going (what is posted before a run is kept for it), with
    `drainingInbox_` holding one drain at a time, and `processEvent` draining first as the Interpreter's does
    (`StaticExecutionEngine.h`);
  - Rust: `Engine::enqueue_external` (`engine.rs`), in `std` and `no_std` alike, with the drain's core
    (`inbox/drain.rs`, proved by Verus, ADR 0147 D4) holding one drain at a time. While the
    policy is lent to generated code (`with_policy`), a posted ending for a child session would reach the child that
    code is using, so in `std` it waits in `held_child_endings` and the next drain made with the policy free (the
    macrostep boundary at the latest) applies it first; an ending for the machine's own session is applied at once,
    so its own external queue keeps arrival order;
  - C11: `_raise_external`, the generated machine's only push onto its external queue (`state_machine.c.jinja2`),
    with `draining_inbox`; an interrupt still only posts;
  - Kotlin: `StateMachineEngine.enqueueExternal`, in the blocking and the coroutine mode (whose inbox stays the
    `Channel`), with `drainingInbox`;
  - Go: `Engine.enqueueExternal` (`inbox.go`), while the engine runs, with `drainingInbox`;
  - Python: `Engine._enqueue_external`, while the run goes on, with `_draining_inbox`;
  - Swift: `Engine.enqueueExternal`, with `drainingInbox`; the `Sendable` `EngineInbox` only posts.
  Restoring a saved queue pushes its events back without draining on every runtime: they arrived before anything the
  inbox holds now. The W3C HTTP harnesses of C++ and Kotlin post the listener's event to the inbox, as a host would,
  where they used to raise it on the owner.
  Amended at step 10: the step-9 rule ordered one machine's own external queue, and a tree's sessions shared the
  root's inbox. The root found the session an input names only when it drained, so an ending posted for a child
  session waited in the root's inbox while the parent's `<send>` to that child went through the child's chokepoint,
  which drains the child's own inbox: the ending was taken after a send made later. Rust held such an ending in
  `held_child_endings` until the boundary, and Kotlin's coroutine mode forwarded it to the child's `Channel` after
  the parent's send was already there; both give the same order. The address of a posted input is now resolved
  when it is posted, not when it is drained:
  - Every session has an inbox in front of its external queue (each engine already has one, the root's and a
    child's alike). A tree keeps one owner and one waker: a post to any of its sessions' inboxes wakes the owner.
  - The tree keeps a directory from session id to that session's inbox, safe to read from any thread. The owner
    enters a child in it when the child starts, before the child's first macrostep, and removes it when the child
    ends, after closing the child's inbox; what that inbox holds is applied then, as at the end of a run.
  - An input that names a session (a host-invoke ending, a Mesh delivery for a session) is posted to that session's
    inbox through the tree's handle, which looks the session up. A post naming a session the tree does not hold is
    refused and says so; its outcome is the one the token check gave before, nothing raised.
  - Each session applies its own inbox, at its own macrostep boundary and at its own chokepoint, by its own
    owner-thread operations (D2 as amended at step 9). A child its parent drives whose inbox holds posts is driven at
    the owner's next boundary, by the drive that already reaches the tree's children (`tick_children` and its
    spellings).
  Whatever enters a session's external queue therefore enters in the order its posts linearised against that
  session's own enqueues, for every session of the tree. No posted input is applied inside an engine other than the
  one it names, so none waits for a lent policy: Rust's `held_child_endings` goes, and so does the root's walk of the
  tree for a drained ending. The direct owner-thread call (`endHostInvokeIn` and its spellings) keeps reaching the
  session it names, since it is made between macrosteps, and that session applies the ending through its own
  chokepoint; on the Interpreter, whose doors are taken from any thread, it finds the session through the directory
  instead of walking the tree from the calling thread.
  - Kotlin's coroutine mode: the directory holds each child loop's `Channel`, and the root's forwarding goes.
  - A bounded inbox (C11, `no_std` Rust) is held per session: each child slot the generated code fixes has its own,
    of the capacity the deployment declares for the root (`SCE_MAX_INBOX`). An interrupt posts by the slot's current
    session id, read atomically; an ending that lands in a slot restarted since is refused by the token check, as
    before.
  - Swift posts no input that names a child session (its `HostInvokeEnding` names none, and it has no
    `endHostInvokeIn`), so nothing in it changes; an input of that kind it gains (ADR 0045) takes this route.
  The directories, as step 10 built them:
  - the Interpreter and the generated C++ engine: `TreeSessions` (`core/TreeSessions.h`), one layer for both. The
    generated engine's tree shares it with its invokers and its waker (`SessionTree`, `InboxWaker`), and a cancelled
    child ends its run as every run ends (`endAsCancelled`): its host invocations are cancelled, its inbox is closed
    and applied, and it leaves the directory. On the Interpreter `endHostInvokeIn` asks the directory;
  - Rust: `TreeInboxes` (`inbox.rs`); `held_child_endings` and the lent-policy bookkeeping are gone. A `BoundedInbox`
    answers a post that names a session when it is posted, by the id its engine had when it was attached; `no_std`
    has no child sessions, so its directory holds only the root. The `std` directory opens when a second session
    joins the tree, and a tree of one session keeps none (amended 2026-11-28, "Decided while making a tree of one
    session cost nothing for a directory" below);
  - C11: one directory slot per child slot, holding the session id the slot runs, read under a sequence stamp (rows
    64 and 32) or with interrupts masked (row 0), so a post never waits. C11 never closes an inbox, so a child
    leaves the directory and then what its inbox holds is applied;
  - Kotlin: `SessionTree`, holding each child's engine (in the coroutine mode a child's inbox is its `Channel`); a
    child leaves it when its inbox closes, on every path;
  - Go: `sessionDirectory`, held by `TreeInvokers`; the root enters it when it is made, and `Engine.SetSessionID`
    moves the entry;
  - Python: `TreeInboxes` (`inbox.py`), shared with a child by `share_tree_with`.
  A post naming a session the tree does not hold, which every runtime used to take and then drop at the drain, is now
  refused when it is posted, and the refusal is counted where the runtime counts refusals.
- A post returns whether the inbox took it. A bounded inbox (C11 and `no_std` Rust, whose capacity the deployment
  declares) refuses a post when full and says so; nothing is dropped silently. A hosted runtime's inbox is unbounded.
  Amended 2026-11-24: a bare-metal Rust deployment that declares no inbox has none, as a C11 deployment that declares
  no capacity has none (Open questions). `BoundedInbox`, `Engine::attach_inbox` and the drain of an attached inbox
  are the runtime's `bounded-inbox` feature, which only adds (docs/adr/0053) and which `std` asks for, so the `std`
  profile keeps its inbox and a bare-metal crate that attaches one names the feature. Without it and without `std`,
  an engine keeps no field for an inbox and makes no drain, at a macrostep boundary or before an external enqueue.
  It was present on every target with compare-and-swap of a byte and of a pointer, and a program that never posted
  paid for the drain in each machine's enqueue and in the shared main loop.
  Amended 2026-11-27: a session holds one inbox, never two. The `std` profile has `BoundedInbox` so that a
  bare-metal crate's code compiles and runs in a build that unifies `std` in, and a Rust engine with both used to
  drain its own inbox and then the attached one, so two posts to the two that did not overlap in time could be
  applied out of the order they linearized in (ADR 0147, D1). The engine now holds its inbox as one value of one type
  (`SessionInbox`, `inbox.rs`), of the kind the first of its two doors made: `Engine::inbox` panics on an engine
  a bounded inbox is attached to, and `Engine::attach_inbox` on one whose own inbox was made, as wiring a host
  writes once. The drain's core reaches one inbox per drain (`inbox/drain.rs`, proved by Verus). One sequence that
  both inboxes feed was set aside: it would make the bounded inbox a door into the unbounded channel, which changes
  what a full inbox refuses on a host, or order the two by numbers taken at post, which step 10 rejected.
- A post wakes the owner through a waker the host installs (`wakeWith` and its spellings; a runtime with its own loop,
  such as Kotlin's coroutine mode or the Interpreter's worker, wakes itself). Amended at step 4: Rust's generated
  machines fix their HAL, so `Hal::wake` alone is no waker a host installs. A `std` post calls the HAL's wake and then
  the waker installed with `wake_with`, and a bare-metal deployment names its waking HAL as a parameter of the
  `BoundedInbox` it declares.
- What the inbox holds when a run ends (a top-level final, or the host's stop) is applied then, by the same operations,
  as a direct call would be at that moment: an event joins the external queue of a machine that will not dequeue it and
  is counted as unseen (§scxml-3.13), and an ending finds its invocation over and is refused by the token check. No
  runtime drops a held input. Amended 2026-11-16: what the external queue itself holds when a run reaches its
  top-level final is counted then, in either of Kotlin's modes. Its coroutine mode left it for the host's stop to
  count, so a run that had ended answered none; both modes now count it where the run ends
  (`flushPendingFinalState`). The same round gave the two modes one external-event step (`processNextExternalEvent`)
  after which both complete the macrostep by one body, with the microstep ceiling released only where an event comes
  off the external queue, as on every other engine: the coroutine mode had released it after a scheduled act too, and
  completed no macrostep after a refused delivery. What differs is a post that arrives after the end (decided at
  step 4):
  - A runtime that can close without waiting for a post in flight closes the inbox at the end and refuses later posts:
    C++, Kotlin, Go, Python and Swift.
  - A runtime whose owner cannot wait for a post in flight (a bare-metal owner sharing one core with its posters, at a
    strict priority) never closes: C11 and Rust, whose `std` profile keeps the rule its bare-metal profile needs. A
    later post is taken and applied where the owner next reaches the end of its loop, as the direct call would be then.
    Its outcome is the closing runtimes' outcome; only the post's answer differs, taken rather than refused.
- The C++ implementation is the forge LSCQ (`sce/forge/queue_segmented.h`): a list of the SCQ rings
  `EventQueueBridge.h` wraps, lock-free on both sides like them, and unbounded but for the heap, which a hosted inbox
  must be (amended at step 3: the bounded SCQ alone would have refused a post when full, a refusal no other hosted
  runtime makes). Its segments come from a heap allocator beside the engine (`core/EngineInbox.h`), since the forge
  runtime holds no allocator of its own (SCE_FORGE.md §2.1, C2). C11 uses the same algorithm
  (`queue.h`, `queue_irq.h` for a post from an interrupt). Kotlin's coroutine mode keeps its `Channel` as the inbox and
  widens what it carries. The other runtimes use their standard library's concurrent queue.

The timers of a runtime whose clock is pulled on the owner thread (`tick`, `advance_time`) need no inbox. A timer that
fires on another thread (the generated C++ engine's Mesh deadline, the Interpreter's scheduler thread) posts.

### D3. ARCHITECTURE.md holds the rule once

ARCHITECTURE.md gains "Engine Threading (Single Source of Truth)", stating D1 and D2. Each runtime's own doc comment
says which owner-thread operations it has and what its inbox handle is called, and points there. It does not restate
the rule. A conformance test per runtime drives one tree from one owner while other threads post external events and
host-invoke endings to it, and holds the event order and the invocation table to a single-threaded replay of the same
posts.

### D4. The Interpreter serves every host-declared type through the door the generated engines have

- `StateMachine` gains the registrations the generated engines have: an event processor per type
  (`registerEventProcessor(type, HostSendHandler)`) and an invoker per type (`registerInvoker(type,
  HostInvokeHandler)`), shared by every session of the tree as `TreeInvokers` is (ADR 0045). A type under the reserved
  `sce:` prefix is refused at registration (`SendHelper::isReservedHostType`, held to
  `reserved_type_cases.json`), as everywhere.
- `InvokeHandlerFactory` stops being a closed set. It answers the built-in SCXML processor, then a registered invoker,
  then nothing. Nothing is `error.execution`, as today and as §scxml-6.4.1 requires for a type the platform does not
  serve. The `<send>` processor set widens the same way.
- What a host-served `<send>` and `<invoke>` hand the host is the request `HostProcessor.h` defines, field for field,
  computed by the Interpreter's own evaluation of the element. A request the Interpreter builds and one the generated
  engine builds for the same element are compared in a shared fixture, as the reserved-type and deadline-value rules
  already are.
- Amended 2026-11-16: the BasicHTTP processor's transport is a host door of its own, and it answers whether the
  request was delivered. §scxml-6.2.4: "If it is unable to dispatch the message, the Processor MUST place the error
  error.communication on the internal event queue." A request the transport says it did not deliver (the server
  could not be reached, or refused it with a status outside 2xx) and one made with no transport registered, which
  nothing can dispatch, raise `error.communication` carrying the send id, on every engine. Every engine used to drop
  both unsaid: the harnesses answered a failed POST as a delivery with no reply, and the document waited for an answer
  that was never coming. A delivered request whose reply names no event raises nothing. How each language says it:
  - Rust: the callback returns `HttpSendOutcome`, `Result<Option<HttpSendResponse>, HttpSendFailure>`;
  - Go: the callback returns `(*HttpSendResponse, error)`;
  - Python and Kotlin: the callback raises or throws `HttpSendFailure`, and any other exception propagates;
  - Swift: the callback throws, and whatever it throws means not delivered, since the send site cannot rethrow;
  - the generated C++ engine: the callback returns `HttpSendOutcome` (`Delivered()` or `Undelivered(reason)`);
  - C11: the machine posts through the platform's `sce/http_client.h`, and a request it could not post, or one
    answered outside 2xx, is the failure;
  - the Interpreter: `HttpEventTarget`'s `NETWORK_ERROR` and `TIMEOUT` join the missing target as error.communication,
    read for a send made at once and for a delayed one by one function (`sce/src/events/UndeliveredSendReport.h`).

### D5. The bookkeeping of a running host invocation is written once, in the shared layer

The started table, the token, the record made before the handler is asked, the refusal, the immediate completion, the
deadline, the one ending, and what a save writes of a running invocation move out of `StaticExecutionEngine.h` into a
host-invoke ledger in `sce/include/core/`. Both C++ engines call it. The ledger does not own a clock. It asks its
engine's scheduler, through a narrow interface, to arm or drop a deadline. The generated engine's behaviour does not
change: the move is a refactor first, judged by the existing AOT host-invoke and save/restore tests unchanged.

### D6. A Mesh request on the Interpreter is a row of that door

On the Interpreter, `<invoke type="sce:mesh-rpc">` is served by the invoker the host's router registers through a
dedicated call (`registerMeshRpcInvoker`, the name the Kotlin runtime uses), as on the five backends of §19. It is not a
mechanism of its own. The request the router receives has the shape §19 gives: `_mesh_event` and `_mesh_deadline_ms`
as the first params, and the target as `src` or the evaluated `srcexpr`. The same shared fixture holds it to the
generated backends' lowering (`host_processor_analyzer::lower_mesh`). The deadline stays the router's. With no router
registered, the request raises `error.execution`, which is the §9.5 degradation, unchanged.

The Interpreter's Mesh send keeps the route it has (the target factory under the Mesh scheme, `IChildMeshRouter` for a
child). §1 and §19 of SCE_MESH.md are corrected to say so.

### D7. The lowering stops refusing what the Interpreter now serves

`sce-codegen lower` lets a host-run `<invoke>` and a Mesh request through, lowering their `<param>` and `namelist`
expressions as it lowers a `<send>`'s. The `sce-static` scenarios that use a host-run invocation
(`tests/host_features/scenarios/static_host_{clock,http,kv,notify}.json`) join the Interpreter replay, with the
standard host (`StandardHost.h`) registered on the Interpreter as it is on the generated engine. The bounded-string
`namelist` refusal stays, since it is about what the Interpreter cannot carry, not about the door.

Amended at step 7. The lowering also rewrites a host-run invoke's `srcexpr` and `<content expr>` and a Mesh
request's `srcexpr` in place, to the strings they compute, because the Interpreter evaluates each of them itself.
The replay found two places where the step-6 door did not yet match the generated engine, and both are fixed in the
engine, not in the scenarios:
- A request typed by `sce:request` promised its host the whole record, so on the generated engine a field whose
  value cannot be made starts nothing. The Interpreter did not keep `sce:request`, so it reported the failed field,
  left it out and still started the invocation. Its parser now keeps the attribute, and both engines refuse at the
  same `<param>`s, which one shared predicate names (`typedRequestRequiresParam`, `core/TypedHostInvokeRequest.h`).
- The Interpreter's deadline adapter read the ledger's moment off the steady clock and turned it into a delay with
  a second read of that clock, while the scheduler in MANUAL mode fires by its logical clock. A deadline is now a
  moment of the scheduler's own clock (`IEventScheduler::now`), which the ledger and the adapter both read.

### D8. The Interpreter's own threading becomes the rule's

The Interpreter's scheduler thread posts to the inbox instead of entering under `processEventMutex_`. The thread that
runs the macrosteps is the owner. When nothing enters the Interpreter except through its owner and its inbox, the
mutex is removed. This is the last step, after the Interpreter's existing W3C and integration suites have run on the
inbox, because it changes the engine every other test depends on.

Amended at step 8. The Interpreter differs from every other engine in one way the rule had not named: no thread
loops on it. A host calls `start` and then may only wait, and the scheduler delivers on threads of its own, so
between two macrosteps no thread is its owner, and a post nobody applies would never be applied. The rule is held
there as follows (`StateMachine.h`, `StateMachine.cpp`):
- **The owner is the thread running the macrosteps, for as long as it runs them.** It is recorded in the inbox
  (`claimOwner`, `releaseOwner`, and `ownedHere`, which this step adds to `core/EngineInbox.h`). A call that finds
  no thread running the machine claims it and runs its macrostep and the main event loop after it, a drive, and
  releases it when the loop is done; the loop drains the inbox at each macrostep boundary, before the external
  queue is consulted.
- **A post wakes the machine by running it.** This is the D2 "runtime with its own loop wakes itself" for an engine
  whose loop has no thread: a thread that posts and then finds the machine free drives it, and a thread that ends
  its drive releases the machine and then drives what was posted meanwhile. The four accesses of that handover, a
  post's count and its claim, a release and its read of the count, are sequentially consistent operations of the
  inbox, which makes one of the two see the other, so no post is left unapplied. No standalone fence makes the
  order: ThreadSanitizer, which runs the C++ suites across threads, models atomic operations and not fences.
- **The inbox is the engine's own, and every door is safe from any thread.** `processEvent` and the raiser's
  dispatch, `completeHostInvoke`, `failHostInvoke` and `endHostInvokeIn` (whose session takes the ending through
  its own door, D2), and a deadline the scheduler fires are each taken inside the macrostep the calling thread runs,
  as a drive of the calling thread, or as a post. So the Interpreter hands a host no inbox handle and has no
  owner-thread refusal: no call a host makes can be made from the wrong thread. A posted call answers what a post
  answers (`processEvent` a result that says it was posted, an ending whether the inbox took it); the owner-only
  steps (`runMainEventLoop`, the drain) check the owner in debug builds.
- **A raise from another thread is a post.** The raiser (`EventRaiserImpl`) holds the Interpreter's queues and is
  thread-safe, and a raise it would queue while another thread runs the machine (a delayed `<send>`, a child's
  report or completion, a Mesh router's or an HTTP listener's delivery, a host-served send's reply) used to land on
  the queue the running macrostep was reading. The machine installs its inbox on its raiser
  (`EventRaiserImpl::ForeignEntry`), and such a raise is posted.
- **A call that finds posts still held applies them first.** A thread's earlier call may have been posted and its
  next one find the machine free; that call drains the inbox before its own input, and in auto mode its event joins
  the queue behind what it drained, so no thread sees its inputs taken out of order.
- **The owner applies held posts before its own external events** (the D2 drain bullet as amended at step 8). The
  raiser asks the machine before it puts an external event on the queue (`EventRaiserImpl::ForeignEntry`'s
  `beforeExternalEnqueue`), and a host-run invocation's `done.invoke` and an event handed over inside a running
  macrostep do the same; the machine drains when the calling thread runs it. One drain applies at a time, so applying
  a post that reaches the raiser again does not drain inside the drain.
- **`start`, `stop` and the destructor wait.** They cannot be posted, and each must have happened when it returns,
  so a drive another thread is running is waited for. They are the only waits left; no input waits for a macrostep.
- **Clock.** In MANUAL mode `advanceTime` releases what came due on the calling thread, and that thread is the
  owner of each delivery it makes: a drive of its own when no thread runs the machine, inside the drive when called
  from one, a post only when another thread runs it. The clock is pulled on the owner, as D2's timers rule says.

What closes with the run is the generated engine's: the inbox closes at `stop` and at a top-level final, after
what it holds is applied as a direct call would be then (an event counted as unseen, an ending refused by the token
check, since the exit cancelled its invocation), and a later post is refused and counted.

## Consequences

- A host on any runtime ends a host invocation, posts an event or delivers a Mesh call from any thread by one handle,
  and cannot corrupt an engine by doing so. The defect class measured in Kotlin and the generated C++ engine is closed
  by construction rather than by a lock added where it was found.
- The Interpreter runs every document a generated backend runs with a host-run invocation or a Mesh request, given the
  same host registrations. The dev tools built on it (the visualizer, the scenario replay) stop refusing them.
- One copy of the host-invoke lifecycle in C++ instead of two. The Go, C11 and Python copies stay per language,
  because they are different languages; they are held to the shared fixtures.
- Each runtime gains one public type (the inbox handle) and one documented rule. The existing synchronous calls keep
  their signatures. A host that called them from the owner thread changes nothing. A host that called them from another
  thread was already wrong and now gets an error (Kotlin, debug C++) or a compile error (Rust, Swift, already).
- Cost: every runtime is touched, the Interpreter most, and D8 changes the Interpreter's concurrency model.

## Alternatives rejected

- **A lock per engine.** Correct for mutual exclusion but not for run-to-completion: a host thread blocks for a whole
  macrostep, and a handler that completes from inside the step either deadlocks (non-reentrant lock) or mutates the
  tree mid-step (reentrant lock). Kotlin's `macrostepLock` is this alternative, partly applied, and the unguarded
  ending beside it is how partial application fails.
- **Documenting that the host must serialise.** Today's Go, Python and C11 contract. It asks every host to rebuild the
  same queue, and SCE's own code (the C++ Mesh deadline) does not obey it.
- **A host door for the Interpreter of its own.** A second copy of the lifecycle that D5 makes shared, against Zero
  Duplication.
- **A Mesh route for the Interpreter of its own.** §19 already made a Mesh request a host-served invoke. A second
  mechanism would be a second meaning of the same element.
- **Keeping the Interpreter's refusals.** Leaves the one engine the dev tools run unable to run documents the
  generated engines accept, which the lowering of §2.15 set out to end.
- **A processor of the tree that owns every session's external queue and invocation table** (considered at step 10,
  and recommended first). One function would admit every input of the tree. But a session's queue is typed by its
  own document on Rust, the generated C++ engine and C11, so one owner of every queue either erases those types or
  reaches each queue through the running engine that holds it, inside the parent's macrostep. The second is the
  reentrancy Rust's `held_child_endings` was there to avoid.
- **Draining the root's inbox at a child's chokepoint** (step 10). It orders the child's queue, but the root's inbox
  also holds inputs for the parent and for other sessions, and applying them from inside the child runs them inside
  the parent's macrostep, while its policy is lent.
- **A sequence number taken at post and merged at dequeue** (step 10). A poster can take its number and be preempted
  before it pushes, so the owner may take a later number first, or must wait for one that may never arrive. The order
  is fixed by the push, and an inbox per session makes that push the order of the session's queue.

## Order of work

1. This ADR, and ARCHITECTURE.md "Engine Threading" (D1-D3). Documentation only.
2. Kotlin: owner check and inbox, with host-invoke endings and external events through it (D1, D2). This is the
   measured defect, so it is repaid first, with a JVM test that ends invocations from other threads during macrosteps.
3. The generated C++ engine: inbox on the SCQ queue, the Mesh deadline posted instead of raised, debug owner check.
4. Rust, Swift, Go, Python, C11: inbox handle and the per-runtime conformance test of D3. Rust and Swift change no
   existing signature.
5. The host-invoke ledger in `sce/include/core/` (D5), as a refactor of the generated engine with its tests unchanged.
6. The Interpreter's processor door for sends and invokes on the ledger, and the Mesh request row (D4, D6), with the
   shared request fixture.
7. The lowering (D7) and the `sce-static` host scenarios on the Interpreter replay.
8. The Interpreter's threading (D8), and SCE_MESH.md §1 and §19.
9. Done (2026-11-05). Owed by the D2 drain bullet as amended at step 8: the generated runtimes (C++, Rust, Kotlin,
   Go, Python, C11, Swift) drained only at the macrostep boundary, so an owner's own external event could overtake a
   post that arrived before it. Each applies what its inbox holds before it puts an event of its own on the external
   queue, at one chokepoint (D2 as amended at step 9), with a test of the W3C 201 shape. The generated C++ engine's
   W3C HTTP harness worked around exactly this by raising the listener's event on the owner instead of posting it
   (`tests/w3c/aot_tests/HttpAotTest.h`); it now posts it, natively from the listener's thread and under WASM from
   the owner inside the send.
10. Done (2026-11-05). Owed by D2 as amended at step 10, in this order:
    1. This amendment, and ARCHITECTURE.md "Engine Threading" item 3. Documentation only.
    2. A test in each runtime's inbox conformance test, on `static_invoke_ending_order.scxml` (the shared scenario
       set has no inbox scenario, and `static_invoke_tree.scxml` gives the host no point inside the parent's
       macrostep): with `worker`'s `clock` invocation started, the parent takes `ask`, whose host action
       `beforeQuestion` posts an ending for `clock` naming `worker`, and then sends `question` to `worker` in that
       macrostep. The parent must take `stamped` (sent on `done.invoke.clock`) before `answer` (sent on
       `question`). It fails on every runtime that posts an input naming a child session, before that runtime's
       change; Swift posts none.
    3. The runtimes, one commit each: the Interpreter, the generated C++ engine, Rust (`std` and `no_std`), C11,
       Kotlin (both modes), Go, Python. Each removes what the amendment makes unused in it (Rust's
       `held_child_endings`, the root's walk of the tree for a drained ending, Kotlin's forwarding).

Each step lands with its tests and is pushed under the repository's push rule. A step that finds the rule wrong for a
runtime stops and amends this ADR rather than working around it.

## Decided while making a tree of one session cost nothing for a directory

Measured on 2026-11-28: a release C-ABI library built from documents that start no child session, and whose host
never posts an input naming a session, was about 2.2 KB larger once the root's inbox entered its tree's directory
(D2 as amended at step 10, as Rust built it on 2026-11-27). Every engine's drop of its own inbox looked the inbox up in
the directory to leave it, which linked the directory's lookup, its removal and the hashing of a session id into
every machine. The directory is read by one kind of post alone, one that names a session other than the one whose
handle it goes through, and such a post finds a session only in a tree of more than one. Each decision below makes a
tree of one session pay nothing for the directory, by the zero-overhead principle ADR 0116 followed for a person
(Stroustrup, *The Design and Evolution of C++*, 1994, section 4.5: what you do not use, you do not pay for). It is
the Rust `std` profile's; what a post is answered does not change on any runtime.

1. **Whether a tree needs a directory is the tree's, not a machine's.** A tree holds a second session when a parent
   hands it to a child it starts or resumes (`EngineState::share_tree_inboxes_with`, which the generated code of a
   document with an `<invoke type="scxml">` calls, as does a host that builds a tree by hand), or when a host has a
   session join it (`Engine::adopt_tree_inboxes`). A child's document cannot tell that it is a child: its machine is
   generated from its own document, alone, and its parent names it by its module. A type per machine, as
   `StatePolicy::Principal` is (ADR 0116), would have to name the directory for every machine that may be invoked,
   which is every machine; a Cargo feature is unified over a build (the Cargo Book, "Features", feature
   unification), so one document with a child would make every machine beside it pay. Neither makes a tree of one
   session cost nothing, so neither is used.
2. **The directory opens when a second session joins the tree, and never before.** `TreeInboxes` holds it as a trait
   object in a cell that stays empty until `share_tree_inboxes_with` or a join opens it. The session that opens it
   is entered then, if it has made its inbox, and every inbox made in the tree or joining it later is entered when
   it is. The code that enters, looks up and removes a session is reached only through the object made there, so a
   program that never hands a tree on links none of it: rustc puts each function in a section of its own and asks the
   linker to drop the sections nothing reaches. A tree of one session answers a post that names another session as
   its directory would, refused as naming a session the tree does not hold (`InboxRefusal::UnknownSession`), and one
   that names its own session is taken as before. Nor does it make a hash map, so making an engine no longer draws
   the hash map's random keys.
3. **The directory names an inbox without holding it, so an inbox has no drop of its own.** The directory held each
   inbox and each inbox held its tree, so an inbox left the directory in its drop in order to be freed. The directory
   now holds a weak reference: an inbox is freed with its engine and its last handle, whether it left or not. A post
   through the directory naming a session whose engine is gone finds nothing to upgrade, or finds the owner's half of
   the channel gone, and is refused as naming a session the tree does not hold, as it was when the drop removed the
   inbox. The engine's drop of its inbox drops the inbox's two fields and reaches no tree.

What a tree of more than one session does is D2 as amended at step 10, unchanged. ADR 0147's history test
(`backends/rust/generator-judged/tests/judged/an_inbox_history_of_every_run_is_linearizable_to_its_promise.rs`) runs a tree of two
sessions, whose directory opens when the root hands its tree to the child, before either runs and before any post, so
it holds what `docs/formal/EngineInbox.tla` assumes of `directory`: it starts as both sessions, a session leaves it
when its run ends (`Engine::leave_tree_inboxes`), and a post through it naming a session it does not hold, ended or
never held, is refused as unknown. The model has no tree of one session and no engine that is gone without its run
ending; the first is answered as its directory would answer it, and the second as a session that left.

## Open questions

- Decided in step 4 (the owner, 2026-11-04): the owner of a tree whose host never runs a loop of its own (a C11
  machine driven from a superloop and an interrupt) is the superloop, and the interrupt posts. C11's inbox is bounded
  and its capacity is declared per deployment (`-DSCE_MAX_INBOX=N`, the override every C11 bound takes), with the
  queue's row (`queue.h`'s SCQ, or `queue_irq.h` on a target with no read-modify-write atomic) chosen by the atomics
  the deployment states. A deployment that declares no capacity has no inbox and declares no post.
- Whether a Mesh router's held calls become inbox posts in step 3 and 4, retiring `takeCalls`, or keep the pull they
  have and only gain the thread-safety requirement in writing. The first is the rule applied fully. It is decided when
  step 3 measures the C++ router.
