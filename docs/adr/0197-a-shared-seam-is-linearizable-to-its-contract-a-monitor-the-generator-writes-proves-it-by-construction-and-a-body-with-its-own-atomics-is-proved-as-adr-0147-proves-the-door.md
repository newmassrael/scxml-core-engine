# ADR 0197 — A shared seam is linearizable to its contract: a monitor the generator writes proves it by construction, and a body with its own atomics is proved as ADR 0147 proves the door

- Status: Accepted (2026-12-07) by the main session under the owner's standing rule for what no record has decided,
  given that day: "결정 안되어있는건 비용 무시하고 가장 장기적으로 올바른 궁극적인 구조로, 학술적으로 교과서적이게
  결정해" (what is undecided, decide by the most long-term correct, ultimate structure, textbook in its academic
  foundations, cost ignored).
- Date: 2026-12-07
- Amended by: ADR 0241 (2026-12-21, accepted, not yet built), in order step 4: the history checker judges histories
  against any sequential specification module, not only a seam's contract module (D7 there).
- Amends ADR 0170, which gains the line "Amended by: ADR 0197":
  - D5 clause 5: a shared seam is no longer only refused and listed; it is declared (D1) and judged against its
    contract module by linearizability (D2 to D4). Clause 5 stays the rule for a body of a seam that declares no
    sharing, and for the sequential body of the monitor form (D3);
  - D6's unjudged premises: "every shared seam" gives way to the premises D5 here lists;
  - D7's second bullet ("Shared seams: D5 clause 5"): the consumer's case 6 is this record's first shared seam (D5);
  - item 6 of the amendment in order step 4 ("Clause 5 in C11 is a premise"): the premise is kept for a C11 body of an
    unshared seam that no placement and no machine of a deployment covers (D1), and leaves every other.
- Depends on: ADR 0170 (D1 to D6, and its amendment of 2026-12-07, whose stated frame the contract module carries into
  every check here), ADR 0169 (D10, D12's `<sce:returns within>` and its timeout, D13), ADR 0147 (D3's history and
  its search, D4's sequential core, D5's memory-model lane), ADR 0111 D4 and ADR 0157 D3 (the deployment's critical
  section and the locked ring's lock), ADR 0190 (trace validation), ADR 0111 D5 (the drive).
- Related: ADR 0156 D8 (a seam's contract module in a machine's composition), ADR 0110 D2 (the C11 seams a deployment
  defines), ADR 0178 (the simulation host, which drives a linearizable object at its linearization points, D5 there),
  ADR 0084 (the door), SCE Protocol-Synthesis RFC §synth-5-P (a queue's placement and its refusals for an interrupt).
- Requested by: ADR 0170 D5 clause 5, which leaves a shared seam to "a record of its own", and the consumer's case 6
  of ADR 0170 (its lending operations shared with another context).

## Context

ADR 0170 proves a seam's body against its contract by Hoare's two obligations, and its D5 condition makes the bounded
harness a complete proof. Both are about one context: the induction of D3 runs over a sequence of operations, each
starting from the state the one before left. A seam called from two contexts at once (two threads, a thread and an
interrupt) has no such sequence unless something makes one. Read from the tree on 2026-12-07:

- **A shared seam is refused or assumed.** In Rust, clause 5 refuses `unsafe impl Sync` and `Send` for a body
  (item 8 of the amendment of order step 3); a body's operations take `&mut self`, so safe Rust calls one from one
  context at a time, and a host that shares one writes a lock of its own around it, which nothing reads. In C11, every
  body the rule admits is listed as "admitted as called from one context at a time" (item 6 of the amendment in order
  step 4). `sce-codegen formal seams` lists every shared seam as an unjudged premise (D6).
- **The tree already has the parts of a monitor.** The deployment's critical section, `_sce_critical_enter` and
  `_sce_critical_exit` in C11 and the `critical-section` crate in Rust, declared exactly when a `shared` pool needs
  it (ADR 0111 D4); the locked ring of ADR 0157 D3, whose operations run under `std::sync::Mutex` with `std`, the
  `critical-section` crate without it, and the deployment's pair in C11, and which is refused in an interrupt handler
  where its lock waits; and a deployment's placement of a queue's participants (`queues.<q>.placement`, each a
  `context`, `thread` or `isr`, and its `cores`, `sce-build/src/mesh/deploy.rs`), which decides the refusals a
  document cannot (`queue/progress-insufficient-for-isr`, `queue/alloc-in-isr`).
- **The tree already judges concurrent objects.** Three history checkers (`check-queue-history`,
  `check-broadcast-history`, `check-inbox-history`) share one search and one report
  (`sce-build/src/history_common.rs`, `judge_history_files`); ADR 0147 proves the door's sequential core by Verus
  and judges its atomics by GenMC and loom; ADR 0190 validates an observed run against a model by TLC.
- **The consumer's case 6.** A network driver's lending operations (`sce:std/link/link_lend`, ADR 0170 order step 5)
  are called by the drive, which takes a slot and hands it to the stack, and by the interrupt that reports a send done,
  which returns it.

### Prior art

- **Linearizability** (Herlihy and Wing, "Linearizability: a correctness condition for concurrent objects", TOPLAS
  12(3), 1990). A concurrent object is correct when every history it produces has a total order of its operations,
  consistent with their real-time order, that is a run of its sequential specification. The property is local: a
  history of several objects is linearizable when each object's subhistory is, so each object is judged alone and a
  system of them composes. Linearizability is the observational refinement of the sequential specification: no client
  tells the object from one that runs each operation atomically (Filipovic, O'Hearn, Rinetzky and Yang, "Abstraction
  for concurrent objects", TCS 411, 2010).
- **Monitors** (Brinch Hansen, "Operating System Principles", 1973; Hoare, "Monitors: an operating system structuring
  concept", CACM 17(10), 1974). An object whose every operation runs under one mutual exclusion. Each operation takes
  effect at a point inside its critical section, so a monitor over a correct sequential object is linearizable by
  construction (Herlihy and Shavit, "The Art of Multiprocessor Programming", chapter 3).
- **Deadlock and blocking.** Locks taken in one fixed order cannot deadlock (Havender, "Avoiding deadlock in
  multitasking systems", IBM Systems Journal 7(2), 1968). On one processor, a section that raises the priority to the
  ceiling of the contexts that use it blocks a context at most once, for one section, and cannot deadlock (Sha,
  Rajkumar and Lehoczky, "Priority inheritance protocols", IEEE TC 39(9), 1990; Baker, "Stack-based scheduling of
  realtime processes", Real-Time Systems 3, 1991).
- **Checking a history.** Wing and Gong's search ("Testing and verifying concurrent objects", JPDC 17, 1993), made
  practical by memoising the set of operations placed and the specification's state (Lowe, "Testing for
  linearizability", CCPE 29(4), 2017): the search ADR 0147 D3 runs. Trace validation of an implementation's run
  against a TLA+ specification by TLC (Cirstea, Kuppe, Loillier and Merz, SEFM 2024): ADR 0190's method.
- **A bounded client, exhaustively.** Line-Up (Burckhardt, Dern, Musuvathi and Tan, PLDI 2010) computes the outcomes
  of a small test under every sequential order, then checks every concurrent execution of the test against them.
- **Weak memory.** RC11 (Lahav, Vafeiadis, Kang, Hur and Dreyer, PLDI 2017) and GenMC, which explores every execution
  of a bounded program that RC11 allows (Kokologiannakis, Raad and Vafeiadis, PLDI 2019). What a library's correctness
  means under weak memory (Raad, Doko, Rozic, Lahav and Vafeiadis, POPL 2019). Program logics for C11 atomics in Iris
  (Dang, Jourdan, Kaiser and Dreyer, "RustBelt meets relaxed memory", POPL 2020; Dang et al., "Compass", PLDI 2022).
- **Proving a concurrent Rust body.** Verus (Lattuada et al., OOPSLA 2023) with tokenized state machines, VerusSync
  (Hance et al., "Sharding the state machine", OSDI 2023): the shared state is a ghost state machine split into tokens,
  each atomic holds an invariant over its tokens, and an operation's step of the machine happens at one atomic
  instruction, its linearization point. Safe Rust's `&mut` is exclusive (Jung, Jourdan, Krebbers and Dreyer,
  "RustBelt", POPL 2018).

## Decision

### D1. Sharing is declared by the seam and placed by the deployment

- **The seam declares the kinds of context its contract admits at once.** A seam document holds at most one
  `<sce:shared>`, a child of its root:

  ```xml
  <sce:shared form="monitor">
    <sce:context kind="thread"/>
    <sce:context kind="isr"/>
  </sce:shared>
  ```

  `form` is `monitor` (D3, the default when absent) or `concurrent` (D4); each `<sce:context kind>` is `thread` or
  `isr`, the words of a deployment's placement (`ExecutionContext`), so one word names one kind of context in a
  document and in a deployment. A seam with no `<sce:shared>` admits one context at a time.
- **Why the seam, and why not the priorities.** A seam is declared once for every place that names it (ADR 0170 D1),
  and whether it may be called from several contexts at once is a term of its contract: the form decides the interface
  the generator writes (D3, D4), and an interrupt among the kinds decides which exclusions are admitted (D3). Which
  contexts call it in a deployment, on which cores and at which priorities, is a fact of one deployment on one target
  (an interrupt's priority is numbered as the target numbers it), so it is the deployment's, written as a queue's
  participants are:

  ```yaml
  seams:
    link_lend:
      placement:
        callers:
          - context: thread
            cores: [0]
          - context: isr
            cores: [0]
            priority: 5
  ```

  A caller is a `SidePlacement` with `priority`, which an `isr` caller states and a `thread` caller does not. The key
  is the seam's name (its document's).
- **What the generator sees, and refuses.** It reads the placements of a deployment and the statecharts it runs: each
  machine calls the seams it imports (item 1 of the amendment of ADR 0170's order step 6) from the context that holds
  its drive (ADR 0111 D5), so two machines of one deployment that hold two drives and import one seam call it from two
  contexts. Refused where the deployment is read, as a queue's placement is (stage `generate`, family `seam/`, spec
  `ADR 0197 D1`):
  - `seam/not-shared`: a seam called from two contexts, by its placement or by its machines, that declares no
    `<sce:shared>`;
  - `seam/context-not-admitted`: a placement whose context the seam's `<sce:shared>` does not name;
  - D3 and D5 add the refusals of an exclusion that waits in an interrupt and of an object the seam shares with a
    context outside it.
- **What it cannot see** is a host's call from a thread or an interrupt that no placement and no machine names. Where a
  deployment gives a seam no placement, "called as its machines call it" is an unjudged premise of that seam (D5). In
  Rust that premise is narrow: an unshared body's operations take `&mut self`, so safe Rust calls it from one context
  at a time, and only a lock the host writes can share it (RustBelt); declaring the seam shared is how such sharing is
  judged instead of trusted. In C11 nothing holds a body to one context, so ADR 0170's premise of item 6 of the
  amendment in order step 4 stays for a C11 body of an unshared seam that no placement covers.
- **Refused on the document** (stage `validation`, exit 3, spec `ADR 0197 D1`): `validation/seam-shared`, a
  `<sce:shared>` with a form other than `monitor` and `concurrent`, with no `<sce:context>`, with a kind other than
  `thread` and `isr` or one named twice, or given twice; and `validation/seam-shared-within` (D3).
- **A pure seam** (item 1 of the amendment in ADR 0170's order step 7) may be declared shared and needs no exclusion:
  each operation is a function of its arguments and reads nothing another context writes, so it linearizes at any
  point between its call and its return. Its interface is the sequential one, called directly from every context.

### D2. The sequential specification is the contract module, unchanged

- The specification a shared seam is linearizable to is its contract module (ADR 0170 D4), `<Seam>.tla`, with its
  stated frame (the amendment of ADR 0170 of 2026-12-07). A history of the seam is correct when some total order of
  its operations, consistent with their real-time order, is a behaviour of the module whose actions carry the
  history's arguments and results, the abstract state hidden (Herlihy and Wing 1990). What the module leaves open (a
  listed field no postcondition constrains, a result the postcondition admits among several) a linearization may
  choose.
- **The init is not shared.** It runs once, in one context, before the seam is handed to any other; the shared form is
  made from the state the init returns.
- **Locality.** Each shared seam is judged alone, and a deployment of several is linearizable to the product of their
  contract modules (Herlihy and Wing's locality). So ADR 0156 D8's composition keeps one atomic action per call of a
  seam, as it does for an unshared one, and the simulation host drives a shared seam's operations as actors at their
  linearization points, as ADR 0178 D5 drives the door.

### D3. The monitor form, the default: linearizable by construction

- **The generator writes the shared form.** Rust: `<Seam>Shared<T, W, L>`, which holds the body `T` and its world `W`
  under a lock `L`, has one method of `&self` per operation that takes the lock, calls the body's operation on its
  world and gives the lock back, and is `Sync` where `T` and `W` are `Send`. Each context holds a handle to it that
  implements the checked caller's trait (`<Seam>Calls`, item 7 of the amendment of ADR 0170's order step 6), so a
  machine calls a shared seam as it calls any. C11: `<seam>_shared_<operation>`, which calls `<seam>_<operation>`
  between `_sce_critical_enter()` and `_sce_critical_exit()`. No body writes a lock, and no person writes the form.
- **The lock is the one the tree has.** The exclusion of a shared seam is the exclusion of a `shared` pool (ADR 0111
  D4) and of the locked ring (ADR 0157 D3): Rust, a `std::sync::Mutex` per shared seam under `std` and the
  `critical-section` crate's section (`critical_section::Mutex`) without it, whose implementation the target gives;
  C11, the deployment's `_sce_critical_enter` and `_sce_critical_exit`, declared exactly when a shared seam, a
  `shared` pool or a locked ring is generated. It is a seam of the platform, and its mutual exclusion is a premise of
  each platform the judge lists (D5): a mutex on a hosted target; interrupts masked on one core; a spin lock taken with
  interrupts masked on several.
- **The body is the sequential body.** It is judged by ADR 0170 D3 to D5 as it is, clause 5 included: it holds no lock,
  cell or atomic, and the form that holds them is generated.
- **Why it is linearizable.** The lock admits one context at a time, and each operation runs whole between taking it
  and giving it back. Take each operation's linearization point at the moment it gives the lock back: the order of
  those points is a total order consistent with real time, since each lies between its operation's call and return,
  and in that order each operation runs alone on the state the one before left. That order is a run of the body, and
  the body refines the contract module by ADR 0170 D3's induction, so every history of the shared form is
  linearizable to the contract module (Hoare 1974; Herlihy and Shavit, chapter 3). The premise is the lock's mutual
  exclusion, named per platform.
- **Every wait is bounded, and what bounds it is stated.** A context holds the lock for one operation, whose loops
  have constant bounds (ADR 0170 D5 clause 2) and whose world calls answer within the time the world takes. The
  operation's `<sce:returns within>` states that time (ADR 0169 D12), and a seam shared in the monitor form declares
  it on every operation, refused otherwise as `validation/seam-shared-within` (a pure seam, which holds no lock, is
  not). A context then waits for the lock at
  most once, for the longest `within` of the operations that share its exclusion, on one core under a ceiling (Baker
  1991), and at most once per other context ahead of it under a lock that serves in order. That the world answers in
  time is a premise of the world (ADR 0170 D7, which leaves the world's answer unstated), named for each shared seam.
  The checked caller measures `within` from the call, so the wait for the lock counts, and a late result is
  `error.seam.timeout`, an outcome the model holds for every call (ADR 0169 D12): no property rests on the wait
  being short.
- **The ceiling.** Where the platform's section masks interrupts by level (one core), the level it must mask is the
  deployment's ceiling: the most urgent priority among the `isr` callers the deployment places on its shared seams,
  which the generator writes as one constant of the deployment for the section to read (`SCE_CRITICAL_CEILING` in
  C11). The same section serves the deployment's `shared` pools and locked rings, whose interrupts no placement gives a
  priority, so that it masks their levels too is the platform's premise (D5). A section that masks every interrupt
  meets both as it is, and is what the tree's hosts give today.
- **An exclusion that waits is refused in an interrupt.** A seam in the monitor form placed on an `isr` caller where
  the lane's exclusion is a lock that waits (`std::sync::Mutex`; a hosted C11 section) is refused as
  `seam/lock-waits-in-isr`: an interrupt that preempts the holder on its own core waits for a context that cannot run
  until it returns. ADR 0157 D3 refuses its locked ring there for the same reason.
- **Re-entry.** A world call that calls back into the seam it serves would take the lock it is under.
  - Where the generator sees one, it is refused: a seam below that reaches the seam above it is a cycle of the seam
    graph, refused as `validation/seam-below-cycle` (item 2 of the amendment for the first seam written above
    another). A world's upcall, an operation of the seam the world invokes (a completion), is a call of its own
    context and never one made inside a world call; the simulation host offers it as a step of its own (ADR 0178 D6).
  - Through the deployment's adapter, below the seam, it cannot see one: "no world call of a shared seam calls back
    into it" is a premise of the adapter (D5). The shared form stops a re-entry it can detect rather than run an
    operation inside another: Rust under `std` records the thread that holds the lock beside it and panics on a call
    from that thread; Rust without `std` holds the body in a `RefCell` under the section, whose second borrow panics;
    C11 keeps a word inside the section, set while an operation runs, and a call that finds it set stops as a failed
    assertion does. A C11 section that does not nest (a hosted mutex) deadlocks before the word is read, which is why
    the premise is named and not only checked.
  - "No world call of a shared seam waits for a context its section excludes" is a premise too: a transmit that waits
    for the completion interrupt the section masks never returns.
- **Two shared seams, one order.** A shared seam above calls the shared seams below it inside its section. Where the
  exclusion is the deployment's one section (C11, and Rust without `std`), the seam above holds it once and its calls
  below reach the bodies below directly, not their shared forms, since the section it holds already excludes every
  context that could call them; so no section is entered twice. Where each shared seam has a
  lock of its own (Rust with `std`), the locks are taken in the order of the seam graph, a seam above before the seams
  below it. The graph is acyclic (`validation/seam-below-cycle`), so this is one fixed order on every path, and no two
  contexts wait for each other (Havender 1968). A second order would need a cycle, which is refused; no other refusal
  is needed.

### D4. The concurrent form, for a body with its own synchronisation

A seam declared `<sce:shared form="concurrent">` has a body that synchronises itself, with atomics and no lock around
it, as the door of ADR 0084 does. Its interface takes `&self` in every operation (Rust) and its body type is `Sync`;
ADR 0170 D5's clauses 1 and 5 apply to its sequential core alone (a). It is judged as ADR 0147 judges the door,
generalised from the inbox to any contract:

- **(a) The sequential core.** The body's decisions are taken out into a value with a transition function, as ADR 0147
  D4 takes the drain's out of the inbox: the core holds the state and decides, and the shell holds the atomics and
  moves values. The core is a sequential body of the same seam, proved against the contract module by ADR 0170 D3 to
  D5 unchanged. Proves: each step of the core refines an action of the contract, for every length of run (D3's
  induction), within nothing.
- **(b) Rust: Verus proves the shell refines the contract, unbounded.** The generator writes, from the contract module,
  a tokenized state machine (VerusSync) whose state is the contract's abstract state and whose transitions are its
  operations; the shell's atomics hold Verus atomic invariants over the machine's tokens, and each operation takes its
  step of the machine at one atomic instruction, its linearization point, with its `ensures` the operation's
  postcondition and frame. Proves: for any number of contexts and any length of run, every operation takes effect
  atomically at one point between its call and its return, and the effect is one the contract admits: linearizability,
  unbounded. Within: Verus's soundness, and the memory model of the atomics Verus reads, which are sequentially
  consistent in the pinned `vstd`; the shell uses those atomics, token for token, as ADR 0170's order step 7 writes a
  specification from the body's own block, so the code proved is the code shipped. Order step 6 confirms on the pinned
  Verus what this item relies on before any step does, as ADR 0170's order step 2 confirmed Kani's and CBMC's, and
  this record is amended where it is not as described.
- **(c) C11: GenMC judges the atomics under RC11, for generated bounded clients.** The generator writes clients of two
  contexts, one for each pair of operations and for each operation twice, over the generated world, with arguments
  from the contract's domains. As Line-Up does, it first computes from the contract module by TLC the outcomes each
  client may show under every sequential order of its operations, and asserts at the client's end that the outcome is
  one of them; GenMC explores every execution of the client RC11 allows (ADR 0147 D5's lane, `genmc-queue`). Proves:
  for each client, every outcome any execution under RC11 can show is the outcome of a sequential order, the
  observational refinement linearizability gives a client (Filipovic et al. 2010). Within: those clients, their two
  contexts, their operations and their argument values; an `isr` context is modelled as a thread, whose interleavings
  include the interrupt's. A Rust concurrent body needs no such client: its atomics are sequentially consistent (b),
  so the memory model holds no behaviour (b) does not cover.
- **(d) Every lane: a stress test writes a history, and a checker decides it.** The generator writes, for each lane
  (Rust and C11, the lanes of a seam's interface, item 9 of the amendment of ADR 0170's order step 2), a stress test
  of several contexts that call the operations with arguments from the contract's domains, each recording every
  operation's arguments, result and the two readings of one shared clock it was called and returned at, per context in
  program order as ADR 0147 D3's inbox history records a post, a bare-metal target calling from interrupts in its
  emulated target as ADR 0147 D3's tests post from them. `sce-codegen check-seam-history` decides it, the fourth
  history checker beside the queue's, the broadcast log's and the inbox's, reported through `judge_history_files` as
  they are. Its search is ADR 0147 D3's with the
  specification read from the contract module: it writes, from the module and the history, a module of trace
  validation (ADR 0190 D2's construction) that holds one cursor per context and admits a context's next operation
  when every operation that returned before that one was called has been taken (the real-time order), with the
  history's arguments and result and the abstract state hidden; TLC explores it, and the history is linearizable
  exactly when a state whose every cursor is at its end is reachable. TLC's set of states reached, cursors and
  abstract state together, is the memo of Lowe's search, so the search is the one ADR 0147 D3 runs, over the contract
  module rather than a hand-written specification; the deepest cursors reached are the verdict's `deepest` when it
  fails. A value the module explores is drawn from the values the history holds and one it does not, which data
  independence makes enough (Wolper 1986). Proves: the histories the run produced are linearizable. Within: the
  schedules the run met. It refutes and never proves; it is evidence of the premises (b) and (c) do not reach, and a
  mutant it must refuse shows it reads what it is given.
- **(e) C11 beyond GenMC's bound is a premise.** That a C11 concurrent body is linearizable for a client larger than
  (c)'s is named in the theorem's unjudged premises with (c)'s bound (two contexts, each pair of operations, the
  domains), until a program logic for C11 atomics is pinned and a proof written in it (Compass, over iRC11, is the
  candidate the literature gives). Proves: nothing; it is stated so that no verdict claims more than (c) judged.
- **The world below a concurrent body** is called from several contexts at once, so its calls are themselves a shared
  object. The deployment's adapter is linearizable to the calls' contracts as a premise of the adapter (D5); the
  generated worlds of the harnesses, the clients and the stress test run each call under a lock, so they are.
- **Progress.** A concurrent body states it, `progress="wait-free"` or `progress="lock-free"` on `<sce:shared>` (a
  blocking body is the monitor's form, and `progress` on the monitor form is `validation/seam-shared`). A placement on
  an `isr` caller needs at least `lock-free`, as a queue's does (`queue/progress-insufficient-for-isr`), refused
  otherwise as `seam/lock-waits-in-isr`. A shell whose every loop has a constant bound, as ADR 0170 D5 clause 2 reads
  it, is wait-free by it; that a `lock-free` shell is lock-free is a premise (D5).

| | What it proves | Within |
|---|---|---|
| (a) the core, Kani or CBMC | each step of the sequential core refines the contract | every length of run |
| (b) Rust, Verus | linearizability of the shell to the contract | every number of contexts and length; sequentially consistent atomics; Verus |
| (c) C11, GenMC | every RC11 outcome of each client is a sequential outcome | the generated clients: two contexts, each pair of operations, the domains |
| (d) every lane, history | the histories the run produced are linearizable | the schedules the run met; refutes only |
| (e) C11 beyond (c) | nothing: a named premise | (c)'s bound, stated |

### D5. Diagnostics, registration, the premises the judge lists, and the first shared seam

- **The codes.** Each enters `DiagnosticCode`, the catalog of `SCE_ERROR_CONTRACT.md` section 5, and the appendix of
  `docs/SCE_ACCEPTED_SUBSET.md` (`acceptance_doc_covers_every_code`) in the step that first emits it, with a golden
  record and a fixture that fails without it (ADR 0169 D16's rule):

  | Code | Stage | Refuses |
  |---|---|---|
  | `validation/seam-shared` | `validation` | a malformed `<sce:shared>`: an unknown form or kind, no context, a kind twice, the element twice, `progress` on the monitor form or missing on the concurrent (D1, D4) |
  | `validation/seam-shared-within` | `validation` | an operation of a seam shared in the monitor form with no `<sce:returns within>` (D3) |
  | `seam/not-shared` | `generate` | a seam called from two contexts, by its placement or its machines, that declares no sharing (D1) |
  | `seam/context-not-admitted` | `generate` | a placement whose context the seam does not admit (D1) |
  | `seam/lock-waits-in-isr` | `generate` | a monitor whose exclusion waits, or a concurrent body below `lock-free`, placed on an `isr` caller (D3, D4) |
  | `seam/object-not-shared` | `generate` | a shared seam whose world reaches a pool or queue that a context outside the seam also moves, declared `owner` (below) |

  A history `check-seam-history` cannot linearize is reported as the other history checkers report one, and a
  refusal of the judge is `formal/verdict`, as ADR 0170 D6 reports a harness's: no further code.
- **Registration.**
  - The form is the document's, so the seams manifest (`schemas/sce-formal-seams.v1.schema.json`) needs nothing for
    the monitor form, whose shared form is generated from the document. An implementation of the concurrent form
    names its sequential core beside its body (`core`, the type or the prefix and file of it), as an implementation
    names its body today; its clients and its stress test are generated.
  - The verdicts of an implementation of a shared seam, beside ADR 0170 D6's for its body: in the monitor form,
    `monitor` (the shared form generated, and its bounded clients passed: GenMC in C11, loom in Rust, each with the
    mutant of a shared form that takes no lock, which it must refuse) and `linearizable` (the stress run's history);
    in the concurrent form, `core` (a), `refines` (b, Rust), `rc11` (c, C11) and `linearizable` (d). A verdict
    that proves is kept in the discharge cache under its checker's discharger, one per checker as ADR 0170's order step
    4 added `cbmc` (`genmc`, `loom` beside `verus`); a history accepted proves nothing and is never kept as a
    discharge.
  - The history is a wire surface registered as the inbox history is:
    `tests/forge/conformance/seam_history.schema.json`, a row in `SCE_WIRE_CONTRACTS.md`, `pre-release`.
    `<sce:shared>` joins `schemas/sce-forge-ext.xsd` (`pre-release`), and `seams.<name>.placement` the deployment's
    schema beside `queues.<q>.placement`.
- **The premises the judge lists** for a repository, beside ADR 0170 D6's:
  - per platform: the exclusion's mutual exclusion, and, where the section masks interrupts by level, that it masks the
    ceiling (D3) and every level an interrupt that moves a `shared` pool or a locked ring of the deployment runs at;
  - per seam shared in the monitor form: each operation's `within` (the world answers in time); no world call waits
    for a context the section excludes; no world call calls back into the seam;
  - per seam shared in the concurrent form: the world below is linearizable to its calls' contracts; in Rust, Verus
    and the sequential consistency of its atomics; in C11, linearizability beyond (c)'s bound, stated with it (e); a
    `lock-free` shell's progress;
  - per deployment: a seam no placement covers is called as its machines call it (D1); a C11 body of an unshared seam
    no placement and no machine covers is called from one context at a time (item 6 of the amendment in ADR 0170's
    order step 4).
- **The first shared seam** is `sce:std/link/link_lend`, the consumer's case 6, in the monitor form, which ADR 0170's
  order step 5 wrote (after ADR 0111's order steps 3 and 3a) and which lands before this record. The drive calls `take`, which hands the slot's
  bytes to the world's `transmit`, and the interrupt that reports a send done calls `complete`, which returns the
  slot: `<sce:shared><sce:context kind="thread"/><sce:context kind="isr"/></sce:shared>`. On one core its section
  masks that interrupt, so `transmit` runs with it masked, and the premise that no world call waits for a context the
  section excludes is named for it: a stack whose transmit waits for its own completion interrupt cannot stand below
  it. The pool whose slots `complete` returns is also lent by the drive outside the seam, as the machine builds a batch
  (ADR 0111 D3), so two contexts move it and it is `shared` (ADR 0111 D4): a deployment that places `link_lend` on
  two contexts and gives the link's transmit pool `owner` is refused as `seam/object-not-shared`, the generator
  seeing both in the deployment. Beside it, the first fixture is a seam of
  `backends/rust/seam-conformance` with an abstract state, called from two threads and, on the emulated target, from
  an interrupt, in Rust and C11, so the monitor form is held on a seam no link's machinery is part of.

## Consequences

- A shared seam has one text and one specification, as an unshared one has: the contract module. Sharing adds a
  declaration, a generated shared form or a proof of the shell, and a history, never a second contract.
- The default costs a body nothing: the monitor form proves a shared seam with the proof its body already has, and
  the premise it adds is the platform's exclusion, the one a `shared` pool and a locked ring already rest on.
- A body that needs to share without a lock takes the concurrent form and its proofs, as the door did; Rust's is
  unbounded, and C11's is bounded and says so.
- The judge's list of premises stops saying "a shared seam" and says what each shared seam rests on.

## Alternatives rejected

- **Leaving sharing an unjudged premise.** A shared seam is where a schedule changes an outcome, the one place ADR
  0156's third premise can fail in a way no sequential proof sees. Listing it judges nothing, and the textbook gives a
  method that judges it.
- **History testing alone.** A stress run samples schedules; a history it accepts is one schedule's. It refutes and
  never proves, so it is evidence beside the proofs (D4 (d)), not the verdict.
- **The monitor written by hand in each body.** Every body would carry its own lock, which ADR 0170 D5 clause 1
  refuses for a reason (a lock is state no harness reads), and every lane a different one; the shared form is the same
  few lines for every seam, so it is generated once and judged once.
- **Requiring the concurrent form everywhere.** It needs a sequential core, a Verus proof or GenMC clients, and its C11
  half is bounded. A seam whose operations are short and whose callers can wait loses nothing under a monitor, and a
  correct monitor is a theorem, not a search.
- **Sharing declared by the deployment alone.** The form changes the interface the generator writes for every user of
  the seam, and the admitted kinds of context decide which exclusions are sound; both are terms of the contract, which
  ADR 0170 D1 declares once. The deployment keeps what is its own: which contexts, on which cores, at which priorities.
- **A lock of its own for every shared seam on every lane.** C11 has no lock outside the deployment's seams, and on one
  core the exclusion is interrupt masking, which is one per core; a lock per seam there would be a second primitive
  the platform must give and a second premise. Where a lane has a lock type (Rust with `std`), it is used per seam
  and ordered by the seam graph (D3).
- **A history checker that evaluates contracts itself.** It would be a second semantics of the contract language beside
  the contract module's, which every other check reads; the module, explored by TLC, is the one.

## Order of work

Each step lands with a test that fails without it.

1. This record; ADR 0170 marked amended.
2. D1 and D2: `<sce:shared>` and `<sce:context>` in the grammar, the parser and the model; `seams.<name>.placement`
   in the deployment's schema; the refusals of D1 (`validation/seam-shared`, `seam/not-shared`,
   `seam/context-not-admitted`), each with a fixture and a golden record; the judge's list of premises (D5).
3. The monitor form (D3), Rust and C11: the generated shared form over the exclusion the tree has (`std::sync::Mutex`,
   `critical-section`, `_sce_critical_enter` and `_sce_critical_exit`), the ceiling constant, the re-entry stop,
   `validation/seam-shared-within`, `seam/lock-waits-in-isr` and `seam/object-not-shared`; on the first fixture
   (D5), then on `link_lend` shared with an interrupt.
4. The history (`seam_history.schema.json`), `sce-codegen check-seam-history` and its corpus of histories each named by
   what it must be judged, as `sce-build/tests/fixtures/queue_histories` holds the queue's; the generated stress test
   on Rust and C11, for the monitor form first.
5. The bounded clients: GenMC for the C11 shared form and the C11 concurrent form, loom for the Rust shared form, each
   with the mutant of a shared form that takes no lock, and Line-Up's outcome sets from the contract module by TLC.
6. Verus for a Rust concurrent body (D4 (b)): the tokenized state machine generated from the contract module, one
   fixture body with its sequential core, and mutants (an operation that takes its step at two instructions, an
   atomic invariant weakened, a core that breaks the postcondition) that Verus must refuse; with it, the Verus mutant
   of ADR 0170's order step 9 (a body that changes a field its frame does not list).

## Sources

Read for this record: ADR 0170 and its amendments, ADR 0147, ADR 0111 D3 to D5, ADR 0157 D3, ADR 0169 D10 to D16, ADR
0178 D5 and D6, ADR 0190 D2, and the tree at `a0d0225b6a0` (`sce-build/src/mesh/deploy.rs`,
`sce-build/src/history_common.rs`, `tools/codegen/templates/forge/c/buffer_pool_over.h.jinja2`,
`backends/c/forge-runtime/include/sce/forge/queue_locked.h`). Cited from their published statements, and not read
again for this record: Herlihy and Wing 1990; Hoare 1974; Herlihy and Shavit; Havender 1968; Sha, Rajkumar and Lehoczky
1990; Baker 1991; Wing and Gong 1993; Lowe 2017; Burckhardt et al. 2010; Filipovic et al. 2010; Lahav et al. 2017;
Kokologiannakis et al. 2019; Raad et al. 2019; Dang et al. 2020 and 2022; Lattuada et al. 2023; Hance et al. 2023; Jung
et al. 2018; Wolper 1986. What the pinned Verus and GenMC do is confirmed by the step that first relies on it.
