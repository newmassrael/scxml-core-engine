# ADR 0115 — A protocol is specified by what it promises, refined to what it does, traced from the code that does it, and a gate runs all of it

- Status: Accepted (2026-11-22, by the owner), in its third draft: D7 to D11 were added and D13 corrected at the owner's
  order, and the sources checked. D5's gate, and D1 and D2 for two models, were built before it was accepted, at the
  owner's order. Amended 2026-11-22 by the owner: D15, with what it changes of D7 and D8. Amended 2026-11-23 by the
  owner, at a consumer's requirements for a proof made at the level of a design: D7 takes a codec by its values and
  refusals, a connector of every kind by its promise, and the faults of a channel as parameters; D8 gains its converse.
- Amended 2026-11-29 by the main session under the owner's standing rule, at a consumer's report that every behaviour
  of its machines ended at the count of events from outside, so that no property of progress could be judged and a
  search took over half an hour: D15 gains a properties document's assumption `<sce:arrival when="settled"/>`, under which time and the environment
  wait for the machine to settle, and the bounds and guarantee it brings (section D15, "A properties document may assume
  that the environment waits").
- Amended 2026-12-04 by the main session under the owner's standing rule, at a consumer's transport statechart: D15's
  time is a second module in explicit time that refines the document's untimed module (section D15, "The timed module
  refines the untimed one").
- Amended 2026-12-09 by the main session under the owner's standing rule, at a consumer's `sce-static` machine whose
  properties could say nothing of the data it keeps to itself: D16, a machine's own invariant
  (`<sce:invariant id cond>`), stated in its properties document and judged with them, apart from D15's guarantees and
  no part of any contract (section D16).
- Amended 2026-12-10 by the main session under the owner's standing rule, at a consumer's report that six properties
  took twenty-one runs of TLC and four hours, each run exploring the same state graph again, and gave no verdict: every
  check of a document's states, the parts of its guarantees made stronger among them, is decided over the graph of one
  run, and only a violation or a witness is run again (section D15, "One search for many checks").
- Amended 2026-12-11 by the main session under the owner's standing rule, at the same consumer's runs: the graph of one
  run labels each state by a variable of its own for each check, evaluated in the step ("Labelled by the step"), and
  the judge writes that graph by its own writer, which TLC loads, a record of fingerprints and labels for each state and
  step (section D15, "Written by the judge's writer").
- Amended 2026-12-11 by the main session under the owner's standing rule, at the same consumer's report that a
  judgement made five searches, one of its three temporal properties together, which TLC ended at a violation it did not
  name: each temporal property is a run of its own, every macrostep ending and the machine settling again among them,
  as properties judged under fairness the graph of the states cannot decide (section D15, "Each progress check a search
  of its own").
- Amended 2026-12-11 by the main session under the owner's standing rule, at the same consumer's figures of one
  search's memory and processors: the searches a judgement plans are made up to `--jobs` at the same time, each given
  an equal share of the processors and memory the judge was given, and what each found is said in the plan's order
  (section D15, "Searches made at once").
- Amended 2026-12-11 by the main session under the owner's standing rule, at a consumer's guard whose deadline a
  leads-to was reported violated on a run in which events from outside came one after another, each as the machine
  settled: a send pending is owed its coming due strongly, by the send and not by its mark, and the clock its ticks
  strongly (section D15, "A send is owed its coming due however often its turn is taken away").
- Amended 2026-12-14 by the main session under the owner's standing rule, at a consumer's account and claim services,
  whose run of every macrostep ending held under weak fairness to each send and ended with no verdict under strong: a
  machine that makes no send with a delay is owed nothing of its sends, and its live specification holds no fairness of
  them (section D15, "A send is owed its coming due however often its turn is taken away", "What TLC can judge of it").
- Amended 2026-12-14 again by the main session under the owner's standing rule, closing the item the amendment before
  left open: a machine that makes a send with a delay is owed its sends by the first send pending of each kind, one
  conjunct by kind and none by send, the same fairness in a form whose normal form does not grow with the capacity
  (section D15, "One conjunct by kind of send").
- Amended 2026-12-14 a third time by the main session under the owner's standing rule, at the run that judged each
  pair of the fixture under both forms: the equivalence of the form by kind and the form by mark is the change's
  evidence, recorded as a table of every pair, and four pairs stay in the gate as the oracle of the writer by kind
  (section D15, "One conjunct by kind of send", "Held to the form by mark").
- Amended 2026-12-14 a fourth time by the main session under the owner's standing rule, at the transport connection
  the gate judges, whose judgement took about two hours: the observation before the last is kept only where an
  `<sce:step>` reads it, a temporal property is checked once, over the whole graph, and the connection's
  explorations give three events from outside, where they gave four (section D15, "What a search keeps").
- Amended 2026-12-18 at the lanes formal-symbolic and formal-traces, whose runs of StaticHostCall under Apalache ended
  out of memory: what an `EXCEPT` that reads `@` is applied to is a name, since Apalache writes `@` out where TLC binds
  it (section D15, "Labelled by the alias").
- Amended 2026-12-11 by the main session under the owner's standing rule, at a consumer's exploration of three
  deployments, in one of which a feature is off: what stays possible may be asked from where a condition holds,
  `AG (from => EF cond)`, by the `from` of `<sce:possible>` (section D9, "Amended 2026-12-11").
- Amended 2026-12-18 by the main session under the owner's standing rule, at four items of the landing queue refused
  after hours for two commits that changed a proved file's contracts and named no reason, whose repair was a reworded
  message: D11's judge is asked of each commit as it is made, by `commit-msg`, with the verdict the gate gives, and the
  gate stays the judge of a push's ranges (section D11, "Amended 2026-12-18").
- Amended 2026-12-25 by the main session under the owner's standing rule, at landing item 1024, refused 33 minutes into
  its judgment for the generated modules the landing queue had written with a check changed among them: the branch
  brings them, and `pre-push` refuses a tip whose generated modules another semantics wrote, at the submission
  (section D11, "Amended 2026-12-25").
- Amended by: ADR 0117 (D1): D13's first module is the `https` client's core, separated from its native shell
  (`https/client_core.rs`), and its numbers (`https/client_mailbox.rs`) are the first proof.
- Amended by: ADR 0119 (2026-11-28, the owner): a level of quantity; a document's probabilistic model is generated
  from the same tables, held to the TLA+ model and checked by Storm; D15's properties gain forms of quantity.
- Amended by: ADR 0146 (2026-11-26, the owner): the judges of every level are `sce-codegen formal`, run on a manifest
  it is given (D5), with the tools pinned by the judge and not by a manifest (D13), D11's refusals in the judge, and
  D7's module and D4 and D8's traces judged by its one runner.
- Amended by: ADR 0147 (2026-11-26, the owner): the Scope gains ADR 0084's door, the one concurrency of every runtime,
  proved as a concurrent object: a promise, a protocol refining it, every runtime's history linearizable to it.
- Amended by: ADR 0165 (2026-11-29, the main session under the owner's standing rule): D11 and D13, an entry of
  `docs/formal/proofs.json` names the crate root its file is read from and the specification files it includes,
  and every included file is held by D11's isolation as a proved file's contracts are.
- Amended by: ADR 0164 (2026-11-29), D7 and D10: a document's model holds an inductive value in its canonical preorder
  form, computes over it by folds (each structural recursion as `ApaFoldSeqLeft` over its frames) and names the node
  bound an exploration judged it at; and an algorithm's signature may hold `<sce:measure param>`, an element apart
  from a loop's `<sce:decreases>`.
- Amended 2026-11-27 by the owner: Apalache is approved as D3's tool, the dependency the first question decided at
  acceptance left to the owner's approval when its step came. It is pinned by the judge with TLC and Verus (ADR 0146,
  D3). TLAPS is not approved, and D3 decides per theorem whether it would be worth its upkeep.
- Amended by: ADR 0166 D7 (2026-11-29, accepted, not yet built): a document with type parameters has no model and no
  proof of its own; the generated model, a contract's proof (D10) and a proof obligation are of each instance, which
  is a written document to every level.
- Amended by: ADR 0162 (2026-11-29): D15's "a real number" with no translation is a binary one; a decimal is
  translated as its integer coefficient, and a step of TLC's search that forms one past TLC's integers is cut and
  counted (`integer-range`), judged whole by Apalache (built 2027-01-02).
- Amended by: ADR 0156 D16 (2026-12-02, the main session under the owner's standing rule): D8's converse gains the
  paths that take every row of a machine's transition table, chosen by trap properties under D15's assumptions and
  replayed by every lane as D15's scenarios are; a selection of none, or a lane that replayed none, is refused
  (`formal/no-paths`).
- Amended by: ADR 0156 D17 (2026-11-29, accepted with the review's amendments): D7's generator translates a
  `sce-static` document's typed values (integers of every width, enums, records, unions, optional values, lists, texts
  as code points, byte strings, maps in put order, sets), its checked expressions, its statements, its events' data,
  its host calls as outputs and its host-run invocations' results as the exploration names them (D15); D8's runs and
  scenarios carry their data at every step; TLC's 32-bit integers are a bound named `integer-range`, and a loop with no
  measure one named `loop-passes`. Apalache judges each width's whole range once `AppendixD.tla` is read by it, ADR
  0156's order step 2a.
- Amended by: ADR 0179 (2026-12-02, the owner): D3's theorem for every size is proved by TLAPS on a skeleton the
  judge generates from a `theorems` entry of the models manifest.
- Amended by: ADR 0211 (2026-12-08, the main session under the owner's standing rule): D1 and D2, what a protocol
  refines is any other module the manifest declares, a model with runs of its own among them, which may refine a
  third, and `abstract` says only that a module has no run; D4, a run of code that is no document's is read against a
  model a person wrote, through a map module its repository writes, by the cursor every trace module shares; D5, a
  module `sce-codegen model` wrote names the semantics modules it was written against, and the judge refuses one
  written against others.
- Amended by: ADR 0151 (accepted 2026-11-28; D7 and D10 there, steps 4 and 7 of its order of work): D7's generator
  translates a view as its relational meaning (`docs/formal/View.tla`), so a machine that holds one has a model;
  D15 admits two properties of two runs, `<sce:noninterference view>` of a view and `<sce:noninterference/>` of the
  machine, each judged by TLC on the machine's self-composed model, and every other property of two runs stays
  refused.
- Date: 2026-11-22
- Written under the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost
  ignored) at the owner's question whether TLA+ can be designed and applied so, and whether SCE can meet what a survey
  of the field asks of it (reasonable.io, "The internet discovers TLA+. Now what?", 2026-09-25).
- Amended by: ADR 0214 (2026-12-08, the main session under the owner's standing rule): D15, the observation a
  property reads says what the macrostep sent out of the session, read by `sent(...)`; an event a machine that
  sends takes and the exploration does not give is a named bound; and a properties and an exploration document
  may be of a deployment, whose product is judged at the cutoff the exploration names.
- Amends (each amended document gains an "Amended by: ADR 0115" line in the landing that moves it): `docs/formal` (a
  README that states the levels), `scripts/formal`, the gate registry, ADR 0113 and ADR 0114 (their "Order of work" gain
  the levels below), `docs/SCE_TRANSITION_TABLE.md` (a run read against a model), `SCE_FORGE.md` section 4.12 (an
  algorithm's contract, D10), `docs/SCE_TEST_PROFILE.md` (a trace is evidence).
- Scope: the models of `docs/formal`, the Rust host core's protocols first, and the `sce-static` documents. A generated
  machine's output does not change.
- Related: ADR 0034, ADR 0062, ADR 0064, ADR 0089, ADR 0091, ADR 0113, ADR 0114, RFC §synth-5-P (GenMC, which judges the
  atomics of the code itself).
- Amended by: ADR 0179 (2026-12-11, "Amended 2026-12-11: step 5 on the judges of ADRs 0217, 0220 and 0221"):
  Values.tla's `RepeatStrict` and `FoldSeqLeftStrict` fold their record through `Iteration`'s `FoldUpTo` and
  `FoldSeqLeft`, and DocumentTables.tla's folds are `Iteration`'s; the text the checkers read of each is Apalache's own
  fold, so what TLC and Apalache evaluate is unchanged.

## Context

Six models were under `docs/formal`. They found real defects, and each holds small configurations explored whole, with
others in which one part is taken out and TLC must find the violation. What they are not:

1. **Nothing ran them.** No workflow, gate or declaration of bx called `scripts/formal/check.sh`. And its pin was of a
   rolling pre-release whose asset is replaced, so a machine that fetched TLC later was refused: found on the first run
   of the gate on another machine.
2. **They are bounded**, and all but one state no liveness.
3. **They state invariants and no promise.**
4. **They do not judge the code.** A model that holds and a program that differs are both green, and the two drift as
   each is edited.

The fourth has an answer here that other systems have not. A protocol is a hand model because the program is a hand
program. In SCE the document is the source of both: the machine is generated from it in seven languages, so a **model
generated from the same document** cannot drift from the code by editing one of them. What remains is the question every
compiler has, whether the generator was right, and it has a textbook check (translation validation, Pnueli, Siegel and
Singerman 1998), which ADR 0091 applies to its exports.

## The textbook structure

- **A specification is what a user may rely on**, and an implementation is another that refines it (Lamport 2002; Abadi
  and Lamport 1991).
- **Bounded exploration finds errors; an inductive invariant shows their absence for executions of any length, and a
  proof of it for any size.** Apalache checks the step of an invariant symbolically and, as its authors say, with every
  parameter fixed and every state finite (Konnov et al., OOPSLA 2019); TLAPS proves it for every size.
- **A trace accepted by the specification ties a program to a model** (Cirstea, Kuppe, Loillier and Merz, SEFM 2024).
- **A generator is checked by checking each output**, not by proving the generator (Pnueli et al. 1998).
- **A semantics is written once** and a program of the language is data for it (an operational semantics; ADR 0064).
- **Safety alone is met by doing nothing**, so progress is stated under fairness (Lamport 1977; Lamport 2002, chapter
  8).
- **Linear time is enough for what must hold of every execution, and cannot say that an option stays open**; branching
  time can (Emerson and Halpern 1986). Lamport (2002,
  8.9.3) holds that such a property is never a useful assertion about a system, and may be one about a specification:
  that what its environment may do has not been shut out.
- **A contract is a precondition and what follows from it** (Hoare 1969, who proves it of a program that ends and leaves
  its ending to another proof); a language can check it as the program runs (Meyer 1992, Eiffel) or prove it before,
  with its ending (Lattuada et al., Verus, SOSP 2024).
- **A check that cannot fail shows nothing**, and a check nobody runs decides nothing.

## The levels

| Level | Holds | Verdict |
|---|---|---|
| 1. Promise | what a user may rely on, no mechanism | read by a person (D1) |
| 2. Protocol | refines the promise, parts each needed | TLC, whole, small (D2, D5) |
| 3. Theorem | the few that matter, for every size | Apalache, TLAPS (D3) |
| 4. Document | the model generated from the document | TLC over the generated module (D7) |
| 5. Run | a run of the code is a behaviour of the model | TLC over the trace (D4, D8) |
| 6. Function | an algorithm meets its contract; the core's decisions refine the protocol | Verus (D10, D13) |

## Decision

### D1. The promise is a module

Each protocol has an **abstract module** that says what its user may rely on and no mechanism: `AtMostOnceService` and
`JournalService`. It is short enough for a reader to judge by eye and is the sentence a document quotes.

### D2. The protocol refines it

Each protocol module instantiates its abstract module with state functions and TLC checks the abstract `Spec` as a
property of every holding configuration. Where the mapping needs history or prophecy, the variable is added and named as
one. The refinement was written for both protocols on 2026-11-22 and checked; with each part taken out in turn, TLC
finds the promise broken for 12 of 13, and the thirteenth (a clock in place of a position) breaks an answer the promise
does not speak of, which its run says. It also changed the promise: the first `AtMostOnceService` let a request end
unanswered without a fault, so a protocol without its handshake refined it, and the promise now says that nothing the
network does ends a request.

### D3. The few theorems that matter are proved for every size

An **inductive invariant** is written for at most once (ADR 0113, D4 and D5) and for a follower that misses nothing (ADR
0114, D3 and D4). Apalache checks the base case and the step at fixed parameters in the gate, which is any length of
execution at that size; TLAPS proves the same invariant for every size where the proof is worth its upkeep, decided per
theorem and written with its reason in `docs/formal/README.md`. A theorem not proved is named as bounded, and the README
is the one place that says which.

### D4. A run of the protocol code is a behaviour of the protocol model

`backends/rust/world` runs the Rust host core under virtual time over a network it owns and keeps a trace, and the
server suite kills and restarts processes at chosen points. The code reports the events its module names through a
**trace port** of the core, empty unless a test installs one, never on a release path. A run is written as a TLA+ module
holding its sequence, and a trace specification constrains the protocol's next-state relation to it. TLC accepts the run
or names the event it cannot explain. An event may leave a variable unsaid, and that is a danger and not only a
convenience: the authors of trace validation report that an incomplete trace may be accepted though the run was wrong,
in the extreme a trace that says only its length. So a trace declares, per event, the variables it must say; a run that
leaves one unsaid is refused; and the check has an altered run per event kind that it must reject.

### D5. A gate runs them, and the manifest is complete

`docs/formal/models.json` declares every module and configuration, the **parts** of each protocol, what each run must
answer and what each module refines; `scripts/formal/models.py` judges them and `scripts/gates/formal-models.sh` is the
gate, with a workflow of its own. Refused as a verdict: a module or configuration not declared; a part no run takes out;
a violating run that takes out something else or finds another invariant; a holding run that does not check the promise,
or whose count of distinct states moved; a run that takes a part out and does not say whether the promise is broken
without it; and a property a holding run checks that no run shows to fail. The last is the owner's order of 2026-11-23:
an always-true property passes every model, so what is shown is not that a property can be altered to fail (Spencer et
al., TLA-Prover, 2026, alter the property) but which part of the protocol it stands on. Applied to the models of that
day, twelve properties had no such run: ten have one now, each by taking one part out or going against one assumption,
and two of `BroadcastLogWrapped` were arithmetic and were taken out. "Could not run" (exit 3) is the answer without Java
or TLC. TLC was a stable release pinned by its digest, 1.7.4; since 2026-12-10 it is the commit `932d35ec2b9f` of
its 1.8 line, pinned by the digest of its source and built from it (ADR 0146 D3), since its 1.8 line has no release
whose bytes stay put.

### D6. Assumptions are named

Each module opens with what it takes as given and the code must be shown to have: a transaction is atomic and durable; a
fence is judged where the data is; a counter is never given twice; a clock may lag and never runs back for one process;
authentication proves a name. An assumption is a named constant or conjunct, so a run that takes it out is a run of D5.
Cryptography is assumed. The README lists the trusted base of every level: TLC, the pinned toolchain, the generator of
D7 as far as D8 does not check it, the compilers, the operating system.

### D7. A document's model is generated from the document

- **One semantics.** `docs/formal/scxml/AppendixD.tla` is Appendix D once, over tables: configuration, the selection of
  transitions, entry and exit sets, microstep and macrostep, the two queues, the delayed sends and their cancellation,
  as ADR 0064 runs it once in the runtime. It is written in the order and the words of the recommendation, each operator
  citing its section, and is the model's only place of SCXML.
- **A document brings tables and behaviour.** `sce-codegen model` writes `<machine>.tla` from a `sce-static` document:
  its states, its transitions by the row of its transition table, its variables with their types, and each `cond`,
  `<assign>`, `<sce:call>` and algorithm body as operators. The numbers of a build (bounds, named limits) are constants
  of the module. The data of a document are unbounded in the model only where they are in the document, so a finite
  exploration needs **domains**: an exploration document (D15) names the values each input may take and the most events,
  and is no part of the machine's document; a build never reads it.
- **A codec is a partial function of values** (amended 2026-11-23). The model holds values and never bytes. Of a codec
  `C` it needs two things: which values its encode refuses, `Refuses_C(v)`, and the round trip of every other value
  (ADR 0058 §5, law 1), so a receiver holds the value that was sent, and a frame stands in the model as the value it
  carries. `sce-codegen model` writes `Refuses_C` from the one analysis of when an encode refuses
  (`codec_totality::refusals`, ADR 0065 §2), one disjunct per refusal by its kind: a length, a count or a depth past
  its bound (ADR 0077 §1), a value outside its `sce:range` or an all-zero `sce:nonzero` string (ADR 0100 §6), and
  whatever kind the analysis names after this. A value that a type already rules out (ADR 0065 §6, and a tag that a
  refusal covers, ADR 0100 §2.3) is no disjunct: it is not a value of the type, and an exploration that names one is
  refused. What a refused encode does is the document's, as each lane runs it: the outcome `encode-refused` (ADR 0111
  D3) or `error.communication` (§scxml-6.2).
  - The receiving node has one refusal more, and it is the deployment's: a value inside the bound and past what a storing
    form of that node holds is refused there with `CapacityExceeded` (ADR 0077 §7). `StoreRefuses_{C,n}(v)` is a
    predicate of the node, from the deploy input's `capacity:`.
  - A frame that a decode refuses for its bytes is no value. It enters only as a fault of the channel (`corruption`,
    below), and its effect is what the receiving runtime does with a refused frame (ADR 0100 §8). A frame that decodes
    as another value than the one sent is not modelled: a checksum and an authenticator are assumed, as cryptography is
    (D6).
- **Every connector enters by its promise** (amended 2026-11-23). An event from outside is any event of the document's
  alphabet the domains allow. A machine meets another machine through a connector, and each kind of connector is one
  module of `docs/formal/scxml/` that states what a user of it may rely on (D1), never how it is built:
  - a Mesh binding: `MeshChannel.tla`, a channel per binding with the faults below;
  - a link (ADR 0111): `LinkChannel.tla`. Per instance, its stages, each a queue of batches the driver takes in strict
    priority and in the order they were armed (D3); its pool of `c` slots, lent and given back (D4); each operation's
    outcome as the value D3 names, `encode-refused` included, from `Refuses_C`; the instance's opening and closing as
    events of its driver, which is environment; and under it a channel with the faults below, which a stream transport
    sets to none but loss of the whole link;
  - a `queue`: its sequential specification, a first-in first-out list of capacity `c` that refuses a writer when full;
  - a `broadcast-log`: the abstract data type of ADR 0062 §2, read by cursors its readers own, with `Lagged`.
  A connector that two execution contexts share is used through its sequential specification, which is sound because
  each implementation is linearizable and linearizability is local: "a system is linearizable if each individual object
  is linearizable" (Herlihy and Wing 1990). That each one is linearizable is the connector's own obligation, judged
  where it is built (ADR 0062 §6; RFC §synth-5-P under GenMC), and the README names it as an assumption of this level. A
  kind of connector with no promise module is refused by name, as a construct with no translation is (below).
  A deployment's machines and the connectors between them are composed into one model and checked together; a
  macrostep is one step, as Appendix D runs it to completion, and the steps of machines that share no execution context
  interleave.
- **The faults of a channel are parameters** (amended 2026-11-23). A Mesh binding's channel, and the transport under a
  link, are described by five, each with one meaning:
  - `loss`: a message may be lost;
  - `duplication`: a message may be delivered more than once;
  - `reorder`: two messages may be delivered in another order than they were sent;
  - `delay`: the moments between a send and its delivery, `[min, max]`, with `max` unbounded for an asynchronous
    channel, and optionally a moment the environment chooses from which `max` holds, the second of Dwork, Lynch and
    Stockmeyer's partial synchronies (1988: "the bounds are known, but are only guaranteed to hold starting at some
    unknown time"); time is D15's;
  - `corruption`: a frame may arrive that the decode refuses (above).
  The default of each is what the deployment gives: the binding's `ordering:`, `delivery:` and `receipt:` and the
  transport's own guarantees, so a deployment is modelled as it is deployed. A variant of a design sets them, and where
  it sets one depends on what that does to a verdict:
  - a fault a variant **adds** is set in its exploration (D15). The channel has more behaviours, a property that holds
    of it holds of the deployed one, and nothing is claimed that was not judged;
  - a fault a variant **takes away** from what the deployment gives is an assumption of the environment, set in the
    properties document and listed with every verdict as *not discharged*, or as discharged by the transport's
    conformance kit where one holds it;
  - a limit on how many faults happen (at most `k` losses) cuts behaviours and is a bound: the exploration names it, and
    a verdict that reached it says so (D15).
  A channel that loses is **fair lossy** unless the properties document says otherwise: it creates no message, and "if
  an infinite number of messages are sent, an infinite subset of these messages is received" (Basu, Charron-Bost and
  Toueg 1996). It is the channel's fairness under D9, a strong fairness of its delivery, so a protocol that sends again
  can be shown to progress and one that does not is shown not to. A channel that loses with no fairness has no progress
  property, and the manifest says so.
- **A kind with no translation is refused by name**, as a lane refuses a construct it does not lower. A refused document
  is recorded and has no model, never a partial one.
- A document's properties are declared in SCE's own terms (D15), each named by the `sce:req` token it states, so a
  requirement, the property that judges it and the verdict are one thread, and a requirement with no property is listed
  as one. `sce-codegen model` writes them as operators of the module; a property D15 has no form for is written in TLA+
  beside it (`<machine>.properties.tla`) and is listed as one.

### D8. A run of every backend is a behaviour of the generated model

The scenarios every lane replays are runs of the code whose transitions are told by row (ADR 0089) and whose snapshots
are recorded. Each run of a document that has a model is written as a trace and accepted by the model, lane by lane:
this is translation validation of the machine generator, by the runs and not by the generator's proof. The theorem held
is:

> for every document with a model, every lane and every scenario, the lane's run is a behaviour of the model.

- The same check binds `AppendixD.tla` to the recommendation: the W3C corpus run by the Interpreter is accepted by the
  semantics, and a semantics altered in one operator rejects a run of it (the part-taken-out rule of D5).
- A lane whose run is refused is a defect of the lane, the model generator or the semantics, and which is settled before
  any is edited.
- Runs drawn at random over an exploration (D15) are runs the model accepts too, beside the scenarios.
- It judges executions; D3 and the exploration of D7 judge the rest.

**Its converse: a behaviour of the model is a run of every lane** (amended 2026-11-23). The theorem above says the code
does nothing the model does not. The converse is conformance testing, in which tests are derived from the specification
and run against the implementation (Tretmans 1996), and it shows that what the model found is what the code does. A
machine is deterministic in its events, its moments and its host's answers (D15), and the choices of a generated model
are its environment's alone, so one behaviour of the model fixes the inputs of a run and the observations it must make.
- **What is replayed.** Every behaviour TLC reports of a generated model, before it is reported as a verdict: a
  violation and a witness (D15), a run in which time stops, a macrostep that does not end; and behaviours drawn at random
  from the model over its exploration (TLC's simulation), beside D8's runs drawn over the same exploration and given to
  the code. A counterexample that no lane reproduces is a defect of the model, its generator or the lane, settled as
  above, and is not reported as a verdict about the document.
- **Where.** A behaviour of a composed model is replayed on every lane for each machine by its projection: the events
  that cross that machine's boundary, with their moments and the host's answers, which is a scenario as every lane
  replays one. It is replayed whole, the faults of its channels included, on a lane whose harness owns the network:
  `backends/rust/world` first (D4). A lane with no such harness replays the projections and says that it does not
  replay the whole.
- **What it shows.** Tretmans calls a test suite sound when it "can only detect nonconformance", and exhaustive when
  it can only assure conformance. These replays are sound in that sense: a lane that fails one does not conform, and a
  lane that passes all of them conforms on the behaviours explored and no further, which the exploration's bounds name.
  With the theorem above, the code and the model are shown to agree on those behaviours, in both directions.

### D9. Every model says what must happen, and what must stay possible

- **Progress.** Every protocol and every generated model states liveness under named fairness, or the manifest says why
  it has none. A model whose safety holds because nothing moves fails its own liveness.
- **A liveness that cannot fail shows nothing.** A behaviour cut off by a constraint ends in stuttering, where the
  fairness it would have met is false, so any progress holds of it (Lamport 2002, 14.3.5). A run that checks a temporal
  property has no constraint, symmetry or view, and every progress property has a run that takes its fairness away and
  must violate it. Fairness is asked only of steps the protocol itself may take, so it adds no safety of its own
  (machine closure, 8.9.2).
- **Branching time where a specification must leave something open.** "From any state a new election can still be
  started" is `AG EF p`, which linear time cannot say. TLC explores the whole graph and writes it (`-dump`), and
  `scripts/formal/models.py` decides `AG EF p` over it: every reachable state is in the backward closure of the states
  that satisfy `p`. It needs no other tool and it decides exactly that form and no more. It is a statement about the
  specification, of what its environment may still do; a thing the system must do is progress, and is stated as that. A
  module states each with a name, and the manifest declares it.
- Strategic properties (`ATL`) have no place: no document here states one.

**Amended 2026-12-11: what stays possible from where a condition holds.** A consumer explored a machine under three
values of its deployment, in one of which a feature is off. From the states of that deployment the feature's states are
never reached, so `AG EF` over the whole graph fails, and rightly: the document could not say that they stay possible
wherever the feature is on. The textbook form is `AG (from => EF cond)` (Clarke, Grumberg and Peled, *Model Checking*,
1999): from every reachable state where `from` holds, a state where `cond` holds can be reached. `<sce:possible>` takes
it as an optional `from`, the word `<sce:leads-to from to>` already gives the condition an obligation starts from; the
`unless` of `<sce:recurs>` excuses a guarantee from some moment on, and the `when` of `<sce:arrival>` is a moment of
the environment, so neither names this. `from` is a condition as `cond` is, read over the same observation (a value the
machine publishes, its states, an observer), and `previous()` in it is refused as in every form but `<sce:step>`. The
graph that decides `AG EF` decides it: the module that labels each state carries `from` beside `cond`, and every state
where `from` holds must be in the backward closure of those where `cond` holds. Without `from` every state is asked, as
before. A part of `from` made stronger is made true (the guarantee is stronger asked from more states), so a `from` that
no reachable state meets leaves `cond` vacuous and is said so. A witness, and a verdict not judged because a bound may
have cut the way, are said as for every `<sce:possible>`. Over a family of more than one session of a deployment
(ADR 0214, the amendment of 2026-12-09, S6) the element does not say whether each session is asked from its own
condition or one from any, and it is refused by name.

### D10. An algorithm's contract is checked by Verus

An `algorithm` is a pure, bounded, total function: the shape a deductive checker is best at, and a construct of SCE's
own.
- **The contract is the document's.** `<sce:require>` is its precondition; `<sce:ensure>` and, on a loop,
  `<sce:invariant>` and `<sce:decreases>` are added to the kind, in the algorithm's own expression language, so a
  contract is one expression of the document and every lane's generator reads it (a lane that has no checker keeps it as
  a documented contract and refuses nothing).
- **The proof is of the code that runs.** The generator writes the Rust of an algorithm that carries a contract in a
  form Verus checks and a Rust compiler builds, so there is one rendering and no second to drift from it. Where the
  pinned Verus cannot check a construct the algorithm uses, the contract is refused by name for that algorithm. The lane
  that proves it is declared, and its proof is in the gate.
- **First:** one algorithm of the standard library whose contract is not trivial (`sce:std/rate/gcra_admit`
  is the candidate: its arithmetic must never overflow and its decision must be monotone).
  What it costs, and what it finds, decide how far this goes.

### D11. The specification cannot be edited to make a check pass

An agent or a person that is asked to make a check green must not be able to do it by changing what is checked.
- The promise modules, the abstract modules of D1 and the contracts of D10 are changed by a commit that changes nothing
  else and names the reason; a gate refuses a commit that edits one and the code it judges together.
- A proof or a check that contains `assume`, `admit`, an `OMITTED` step, a `PROOF OMITTED`, or a model constant that
  makes a guard true is refused, by name, in the same gate.
- The manifest pins the numbers of states, so a model narrowed until it holds is seen, and every part has a run that
  fails without it.
- A check judged by an agent is judged again by another that reads the specification and the verdict and not the first
  agent's account.

**As landed (2026-11-23).** `tools/git-hooks/spec_isolation.py` judges each commit of a push, as `pre-push` and so the
landing queue asks it. What a check says is read out of the commit's parent: a promise module whole; in another module
the properties a holding run checks and what only they are made of; the checks of a configuration; in the manifests a
model, run, part, progress, proof or mutant, and what a run must answer; the contracts and checked callers of a proved
file. A commit that changes one of these changes documents beside it and nothing else, not the rest of the module, a
count, a bound, the proved file's code, a judge or any other file, and names its reason in a bullet (`- Spec: <why>`).
What is added is no change. `models.py` refuses `OMITTED` and `AXIOM`, as `proofs.py` refuses what Verus would take on
trust. It was found the day it was written, by its first case: the commit that took two properties out of a model and
gave the rest their runs was one, and is two. What it does not see: a definition the protocol's steps and a property
both use is the model's, so a check made hollow through it is seen by the runs that must fail (D5) and not here; a rule
that is itself changed, which is a commit of its own and a person's to read. D10's `<sce:ensure>` joins it when it is
built, and the second judgement (the last bullet) is not a gate's: it is asked of whoever runs two agents.

**Amended 2026-12-18: judged at the commit as well.** The rule is one commit's own, its files and its message, yet it
was judged only by the gate `formal-isolation` over a push's ranges, which the landing queue reaches hours after the
commit. On 2026-12-18 four items of the queue (927 to 930) were refused that way, for two commits that changed
`backends/rust/formal-spec/view.rs` and gave no bullet `- Spec: <why>`; the repair was a reworded message. A rule of
one commit belongs where the commit is made, where it costs nothing.
- **The hook asks the same judge.** `commit-msg` (`tools/git-hooks/formal-isolation-gate.sh`) writes the commit being
  made as an object no ref names, the index's tree under the parent the commit will have with its message as git keeps
  it, and runs `sce-codegen formal isolation <parent>..<that commit>`, the command the gate runs. The hook holds no rule
  and no classification of its own, so the commit and the gate give one verdict of one commit by one command.
- **Not a declared list of paths.** What a commit changes of a check is read out of the parent by parsing what the
  manifests declare: a property and what only it is made of, the checks and bounds of a configuration, the contracts of
  a proved file. A path decides none of it (a model's module changes beside code unless a property of it changes), so
  a data file read by the hook could name only paths, and a hook that read more would be a second judge, which ADR
  0146 rejects ("A copy of the judge in the consumer").
- **The commit judged is the one git makes.** Its parent is HEAD, or for an amend, which git does not name to the hook,
  HEAD's parent: a message that carries HEAD's `Change-Id` is HEAD written again (COMMIT_FORMAT.md, "Trailers"). As
  the gate does, the hook judges no merge (a merge is judged by the commits it brings) and no first commit; nor a
  `fixup!`, `squash!` or `amend!` commit, which is folded into the commit it names before a push carries it.
- **A missing generator is a stated skip.** A commit builds nothing, and a generator built from other sources may hold
  another judge, which would refuse or pass a commit the gate does not. So the hook asks the shell locator for one built
  from the sources of the tree (`sce_codegen_current`), and where there is none it says the commit was not judged and
  leaves it to the gate, as pre-commit leaves a missing clang-format to CI and staged mutation anchors that read a
  generated tree to the sweep. The cost of the choice: in a fresh worktree, which holds no build, the commit is judged
  by the gate alone, as before. `SKIP_COMMIT_MSG=1` waives it with the format.
- Its test is `tools/git-hooks/test-formal-isolation-commit.sh`, which the gate `tree-hygiene` runs with the generator
  its `cargo test` built: through the real `commit-msg`, a change of a property with no reason, one with code beside
  it, an amend that puts code beside one and an amend that takes the reason out are refused; the same change with its
  reason, a change of the model beside code, a merge, a `fixup!` commit, and a commit with no generator to ask are made.

**Amended 2026-12-25: a branch brings the generated modules whose checks it changes, and is told so when submitted.**
Item 1024 of the landing queue gave `docs/formal/AppendixD.tla` a constant, `Takers`, and left the modules the
generator writes over it to the queue's derive (ADR 0097). The derive wrote them in its one commit, which so changed
`Ref`, `Promise` and `Agrees` of twelve modules beside other files and gave no reason, and `formal-isolation` refused
it 33 minutes into the judgment. Only a branch can give the reason, so only a branch can make that commit: the queue
may write a generated module where no check changes with it, and nowhere else (ADR 0097, "Amendment (2026-12-25)").
- **Said at the submission, by a digest.** Every module `sce-codegen model` writes names the semantics it was written
  from (ADR 0211, D6), so a tree whose modules name another digest than its own semantics have is one the queue would
  write again. `pre-push` asks that of the tip of every ref it publishes (`tools/git-hooks/formal-modules-gate.sh`),
  a landing item's among them, before the queue holds the item, and refuses a stale tip with the modules, the action
  that writes them and the two commits to make. It reads a commit and builds nothing.
- **One rule, not two.** The list of the semantics' modules, the mark and the words that tell a generated module are
  `sce-build/src/formal/semantics.rs`, which the generator is compiled from and the hook reads out of the commit. The
  text of `Iteration` the checkers read became a file for the same reason.
  `the_hook_refuses_the_formal_modules_the_judge_refuses` holds the hook's answer to the judge's.
- **What the digest does not see.** A change of the generator's own templates can move a promise and leave the
  semantics as they are. The queue then writes the module, and the gate is still the first to judge it. An author who
  changes what `sce-codegen model` writes sees it before the submission with `bx --land-preview`, which makes the
  commit the queue would derive, on the queue's own path: a module it changes beyond the line that names the semantics
  is the branch's to bring.
- **Not taken: an installed generator as a tool of the hook**, as `mnemosyne-cli` is one. That tool is another
  repository's, so one pinned release is the right judge of every tree here. The generator is this tree's own, and the
  case in question is the one in which its sources have changed: a pinned one is then another judge, which "A missing
  generator is a stated skip" above rules out, and one pinned to the tree's sources is a compile of the generator for
  each candidate in the account that lands, which bx leaves to build machines. What fits is the generator the derive
  has already built: `commit-msg` asks `sce_codegen_current`, which takes a generator put at `bin/sce-codegen` that is
  of the tree's sources before any other, so the hook judges the derived commit with no change here once the queue puts
  that product in the candidate's tree before it commits. That is bx's to offer.
- **Not taken: a judgment inside the derive action.** An action's result is kept by its inputs, and the commits it
  would judge are none of them, so a kept result would answer for a commit nobody judged.
- **Not taken: the generator's sources in the digest.** Every module would be written again on every edit of the
  generator, and the modules whose text did not move would hide the one whose promise did.
- **Not taken: a refusal of whatever a derive changes beyond that line.** It refuses more than this decision does, a
  comment among it, and it would send back two items that are each whole and that only together make a stale tree.
- What holds it: `a-tip-brings-the-formal-modules-its-semantics-writes` of the registry's self-test, over a repository
  whose every listed module is moved in turn, and the cases of `tools/git-hooks/test-prepush-gates.sh` that push a
  stale and a current item through the whole hook.

### D12. The composition

The modules meet in the checkpoint: a session's state, its outbox, its journal and a member's records are one write. A
module `CheckpointWrite` states that one write, and the two protocols are instantiated over it and checked together, so
that a property of each is not broken by the other. Time is an input of it where a lease or a retention is judged, as a
clock that may lag, so that a property of a deadline is said to be one of time.

### D13. The decisions of the host core are a synchronous core, proved; the shell is thin and traced

Read from the tree on 2026-11-22: the Mesh core's decisions (`router.rs`, `inbound.rs`, `outbound.rs`, `checkpoint.rs`,
`causal.rs`, `rpc.rs`, `https/rate.rs`, `https/signature.rs`) and the session store's rules use no `async`, tokio or
lock, and `endpoint.rs` and `pool.rs` use no `async` or tokio either; the asynchronous code is in the shell
(`https/server.rs`, `https/adapter.rs`, `wss.rs`); and `pool.rs` holds most of the locks and threads. The structure is
the one verified distributed systems use (IronFleet, SOSP 2015): each host a state machine whose steps are proved to
refine the protocol, and a small main-event loop that moves packets and is trusted, with the network's own behaviour
assumed. Its checker considers one single-threaded program, which the split below also asks for.

- **The core is proved by Verus** to refine the protocol module of D2, one module at a time, from the smallest that
  decides something. Where Verus cannot check a construct the core uses, the core is written so that it can, and the
  change is judged by what D4 and the suites see, not by the proof.
- **The lock's guarded state becomes a value with a transition function**, taken out of `pool.rs`, and that function is
  proved. What is left of `pool.rs` is who holds which lock and when, judged by a model and, for its atomics, by GenMC's
  method (RFC §synth-5-P).
- **The shell is kept thin and is not proved now.** Verus has had `async` functions and `.await` since 2026
  (`vstd/future.rs` is on its main branch, and issues on closures and `Send` futures are open), where its feature list
  of 2026-05-13 says it does not; the runtime, wakers and `Pin` polling are not covered. Verifying one costs: Lion, a
  clean-slate runtime with a Tokio-compatible interface, has about 40,000 lines of specification and proof for 3,400 of
  code. The shell moves bytes and readiness; what it may not do is decide. D4's traces judge it, and it has tests that
  drop a task at each `await`, which hold that a cancellation loses nothing a `200` acknowledged.
- **The first module (2026-11-23, Verus approved by the owner): `https/client_mailbox.rs`**, the numbers of the `https`
  client's core, and not `rate.rs` as this record first had it: the core was separated that day (ADR 0117 D1), and these
  are the rules it loses or repeats an envelope by. Proved, whatever a response is: the client acknowledges nothing it
  did not hand on, so the server drops nothing unread; in one incarnation no number is handed on twice; under `receipt:
  durable` it acknowledges nothing above what its host reported; and no number wraps. What is taken as given of the
  server (it answers from the oldest number it holds above the acknowledgement, without a gap) is a precondition, as is
  that a request acknowledged no more than the client does now, and the proof fails without either. The core keeps an
  incarnation as the number its 32 digits spell, which Verus reads.
- **How a proof stands beside the code.** A file of its own, which Verus reads alone: its contracts are attributes that
  are there only under `cfg(verus_only)`, so the same text is the plain Rust the crate compiles, and nobody who builds
  it needs a crate more. `docs/formal/proofs.json` pins Verus by digest with the Rust release it runs on, and declares
  each proof with the number of functions it verifies and the changes of the code it must refuse;
  `scripts/formal/proofs.py` is the judge, refuses a proof that takes anything on trust, and a file with a contract that
  is not declared. The contracts are tied to the functions: a checked caller takes `enter` and `take` through a whole
  response, so a contract that is weakened fails there.
- **What it cost and found.** 22 seconds to check, with eleven changes refused, and three restatements of the code (an
  index for an open range, a number for a text, the rules out of the core). It found a fault the suites had not: a
  `Sce-Mesh-First` of the last number there is made the client panic in a build that checks overflow. The suites are
  what still say that the core asks these rules (`client_core.rs`, the kit); they do not prove it. `outbound.rs` and
  `rate.rs` are next.
- **The second and third (2026-11-27): `outbound/gate.rs` and `https/rate/limits.rs`**, the decisions of `outbound.rs`
  and `https/rate.rs` taken out of them as the client's were, each declared in `proofs.json` with one refused change per
  guarantee. Neither protocol has a model of D2, so what each must guarantee is stated in its file from the document it
  serves. Of a target's outbound side (SCE_MESH.md section 10.10): no envelope is sent ahead of one admitted before it
  that still waits; an admit queues only below the bound and drops, told, only at it; every envelope admitted is sent,
  waits or is told; losing readiness is told once per edge; the count of an envelope's sends never wraps. Of the edge
  (ADR 0109, D2): a refused request spends nothing and one the rule could not judge is refused; a table never tracks
  more keys than its bound; a fresh key that is dropped is judged after as if it had been kept; an exchange is refused
  while either failure limiter refuses it, with the longer wait; `Retry-After` is the wait rounded up to a second; the
  client behind a trusted proxy is the rightmost address that is not one. A rule of `sce:std/mesh` or `sce:std/rate`
  stays the one definition of its decision: its verdict is an argument of the core, a proof takes of it what its
  document computes, and its own contract is D10's. Reading the code for these found two faults the suites had not:
  the depth the rules read was the queue's length cut to 32 bits, so a queue a checkpoint put back past that length
  would read as empty and the next envelope would overtake it; and the count of sends was taken one past `u32::MAX`
  under a policy of that many retries. Both now stop at the edge (a full queue; the envelope given up), each with a
  test. Restated for Verus: the seconds of `Retry-After` without `div_ceil` and `Duration`, and two conversions
  without `try_from`, as arithmetic of the same values. The suites see the same answers but at those two edges.

### D14. What stays assumed, and of what kind

A level names what it takes as given. Each item is of one of four kinds, and only the first two are limits that no work
removes.

| Kind | What | What we do |
|---|---|---|
| Mathematical | no procedure decides every program (Rice); asynchronous consensus with one crash cannot promise to end (Fischer, Lynch and Paterson 1985); two parties over a channel that loses cannot both know the outcome (Two Generals); a client whose answer was lost cannot know whether it was done | a theorem is stated under the assumption that makes it true (a fairness, a partial synchrony), and "outcome unknown" is a result the document handles, never hidden |
| Physical | a signal takes time and clocks disagree; a medium can report a write it did not make; a bit can flip; a machine stops | the clock may lag and never orders; a store's durability is an assumption with a name and a test that cuts the power in a virtual machine; checksums detect, and do not cure |
| Trust | the compiler, the checker, the runtime's scheduler, the TLS library, the database, the operating system | named in the README; each is a program somebody can verify (a verified compiler, TLS library, runtime or store exists for some), so it is a cost and not a wall |
| Judgement | whether the promise says what the user meant; whether a model is of this system | no tool reads a wish. The promise is short and read by a person, and D4, D7 and D8 tie the model to the code |

Two more are often called limits and are costs: a **state space** that grows faster than any machine (met by a proof,
which does not enumerate) and an **inductive invariant** that no program finds in general (met by a person, or an agent,
and checked by a program). Interleavings at `await`, an executor and cancellation are in this group: they are hard, they
are verified elsewhere, and D13 arranges that they decide little.

### D15. A document's author declares its properties, and a violation is a run every lane replays

Added by the owner's amendment of 2026-11-22. A valid document does not say which of its rests is intended, which is why
ADR 0002 refuses a liveness diagnostic; here the author says it, and a document that declares nothing is judged as it
was.

**What a property is of.** A run of a machine, as its user sees it, is a sequence of *observations*, one at the end of
each macrostep: the event it took, what it sent, the values it publishes and the states it is in (`In()`). A property is
of that sequence and of nothing private, so a machine may be rewritten under it (D1). Two documents, each of its own
kind, hold what is said:

- `sce:kind="properties"` imports the machine (or a deployment, D12) and states an **assumption** of its environment and
  the **guarantees** of the machine under it. It is the specification: it changes by a commit of its own (D11), and
  assuming more is a change of it, since it promises less.
- `sce:kind="exploration"` names the finite values and counts a search is made over. It claims nothing, is no part of
  the specification, and takes the place of D7's model configuration file.

They are not in the machine's document, which a build reads and an author edits to make a check pass.

**History is an observer.** A property that must remember is written over an *observer*: a deterministic `sce-static`
statechart that takes each observation as its event, sends nothing, and is read by nothing but the property. It never
refuses an observation, so it adds no behaviour and takes none away: it is a history variable (Abadi and Lamport 1991),
in the language the author already writes, generated and tested as any document is. A condition is then an expression of
the last observation and of the observer's states. An expression that may fail is refused: it would be neither true nor
false.

**The forms, and why they are enough.** Every property is the intersection of a safety and a liveness property (Alpern
and Schneider 1985), and every formula of linear temporal logic is equivalent to a conjunction of formulas `[]<>p \/
<>[]q` over the past (Manna and Pnueli 1990, *simple reactivity*), which are also what the deterministic automata of
Streett specify. An observer is such an automaton, and a document's properties are a conjunction. So the first and the
third form below, with observers, say all that linear time can; the second and the fourth are shorter words for what an
observer would say.

| Form | Says | Judged as |
|---|---|---|
| `<sce:always>` | a condition holds of every observation | an invariant |
| `<sce:step>` | a condition holds between an observation and the one before it | an invariant, with the observation before kept |
| `<sce:recurs>` | a condition holds again and again, unless from some moment another always does | simple reactivity |
| `<sce:leads-to>` | after a condition, another comes | `<sce:recurs>` of an observer that waits for it |
| `<sce:possible>` | from every reachable state, or each where `from` holds, a condition can still be reached | `AG EF`, `AG (from => EF cond)` (D9) |

The fifth is of branching time and says nothing of what the machine does; it says the document has not shut something
out (D9). A property of two runs compared (that what one viewer may not see changes nothing another sees) is no property
of a run, and is refused by name until a record of its own.

**An assumption is of what the environment does, and a guarantee outlives it by a step.** The assumption is written in
the same forms, over the events that arrive and never over a value or an event the machine decides: a machine cannot be
excused by an assumption about itself. It is a safety property with, where the guarantee needs one, a fairness (an event
that keeps coming). The meaning is Abadi and Lamport's (1995): the guarantee can become false only after the assumption
has. An assumption is **discharged** where the environment is a machine of SCE: the property document of that machine
must guarantee it, and the composition is checked whole (D12). Two machines may each assume the other's guarantee where
both are safety; not where either is progress, for which the same paper shows the argument fails. An assumption of a
person or of another system is listed with every verdict as *not discharged*, and is watched at run time (below).

**A bound is not an assumption.** The exploration names values and counts. One that is all the values of its type (a
`bool`, an enum) cuts nothing. Any other cuts, and so does a count that refuses a step the document would have taken:
the model records each as *reached*, by its name. A document that only copies and compares a type for equality is *data
independent* in it, and a few values may stand for all; how many, and for which properties, is a theorem with conditions
of its own, so no verdict uses it before it is read and stated here.

**A properties document may assume that the environment waits** (amended 2026-11-29, section "Amendment of 2026-11-29").
`<sce:arrival when="settled"/>` in a properties document's assumption states that the host gives the machine its next
event from outside only when it is settled: running (Appendix D's `phase = "loop"`), its macrostep ended (no eventless
transition enabled, the internal queue empty) and its external queue empty. It is a safety property over the arrival
step that reads the machine's state but constrains none of its steps (Abadi and Lamport 1995). No observation shows it,
so it is a form of its own, written only as an assumption. An exploration never states it; an exploration of a document
that states it names no count of arrivals, and one that names a count is refused.

- It is listed with every verdict judged under it as *not discharged*, unless the sender is a machine of SCE whose
  properties document guarantees it (D12). A host of the Rust runtime keeps it when: `initialize` has returned before
  the first event; each event from outside is handed by one call of `process_event`, `process_event_with` or
  `process_event_with_meta`, and never by `raise_external` or its spellings, `apply_mesh_call(s)`, or the end of a
  host-run invocation without such a call between two of them; the session never has an inbox (no `inbox()`, no
  `attach_inbox`), since ADR 0084's drain adds events at every macrostep boundary while the machine's own sends are
  still queued; and no call was cut (`truncated_event_chains` and `truncated_macrosteps` stay zero). `tick` may be
  called between those calls.
- Under it, at most one event from outside waits. The model bounds what the count bounded: the delayed sends waiting by
  the document's `sce:scheduler-capacity` (ADR 0132), and the external queue by its `sce:capacity`. A step that would
  pass either is *violated*, since the runtime refuses it, or, where no capacity is declared, a bound *reached*. A
  machine whose other values, counts and capacities cut nothing is explored whole, and its verdict can be *holds of the
  whole space*. The runtime reads its clock once per turn (`begin_turn`), and `tick` hands over one due send at a
  time, into an empty queue; so under the element `Due` is also enabled only when the machine is settled: time does not
  pass within a macrostep.
- Under it, every properties document also guarantees that the machine settles again: `<>`settled leads to itself,
  judged with the interpreter's weak fairness. A machine that never lets its external queue empty (it answers an event
  by sending itself another) is *violated*, with the run to the cycle, as one whose macrostep never ends is; this is the
  case the runtime's external-event budget cuts. Without this guarantee the machine could keep every event out, and
  every guarantee about answering one would hold for nothing. A fairness assumed of an arriving event is
  `WF_vars(Arrive(e))`, which the element makes meaningful: `Arrive(e)` stays enabled while the machine rests.
- Without the element, events arrive at any moment up to the count the exploration names, as before. A machine that
  must cope with events arriving while it is busy (a burst from a network, a post through the inbox) is judged by a
  properties document without it. A machine judged both ways has two properties documents, the second importing the
  first's guarantees. D5's `RunToCompletion` part is always judged under an exploration without the element, which
  would otherwise hide what taking it out breaks.
- The model writes it as a constant `ArriveSettled` of Appendix D's environment. `Settled == phase = "loop" /\
  MacrostepDone(Machine) /\ externalQueue = <<>>` is defined without reference to `RunToCompletion`. When the constant
  holds, `Arrive` and `Due` require `Settled`, and `arrived` stays unchanged. Appendix D's header comment says so,
  and the generator writes the capacities above.
- D8 under it: each scenario hands every event from outside to a settled machine, and each lane replays it by the calls
  listed above, with no inbox. The runs drawn at random keep the assumption. A trace from a host that breaks it (an
  arrival while the machine was not settled) is reported as the assumption broken at that step, and is not judged
  against the guarantees past it, which is the meaning of an assumption.

**Amendment of 2026-11-29.** A consumer reported that every behaviour of its machines ended at the count of events from
outside, so that no property of progress could be judged, a *recurs*-assumed *leads-to* was always vacuous, and a search
took over half an hour. The paragraph above was proposed as an exploration's element and reviewed independently the same
day; the review's seven required amendments are all taken (the assumption is a properties document's, since an
exploration claims nothing; the host conditions under which the Rust runtime keeps it, `process_event` returning when
the external queue is empty and the inbox draining at every boundary; the capacities that bound the space and `Due`
waiting too; the guarantee that the machine settles again; D5's part taken out judged without it; the model's
`Settled`; D8's scenarios and traces), as are its two optional ones (the header's wording, the model's consequence). Its
suggestion that the runtime count arrivals made while the machine was not settled is not taken here: it is a runtime
feature with its own record.

**A verdict never says more than was judged**, and is of exactly one machine, properties, exploration and tool, by their
digests; a verdict of other digests is none.

| Verdict | Said when |
|---|---|
| *proved* | a theorem of D3 says it for every size |
| *holds of the whole space* | every reachable state was explored and nothing was reached |
| *holds within* | explored, and these bounds were reached |
| *violated* | a run breaks it, under the assumption; a run found within bounds is a run |
| *vacuous* | below |
| *not judged within this bound* | a guarantee of progress whose every fair behaviour ends where a bound decides it: below (amended 2026-12-20) |
| *not judged* | the construct with no translation, or the limit the search came to |

A behaviour that ends at a bound is neither proof nor violation of a progress property. A machine whose macrostep never
ends has no next observation, and is *violated* under every property document, with the run to it.

**The properties are judged too**, in both directions, by the rule of the part taken out (D5):

- *Vacuity*: a property that holds though a part of it is replaced by what makes it stronger (a condition before a
  `<sce:leads-to>` that nothing meets is the plainest) passes for nothing, and is refused. One that holds and is not
  vacuous has a **witness**, a run in which it was at stake, written as a scenario as a violation is.
- *Coverage*: the machine is altered in each way of a closed list (a transition taken out, by its row; its condition
  made true, made false; an action taken out; an event it sends, or a value it writes, changed), and never its
  environment, which it does not control (Chockler, Kupferman and Vardi 2001). A property no alteration breaks is
  refused. An alteration no property notices is listed, and the document says why it may go unnoticed, or the set of
  properties is not complete.

**Amended 2026-12-20: vacuity is asked of the behaviours no bound decides.** A gate judged the bell of
`guard_rung_durable_properties.scxml` vacuous: its `<sce:recurs>` that it keeps telling the gate held with that send
replaced by false, so the gate's assumption it discharges did not stand and neither guarantee of the yard was judged.
Every fair behaviour of the bell's search, a ring assumed to keep coming and at most one counted, ends where the bound
refuses the next ring. A guarantee of progress is written `BoundReached \/ P`, and so is each part of it made stronger,
so each held of every fair behaviour, the part made stronger with it, because no behaviour was left that the bound did
not decide. No commit changed that verdict: the fixture's expected verdicts, written with it (`7bb34d0e713`), were never
observed, since every earlier run of the gate's first part ended at an earlier case, and the semantics that gives it is
`885266e452a`'s (2026-11-29), whose `BoundReached` each part made stronger has carried since.
- Vacuity is a question of the parts the author wrote (Beer et al. 1997; Kupferman and Vardi 1999): a part plays no
  role where the property with it replaced still holds of the behaviours the property is judged of. A guarantee of
  progress of a bounded search is judged of the fair behaviours no bound decides, and `BoundReached \/ P'` holds of
  every fair behaviour exactly where `P'` holds of each of those. The bound is the search's and not the author's, and
  is no part the check replaces.
- Where some fair behaviour is decided by no bound, a part made stronger that holds is vacuity, as before. Where none
  is, the part held because nothing was left to break it, and the guarantee is said *not judged within this bound*, the
  bounds it reached named, with the repair: raise the bound, or, where an event is assumed to keep coming and so comes
  in every fair behaviour until the count is reached, judge it where the environment waits for the machine to settle
  (`<sce:arrival when="settled"/>`, the amendment of 2026-11-29), which counts no arrival. It is a verdict of its own
  (`decided-by-bound` in the record), neither holding nor vacuous, and makes the judgement `formal/verdict`.
- The question is asked only where a part made stronger holds, by one run of `BoundReached` alone (of a product,
  `ProductBoundReached`) under the live specification, once for a judgement: it holds where the bound decides every
  fair behaviour. A part that is broken shows a fair behaviour no bound decides, so a guarantee that is not vacuous
  costs no run more. Where that run gives no answer, the guarantee is not judged, the reason named.
- An assumption is discharged only by a guarantee that holds as its machine was judged (ADR 0214, D9), so one not
  judged within its bound discharges nothing.
- A refinement's part made stronger, `[][mapped' = mapped]_pvars`, is a property of every step, which TLC checks over
  every reachable step whatever the fairness says, so no bound decides it, and it is asked as before.
- The fixtures: `settled_wait_counted_properties.scxml`, every fair behaviour of which ends at the third event, is now
  the gate's case of this verdict, where it was its case of vacuity. The rung's contracts of the bell and the gate
  (`guard_bell_properties.scxml`, `guard_gate_rung_properties.scxml`) assume `<sce:arrival when="settled"/>` and are
  searched with no count (`guard_bell_settled_exploration.scxml`, `guard_gate_settled_exploration.scxml`), so their
  guarantees of progress are judged of every fair behaviour, the durable rung argues what its header says, and the two
  machines' settling is listed among what the yard's guarantees rest on.

**A violation is a scenario.** The run found (its external events with their data, the moments that pass, and the
observation after each) is written in the form every lane replays. A machine is deterministic in its events, its moments
and its host's answers, so each lane must make the same observations. A lane that does not is a defect of the model, the
generator or the lane, settled as D8 settles one, and not a verdict about the document. A `<sce:recurs>` that fails is a
run and a cycle: the scenario replays the cycle once and shows the saved state, the observer's included, the same at its
two ends. A `<sce:possible>` that fails has no run that shows it: the scenario goes to the state from which it was lost.

**One explorer, and a watch.** TLC explores the generated model, and nothing explores generated code: that would be a
second semantics, for what the replay already asks. D8 holds the model to the code, by the scenarios and by runs drawn
at random over the exploration, every step of which the Interpreter, each lane and the model agree on. The observers and
the safety forms are also run beside a lane's scenarios, and may be run beside a host's machine, where the assumptions
are watched with them. A finite run answers *violated* or *inconclusive*, and *holds* only where no continuation could
break it (Bauer, Leucker and Schallhart 2011); it is never read as a verdict of the search.

**One search for many checks** (amended 2026-12-10, at a consumer's report that six properties took twenty-one runs of
TLC, each exploring the same state graph again, most of them to show a guarantee is not vacuous). A model checker builds
a specification's state graph once and decides every property asked of it over that graph (Clarke, Grumberg and Peled
1999); what needs no behaviour to show it is decided over the graph's states alone, by labelling them, as CTL's
labelling algorithm decides a formula. So the judge asks the states of one run, and of no behaviour, whatever a check of
them answers: whether each invariant guarantee holds in every reachable state, each part of one made stronger, each
bound a search may reach (the most events from outside, a queue's capacity, TLC's integers), and whether a state where
it holds stays reachable from every state, of each \`<sce:possible>\` and each part of one made stronger. The module the
run explores labels each state with whether each predicate holds there, by a variable of its own for each, the
predicate of the state's values, so the graph TLC writes whole is the specification's, a state for each of its states,
and each is read off it ("Labelled by the step" below). The graph is read a record at a time as TLC writes it ("Written
by the judge's writer" below): of a predicate asked of every state nothing is kept but whether a state broke it, and
only where `AG EF` is asked are the steps kept, as the numbers of the states they join, with one bit for each such
predicate of each state; where it is asked of none, no step is kept. TLC's own writer of the graph (`-dump dot`) writes
a line for every step and one for each state, and each state's line holds the whole state, every variable of the machine
as it prints it beside the predicates. The pinned TLC (amended 2026-12-10: the commit `932d35ec2b9f` of its 1.8 line,
built from its source, where it was 1.7.4) labels the state with the whole state and writes it again as the line's
tooltip, but for a state the run starts in; 1.7.4 wrote the whole state as the label alone. An `ALIAS` would make the
label smaller and not the line, which the tooltip keeps as large as the whole state, and TLC evaluates it one state at a
time ("Labelled by the step"); a `VIEW` is the state's fingerprint as well as its label, so a graph of the predicates
alone would be a graph of fewer states. So the graph a check of the states reads is written by the judge's own writer, a
record of the fingerprint and the labels of each state and of the two fingerprints of each step, and TLC's own writer
stays the writer of the graph of whole states, which ADR 0119's D4.1 and the judge of a run's trace read for the values.
Either graph never reaches the disk: TLC writes it into a pipe in the run's directory, which the judge reads on a
thread of its own while TLC searches (on Linux; elsewhere it is a file, read once TLC has ended and
removed with the run's directory). Written to a file, one consumer's graph took 21 GB of disk in 16 minutes. A part made
stronger breaks in a document none of whose guarantees is vacuous, and costs nothing: the guarantee is vacuous by the
first part, in order, that holds, as before. Only what a verdict shows the run of needs a run of its own, made of that
one check alone for the behaviour TLC gives of it: an invariant guarantee the graph found broken, a capacity a step
passes, and the witness of each \`<sce:possible>\` that holds, whose run ends at the first state where it holds. The
temporal properties (every macrostep ending, the machine settling again, each temporal guarantee) are each checked by a
run of the live specification of its own (amended 2026-12-11, "Each progress check a search of its own" below). A
refinement is judged under a specification of its own, and a part of a temporal guarantee made stronger by a run of its
own, once the guarantee holds. A document none of whose guarantees is violated is so judged by one run of its states and
one run of each temporal property, with a run for each witness and for each temporal part made stronger. Where the graph
is not read (a predicate TLC cannot evaluate), each check of the states is made as a judge with no graph makes it, the
invariants listed together in one run and then by as few runs as TLC's answers allow, an invariant TLC names broken read
as that one's and any other answer (an evaluation that fails) as no check's, after which each is run alone, so one check
that cannot be evaluated leaves the others judged. TLC's \`-continue\` is
not used for any of it: a run with it reports every state that breaks an invariant, with the behaviour to each, and of a
state that breaks several only the first listed, so a bound reached (\`WithinMost\`) would be reported once for each
state at it, and a check broken only where another is would never be named. The account of a violation is headed by the
run that found it and what it broke (\`formal: TLC run 4: Guarantee2 (REQ-4) is violated\`), as each run's line of
progress names it.

**Labelled by the alias** (amended 2026-12-11, at a consumer's report that the run of one graph over twenty-one
predicates of a document stalled at six states, where the commit before the bundling above reached hundreds of
thousands). The module of the graph carried each predicate into the next state, `sce_holds_n' = (P)'`. TLC binds what an
operator is given, and what a `LET` defines without arguments, without evaluating it, and keeps the value once it is
evaluated only where the evaluation has a next state; it evaluates the operand of a prime with none. So under the prime a
lazy value is evaluated again at each read and never kept (the pinned TLC, `932d35ec2b9f`: `Tool.evalApplImpl` reads a
lazy value afresh where the next state is null, and the prime evaluates its operand with a null next state; 1.7.4 has
the same branch). The predicates read the semantics' folds there (a step's result under `WithinIntegerRange`,
`DelayedKept` and `QueueKept`), and a fold of n passes whose step reads its accumulator k times costs k^n: Checked.tla's
`Digits` reads it three times over 64 passes, `Shl` up to three times over 64, Values.tla's `DecimalText` twice over 20.
Before the bundling those predicates were invariants, evaluated in the state and kept. Decided:

- The module of the graph declared no variable: its specification was the one it extends, and its `ALIAS` the record
  `[sce_holds_n |-> (P_n)]`, which TLC evaluates in the state it writes into the graph, where it keeps what it
  evaluates. Replaced the same day ("Labelled by the step"): TLC evaluates the alias one state at a time.
- Every fold of the semantics gives its step the value of the folds before it, read once: Values.tla's `RepeatStrict`
  and `FoldSeqLeftStrict` hold the accumulator as a record of one field the step replaces by `EXCEPT`, whose `@` TLC
  binds to the value itself, so the step reads it as often as it likes; Apalache reads the same text as the fold it is.
  The step is an operator a `LET` defines with its type, never a `LAMBDA` (amended 2026-12-14, at a consumer's report
  that every symbolic run of a model over the semantics ended with status 120): Apalache's type checker types each
  definition by itself, and in the step nothing but its annotation says whether what `EXCEPT` replaces a field of is a
  record or a function, which it refuses to choose (`Annotation required`). The symbolic runs of
  docs/formal/models.json had ended so on every run since the strict folds landed, in a lane judged only after
  landing, so the reading of the modules before landing (`formal models --units parse`, the gate formal-parse) types
  each module a run of Apalache checks with the pinned Apalache's type checker alone, as it reads each with SANY.
  A model's own folds (an algorithm's loop, a trace's rows) are written as these, and Effects.tla's `Then`, of which a
  block is a chain, reads the effect before it once the same way. DocumentTables.tla's folds stay Apalache's: they are
  in `StructureOf`, a constant TLC evaluates once before it explores, and the module instantiates no value module.
- Every operator a generated module gives another is such a definition, the steps of a block among them (amended
  2026-12-31, at a consumer's report that Apalache 0.63.0 refused a document's flat module as `RECURSIVE LAMBDA`). A
  block composes its statements by operators (`Then`, `Computed`, `Branched`, `ForEach`), each given the step after it,
  so a statement's step stands inside the step of the one before it, and the predicate of what a list, a map or a set
  holds inside that of the collection around it; each was written a `LAMBDA`. Apalache's reader gives a `LAMBDA` the name
  `LAMBDA`, and marks recursive a definition whose body names it (0.63.0: `ExprOrOpArgNodeTranslator` and
  `ModuleTranslator.workaroundMarkRecursive`), so a `LAMBDA` inside another is read as recursive, which Apalache does not
  support. Each is now defined by a `LET` around the operator that takes it, by a name no other definition of the
  document's modules takes and with its type, the type of the value a step reads being the one its place, its event or
  its expression has. `docs/formal/documents/steps_within_steps.scxml` is a chart of such blocks that Apalache runs. Held
  by `no_module_of_a_document_gives_an_operator_without_a_name`.
- What an `EXCEPT` that reads `@` is applied to is a name (amended 2026-12-18, at two lanes judged after landing,
  formal-symbolic and formal-traces, whose runs of StaticHostCall under Apalache ended out of memory from the commit
  their modules typed again). The two checkers read `@` differently. TLC binds it to the value. Apalache's reader
  writes it out, once for each `@`, as the field of what `EXCEPT` is applied to, and its inliner gives an operator of
  parameters its arguments as text, once for each read. `Then` applied `EXCEPT` to a record written in place,
  `[[value |-> e] EXCEPT !.value = ThenRead(@, S)]`: one evaluation of `e` to TLC, and to Apalache as many copies of it
  as `ThenRead` reads, multiplied by each statement of the block. `Then` and `ThenRead` now name that record by a `LET`
  with no parameter, which each checker reads once, so a block's formula grows with its statements and not with a
  power of them. What the runs check, their bounds and the values computed are the same. That Apalache copies is read
  from its sources (0.63.0: the reader of `@` and the inliner), and no copy was counted in a run. A fold's step needs no
  such name: its accumulator is its parameter, which Apalache binds to a value at each pass. Held by
  `an_except_that_reads_its_old_value_is_applied_to_a_name` over every module of the semantics.
- What has no such form stays a cost where TLC keeps nothing: a `LET` or an argument read in several places whose value
  is of another type than what reads it (an algorithm's answers, a statement's computed value) is evaluated at each
  read, a cost exponential in how deep the document nests them, bounded by its text and not by a fold's passes. TLA+
  binds a value strictly only by a bound variable (a quantifier, a set or a function constructor, `CHOOSE`); a
  function constructor reads its value twice, and the semantics holds no `CHOOSE`, which Apalache reads as a choice of
  its own. So the judge evaluates no predicate under a prime: the module of the graph is held to it by
  `the_module_of_the_graph_primes_no_check_of_the_states`, the folds by `every_fold_step_reads_its_accumulator_once`,
  and `Then` by `a_block_reads_the_effect_before_each_statement_once`.

**Labelled by the step** (amended 2026-12-11, at the same consumer's next run: no longer stalled, it reached seven to
eleven thousand states a minute on twenty-five cores at 131% of one). TLC evaluates the `ALIAS` of a state in
`DotStateWriter.writeState`, which holds the writer's lock while it evaluates and writes the state (the pinned TLC,
`932d35ec2b9f`: thirty-one of thirty-two workers waited on that lock, entered from `Worker.isSeenState`, while one
evaluated twenty-one predicates). So a label evaluated by the alias is evaluated by one thread, however many workers
search. The label is the predicate of the state's values; what TLC evaluates in every worker is the next-state action.
Decided:

- The module of the graph declares a variable for each predicate, `sce_holds_n`, and gives it the predicate of the
  values the state gives every variable of the module it extends: `PossibleAt(x_1, ..., x_k) == INSTANCE M WITH x_1 <-
  sce_at_1, ...` is `M` instantiated with a parameter for each of its variables (a parameterized instantiation:
  Lamport, *Specifying Systems*, 2002), so `PossibleAt(v_1, ..., v_k)!P` is `P` in the state whose variables
  have the values `v_1`, ..., `v_k`, the module's own definition of `P` and no second writing of it. The initial
  predicate gives `sce_holds_n = PossibleAt(x_1, ..., x_k)!P_n`; the next-state action binds the values the step gives
  the variables and gives each label the predicate of them, `\E n_1 \in {x_1'}, ..., n_k \in {x_k'} : sce_holds_n' =
  PossibleAt(n_1, ..., n_k)!P_n`: a prime applies to a variable alone, so the predicate is evaluated in the step, with
  its next state, where TLC keeps each value it evaluates once, by the worker that computes the step. The graph needs
  no `ALIAS`, and the judge reads each `sce_holds_n` off the state's label.
- The next values are bound, and not given to the instance as `PossibleAt(x_1', ..., x_k')` (amended the same day, at
  the formal-parse gate's refusal of the turnstile's module). An instantiation may substitute for a variable of the
  module it instantiates no expression above the level of a state, since the module may prime the variable; SANY holds
  a parameterized instance's argument to the same level where the parameter stands for a variable the operator reads.
  It refused each label's operator at the arguments of exactly the variables its predicate reads, a prime in it or
  not (`WithinMost` at `arrived`, `Guarantee1` at `obs` and `observers`), which is that rule and not one of where a
  parameter is primed. A bound identifier is of a constant's level, whatever the level of the set that bounds it, so
  `PossibleAt(n_1, ..., n_k)` is given constants, and the quantified formula is of the level of an action, as the
  next-state action is. `\E n \in {e} : F(n)` is `F(e)`, so each label is the predicate of the next values as
  before, and TLC evaluates the set once, binds each `n_i` to its value and evaluates the predicate with the next
  state, where it keeps what it evaluates. A label of the state the step leaves, given to the state it reaches, would be
  of no level a prime raises, but it is not a function of the state it labels: a state reached from two states that
  differ on a predicate would be two states of the graph, and the count and `AG EF` would be of another graph.
- The graph is the specification's. In every reachable state `sce_holds_n` is `P_n` of the other variables: the
  initial predicate makes it so of each initial state, and a step makes it so of the state it reaches. So two reachable
  states that agree on the module's variables agree on every `sce_holds_n`, a state of the module is one state of the
  graph, and a step of the module one step of it: the distinct states TLC counts are the specification's, which the judge
  holds the graph's count to. The judge reads the module's variables, those it declares and those of every module it
  extends, from the modules the run is staged with; a variable left out would be given the value of the state before,
  so it is held to the modules TLC reads by `the_module_of_the_graph_primes_no_check_of_the_states`, and a model of the
  manifest keeps its recorded count and its verdict under the labels
  (`a_model_of_the_manifest_keeps_its_states_and_its_verdicts_under_its_labels`).
- What a check reads is evaluated under no prime anywhere in a module the judge writes for a graph. The properties
  module's step read `AtRest'`, Appendix D's `MacrostepDone` of the machine under a prime, whose `LET`s TLC then
  evaluates at each read: it reads `AtRestIn(phase', Machine')`, the same predicate of the values the step gives
  (`Machine` is the record of the variables). The primes left there are of variables and of definitions that read
  variables alone (`InCapacity`, `configuration`), or of a refinement's prophecy, which reads the observation.
- What a fold or a statement costs is then linear. A fold's step reads the value of the folds before it
  ("Labelled by the alias"), so a fold of n passes costs n steps; TLC evaluates it by recursion, one level of the
  operator's application for each pass, which is the depth of its stack and not a cost that grows faster. A chain of
  `LET`s and arguments whose values are of another type than what reads them (an algorithm's answers,
  `DocAnswer`; a statement's computed value, `Computed`'s `r`) is evaluated once for each place it is defined where
  TLC keeps lazy values, which is everywhere but under a prime; under one, a chain d deep whose definitions are read r
  times each costs r^d. TLA+ binds such a value strictly only by a bound variable, and the semantics holds no `CHOOSE`
  ("Labelled by the alias"), so that bound stands, and is why no check is evaluated under a prime.

**Written by the judge's writer** (amended 2026-12-11, at the same consumer's run after "Labelled by the step": five to
seven times faster, about 54,000 states a minute with TLC's virtual machine at 1359% of one processor of thirty-two,
and fifteen of twenty-nine workers waiting on the lock of `DotStateWriter.writeState`; before it, the run had taken
4 hours 31 minutes, 2,926,068 states generated and 2,038,566 distinct). TLC hands its writer of the graph each state and
each step from the worker that finds it. The dot writer (the pinned `932d35ec2b9f`, and TLC's master the same) holds
one lock while it prints the new state whole twice, its label and its tooltip, each value pretty-printed by
`Values.ppr`, which parses the value's text and lays it out again, and while it writes the line into the pipe, which
waits on the judge's reader, which matched each label against a pattern for each check. So writing the graph was the
section every worker passed one at a time. Weighed, from the pinned TLC's sources:

- A smaller line of the dot writer. An `ALIAS` makes the label the labels alone, but the tooltip
  (`states2dot(successor)`) is written whatever the alias, so each new state is still printed whole once under the
  lock; a `VIEW` makes the fingerprint the view's, a graph of fewer states.
- Another option or a later TLC. The dot writer's options (`colorize`, `actionlabels`, `snapshot`, `constrained`,
  `stuttering`, `strict`) choose what is drawn and none what is printed of a state; `strict` keeps the set of the
  exclusive or of the two fingerprints of each step written and drops a step whose value is in it, among them one of
  every two opposite steps, which would decide `AG EF` over another graph. TLC's master writes a state the same way
  under the same lock.
- TLC's own stores. The fingerprint set holds fingerprints and no step; the queue holds the states not yet explored;
  the trace file holds the one step by which each state was first found, a tree of the graph. `AG EF` needs every step.
- TLC deciding it. TLC checks properties of behaviours; `AG EF p` is a property of the branching, which no formula of
  TLA+ says (D9). The pinned TLC's `_Possible` counts the states where a predicate holds, which is `EF` from the
  states a run starts in, never from every state.
- A patched TLC. The judge builds TLC from the source of a commit (ADR 0146, D3), but a patch is a fork, kept against
  every commit the pin moves to.

Decided:

- The judge writes the graph by its own writer. TLC loads a writer of its caller's by `-dump class,<class>`
  (`tlc2.TLC.handleParameters`: a class on the class path that implements `tlc2.util.IStateWriter`, made by a
  constructor of no argument), the extension point by which a tool consumes the graph TLC explores. The writer,
  `sce-build/src/formal/tlc/LabelledGraph.java`, is called where the dot writer is and writes, for each line that writer
  writes, a record of a fixed size: a state's fingerprint and a bit for each label, the value of the label's variable,
  a Boolean in every state; a step's two fingerprints. It is told the file and the labels, in order, by two system
  properties, and the graph opens with the count of labels, which the reader holds to the count it asked. It reads the
  labels and computes the fingerprints before it takes its lock, and holds it only to append the record's bytes. A
  label that is no Boolean, or the graph not written whole, fails the run, which is then no graph to read.
- The judge carries the writer's source and compiles it in each run's directory by the pinned JDK's `javac` (beside
  its `java`) against the pinned TLC, as it writes the semantics' modules there: the graph is always of the form the
  judge's reader reads, and no installation of TLC holds a writer of another release. The compilation is seconds of a
  run that searches for minutes or hours, and it runs before TLC, within the run's memory.
- TLC's dot writer stays the writer of the graph of whole states, for a reader of the states' values.

The count and every verdict are as before. TLC calls its writer at the same points with the same arguments whichever
writer it is given, and neither writer changes what TLC explores: its search, its fingerprints (`-fp 0`) and its count
of distinct states do not depend on the writer, which observes. At each call the dot writer writes the step's line,
and, where TLC has not seen the state the step reaches (`IsSeen` unset, which TLC tells one worker of each state, the
one whose insertion into the fingerprint set found it new), that state's line; for each state the run starts in, that
state's line. The judge's writer writes a step's record and a state's record at exactly those calls, with the same
fingerprints (`TLCState.fingerPrint()`, which the dot writer writes too), and neither writes a stuttering step. A
state's label in the dot form is the state printed whole, in which each `sce_holds_n` is `TRUE` or `FALSE` and was read
by its name; in the record it is the same variable's value, a bit in the order the run named the variables. So the
steps (as a multiset), the states with their fingerprints and the value of every label are the same, the reader
counts a state for each state's record as it counted a state's line, and each check is decided over the same data by
the same procedure, whatever order the workers hand the records over in.
`the_labelled_graph_is_the_graph_tlc_writes_whole` holds the two graphs of one module equal, state for state, label for
label and step for step, under four workers and over labels that take two bytes;
`a_model_of_the_manifest_keeps_its_states_and_its_verdicts_under_its_labels` holds EventJournal to the count and the
verdict its manifest records, and `the_graph_of_the_states_decides_each_check_as_tlc_does` the turnstile's checks to
TLC's runs of each alone.

**Each progress check a search of its own** (amended 2026-12-11, at a consumer's report on the commit `646f301e7c0`
that one judgement made five searches in 9556 seconds: the graph of the states for twenty-one checks, 52 minutes; its
three temporal properties together, ended after a minute by a violation TLC did not name; every macrostep ending alone,
56 minutes; the machine settling again alone, about 48 minutes; its leads-to alone, violated after 76 seconds). The
report read the cost as the checks of the states searched again. They were not: the one graph decided every check of
the states, each part made stronger among them, and no invariant was run again, none being violated. The runs after the
graph were the temporal properties', and the first of them answered nothing: TLC ends a run of several temporal
properties at the first it finds broken and names none ("Temporal properties were violated"), so a run of them together
answers only where every one holds, and where one is broken each is then run alone after it. Decided:

- Each temporal property is a run of the live specification of its own, and no run lists a temporal property beside
  another check: a run lists invariants alone (`Check::Invariants`) or one temporal property
  (`Check::Property`). Each run answers one check, so a violation is its property's and hides no other, the runs a
  judgement makes are the same whichever property TLC finds broken, and each is the run a judge that made one check a
  run makes, the scenario of a violation among it.
- Every macrostep ending and the machine settling again are temporal properties, not predicates of a state:
  `MacrostepsEnd` is `[]<>(AtRest \/ phase = "end") \/ <>[]CutHere` and `SettlesAgain` is
  `[]<>(Settled \/ phase = "end")`, each judged of the behaviours of `PLiveSpec`, the safe specification with its
  fairness: the interpreter's step taken where it stays enabled (`[]<>(~StepEnabled) \/ []<><<PStep>>_pvars`),
  `TimeGoesOn` (weak fairness of each send pending coming due, by its mark), strong fairness of each arrival an
  assumption says recurs, and, with children, the children's. A behaviour that violates one under fairness is a cycle of
  the graph on which each fair action is taken where the fairness asks it (Clarke, Grumberg and Peled 1999, fair CTL;
  Lamport 2002, chapter 8), which needs each step's action and where each action is enabled. The graph of the states
  has neither: TLC splits a next-state relation into actions only at a disjunction, an existential quantifier and an
  operator of no arguments, so every step of the module of the graph is of its one next-state action
  (`PossibleNext`), and its labels are predicates of a state. No fairness is read off it, and every temporal property
  stays a run of TLC, whose liveness checker decides it over the graph of that run with the actions it names.
- What the graph decides is unchanged: every invariant and step guarantee, every bound, every `<sce:possible>` and
  every part made stronger, by the one graph and with no second search for any of them, a temporal property broken or
  not (`a_violated_progress_guarantee_leaves_the_checks_of_the_states_to_the_one_graph`). The graph is read by one
  function, `models::labelled`, whatever form TLC writes it in.
- The behaviour of an invariant guarantee the graph found violated is still the run of that check alone, and not a
  path of the graph: the graph names no step's action, as above, and the judge keeps of each state its labels alone, so
  a path to the state that breaks it is a path of fingerprints, without the step each is (`PStart`, `PArrive`, ...)
  and the values a lane replays. TLC searches breadth first and ends at the first state it finds that breaks the
  invariant, so the run alone explores the space only as far as that state, and the behaviour is TLC's, printed as TLC
  prints it.
- The cost: a document with L temporal properties (every macrostep ending, the machine settling again, each temporal
  guarantee) costs L searches of the live specification where every one holds, where the run of them together cost
  one, and L where one is broken, where it cost L + 1. The consumer's judgement is four searches where it was five (the
  graph; every macrostep ending; the machine settling again; the leads-to), the minute of the run together saved; the
  graph and the two properties judged under fairness, about two and a half hours, remain, each a search TLC must make.
- The gate formal-models runs `each_verdict_of_a_judgement_is_tlcs_of_its_check_alone`, which holds the judgement of
  the turnstile's documents (every guarantee holding, one broken, one vacuous) to TLC's verdict of each check alone,
  the account and scenario of a violation among it.

**Searches made at once** (amended 2026-12-11, at the same consumer's next figures: its machine has 32 processors and
71 GB free, one search took at most 11.8 GB, and a run given 24 workers kept 13.4 of them busy on average, while the
four searches of its judgement were made one after another). The searches a judgement plans, the graph of its states
and each temporal property alone, read nothing of each other: each is a run of TLC over the modules staged once, and
what one finds is no input of another. Decided:

- `formal properties --jobs <n>` makes up to n of them at the same time, each a TLC of its own, never more than are
  planned. One, the default, makes them one after another, each given the whole, as before. The repository reads no
  option of a judge from the environment, so `--jobs` has no default there either.
- What the judge was given is divided among the searches made at once, never given to each: each is given
  `--workers` divided by how many are made at once, one at least, and `--memory` divided the same way and split as
  every run's is, never under the floor a virtual machine is given (`tlc::Resources::shared`, the one place a share is
  computed; TLC's `-workers`, the processors its virtual machine sees and its `-Xmx` are read from it, and the reads of
  SANY made at once take their memory from it too). So n searches use together no more than one did, and n is chosen
  where a search is held by what it waits on and not by its processors, as the consumer's 13.4 of 24 were: at
  `--memory` 71 GB and `--jobs 4` each is given 17.75 GB, above the 11.8 GB one took.
- What each search found is kept at its place in the plan, and every verdict and account is said after the searches
  end, in the plan's order, so what a judgement says, and in what order, is the same whatever order the searches end
  in (`a_search_planned_first_and_ended_last_is_read_first`). The number of a run, which a line of progress and the
  head of an account name, counts the runs as they start: with several made at once it may differ from one judgement
  to the next, and it still names the run the lines of progress name.
- A search that cannot be made (its run did not start, or ran out of what it was given), which is no verdict of any
  check, is the answer: no search starts after it, every TLC a search made at the same time started is ended with its
  process group (`ending::Halt`), and the judgement says which search it was (`not made: ...`) before it fails with
  that search's error. A violation is a verdict and ends nothing.
- A search made at once is made in the steps of the judgement that planned it, so its line of progress names them as
  one made on the judgement's own thread does.

**What a search keeps** (amended 2026-12-14, at the transport connection the gate judges, `cantp_properties.scxml`
under `cantp_exploration.scxml`, whose judgement took about two hours: its safe specification reached 1,509,704
distinct states in 166 seconds on eight workers, and 564,542 in 67 seconds with the observation before the last held
still, which none of its properties reads). A history variable is part of each state TLC tells apart, so one that keeps
what no property reads tells apart states that differ only in what it remembers, and every search of the judgement
makes them all. Removing a variable no property and no step reads leaves every verdict as it was (the cone of
influence; Clarke, Grumberg and Peled 1999): the behaviours are the same up to the steps that changed only it, and a
property that does not read it cannot tell those steps from stuttering. Decided:

- `before`, the observation before the last, is written only where a guarantee reads it: an `<sce:step>`, the one
  form whose condition may read `previous()` and which says nothing until two observations are made, of the machine
  judged alone, or of a product the machine is a member of, whose step reads each member's (`ModuleParts::previous`,
  `AsMember::previous`). `sending`, `calling`, `met`, `dueAt` and the counts were written only where read already;
  `taking`, `obs` and `observers` are what every condition reads, and stay.
- A scenario is read of the machine's own variables, never of `before`, so every lane replays a violation as before.
- Held by `the_observation_before_is_kept_only_where_a_step_reads_it` and
  `a_member_keeps_the_observation_before_only_where_a_step_reads_it`.
- A run whose configuration names a temporal property is given TLC's `-lncheck final`, which defers its liveness
  checking to the end of model checking (the pinned TLC's `TLCGlobals.lnCheck`, read by `LiveCheck`): the
  properties are checked once, over the whole graph, and not also periodically over the part of it found so far. A
  cycle of the partial graph is a cycle of the whole, and the check at the end is made either way, so every verdict is
  the same. A run TLC would have ended at a violation found over the partial graph now ends only once the search of
  the states is complete. Every judge's runs are built by one function (`tlc::java_command`), so every run of a
  temporal property is given it, and a run of none is not
  (`a_temporal_property_is_checked_once_over_the_whole_graph`).
- What the two saved, measured on a build machine (2026-12-14). With `before` written, the safe specification
  reached 1,509,704 distinct states in 165.9 seconds on eight workers, and the one graph of the states for six checks
  took 356.1 seconds; with `before` held still, 564,542 in 67.1 seconds (55.8 with `taking` held still as well,
  which every observation reads and the module keeps). With both changes, judged on one worker as the gate judges,
  every macrostep ending alone took about two and a half hours, and the judgement was stopped at 2.9 hours with three
  temporal properties and four parts made stronger still to run.
- So a fixture the gate judges is sized to the gate. `cantp_exploration.scxml` and `cantp_relay_exploration.scxml`
  give at most three events from outside, where they gave four. Every verdict the gate expects of them is the same at
  three. A behaviour with fewer arrivals is a behaviour of the larger bound too, the fairness reading no arrival, so a
  guarantee that held at four holds at three, and every macrostep still ends. Each part made stronger is broken with one
  event (a first frame or a send that nothing follows; a close, after which the connection is never idle), which leaves
  the bound unreached, as a progress guarantee's counterexample must, so neither leads-to is vacuous. The defect of
  `relay-every-request` is two requests, the second handed on while the first is pending. And three events still reach
  every path the guarantees are about: a first frame and the two consecutive frames its 20 bytes ask for complete a
  reception, the first of them making the flow control at a block of 1, and a send, a wait and a clear to send
  complete a sending that waited.

**Time** is a variable of the model that advances (Abadi and Lamport 1994): to the next moment a delayed send is due, or
to a moment an event comes before it. The exploration names the moments an event may come at. That time can always go on
is a property of every model, so a machine that stops it is found and not assumed away.

**The timed module refines the untimed one** (amended 2026-12-04, at a consumer's transport statechart, whose
handshake, lease and keep-alive are all delayed sends). A document's module stays untimed: a delayed send is due at
any moment after it is made, under fairness to each entry (ADR 0156, "Amended for delayed sends and their
cancellation"; strong to each send since the amendment of 2026-12-11 below), which is sound for safety and for liveness
over every timing. Where every delay a document writes is
a constant or an expression of bounded values, a second module is generated beside it in explicit time (Abadi and
Lamport 1994; Lamport 2005, "Real Time is Really Simple"). Each pending entry holds the integer time left until it is
due, in the document's least unit of delay, and not an absolute deadline, so the state stays finite and needs no
clock that grows: discrete time is exact for delays that are integers of one unit (Henzinger, Manna and Pnueli 1992).
`Tick` is enabled only where the machine is settled, since time does not pass within a macrostep (Appendix D, and
the runtime's one read of its clock per turn), and advances by at most the least time left; `Due(i)` is enabled only
at zero, entries due at one moment in any order. An event from outside comes between ticks. The timed module
refines the untimed one under the mapping that hides the time left, and TLC checks that refinement, so a property
judged of the untimed module holds of the timed one; what only time decides ("the keep-alive is sent before the
lease runs out") is stated in a properties document over the timed module, as an order of observations. That time can
always go on is checked of it as of every model. A delay the module cannot bound is refused there by name, and the
untimed module still judges the document.

**A send is owed its coming due however often its turn is taken away** (amended 2026-12-11, at a consumer's guard of a
supply). The guard's dipping state sends a timeout to `#_internal` after 100 ms on entry and cancels it only on exit;
each reading of the voltage comes from outside and is taken by a transition that targets nothing, which keeps the
reading and raises a judgement that leaves the state as it is. Judged under `<sce:arrival when="settled"/>`, its
leads-to from dipping to a verdict was reported violated by readings that came one after another, each as the machine
settled. Under the element `Arrive` and `Due` both wait for `Settled`, and each arrival takes the timeout's
enabledness away until the machine settles again; the fairness written then, weak to each send by its mark
(`WF(DueMarked(n))`), owes a send its coming due only where it stays enabled, so it let the timeout wait for ever while
readings kept coming. That run puts infinitely many events within one delay: time stops in it (a Zeno run, Abadi and
Lamport 1994), and no host makes it.

- **Strong fairness to each send.** For each mark `n` the environment is held to
  `[]<>(~MarkHeld(n)) \/ <>[](~ENABLED <<DueMarked(n)>>_v)`: a send held for ever is from some point never one that
  may come due. A step marks a send with the least mark free of the sends pending as it began and as it runs
  (`FreeMark`), so a mark held in two states in a row is one send's, and a mark held for ever one send's for ever: the
  formula is SF of that send's coming due (Lamport 2002, 8.9.1), stated of the send. The properties module writes it
  as `TimeGoesOn`, of each child's delayed sends alike (by kind since the amendment of 2026-12-14, below), and `docs/formal/TimerFairness.tla` shows the difference: an
  event from outside that comes each time the machine settles breaks the deadline under weak fairness
  (`TimerFairness_weak.cfg`) and not under strong.
- **Not strong fairness to each mark.** `SF(DueMarked(n))` is unsound here, since marks are taken again: a send
  cancelled and made again in one step takes another mark, and the next one the first again, so each mark is held and
  enabled again and again by sends each held for a while. Strong fairness to the mark would make one of them come due,
  though each event from outside may come before its delay ends; a guard that each reading arms again would be judged
  to reach its verdict, which time passing does not promise. Of the sends, each is held only for a while, and nothing is
  owed. The fixture's `supply.scxml` judges the guard (holds of the whole space) and `supply_rearmed.scxml` the guard
  each sag arms again (violated).
- **What it changes of the verdicts.** It implies weak fairness to each mark (a send enabled for ever is held for ever),
  so every verdict that held holds still; a violation found only on a run it rules out holds now. It asks only of the
  environment's own step, as the weak fairness did, so it adds no safety (machine closure, D9).
- **The timed module.** A tick waits for `Settled` too, so the clock is owed its ticks strongly
  (`<>[](~TickReady) \/ []<><<Tick>>_timedVars`), and each send its coming due strongly by its mark, over
  `DueNowEnabled` (`DueFair`). What the timed module earns of the untimed one's fairness (`SendsComeDue`, which
  `TimedRefines` checks) is the same form over `DueEnabled`: a send held for ever that may come due again and again is
  given ticks until none is left to it, and then comes due by `DueFair`. A machine that never settles leaves the clock
  stopped under either fairness; the guarantee that the machine settles again is what rules that out under the element.
- **What TLC can judge of it** (amended 2026-12-14, at a consumer's account and claim services, whose run of every
  macrostep ending TLC ended with "TLC cannot handle the temporal formula because it exceeds the maximum supported
  size in disjunctive normal form"). TLC judges a temporal property by searching for a behaviour of the fairness and
  the property's negation, which it first puts in disjunctive normal form. It joins the `[]<>` of a disjunction into
  one, so weak fairness adds no disjunct; each mark's strong fairness is a `[]<>` and a `<>[]`, two, and the
  conjunction over 2 * `DelayedCapacity` marks has 2^(2 * `DelayedCapacity`), which TLC counts in a Java `int`. At
  the runtime's 32 sends, which a document that declares no `sce:scheduler-capacity` is judged at, the count passes
  2^31 and TLC ends the run. The services make no send with a delay: the 64 conjuncts were of sends never pending. The
  refinement they declared in the same change was not the cause; its maps are operators of the module that only the
  refinement's run reads (`PRefineSpec`), and a run of a progress check holds its property and `PLiveSpec`'s
  fairness alone.
  - A machine that makes no send with a delay has none pending in any state, so each mark's conjunct holds of every
    behaviour and the obligation is `TimeGoesOn == TRUE`: the live specification admits the same behaviours, and
    its formula holds the interpreter's fairness and nothing of sends. A child or a member of a product that makes
    none is owed nothing of its sends alike.
  - Whether a machine makes one is its tables' `delays`, for a document of every data model: a delayed send of an
    `ecmascript` document sets it as one of a `sce-static` document does, or the fixture's turnstile, which locks
    itself again after a delay, would be owed nothing.
  - A machine that makes a send with a delay was owed its sends by mark: below a declared capacity of 16 TLC counted
    the normal form, at 2^(2 * capacity) searches, and at the runtime's 32 it ended the run as above. Closed by the
    amendment that follows.
- **One conjunct by kind of send** (amended 2026-12-14, closing the item above). Time is state, and what a bound of
  time owes is a bounded number of conditions on that state, never one by slot (Abadi and Lamport 1994; Lamport 2002,
  chapter 9, "Real Time"): the sends pending are a sequence the module keeps, and its order is what bounds the formula.
  For each kind `k` of send, `First_k` is the place of the first send pending of the kind (0 at none) and `MarkAt`
  its mark (0 at none), and `TimeGoesOn` is the conjunction over the kinds of
  `[]<><<MarkAt(First_k)' # MarkAt(First_k)>>_v \/ <>[](~ENABLED <<DueAt(First_k)>>_v)`: strong fairness to the
  first of each kind, its changing standing where the form by mark had the send's leaving. Each conjunct is two
  disjuncts of the normal form, so a machine with no clock owes 4 and one with a clock 16 at every capacity, where the
  form by mark owed 2^(2 * capacity). A child's copy is owed its sends alike (`ChildrenFair`).
  - The kinds. Without a clock a send pending may come due by `DueReady`, which reads of the send only whether it
    goes to the internal queue, so the sends to the internal queue are one kind and the rest another, and the sends of
    a kind are ready to come due in the same states. With a clock (docs/adr/0172, D3) the module reads each send's
    instant too: one whose instant the turn's has reached is ready wherever its queue's sends are, and one a moment
    named reaches that opens a turn (no output out of the session) is ready wherever they are and the machine is
    settled, since the turn it opens may open at any later moment named. So each queue's sends are of two kinds,
    reached and reachable, and the first of a kind is ready wherever another send of it is.
  - It rules out no behaviour the form by mark admits. Where the first of a kind changes only finitely often, from some
    point it is none, or one send held for ever (a mark held in two states in a row is one send's, `FreeMark`); the
    form by mark makes that send from some point never ready, and so the first.
  - It admits no behaviour the form by mark rules out. Take a send `s` held for ever and ready again and again. A step
    makes a send at the end of those pending, and a send that leaves leaves the rest in their order (`Timed`), so no
    send made later is older than `s`. With a clock the instant never goes back and the moments named are finite, so
    from some point it does not move; a send keeps its own instant while it is held, so from some point no send pending
    changes kind, and `s` is of one kind `k` for ever. The sends of `k` older than `s` then only leave, and are
    finitely many, so the first of `k` changes finitely often: from some point it is one send `o`, held for ever and
    ready wherever `s` is, so again and again, which the conjunct of `k` rules out.
  - Where the kinds do not tell readiness apart. Where a refinement's prophecy is chosen as a send out of the session
    comes due (`Prophesy(DueObserved)`), what the prophecy holds decides whether that send may come due, so two sends
    of a kind need not be ready in the same states. There the form by kind still rules out nothing the form by mark
    admits, but may admit more: a verdict that holds under it holds under the form by mark, and a refinement found
    violated may be broken only on a behaviour the form by mark rules out. No machine of the fixture is so. Fairness
    stated of the machine's own action, without the prophecy, which a prophecy leaves as it was (Lamport and Merz 2022,
    "Prophecy Made Simple"), is the form owed there.
  - Held to the form by mark (amended 2026-12-14 a third time, at the measurement below). Each pair of a properties
    document of the fixture whose machine makes a send with a delay and an exploration the gate judges it by was judged
    under both forms by a test of `formal::verdicts::tests` (`owed_by_kind_as_by_mark_<pair>`), which requires the same
    report of every check. Each pair is judged with as many slots for its delayed sends as the machine holds pending at
    once there (1 to 3, each declared with its reason beside the pair): at that peak the marks of the form by mark are
    every mark a send can take, and each slot more adds two conjuncts, each of which doubles the normal form TLC checks.
    The 23 pairs judged at 3 slots in one test, on one worker, did not end in four hours. Judged each at its peak, four
    tests at once on a build machine of 8 processors, TLC given every one of them (2026-12-14):

    | Pair (`owed_by_kind_as_by_mark_<pair>`) | Slots | By kind (s) | By mark (s) | Same report | In the gate |
    |---|---|---|---|---|---|
    | `turnstile` | 2 | 56.5 | 60.1 | yes | no |
    | `turnstile_broken` | 2 | 35.5 | 35.4 | yes | no |
    | `turnstile_vacuous` | 2 | 25.1 | 30.7 | yes | no |
    | `turnstile_unreachable` | 1 | 10.3 | 11.3 | yes | no |
    | `turnstile_refines` | 2 | 24.9 | 21.9 | yes | no |
    | `turnstile_still_refines` | 2 | 23.7 | 21.9 | yes | no |
    | `turnstile_unpaid_refines` | 2 | 18.0 | 17.4 | yes | yes |
    | `bounded_wait` | 1 | 15.2 | 20.8 | yes | no |
    | `bounded_wait_open` | 1 | 8.5 | 12.0 | yes | no |
    | `supply` | 1 | 45.4 | 46.2 | yes | no |
    | `supply_rearmed` | 1 | 27.9 | 27.0 | yes | no |
    | `pulse` | 3 | 28.4 | 27.9 | yes | yes |
    | `timer_errors` | 1 | 16.6 | 17.0 | yes | yes |
    | `internal_timer` | 2 | 24.9 | 21.0 | yes | no |
    | `internal_timer_external` | 2 | 11.2 | 14.2 | yes | no |
    | `deployed_delay` | 1 | 8.5 | 10.9 | yes | no |
    | `beacon` | 1 | 10.4 | 11.8 | yes | no |
    | `deployed_reads` | 1 | 15.0 | 13.5 | yes | no |
    | `cantp` | 1 | 7475.9 | over 6,000, unjudged | no verdict | no |
    | `cantp_relay` | 1 | 7870.8 | over 6,000, unjudged | no verdict | no |
    | `watch` | 1 | 238.7 | 241.6 | yes | no |
    | `watch_unarmed` | 1 | 102.3 | 81.0 | yes | yes |
    | `watch_stale` | 1 | 263.0 | 249.1 | yes | no |

    - 21 pairs: the same report under both forms, every macrostep ending, the machine settling again and each property's
      verdict, the violated ones among them (each of `turnstile_broken`'s four forms, a leads-to of `bounded_wait_open`,
      `supply_rearmed` and `watch_unarmed`, `turnstile_unpaid_refines`'s refinement). Neither form was the faster
      throughout: the time by kind was 0.7 to 1.3 times the time by mark.
    - `cantp` and `cantp_relay`: inconclusive. The form by kind was judged in about two hours each (every check holds
      under `cantp_exploration`; CANTP-1 is violated under `cantp_relay_exploration`, the rest hold); the form by mark
      had judged nothing when the run's four-hour deadline stopped it, about 6,700 s and 6,300 s after it began. At 1
      slot the two forms are the same size, two conjuncts and 4 disjuncts of the normal form (the machine reads no
      clock), so the cost is the exploration's and not the fairness's. That cost, about two hours for one exploration of
      the machine under either form, is an open debt of its own, investigated on the branch `formal-cantp-cost`.
    - An equivalence of a form and the one it replaces is the evidence that the replacement is right, and belongs to the
      change, not to every run of the gate: the table above is that evidence, and the 19 tests not kept are gone with it
      (a test marked `#[ignore]` that no gate runs is refused by the gate registry). Four stay, which the gate
      formal-models runs by name, as the oracle against the writer by kind drifting from the meaning by mark, one of
      each shape the form by kind has to get right, about five minutes one after another: `pulse`, the most marks (3
      slots, the entry that arms three sends and cancels one); `watch_unarmed`, a clock, whose sends of each queue are
      of two kinds, reached and reachable, so four kinds and the 16 disjuncts of the form with a clock, with a leads-to
      that is violated; `turnstile_unpaid_refines`, a refinement and its violation; and `timer_errors`, a send that
      fails to be made, the error path.
    - `time_goes_on_is_written_alike_at_every_capacity` holds the text the same at a capacity of 2 and of 32.
  - The timed module's `DueFair` and `SendsComeDue` are still written by mark. The same rule holds there over
    `DueNowEnabled` and `DueEnabled`, with a send whose ticks have run out a kind of its own, since a tick passes
    none; it is owed with the generated modules it moves.

**What has no translation is refused by name** (D7): a real number, a text or a byte string the exploration gives no
finite values to, a host operation whose answers it does not name, an algorithm construct with no operator. A document
refused has no verdict for any property, and none is reported as holding.

**The values the environment gives** (amended 2026-12-07, at a consumer's ISO 15765-2 transport machine, whose
frames carry bytes, whose conditions call algorithms, and which read a value of its deployment and an input of its
host: the judge refused it with sixty constructs that had no translation, and gave it no model). The exploration
names each finite domain the environment chooses from, as a set the configuration holds and `Init` or a step
chooses from:

- **The data of an event from outside**: each `<sce:value>` of the exploration's `<sce:event>` is one record of the
  fields its schema declares, in JSON, a byte string written `{"hex": "..."}` as a scenario's replay dialect writes
  it. The event comes with one of them each time it comes. An event whose schema declares fields the exploration
  names no value of is refused by name (`Construct::OutsideData`).
- **A value the deployment supplies** (`sce:from="deployment"`, ADR 0109 D12): `<sce:deployed data>` names the
  values it may hold, one chosen when the session starts and held for the whole session.
- **An input of the host** (ADR 0172 D6): `<sce:sampled data>` names the values it may hold, one chosen anew as
  each turn opens; a `bool` or an input of a declared range named nothing takes every value.
- **The turn's instant** (ADR 0172 D3 and D6): `<sce:sampled data="_x.now_ms">` names the moments a turn may open
  at, one chosen as each turn opens that is not below the last turn's; a machine that reads `_x.now_ms` named no
  moment is refused at each read by name (`INSTANT`), and moments named for a machine that reads none are a problem
  of the exploration. A send with a delay that such a machine makes comes due against the same instant (ADR 0172 D6,
  "Built 2026-12-08 (one clock)"): in a turn that opens no earlier than the instant of the turn that made it and its
  delay, at any moment named from there on, and never where no moment named reaches it, which ends the model's time
  for that send and is a bound a progress guarantee is excused by.

A value outside its type or its bound, a set named for a `<data>` the machine does not declare so, and a set named
for an event that never comes from outside are problems of the exploration, refused when it is read
(`FormalError::Declaration`), never values the model holds. Each set that is not every value of its kind is a bound
every run chooses from, so a verdict that holds *holds within* it, named as the gate reads it ("the data of the
event `cantp.frame` the exploration names (8)", "the values of `config` the exploration names (2)"): a bound is
not an assumption. The values given are part of a scenario's run (`run_trace::Given`, the instant among the inputs
by its name `_x.now_ms`); no lane's harness gives a deployed value, an input or the instant from a scenario yet, so
a run that depends on one is judged and not replayed, and the fixture's violation of such a machine is judged without
`--scenarios`. A byte string is held as ADR 0156 D17 holds it, and an algorithm a condition or a block calls is the
operator its body is (ADR 0156, "Amended: D17's byte strings, values given and algorithms as built"), never an oracle
that answers anything: what it cannot write is refused by name, as every construct above is. The fixture
`cantp.scxml` under `sce-build/tests/fixtures/formal_properties` holds four guarantees of the transport within its
exploration, and the variant built with `relay-every-request` is found to break the first.

### D16. A machine's own invariant is stated apart from what it guarantees

Added 2026-12-09, amending D15. A guarantee reads what the machine's user sees (D15, "What a property is of"): of a
`sce-static` machine, the `<data>` it publishes (`sce:direction="out"`) and nothing else. So the properties had no
form for what a machine keeps true of its own state, a count that never passes the bound another field sets, two
fields that move together, where the data are its own. Written as a guarantee, the private data would become a
public promise, and the machine could no longer be rewritten under its properties (D1).

**The form.** `<sce:invariant id="..." cond="..."/>`, any number, children of a properties document beside its
`<sce:assume>` and `<sce:guarantee>`. Its `id` is an identifier, written once, taken by no `sce:req` the document
states, since a verdict names each by it. A document that holds an invariant may guarantee nothing, as one that
declares a refinement may (ADR 0156, D6).

**One reading.** The condition is read as a guarantee's is, by the one translation every condition goes through
(`document_model::translate` over the properties' scope), with each value written as the machine's model holds it
(ADR 0156, D17), so there is no second reader to drift from the first. It reads the states (`In()`) and every
`<data>` of the machine, whether it publishes it or not, as a map of a refinement reads them (ADR 0156, D6). It
reads nothing that is not the machine's state: the event the observation took (`_event`), what the macrostep sent
(`sent()`), the observation before (`previous()`), an observer and a prophecy are each refused by name, since an
invariant is a predicate of a state, and what came before or around it is a guarantee's.

**Judged as an invariant.** TLC checks it in every state the safe specification reaches, of the last observation
(`obs.made => cond`), so it holds of the machine at rest after every macrostep; the middle of a macrostep is no state
the machine's user or its next macrostep sees (Appendix D). Each part of it is made stronger in turn, as a
guarantee's is, and one that still holds is vacuous and refused. A violation is a run every lane replays, as D15's
is. Its verdict is reported and recorded by its id apart from the guarantees' (`invariants` of
`schemas/sce-formal-verdicts.v1.schema.json`).

**No contract, and an obligation all the same.** An invariant is no guarantee. It is not among what a machine keeps
for a deployment's composition (D12; ADR 0214, D9): a `<sce:discharge>` whose `by` names one is refused by name, so
no property of another machine rests on it, and nothing it says is an emission or an assumption of a peer. The
properties of a deployment state none, refused by name, since the product reads what each member publishes (ADR 0214,
D8); a member's invariants are judged where its own properties are. Being left out of what composes is not being left
out of what must be shown: an invariant is an obligation of the machine itself. So the obligation manifest of ADR 0169
lists each, of a kind of its own (`invariant`), for each exploration of the same machine the set of documents holds,
by the name `invariant:<properties>:<node>:<id>:<exploration>`; its statement is the invariant as the properties
module states it, its discharger TLC, and its key the digest of what the runs that decide it read, by the one account
the judge stages its modules and admits its tools by: each module those runs are staged with (the properties, the
machine's, the promise it refines, a self-composition's and a child's), the configurations they are given, the
exploration and the pinned archives they run on, Apalache's where a module they read extends one; so no run reads what
its key leaves out, and whether it was judged can be asked of the manifest. A properties document that states an invariant in a set that holds no exploration of its machine is
refused by name. The alterations of the machine (D15, coverage) are judged against its invariants as against its
guarantees: an invariant that no alteration breaks holds for nothing, and cannot catch the fault it was written for.

**Amended 2026-12-12 (D15 and D16): a value the deployment supplies is read as the constant it is.** A consumer's
`<sce:possible from>` read two fields of a record its deployment supplies (`sce:from="deployment"`), a threshold
compared with 0 and an enum field compared with a variant, and was refused as reading a `<data>` the machine does not
publish. The refusal was wrong. A value the deployment supplies is fixed by the deployer and handed to the machine before
it starts (ADR 0109, D12): it is a constant of the run, a rigid variable (the `CONSTANT` of a TLA+ specification,
Lamport 2002), and the machine's user is who gave it, so it is part of what that user sees. Making the machine publish
it (`sce:direction="out"`, which ADR 0109 refuses on such a value besides) would add an output to the machine's
interface for a property's sake and hand the host back what it gave.

- **One rule.** A property reads of an observation the `<data>` the machine publishes and each value its deployment
  supplies, by one function (`readable_data`, `sce-build/src/formal/properties.rs`) that every form reading an
  observation is held to: `<sce:always>`, `<sce:step>` and `previous()` in it, `<sce:recurs>` and its `unless`,
  `<sce:leads-to>`, `<sce:possible>` and its `from`, and a member read by the properties of its deployment (ADR 0214,
  D8). An invariant (D16) and a map of a refinement (ADR 0156, D6) read every `<data>` already. Any other `<data>` the
  machine keeps to itself stays refused by name.
- **Rigid because nothing writes it.** The model holds the value as a field of the machine's datamodel, chosen once at
  the start from the values the exploration names and kept by every later step (`Sample(start, d)` chooses it only
  where `start` holds): a variable fixed at Init, not a `CONSTANT` of the module. Reading it as a constant is sound
  only while no step changes it, and none does: every route that reads a document refuses a statement that writes such
  a value or a place inside it, naming the statement (`validation/deployment-value-assigned`: an `<assign>`, each other
  statement that writes a place, an `<invoke>`'s `idlocation`), and a `sce-static` machine runs no script and no
  `<finalize>`, so a child's answer reaches it only as an event a statement of its own takes. The judge of properties
  reads the machine by that route, so a machine that writes one is refused where its document is read, before any
  property, and no second check is written here. A scenario of a violation names the value chosen (`given.deployed`),
  so each lane replays it under the same deployment.
- **An assumption is not widened.** It is a condition of the event that comes (D15), and what an `<sce:always>`
  assumes is carried into a judgement by composition, where a peer's guarantee over the events it sends discharges it
  (ADR 0214, D9) and the receiver's observation is no term. One that reads a value the deployment supplies is refused
  as one about the machine, as before, until that composition names the receiver's deployment.

The fixture `deployed_reads_properties.scxml` reads a record of a threshold and an enum field, by a possibility asked
from where it arms the machine and by an `<sce:always>`; `deployed_reads_written.scxml`, which writes the threshold, is
refused by its `<assign>`.

## Sources

The passages these claims rest on were checked against the papers' own text on 2026-11-22; the papers were not read
through. Checked: Abadi and Lamport (refinement mappings; history and prophecy variables); Lamport 1977 (safety and
liveness; a schedule that always runs one process has to be ruled out to prove progress and does not touch safety);
Lamport 2002 (8.9.2, 8.9.3, 8.9.5, 14.3.5); Hoare 1969 (partial correctness); Meyer 1992 (assertions may be monitored as
the program runs); Emerson and Halpern 1986; Pnueli, Siegel and Singerman 1998 (each run of a translator is validated,
by refinement, and the translator is not proved); Liskov, Shrira and Wroclawski, the technical report of April 1990
(which corrected what ADR 0113 had said of it); Kreps 2013 (a log is totally ordered, its position is the timestamp, and
order holds within a partition and not across them); Jensen and Snodgrass, the technical report of June 1997 (the two
times); Birrell and Nelson 1984 (a call that ends in an exception ran "either once or not at all", and the caller is not
told which: the "outcome unknown" of ADR 0113); Gray and Cheriton 1989 (a lease's definition); Gray 1978 (the generals
paradox); Fischer, Lynch and Paterson 1985 (every protocol may not terminate with one faulty process); Saltzer, Reed and
Clark 1984 (its abstract); Bernstein et al. (Orleans) 2014 (an identity is a type and a key); RFC 1498 (names and
binding); RFC 9110 (a server must not perform a method whose `If-Match` is false, and may answer `412`; `410` is
heuristically cacheable and `412` is not); Snodgrass 1999 (valid and transaction time); Helland 2015; Lee et al. (RIFL)
2015 (completion records, low-water mark, leases); Hawblitzel et al. (IronFleet) 2015 (its assumptions, section 2.5);
Konnov et al. 2019; Lattuada et al. (Verus) 2024 (its trusted base); Sun et al. (Anvil) 2024; Cirstea et al. 2024; Li et
al. 2026 (for the figure about Lion); the Verus guide's feature list and the `vstd/future.rs` of its main branch.

For the amendments of 2026-11-23, checked that day: Herlihy and Wing 1990 (linearizability is local, and a sequential
specification is a prefix-closed set of sequential histories), from the TOPLAS text; Dwork, Lynch and Stockmeyer 1988
(the bound on a message's time, and the two partial synchronies), from the JACM text; Basu, Charron-Bost and Toueg 1996
(eventually reliable and fair lossy links, which create nothing), from their Cornell technical report of September 1996,
"Solving Problems in the Presence of Process Crashes and Lossy Links", read in place of the WDAG paper, which was not
reached; Tretmans 1996 (a test suite that is sound, exhaustive or complete, Definition 3.4), from the University of Twente
text of "Conformance Testing with Labelled Transition Systems".
For D15, checked on the same day: Alpern and Schneider 1985 (its theorem 1); Manna and Pnueli 1990 (the reactivity
theorem and the correspondence with automata, as it states them; it gives the proof of the first elsewhere); Abadi and
Lamport 1995 (the meaning of assumption and guarantee, and the composition of safety); Chockler, Kupferman and Vardi
2001 (coverage, and the environment left out of it); Purandare and Somenzi 2002 (vacuity, as a strengthening that does
not fail); Bauer, Leucker and Schallhart 2011 (three values); Abadi and Lamport 1994 (time as a variable, and that it
must go on); Lazić, Newcomb and Roscoe 2003 (what data independence is; not its thresholds). **Not reached, and not
relied on:** Beer et al. 1997 and Kupferman and Vardi 1999 on vacuity, Wolper 1986, Vardi and Wolper 1986, Clarkson and
Schneider 2010, Dwyer et al. 1999. **Read in another edition than the one cited:** the TKDE 1999 text of Jensen and
Snodgrass (ADR 0114) and the conference text of Liskov, Shrira and Wroclawski were not reached, and the reports above
were read for them. **Not reached:** Tomlinson 1975, for which ADR 0113 now cites RFC 9293, and the paper on Lion
itself.

## Not in scope

Models of cryptography, of a transport's or a codec's bytes (their conformance kits judge those; a codec is in the
model by its values and its refusals, D7), of the C++ Interpreter beyond D8's
use of it, a proof of the asynchronous shell (D13 says what judges it), strategic logics, a search of protocol variants
(the parts of D5 are the variants a person means), and a playground for learning.

## Consequences

- A protocol change edits its promise, its model, its refinement and its code, and the gate says which moved. A document
  change regenerates its model with its code.
- Proof has a price in upkeep, so D3, D10 and D13 name what pays it and no more.
- New tools (Apalache, TLAPS, Verus) are dependencies, pinned by digest as TLC is, and added only when their level is
  built. A lane without one says so and judges nothing in silence.
- The generator gains a second output to keep right, and D8 is what keeps it so.

## Alternatives rejected

- **A hand model of every document.** It drifts from the document, which is the fault this record is about.
- **A semantics per document.** Appendix D would be written as often as there are documents.
- **Proving the generator.** It moves with every construct; translation validation judges each output.
- **Trace validation alone**, or **bounded exploration alone**: each judges what the other does not.
- **More invariants and larger bounds** in place of a promise, which no size and no count of invariants makes.
- **nuXmv for branching time.** A second checker and a second semantics for one form of property.
- **Proving the asynchronous shell of the host core first** (the socket adapters, the HTTPS server). It is where
  interleaving at every `await`, cancellation and an executor meet, and it decides nothing a smaller shell would not
  leave to the core (D13).
- **Translating documents to Lean or Veil.** A second target with no second use; a theorem of D3 is TLA+'s.
- **Properties in the machine's own document.** Who edits the machine then edits what it is held to, in one commit
  (D11).
- **A property language with temporal operators.** Observers and simple reactivity say all of it, in the language the
  author writes and the generators already lower.
- **The finite values of a search as an assumption.** What was not searched would read as what cannot happen.
- **Properties in TLA+ alone.** An author of a document reads and writes SCE's language, and the gate would hold a
  second one to the first by hand. TLA+ beside the module stays for what no form says.
- **An explorer of generated code.** A second explorer and a second semantics, for what the replay of a violation
  already asks of the code.
- **A bound that says nothing when it is reached.** What was cut would read as what holds.

## Order of work

Each step lands with a test that fails without it.

1. (2026-11-22) D5: the gate, its manifest and its self-test. D1 and D2 for `OpenInstances` and `EventJournal`.
2. (2026-11-22) D9's progress for every model of today, and `AG EF` with its first use (a journal's follower can always
   come to have taken in all there is); D6's README and the assumptions. The first use found a condition ADR 0114 had
   not stated: a store ends the transactions of a writer that is gone.
3. (2026-11-23) D11's refusals, in the gate and before a push.
4. D7: `AppendixD.tla`, accepted against the W3C corpus by the Interpreter's traces (D8's second bullet); then
   `sce-codegen model` for one machine, then for every document that has no refused construct, and D8 lane by lane. Then
   D15, for one machine and then for every document that has a model: the two kinds, observers, and the verdicts with
   their digests; the scenarios of a violation and of a witness, replayed on every lane; vacuity and coverage; the
   assumptions discharged between two machines; the watch. Its tests: the model, the Interpreter and each lane agree on
   every step of random runs; a property broken on purpose in each form is found and its run replays on every lane; a
   bound reached is named and its property is not told as holding; a vacuous property, a property no alteration breaks,
   an assumption about the machine itself and each refused construct are refused by name; a verdict of another digest is
   not read.
   With them, the amendments of 2026-11-23: `Refuses_C` and `StoreRefuses_{C,n}` from the codec analysis and the
   deploy input; `MeshChannel.tla`, `LinkChannel.tla` and the specifications of the queue and the log; the five faults,
   their defaults from the deployment and where a variant sets each; D8's converse, by projection on every lane and
   whole on `backends/rust/world`. Their tests: a value past each kind of bound takes the refusal path in the model and
   on every lane; an exploration that names a value its type cannot hold is refused; a protocol correct over an ordered
   channel is violated with `reorder` on, and one that sends again has its progress violated without fair loss; a fault
   taken away outside the properties document is refused; a limit on faults that a search reached is named; a
   counterexample is replayed on every lane before it is reported.
5. D4, with the code of ADR 0113 steps 4 and 5 and of ADR 0114 step 4, so that each lands traced.
6. D10's first algorithm. D13's first module. D3 with Apalache. D12.

## Questions decided at acceptance

1. Apalache, TLAPS and Verus as dependencies: Verus with D10's first algorithm and D13's first module, Apalache with D3,
   TLAPS per theorem. Acceptance of this record adds none of them; each is the owner's to approve when its step comes.
   Apalache was approved on 2026-11-27, with D3.
2. Whether a trace is kept by a failing run only, or always: always, in the world tests, the server suite
   and the scenarios of a lane, since a run with no trace has judged nothing of the model.
3. Whether `<sce:ensure>` is a change every lane reads at once: yes, as a documented contract, and checked
   on the Rust lane alone.
