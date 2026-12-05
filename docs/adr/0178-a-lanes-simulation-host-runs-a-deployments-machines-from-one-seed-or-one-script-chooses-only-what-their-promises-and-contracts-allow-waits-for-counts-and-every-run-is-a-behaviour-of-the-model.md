# ADR 0178 — A lane's simulation host runs a deployment's machines from one seed or one script, chooses only what their connectors' promises and their seams' contracts allow, waits for counts, and every run it makes is a behaviour of the model

- Status: Accepted (2026-12-02, by the owner): "비용무시하고 가장장기적으로 올바르고, 학술적으로 교과서적이고, 궁극적인
  구조로 설계하고 R5까지 진행해" (cost ignored, the most long-term correct structure, textbook in its academic
  foundations, the ultimate structure: design it and carry it through R5). R2 of the request below is this record.
- Date: 2026-12-02
- Requested by: a downstream consumer, 2026-12-02, as R2 of five requirements for tests written as test-profile
  documents and seams with no logic, proved with TLA+: (a) the door's interleavings (ADR 0084) as choices of a seed,
  (b) ADR 0111's in-memory link, its transmit side, (c) a simulated seam bound to its seam's contract, (d) a C11 lane
  host, needed first because the consumer's system under test is a C ABI library.
- Amends, each in the landing that moves it (each amended document gains an "Amended by: ADR 0178" line there):
  - ADR 0156 D15 and order step 10a: D15 names "the seam-contract record of D7, which takes the simulation host as its
    second half". ADR 0170 is that record and decided the seam's form, harness and judge; it does not take the host.
    This record is D15's record, and D15's decisions stand as this record's premises;
  - `backends/rust/world`: its virtual time, its seed and its counted guards become the Rust lane's host under the
    choice vocabulary and log of D2 and D3;
  - `SCE_WIRE_CONTRACTS.md`: the schedule (D3) is a `pre-release` surface.
- Related: ADR 0084 (one door), ADR 0111 (links), ADR 0115 D4 and D8 (a run read against a model), ADR 0147 (the door
  proved linearizable), ADR 0156 D1, D2, D5, D8, D15 and D16, ADR 0169 D10 to D13 (a seam is the environment), ADR
  0170 (a seam's document, its world and its contract).

## Context

ADR 0156 D15 decided what a simulation host is: one per lane, a product surface, owning the clock, the in-memory
implementation of every connector and seam a deployment uses, and the schedule; its choices exactly the promise's,
drawn from a seed or given by a script; a guard a count; a simulated seam held to the contract of the seam it stands
for. It left the record that builds it to ADR 0170, which did not take it: ADR 0170's review reconciled it with ADR
0169 and kept it to the seam's form, harness and judge. So the host has decisions and no record, and its order step
(10a) has nothing to build from. The consumer asks for it now, C11 first.

### What the tree holds, at `25a48f4af85`

- `backends/rust/world` runs several generated Rust machines on Mesh endpoints over a network it owns: every engine on
  `SceClock::Manual` and one shared clock only the world moves; every random choice (a delay, a loss, a duplicate, a
  reordering, an endpoint's ids and jitter) drawn from one seed by SplitMix64; guards that count (`PUMP_LIMIT`,
  `SETTLE_TICKS`); and a run read back one machine at a time as the scenarios every backend replays. It runs every
  machine on one thread and posts to an engine by calling it, so the door is not among its choices.
- Each lane has a manual clock: Rust's `SceClock::Manual`, C11's `sce_clock_t` with `manual` set
  (`backends/c/runtime/include/sce/clock.h`), Go's `clock.go`. The C11 tests link `no_wall_clock.c`, which ends a
  test whose machine reads the wall clock.
- ADR 0147 proved the door: `InboxService.tla` is its promise, `EngineInbox.tla` its protocol, and every runtime's
  inbox history is linearizable to the promise (`sce-build/src/inbox_history.rs`); its atomics are GenMC's.
- The choices a run made are not recorded anywhere as such. A run is recorded per machine (the run trace,
  `sce-build/src/run_trace.rs`), so two runs of the world with the same machine traces may have taken different
  schedules, and no judge reads the schedule.
- ADR 0170 has not landed its seam kind; ADR 0111's transmit side (order steps 3 and 3a) has not started.

## The textbook structure

- **A simulation that owns every source of nondeterminism is a function of its inputs.** Controlled scheduling makes
  every choice the program does not make itself (which thread runs, which message arrives, when time moves) a choice
  of the tester (Musuvathi et al., CHESS, OSDI 2008), and a run is then reproduced by the choices alone. The same
  discipline, applied to time and the network, is what deterministic simulation testing names (FoundationDB;
  TigerBeetle's simulator); this record relies on the scheduling literature for its claims and on those systems only
  as practice.
- **Time advances to the next event.** A discrete-event simulation keeps a clock that moves only when nothing can
  happen at the present instant, and then to the time of the earliest pending event (next-event time advance; Law and
  Kelton, *Simulation Modeling and Analysis*).
- **A linearizable object can be replaced by its atomic specification.** A client of a linearizable object cannot
  tell its executions from executions of the sequential specification in which each operation takes effect at one
  instant, and linearizability is local (Herlihy and Wing, TOPLAS 1990). The door is proved linearizable (ADR 0147),
  so a host that drives the door's operations one at a time, in an order it chooses, reaches every outcome a
  concurrent client could observe of it.
- **A random scheduler can carry a guarantee.** Probabilistic concurrency testing gives each run a probability, at
  least 1/(n k^(d-1)) for n actors and k steps, of exposing any bug of depth d (Burckhardt, Kothari, Musuvathi and
  Nagarakatte, ASPLOS 2010); a uniform choice carries none such.
- **A generator whose output is checked need not be trusted** (Pnueli, Siegel and Singerman 1998), and a run is
  checked against a model by trace validation (Cirstea, Kuppe, Loillier, Merz and Rinaldi, 2024; ADR 0115 D4): the
  run is mapped to a behaviour and the model is asked whether it has it.
- **A test double generated from the contract is the contract's most general environment** (Jones 1983; Abadi and
  Lamport 1995; ADR 0169 D10): it answers every value the contract admits and no other, so a test that passes against
  it passes against every implementation that keeps the contract, and a hand-written double tests only the answers its
  author thought of.
- **One pseudo-random generator on every lane.** SplitMix64 (Steele, Lea and Flood, OOPSLA 2014) is a 64-bit state, an
  addition and a mixing function; every lane computes it bit for bit, so one seed gives one sequence of draws in every
  language.

## Decision

### D1. One host per lane runtime, a product surface

- **A host per lane runtime**, written once in that lane's language beside its runtime, runs the machines of any
  deployment (ADR 0156 D1: the documents, their connectors, their seams) a repository gives it. Rust's is
  `backends/rust/world`, amended by this record; C11's is `backends/c/sim`, the library `sce_c_sim`; the other lanes
  follow (D8).
- **It owns**: the clock, which only it moves; the actors (each machine's macrostep, each poster's door operation,
  each world's upcall, each connector's delivery); the in-memory implementation of every connector and seam the
  deployment uses (the door, a link of ADR 0111, a Mesh binding, a host invocation, a seam's world); and the schedule.
- **It is not a test framework.** A test gives the host a deployment, a seed or a script and the counts it waits for,
  and reads what the run did; its assertions are the model's (ADR 0156 D16), its own observers' (ADR 0115 D15), or a
  count. A test that asserts a value it wrote by hand is a second statement of the specification (ADR 0156, "The
  textbook structure") and is not what the host is for.

### D2. Every choice is one of a closed list, and each is an action of a promise or a contract

The host makes a choice where, and only where, the deployment's specification leaves one. The list is closed:

| Choice | Offered when | The action it is |
|---|---|---|
| which actor takes the next step | more than one actor is runnable at the present instant | the interleaving of the composed model (ADR 0156 D8) |
| a door operation's order | a poster's post and the owner's drain are both runnable | an action of `InboxService.tla` (Begin, a decision, Take), D5 |
| a link's delivery, loss, duplicate or reordering | ADR 0111's link promise allows it | an action of `LinkChannel.tla`, once ADR 0111 order step 3 lands it |
| a Mesh binding's network event | as `backends/rust/world` draws them now | an action of the binding's promise, once ADR 0156 D2 writes it; until then a named assumption |
| a world call's answer | a seam's body calls its world | a value the call's `<sce:ensure>` admits from the world state (ADR 0170 D1, ADR 0169 D10) |
| a world's upcall | an operation of a seam the world invokes (a completion, a received frame) has its precondition true | the operation's action in the seam's contract module |
| a host invocation's completion | the invocation is running | a value of its result schema, or a failure it declares (ADR 0169 D10) |
| time | no actor is runnable at the present instant | the clock moves to the earliest due instant (next-event time advance); a script may move it by a tick |

- **Nothing else varies.** An actor's step is deterministic given its inputs (a machine is deterministic in its events,
  its moments and its host's answers: ADR 0115 D15), so a run is a function of the choices.
- **Each choice names its action**: its kind, the actor, the promise or contract module, the action's name and its
  arguments. That is what lets a run be read as a behaviour of the model (D7), and what a script gives back (D3).
- **A choice the promise does not allow is never offered.** A simulated link loses only where its promise lets a link
  lose; a world call answers only what its contract admits. Where a connector has no promise module yet, its choices
  are a named assumption of every verdict the run supports, never silently trusted.

### D3. The choices come from a seed or a script, and every run writes its schedule

- **A seed** draws each choice by SplitMix64 under a named strategy: `uniform`, or `pct` with a depth `d` and a bound
  on steps `k` (Burckhardt et al. 2010), whose priorities and change points are drawn from the same seed. A failing
  run prints its seed and its strategy, and they reproduce it.
- **A script** is a schedule: the list of choices, each as D2 names it. Replaying a script makes exactly its choices;
  a script whose next choice is not offered at that point (an actor not runnable, an answer the contract does not
  admit) ends the run as refused by name, not as a pass.
- **Every run writes its schedule**, whether its choices came from a seed or a script, in one format: the schedule
  surface `sce-sim-schedule.v1`, registered `pre-release` in `SCE_WIRE_CONTRACTS.md` with its JSON schema. So a
  seeded run that failed becomes a script, a script is a test, and ADR 0156 D16's path of a deployment is a script.
- **The same seed gives the same schedule on every lane.** Draws are taken in the order D2's list fixes and the actors
  are numbered as the deployment orders them, so the C11 and the Rust host make the same choices for one seed. The
  hosts' conformance kit (D8) holds them to it.

### D4. A guard is a count, and a run ends at quiescence or at a named bound

- **A test waits for a number** of steps, deliveries, ticks or schedule entries, never for a duration. No host reads
  the wall clock, and a machine in a host that reads it ends the run: C11 links `no_wall_clock.c`; every other lane's
  host gives its machines only the manual clock and refuses another.
- **Quiescence ends a run**: no actor runnable and no event due. A run also ends at a bound the test names (steps, ticks,
  schedule length); a run that ends at a bound reports which bound, as a verdict names a bound (ADR 0115 D15), and is
  neither a pass nor a failure of what it did not reach.
- **A machine that keeps itself runnable** past the bound on its own steps (`PUMP_LIMIT` now) is reported as a loop,
  with the schedule that reached it.

### D5. The door is driven at its linearization points

- The host drives each machine's real door (ADR 0084) on one thread: a poster is an actor whose step is one door
  operation (begin a post, its decision, the owner's drain and take), and D2's choice orders them. Because the door is
  linearizable to `InboxService.tla` (ADR 0147), every outcome a concurrent client of the door could observe is the
  outcome of some order of these operations (Herlihy and Wing 1990), so the host's choices reach all of them.
- What the host does not reach is below the door's linearization points: the memory order of its atomics, judged by
  GenMC (ADR 0147 D5) and loom, and outside this record.
- A poster's post that the promise may refuse as `full` is offered both outcomes where the promise allows both, so a
  test sees the refusal a real schedule can give.

### D6. A simulated seam or connector is generated from its contract

- **A seam's simulated world is generated from the seam document** (ADR 0170 D1 and D2): an implementation of the
  generated `<Seam>World` trait (Rust) or the world prototypes (C11) whose every call answers a value the host
  chooses (D2) among those the call's `<sce:ensure>` admits from the world state, and updates the world state as the
  contract says. Every type a contract speaks of is bounded (ADR 0170 D1), so the admitted answers are a finite set
  the generated world enumerates and filters by the contract's predicate, which the generator compiles once for the
  lane. The contents of `bytes[N]` a contract only copies, slices and compares are drawn as the data-independence
  argument of ADR 0156 D5 allows: a few distinct values stand for all.
- **A world's upcalls** (a completion, a received frame: operations of the seam the world invokes) are actors whose
  steps the host offers where the operation's precondition holds.
- **A consumer's hand-written double** of a seam is a library seam of its own (ADR 0170 D8): its body is proved against
  the seam's contract by the generated harness (ADR 0170 D4), and its runs are read against the contract module (D7).
  It is accepted, and it is not what this record calls a simulated seam: a double that answers less than the contract
  admits passes defects through (ADR 0156 D15, "One body with D7").
- **A connector's in-memory implementation** (a link of ADR 0111, a Mesh binding) draws its choices from the host under
  its promise (D2). The in-memory link is ADR 0111's lending driver with its choices drawn from the host, and comes
  after that record's order steps 3 and 3a.

### D7. Every run is a behaviour of the model, or the host is wrong

- A run's schedule (D3) and each machine's run trace (ADR 0115 D8) are read together as a behaviour of the composed
  model: the machines' models with their connectors' promise modules and their seams' contract modules (ADR 0156 D8,
  ADR 0170 D2). Until ADR 0156 D8 composes a deployment, each projection is read alone: each machine's trace against
  its model (`sce-codegen formal traces`), and the schedule's choices of each connector or seam against that
  connector's promise or that seam's contract module.
- A run that is not a behaviour is a defect of the host, the generated world or the runtime, never a verdict about the
  documents, and is reported with the schedule that made it (`formal/schedule-not-a-behaviour`).
- This is what makes the host's choices "exactly the promise's" checkable rather than asserted: a host that offered a
  choice the promise forbids produces a schedule the model refuses.

### D8. Lanes, and the kit that holds them to one another

- **C11 first**, then Rust's existing world moved onto D2 and D3, then C++, Go, Kotlin, Python and Swift. C11 comes
  first because the first consumer's system under test is a C ABI library, and its host is the smallest: no
  allocation (the deployment's actors and queues are sized by the build, ADR 0110), one thread, the manual clock.
- **A conformance kit of schedules**, as the pool contract is for pools (`tests/forge/conformance/buffer_pool/`):
  a set of deployments with seeds and scripts, each with the schedule and the machine traces every host must
  produce. A host that differs from the kit on any entry is wrong. The same kit, run on two lanes, is the cross-lane
  test of D3.

### D9. What the host does not decide

- Real threads, real sockets and the wall clock are absent by construction, so a defect that needs them is outside
  every run: the memory order (GenMC, loom), a transport's bytes (the conformance kits), and the time a step takes.
- The probability a seeded run finds a defect is PCT's bound where the strategy is `pct` and nothing where it is
  `uniform`. A verdict for every schedule is the model's (TLC, Apalache, TLAPS), never the host's.

## Consequences

- A test of a deployment is its documents, its seams' documents, a seed or a script, and counts: no hand-written mock
  logic, no sleeps, no retries. A failure is reproduced by its seed on any lane.
- The consumer's adapter tests (its socket API as the world of a seam, open, send, recv and close as world calls, its
  callbacks as upcalls) are written against the seam document once ADR 0170 step 2 lands; until then the consumer
  writes its seam documents to ADR 0170 D1's form and runs them on the C11 host's door and clock.
- ADR 0156 D16's paths of a deployment run on this host as scripts.
- `backends/rust/world` keeps what it does and gains a schedule; its seed's draws move to D2's order, so its recorded
  seeds produce other runs after the change and are recorded again.

## Alternatives rejected

- **The host in ADR 0170 as a second half.** One record, one subject: the seam's form, harness and judge is one, and a
  runtime product that runs deployments is another, with its own lanes, order and kit.
- **Real threads under a stress harness.** A failure is then not reproducible, and its schedule is not recorded; the
  door's linearizability (ADR 0147) is what lets one thread reach every outcome a client can see.
- **Hand-written doubles as the simulated seams.** They answer what their author thought of; the generated world
  answers what the contract admits (D6).
- **A wall-clock timeout as a guard.** It makes a test's outcome depend on the machine it runs on; a count does not.
- **A per-lane generator.** The draws would differ between lanes and the cross-lane kit could not hold them to one
  schedule.

## Order of work

1. This record; ADR 0156 D15 and order step 10a marked amended.
2. The schedule format `sce-sim-schedule.v1`, its schema and its registration; SplitMix64 and the strategies
   (`uniform`, `pct`) specified to the bit; the conformance kit's first entries.
3. The C11 host (`backends/c/sim`): actors, the door at its linearization points (D5), the manual clock with
   next-event advance, counted guards and quiescence, seed and script, the schedule written; fixtures of two machines
   and two posters over the door; the same seed giving the same schedule; a script replayed; a wall-clock read ending
   the run; the schedule's door choices read against `InboxService.tla` (D7).
4. Rust: `backends/rust/world` on D2 and D3; the kit run on C11 and Rust, each entry the same schedule and traces.
5. The generated simulated worlds of seam documents (D6) for Rust and C11, after ADR 0170 order step 2; held to the
   contract by ADR 0170 order steps 3 and 4.
6. The in-memory link (D6), after ADR 0111 order steps 3 and 3a.
7. Host invocations completed by the host's choice or a script.
8. The other lanes, each joining the kit.
9. ADR 0156 D16's paths of a deployment as scripts, after ADR 0156 D8.

## Sources

Musuvathi, Qadeer, Ball, Basler, Nainar and Neamtiu, *Finding and Reproducing Heisenbugs in Concurrent Programs*,
OSDI 2008; Burckhardt, Kothari, Musuvathi and Nagarakatte, *A Randomized Scheduler with Probabilistic Guarantees of
Finding Bugs*, ASPLOS 2010; Herlihy and Wing, *Linearizability: A Correctness Condition for Concurrent Objects*, TOPLAS
1990; Law and Kelton, *Simulation Modeling and Analysis*; Steele, Lea and Flood, *Fast Splittable Pseudorandom Number
Generators*, OOPSLA 2014; Jones 1983 and Abadi and Lamport 1995 (rely and guarantee; conjoining specifications), as ADR
0169 cites them; Pnueli, Siegel and Singerman 1998; Cirstea, Kuppe, Loillier, Merz and Rinaldi, *Validating Traces of
Distributed Programs Against TLA+ Specifications*, 2024. **Not checked against their texts for this record, and to be
checked before a step relies on them:** the PCT bound's exact form; the trace-validation paper's method beyond its
summary in ADR 0115 D4; what FoundationDB and TigerBeetle publish of their simulators.

## Amendment, 2026-12-02: what order steps 2 and 3 fixed where this record is silent

The schedule, the generator and the strategies are specified to the bit in `docs/SCE_SIM_HOST.md`, and the C11 host
(`backends/c/sim`, the library `sce_c_sim`) is their first implementation. Where D1 to D9 leave a point open, it is
decided here, each for the reason given:

- **A1. A number below n is drawn without bias, the same way on every lane.** `below(n)` refuses the draws under
  `2^64 mod n` and takes the remainder of the next one, and takes no draw for n of 0 or 1: the threshold method of
  OpenBSD's `arc4random_uniform`, which Lemire (ACM TOMACS 2019) sets beside the faster methods. Those need a 128-bit
  product that not every lane has, and a plain remainder is biased toward the small values.
- **A2. A step is chosen in two parts**: first which actor, among the runnable ones in actor order, then which
  alternative of that actor's step. Under `pct` the first part is the priority rule and draws nothing; the second is
  uniform under both strategies. PCT prioritizes threads (Burckhardt et al. 2010), which is D2's first row; the later
  rows are choices inside one actor's step.
- **A3. PCT is Algorithm 1 as this record reads it**: priorities `d` to `d + n - 1` dealt by a Fisher-Yates shuffle
  (Knuth, *TAOCP* vol. 2, section 3.4.2, Algorithm P), `d - 1` change points drawn in `1..k`, and the priority of the
  actor whose step reaches the i-th change point lowered to `d - i`; a time step is no step of an actor and is not
  counted. That this is the paper's algorithm to the letter is still unchecked, as "Sources" says; the kit fixes what
  every lane computes whichever way that check comes out.
- **A4. A machine's step is one drive of its engine at the external-event budget one** (`tick` for a machine with a
  scheduler, `step` for one without): the macrostep granularity every engine's contract states. The owner's drain of
  its inbox (D5's "the owner's drain and take") is inside that step, where the engine applies posts at its boundary,
  and is not an actor of its own: its order against a post is still chosen, since the post is a step before or after
  the machine's, and what the drain took is written with the step as the inbox port tells it (ADR 0147 D3). A machine
  is runnable while its inbox holds a post it has not taken, its external or internal queue holds an event, or a
  scheduled entry is due.
- **A5. A post is two steps, `Begin` and `Post`**, the actions of `InboxService.tla` of those names. A `Post` offers
  the door's own answer and, where the inbox has room while the inputs it holds and the other posts to the session
  under way reach its capacity, a refusal as `full` the door did not give: the promise's `Reach` allows both there,
  and D5's last point asks for both. The host counts that refusal on the machine, as the door counts its own.
- **A6. The schedule records every step, a forced one too**, with what it was chosen among (`offered`) and, for a
  machine, what the door told during it (`told`). A time advance with one alternative is an entry, so a script
  replays it and a reader sees where time moved; a replay reads neither `offered` nor `told`.
- **A7. A script entry is checked, never trusted**, against what is offered where it stands, and a refusal names the
  entry and one of five reasons (`docs/SCE_SIM_HOST.md` section 6). A script may move the clock to any instant after
  the present one and no later than the earliest due one: D2's "by a tick" read as every instant a scheduled machine
  can tell apart from another.
- **A8. The checks before a step come in one order**: a loop, quiescence, a named bound, the script, the seed. A loop
  is a machine runnable on more consecutive steps of its own than the bound (default 10000, the Rust world's
  `PUMP_LIMIT`), its count restarting whenever it is not runnable.
- **A9. The schedule's text is laid out, not canonicalized**: one entry to a line, members in one order, written as
  the run goes, so two lanes' schedules of one run are the same bytes and two runs of one seed differ by whole
  entries. This is the layout of the run traces (ADR 0115 D8), not RFC 8785, whose one line serves a log nobody reads
  entry by entry, and whose text is not written until the run is over.
- **A10. A read of the wall clock ends the run with its schedule written.** The C11 host links its own link-time clock,
  a trap (`sce_c_sim_wall_clock_trap`) that writes the end `wall_clock` through the run's writer and aborts, in place
  of `no_wall_clock.c` (D4), which ends the process with nothing written: a schedule that stops without an end cannot
  be told from a host that crashed.
- **A11. Actors are numbered as the deployment lists them**, and the kit's deployments list their machines first, so a
  machine's actor number is the session a poster's input names. Every 64-bit value of the kit and of a schedule (a
  seed, a draw) is written as sixteen lowercase hexadecimal digits, since a JSON number does not hold every one.
- **A12. D7's reading of the door is data until the judge takes it.** `docs/formal/sim_schedule_inbox_service.json`
  maps each `door` entry and each `told` of a `machine` entry to the action of `InboxService.tla` and to the
  operation of an inbox history that `sce-codegen check-inbox-history` already judges. The judge's reading of a
  schedule through it, refusing one as `formal/schedule-not-a-behaviour`, is a change of `sce-codegen` that comes
  with order step 4, when two hosts write schedules for it to read.
- **A13. A seed's schedule, replayed as a script under the run's bounds, is written again**, entry for entry and with
  each machine's steps the same, but for its strategy, which is `script`, and an end a replay does not meet:
  quiescence, a loop and the bounds on steps and on entries are met at the same entry and before the script is read,
  and every other end is `script_end`. Under a script, moving the clock is a choice up to the earliest due instant,
  which a `time_ms` bound does not exclude; the step that met the bound `told` or read the wall clock was not
  written. The kit holds every host to this for each run under a seed, so D3's "a schedule replays" is a property
  each lane shows and not one each lane claims.
- **A14. The room a host keeps for what one step tells is a bound of its own, `told`**, ending the run with that step
  taken, counted and not written, since its entry would be incomplete. A lane names its room (the C11 host's
  `SCE_SIM_MAX_TOLD`); a run that meets it is no failure of the deployment, as no named bound is.
- **A15. The kit is data a second lane reads unchanged**: `tests/forge/conformance/sim_host/kit.json` names the
  deployments, the runs and the generator's vectors, and every file a run names is under its `fixtures/`. A run's
  expected steps of each machine are a JSON Lines file, one step to a line as the run trace format lays a step out
  (ADR 0115 D8): what a lane's trace port is told is compared line for line, with no lane name and no wrapping a lane
  would have to strip. A schedule and a script are JSON, which the wire schema validates.

Sources added by this amendment: Knuth, *The Art of Computer Programming*, vol. 2, section 3.4.2, Algorithm P;
Durstenfeld, *Algorithm 235: Random Permutation*, CACM 7(7), 1964; Lemire, *Fast Random Integer Generation in an
Interval*, ACM TOMACS 29(1), 2019; Vigna's reference `splitmix64.c`. Not checked against their texts for this
amendment: whether Lemire's paper names OpenBSD's method as this amendment says, beyond the method itself, which the
kit's vectors fix.

## Amendment, 2026-12-02: what order step 4 fixed where this record is silent

The Rust host is `sce_rust_world::sim` (`backends/rust/world/src/sim.rs`), held to the conformance kit by
`backends/rust/world/tests/a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.rs`, which runs every run of the
kit and requires its schedule and each machine's steps to be the kit's bytes, as the C11 host's test does. Where D1 to
D9 and A1 to A15 leave a point open for a second lane, it is decided here:

- **A16. The Rust host stands beside the world and does not rewrite it.** The "Amends" list above names
  `backends/rust/world` as the Rust lane's host. Its `World` runs machines on Mesh endpoints over a network whose choices
  (a delivery, a loss, a duplicate, a reordering) are D2's rows `link` and `mesh`, whose hosts come in order step 6
  and later. Writing those choices as schedule entries now would write entries no lane can replay, and moving the
  world's draws to A1's `below` would change the run of every seed its tests recorded. So the host is a module of that
  crate taking the rows `machine`, `door` and `time`; the world's generator draws through the host's SplitMix64,
  one generator in the crate, and keeps the plain remainder its recorded runs were drawn with.
- **A17. The host starts each machine itself, on its own clock.** It takes an engine that has not started, sets its
  inbox port (ADR 0147 D3), its clock (`SceClock::Manual` at the host's instant), its inbox and its external-event
  budget of one, and starts it; it refuses an engine that had started, under which a clock cannot be set. The C11
  caller starts the machine on `sce_clock_following` of the host's clock; a Rust manual clock is a value, which the
  host moves on every machine with `follow_clock`, a move that ticks nothing. No machine of the Rust host reads the
  wall clock, so A10's `wall_clock` end is one it never meets.
- **A18. The Rust runtime tells the host what a step entered, by a feature no default asks for.** `inbox-port` adds
  `EngineState::set_inbox_port`, told for each item that enters the external queue whether a drain of the inbox put
  it there (`Entered::Posted`) or it is the machine's own (`Entered::Own`), the C11 port's `posted`; the engine
  keeps whether a drain is under way itself and leaves the proved drain (`inbox/drain.rs`) as it is.
  `EngineState::has_queued_events` answers A4's "its external or internal queue holds an event", and
  `BoundedInbox::count_refusal` counts A5's refusal the door did not give, as `post` counts its own.
- **A19. A poster's input is an event of the inbox of a machine added before it**, refused when the poster is added
  otherwise: an input of another machine's type, which its door could not post, and a host-run invocation's ending,
  which an inbox may refuse for the session it names and not only for room (ADR 0147 D1). The door's answer maps the
  inbox's refusals to the schedule's reasons (`full`, `ended`, `unknown`); through a handle only `full` occurs.
- **A20. The Rust host's room for what a step tells is 64 by default** (`TOLD_ROOM`, the C11 default), and
  `Host::with_told_room` names another; the test holds a room of one to A14 as the C11 host's second build does. A
  bound of 0 is no bound in its API as in section 5 of `docs/SCE_SIM_HOST.md`.
- **A21. A run the Rust host does not make is refused by name**: a second run of one host, a deployment of no actor,
  and `pct` of no depth or no steps. The C11 host's "another run is going on in this process" has no counterpart:
  the Rust host holds its run's state itself, and no process-wide slot.
- **A22. A12's judge comes with the second host.** `sce-codegen formal schedules --deployments <file> <schedule>...`
  reads each schedule through `docs/formal/sim_schedule_inbox_service.json`, which is compiled into the judge and read
  into the rule each row is, a row of a shape it does not read refusing the mapping, as an inbox history, and holds that
  history to `InboxService.tla` with the checker `check-inbox-history` runs. One whose door is not a behaviour is
  `formal/schedule-not-a-behaviour` (exit 1), with the schedule and the entries the promise has no place for. A
  schedule names its deployment by id alone, so what the mapping reads of the deployment (which actors are machines and
  which posters, the capacity of the machines' inboxes, how many inputs the posters post) comes from a deployments file
  in the kit's form, `kit.json` itself for the kit. Every schedule and script the kit holds is judged a behaviour by
  `sce-build/tests/formal_judge.rs`, but the script the hosts refuse for a refusal as full the door did not offer,
  which the judge refuses too.
- **A23. A run cut short is judged as the start of a run.** The history checker judges a whole run, in which every
  input a post took has entered, and a run that ends at a bound, as a loop, refused at a script's entry, at a script's
  end or at a read of the wall clock may end holding inputs it took. The mapping's `history.whole` names the ends of a
  whole run, `quiescent` alone: at quiescence no machine is runnable, so no inbox holds an input. Any other end is read
  as the start of a run (`inbox_history::check_ending` with `Ending::CutShort`), whose operations must still have one
  order that is a run of the promise. A schedule the mapping cannot read (no schedule, an entry no row reads, a
  deployment the file does not list) is `formal/declaration`, no verdict about the run; one it reads whose door is no
  run's, a post decided by a poster that did not begin it or a post of an actor that is no poster among them, is
  `formal/schedule-not-a-behaviour`.

## Amendment, 2026-12-05: what order steps 5 and 7 fixed

Order step 5 is done for Rust and order step 7 for the Rust host. The simulated world of a seam is generated by
`sce_build::seam_sim_world_file` (template `tools/codegen/templates/forge/rust/seam_sim_world.rs.jinja2`), the host's
part is `sce_rust_world::sim`, and both are held by the conformance kit's new deployments, which the Rust host
alone runs until the C11 half below lands. Where D2, D3, D6 and A1 to A23 leave a point open, it is decided here:

- **A24. A simulated world answers within the call's postcondition, in an order every lane keeps.** The generated
  `<Seam>SimWorld<C>` implements `<Seam>World`; for each world call it tries the result's values, outermost, then each
  field of the world state the call may change, in the order the document declares them, each over its type's domain
  and the witnesses the contract names (D6's data independence), and keeps every combination for which the call's
  `<sce:ensure>` holds against the state before the call. The world reads a world call once (`seam_world`) for the
  Kani world and for this one, so the two do not drift. Each kept answer is written as its text, `{"result": ...}`
  then each chosen field by its document name, and the chooser `C` is handed the contract module, the call's name and
  those texts, and answers the index of the one the call returns.
- **A25. The host lends the chooser to one machine step at a time.** `Host::world_choices` gives what a world is made
  with. Under a seed each call draws `below(n)` of its `n` answers from the run's generator, after the draws that
  chose the step; under a script the call takes the `world_call` entries that follow the machine's entry. The answers
  are written as `world_call` entries right after the machine's entry, in the order the calls were made, chosen among
  one actor and as many alternatives as there were answers. A machine's start is no step and writes no entry, so the
  host refuses a machine whose start calls a simulated world (`NotRun`), rather than answer a call no script could
  name.
- **A26. A script's world call is replayed only where the step it follows made that call.** A call of another machine,
  module or call name, or an entry of another kind where a call stands, is refused at that entry as
  `action_not_offered`; an answer the postcondition does not admit is `outcome_not_offered`, two answers being the
  same when their JSON values are; a script that ends inside a step's calls ends the run as `script_end`. Each is
  counted as a step and not written, as A14's step past the room is. A `world_call` entry that follows no machine's
  entry is `action_not_offered`.
- **A27. A host invocation is ended by an invocation actor, the host's choice or the script's.** A machine is added
  with the invocation types the host serves it (`Host::add_machine_serving`); the invoker of each type records an
  invocation as it starts and forgets it as the machine cancels it. An invocation actor
  (`Host::add_invocation(session, type, completions)`) holds one or more completions, each a completion or a failure
  with its `_event.data`; it is runnable while its machine has not ended and runs an invocation of that type, and its
  alternatives are each running invocation, in the order they started, with each completion. Its step ends the
  invocation through `complete_host_invoke_in` or `fail_host_invoke_in` and writes a `host_invocation` entry: module
  `HostInvocation`, action `Complete` or `Fail`, arguments `session`, `type`, `invoke` and `data`, and what the
  machine's door told as the ending entered its queue. A replay refuses an actor that is no invocation actor
  (`no_such_actor`), one with nothing to end (`actor_not_runnable`), another session, type or invocation
  (`action_not_offered`) and a completion it does not hold (`outcome_not_offered`). The host refuses an invocation
  actor of no completion, of a session that is no machine added before it, or of a type it does not serve that machine.
- **A28. The judge reads both kinds** (A22): `docs/formal/sim_schedule_inbox_service.json` passes over a `world_call`
  by its kind alone, a row that names neither an action nor what was told, and reads what a `host_invocation` told as
  its machine's, by `args.session`. An invocation actor is neither an owner nor a poster of the door.
- **A29. A deployment of the kit may name the lanes whose hosts run it** (`lanes`); a host passes over a deployment
  that names others, with its runs. The kit's seam with its simulated world (`sim_latch` over `latch`), the host
  invocation ended under a seed and completed by a script (`sim_job`), and the script whose world answer the contract
  does not admit name `rust` alone.

What the C11 half needs, after ADR 0170 order step 4 (the C11 harness and the C11 world prototypes it proves against):

- A generated C11 simulated world over the world prototypes, trying the same values in the same order (A24) and
  writing the same answer texts, its chooser lent by `sce_c_sim` per machine step as A25 says; a machine whose start
  calls it refused as A25 says.
- Host invocations in `sce_c_sim`: a machine added with the types it is served, the invocation actor, its
  alternatives and its entry as A27 says, the ending reported through the machine's `_complete_host_invoke`, and the
  replay refusals of A26 and A27.
- The C11 host test then drops its pass over `lanes`, the kit's deployments drop `lanes`, and the test's counts of
  runs become the Rust test's (sixteen runs, nine under a seed).
