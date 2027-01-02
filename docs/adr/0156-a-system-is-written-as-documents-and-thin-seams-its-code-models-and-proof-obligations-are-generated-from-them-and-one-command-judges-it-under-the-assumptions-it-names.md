# ADR 0156 — A system is written as documents and thin seams, its code, models and proof obligations are generated from them, and one command judges it under the assumptions it names

- Status: Accepted (2026-11-28, by the owner): "비용무시하고 가장장기적으로 올바르고, 학술적으로 교과서적이고,
  궁극적인 구조로 범용적으로 adr받고 도구 설치도 승인" (cost ignored, the most long-term correct structure, textbook in
  its academic foundations, ultimate and general: the record is accepted, and the installation of the tools is
  approved). The tools that sentence approves, and what each is for, are D13's. Pinning and installing them is
  another change's; this record names the decision only.
- Amended 2026-11-28 by the owner: "에이전트가 만드는 시험에 flaky 가 많으니 제품 밖에도 북극성을 적용" (the tests
  agents write are often flaky, so apply the north star outside the product too), relayed by the same consumer's
  session with two needs, both general: a simulation host that runs generated machines from one seed (D15), and the
  paths of a generated model exported as tests (D16). The Order of work places them.
- Amended 2026-12-02 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building D16 for one machine (order step 3a): what D16 leaves unsaid
  is decided in "Amended in building D16".
- Amended 2026-12-03 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building order step 2a: a document's queues are held in the slots
  its cutoff asks for, each run gives the capacity it judges, and a run one below the cutoff shows it is the least
  ("Decided in order step 2a (D17)", item 13).
- Amended 2026-12-04 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building order step 2a: a symbolic run is bounded by the depth of
  TLC's search, made by one worker and recorded only of a run a symbolic run names, in place of its count of states
  ("Decided in order step 2a (D17)", item 14).
- Amended 2026-12-04 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building order step 2a: the symbolic runs are judged in a lane of
  their own, since a symbolic run's cost is the solver's at its bound and one ran past a part of the models lane
  ("Decided in order step 2a (D17)", item 15).
- Amended 2026-12-04 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building order step 4: D4 as built, its assumptions module, its
  per-action `Next` and its type invariant ("Amended: D4 as built (2026-12-04)").
- Amended 2026-12-06 by the main session under the owner's standing rule (the most long-term correct structure, textbook
  in its foundations, cost ignored), in building order step 2a: Apalache validates the behaviour TLC printed of a
  recorded run TLC accepts, in place of searching for a behaviour of its own ("Decided in order step 2a (D17)", item
  16).
- Amended 2026-12-06 by the main session under the owner's standing rule (the most long-term correct structure, textbook
  in its foundations, cost ignored): the recorded runs are judged in parts, a part every run of one model under one of
  its configurations, so it holds every lane's run of its document and validates it once ("Decided in order step 2a
  (D17)", item 17).
- Amended 2026-12-06 by the main session under the owner's standing rule (the most long-term correct structure, textbook
  in its foundations, cost ignored), in building order step 8: D9's Houdini, a model's candidates pruned to their
  largest inductive subset, which the manifest records ("Amended: D9 as built (2026-12-06)").
- Amended 2026-12-07 by the main session under the owner's standing rule (the most long-term correct structure, textbook
  in its foundations, cost ignored), in building order step 2a: a symbolic run leaves out a transition a step cannot
  take and gives its solver the larger part of its memory, and a run that judged nothing is told by the signal that
  ended it and the memory it was given ("Decided in order step 2a (D17)", item 18).
- Amended (2026-11-29), and accepted the same day: the `sce-static` data model is translated (D17, and order steps 2a
  to 2c). Four independent reviews found that ADR 0151 D7 (a model per document, `<sce:noninterference>`), ADR 0162
  (a decimal), ADR 0164 (recursive types), ADR 0165 (graphs) and ADR 0167 (a value as an internal event's data, an
  effect per element) each rely on a model of `sce-static` documents that no record and no step scheduled, while the
  model generator refuses every such document whole. D17 decides the translation, and the order places it before every
  step that reads such a model. An independent review of the amendment was accepted with all fifteen of its
  amendments by the main session under the owner's standing rule (the most long-term correct structure, textbook in
  its foundations, cost ignored): "Amended on acceptance (D17)".
- Amended 2026-12-04 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: a delayed send, its id and its cancellation are
  translated in order step 2b ("Amended for delayed sends and their cancellation"), one to `#_internal` among them
  (its item 7).
- Amended 2026-12-09 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: a `<log>` whose expression joins texts is
  translated as the step it is, one that changes nothing and fails where an operand fails ("Amended: a log keeps only
  whether its expression fails (2026-12-09)").
- Amended 2026-12-09 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: an algorithm's constants, a write to a record's
  text field, a record schema imported under two aliases and a record `<data>` with no value are each modelled as every
  lane holds them ("Amended: an algorithm's constants, a record's text writes, identity and start (2026-12-09)").
- Amended 2026-12-09 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: a text joined to a text or an integer, two texts
  ordered, and a text tested against a regular expression are computed by the model ("Amended: D17's texts joined,
  ordered and tested (2026-12-09)").
- Amended 2026-12-09 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: the normal forms of a text and their tests are
  read by the model from tables the build computes with the Rust lane's own functions ("Amended: D17's normal forms of
  a text (2026-12-09)").
- Amended 2026-12-09 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), at a consumer's report: in a product, and in a machine whose model
  composes children, the texts a session normalises from the data of an event another sends it are those the
  sender's sends can give ("Amended: D17's normal forms of a text in a product (2026-12-09)").
- Amended 2026-12-15 at a consumer's report: a walk over a byte string is a fold over the bytes its value holds, not
  over as many passes as its type's bound, and TLC folds by the judge's loops ("Amended: a walk over a byte string is
  a fold over its value (2026-12-15)"); the static bound of the walk still reads the type's bound (ADR 0169 D2.5).
- Amended 2026-12-17 at a downstream consumer's reading, as a record: the Status paragraphs of D8 and D17 described
  the tree before order step 2a and ADR 0214. Each gains a dated paragraph that says what the code and ADR 0214 say
  ("Status, amended 2026-12-17" in D8 and D17); the paragraphs they correct are kept as the record of the tree they
  read. No decision changes.
- Date: 2026-11-28
- Amended by: ADR 0167 (accepted 2026-11-29), D3: the list gains, before the finite domains, the step that has the
  model read a `sce-static` document, lifting `Construct::Datamodel`; ADR 0167's model of an event's data, a branch, a
  loop and a host call depends on it.
- Amended by: ADR 0165 (2026-11-29), D9: `docs/formal/Compare.tla` is one of D2's modules of the semantics, built by
  that record's step 2. `docs/formal/Fixpoint.tla` and `docs/formal/Graph.tla` join them with its step 7, which comes
  after order step 2c and waits for the form of a map, a set and a list in D17's translation.
- Amended by: ADR 0178 (2026-12-02, the owner): D15 is built by that record, the record D15 named ("the seam-contract
  record of D7, which takes the simulation host as its second half"), since ADR 0170 took the seam's form, harness and
  judge and not the host; order step 10a reads it.
- Amended by: ADR 0179 (2026-12-02, the owner): D9's TLAPS half, a skeleton the judge generates, one module per action,
  from the invariant, the assumptions and the lemmas a person writes; its first theorem stays the follower. D13's row of
  TLAPS: tlapm is pinned by the source of one commit, since the release 1.5.0 cannot parse `Apalache.tla`.
- Amended by: ADR 0179 (2026-12-06, "Amended 2026-12-06: the proof side reads core TLA+"): "Amended: D9 as built",
  item 7: a Houdini entry gives a bound, `gen`, by which the module the judge writes starts a step from `Gen`, in place
  of a flat module's `AnyState`; the value modules read their folds through `Iteration`, not `Apalache`.
- Requested by: the owner, relayed the same day by a session of a downstream consumer, which is the first reference
  case and not the scope. The owner's words: "sce와 얇은 seam을 이용해 만드는걸 산업표준으로 만들고 싶어, 증명도
  최대한 쉽고 기계적으로 될수있게해야해" (I want building with SCE and thin seams to become an industry standard, and
  proof has to be made as easy and as mechanical as it can be) and "이게 북극성이 되어야해" (this has to be the north
  star). The request listed the needs it saw, their state as it read this repository, the limits and a priority; this
  record decides each from the tree at `3fbffb5110d`, and corrects the request where the tree says otherwise
  (Context, "What the request read otherwise").
- Amended by: ADR 0214 (2026-12-08, the main session under the owner's standing rule): D8, a machine judged alone
  has its peers in its environment, the weakest, and what is assumed beyond it is named; a deployment's product is
  its machines' models wired as its bindings promise, judged at a cutoff an exploration of the deployment names.
  D17, a `sce-static` document's `<send>` out of its session is an output of its model, a `<content>` that names a
  record place is read field by field, and a fact said into the journal is an output and the event it raises.
- Amended by: ADR 0115 (2026-12-11, the main session under the owner's standing rule, D15's section "A send is owed
  its coming due however often its turn is taken away"): the amendment for delayed sends, item 5, owes each entry its
  coming due strongly, by the send, so the steps between that take its turn away each time it comes cannot keep it
  waiting for ever.
- Amended by: ADR 0214 (its amendment of 2026-12-11, D21): D6 as built, item 2, a text a map gives by `value` is
  written as the model holds a text, its code points, and no longer as a TLA+ string.
- Amended 2027-01-02: D17's list of a lower count is held, where it was refused by name ("A list of a lower count").
- Amended by: ADR 0162 (its step 9, 2027-01-02): D17's `Construct::Decimal` is lifted. A decimal is its coefficient, an
  integer, its operations those of `docs/formal/Decimal.tla`, which stands between `Checked.tla` and `Map.tla`; an
  exploration and a violation name one by its canonical text.
- Amends, as each step lands (each amended document gains an "Amended by: ADR 0156" line in the landing that moves
  it):
  - ADR 0115: D3 (TLAPS approved, and candidates pruned to an inductive invariant, D9), D7 (the semantics a public
    surface, D2; the composition of a deployment, D8), D8 (each output's tables held to the model's, D11), D10 (a
    seam's contract in the same expression language, D7; D8's converse, paths that cover the model and a run of none
    refused, D16), D15 (the paragraph "A bound is not an assumption", D5; a
    refinement declared by the properties document, D6), "Questions decided at acceptance", 1 (D13);
  - ADR 0146, the formal judge: D3 (the toolchain gains the tools of D13 as their steps land) and D4 (a runner per
    tool);
  - ADR 0111, once its amendment of 2026-11-28 lands: `LinkChannel.tla` is written as a promise module with its
    refinement (D8);
  - `backends/rust/world`: its virtual time, its seed and its counted guards become the Rust lane's simulation host
    (D15);
  - `SCE_WIRE_CONTRACTS.md` (the surfaces of D2, D7, D10 and D12) and `docs/formal/README.md` (what is built);
  - by D17 (2026-11-29): ADR 0115 D7 (a document's typed values, its events' data, its host calls, and one text both
    checkers read), D8 (a run carries its datamodel at every step, and its scenarios their data) and D15 (an
    exploration names a text's values and a host-run invocation's results; the bounds `integer-range` and
    `loop-passes`); ADR 0119 D2 and D4 (what the second encoding holds, the same cut as an edge guard, its runs replayed
    with their data); ADR 0151 D7, ADR 0162 step 9, ADR 0164 step 5b, ADR 0165 step 7 and ADR 0167 step 6 (each rests on
    D17); `docs/formal/AppendixD.tla` (read by Apalache, an event a variant with its data, `Execute` given the
    configuration, an effect with its datamodel and calls, a state removed after its own `<onexit>`); the properties
    writer's bounds and the judge's admitted Apalache modules; the run trace's row of `SCE_WIRE_CONTRACTS.md` (its
    version moves).
- Scope: this record states the goal, the status of each part of it, the order and the tools. It changes no code and
  no generated output. Each part lands by the record or the amendment its decision names, with a test that fails
  without it.
- Related: ADR 0064 and ADR 0135 (Appendix D runs once over a document's tables), ADR 0084 (one door), ADR 0091
  (translation validation of an export), ADR 0110 (the C11 core), ADR 0111 (links), ADR 0115 (the levels), ADR 0118
  (cost), ADR 0119 (quantity), ADR 0146 (the formal judge), ADR 0147 (the door proved); for D17, ADR 0055 (optional
  values), ADR 0092 (unions), ADR 0108 (a map's order), ADR 0133 (a statement total where the build proves it) and ADR
  0151 (a view, and the one comparison of every type).
- When this record was written two records carried the number 0146 (the formal judge; a bounded FIFO's full policy)
  and two carried 0148 (a reactive turn; a message as a case of a union). On 2026-11-28 the formal judge and the
  reactive turn kept their numbers, the bounded FIFO's full policy became ADR 0157 and the message as a case of a
  union ADR 0158. The subjects this record names beside a number stay, as a reader's check.

## Context

SCE already is most of the shape the owner names. A `sce-static` document is generated into seven languages. The
model of the same document is generated from the tables its code is printed from (ADR 0115 D7), the runs of every lane
are read against that model (D8), and one command of the code generator judges every level on a manifest any
repository gives it (ADR 0146, the formal judge). What a reader cannot find in one place is the goal those records
serve, how far each part of it stands, and what is still missing for the proof of a whole system to be a matter of
running tools. This record is that place.

### What is built, read from the tree

| Part | Where | State at `3fbffb5110d` |
|---|---|---|
| Every resource bounded | ADR 0005, 0050, 0076, 0077, 0132 | built: a document's state is finite, and a bare-metal build allocates nothing |
| One semantics | `docs/formal/AppendixD.tla` | built for the core of the recommendation over tables, the integers and the booleans |
| A model generated from a document (0115 D7) | `sce-codegen model`, `sce-build/src/formal/document_model.rs` | built for the fragment above; `W3CTest388`, `W3CTest570`, `W3CTest403c` generated; every other construct refused by name (`Construct`: `<invoke>`, `<donedata>`, strings, a nested `<datamodel>`, ...) |
| A run read against the model (0115 D8) | `sce-codegen formal traces`, `docs/formal/traces.json` | built: the three documents run by the Rust, C11, C++, Go, Kotlin, Python and Swift lanes, an altered run per kind of step refused |
| An author's properties (0115 D15) | `sce-codegen formal properties`, `properties.rs`, `verdicts.rs`, `coverage.rs`, `behaviour.rs`, `replay.rs` | built for the fixture `sce-build/tests/fixtures/formal_properties`: every form, vacuity, coverage, verdicts with digests, each violation and witness a scenario replayed on all seven lanes |
| Protocol promises and refinements (0115 D1, D2, D12) | `docs/formal/*Service.tla`, `Refines` in seven protocols, `CheckpointWrite.tla` | built |
| Theorems for every length (0115 D3) | `inductive` in `docs/formal/models.json`, `sce-build/src/formal/inductive.rs`, Apalache | built for three hand-written invariants; for every size, none |
| Functions proved (0115 D13) | `docs/formal/proofs.json`, Verus | built for eight Rust files of the host core and the runtime's drain |
| The door proved (ADR 0147) | `InboxService.tla`, `EngineInbox.tla`, `sce-build/src/inbox_history.rs`, `backends/rust/runtime/src/inbox/drain.rs`, the GenMC harnesses of the C11 and C++ inboxes | built |
| A second encoding (ADR 0119) | `sce-codegen model --jani`, `quantities.rs`, Storm | built for one document, its graph held to TLC's and the runs replayed; no distribution and no property yet |
| One judge (ADR 0146, the formal judge) | `sce-codegen formal`, `sce-build/src/formal/toolchain.json`, `sce-build/tests/fixtures/formal_consumer` | built; the manifests and the verdicts record are `pre-release` surfaces |
| What a check says is not edited with what it judges (0115 D11) | `sce-codegen formal isolation` | built |

### What the request read otherwise

- **0115 D7 is not absent.** The semantics, the generator and three generated models have landed, with D8 on every
  lane and D15 for one fixture. What is missing is breadth: the constructs `Construct` refuses, the connectors
  (`MeshChannel.tla`, `LinkChannel.tla`, the queue and the log as promise modules), a codec's refusals
  (`Refuses_C`), the faults of a channel and a deployment's composition.
- **0115 D4 and D8 are not one state.** D8 (a lane's run of a document) is built; D4 (a run of the protocol code under
  `backends/rust/world`) is not, and `traces.json` holds no such run.
- **0115 D13 is further than the request says** (eight files proved) and **D10 is not started**: `<sce:require>`
  is in the grammar, `<sce:ensure>` is in neither the grammar nor the parser, and no algorithm is in `proofs.json`.
- **ADR 0118 is Proposed**, and no module computes a cost; the bounds the build computes (`microstep_bounds.rs`,
  `internal_queue_bound.rs`, `scheduler_bound.rs`, `send_id_bound.rs`) are sizes, not times.
- **ADR 0119 is Accepted** (2026-11-28) and Storm is pinned; its D2 and D4 are built for one document, its D3 is not.
- **ADR 0146, the formal judge, is built**, and ADR 0147's four steps have landed.
- **ADR 0111's amendment of 2026-11-28** (an asked dial, the host's explicit end, the contract observer seam its review
  calls 11(b)) is on a branch (`ac7a1567374`) and not on main; the seam that reports a violation at no cost is not yet
  in the tree.
- **TLAPS was not approved** (ADR 0115, Questions decided at acceptance, 1); `docs/formal/README.md` names the theorem
  it would prove first. It is approved by this record's acceptance (D13).
- **Kani, CBMC and a thinness rule** appear nowhere in the tree.

## The textbook structure

- **A verdict is only as trusted as what it rests on**, so the base it rests on is made small and every part of it is
  named (the trusted computing base; Hawblitzel et al., IronFleet, SOSP 2015, section 2.5, which ADR 0115 D6 follows).
- **A specification is what a user may rely on, and a system is correct when it refines it** (Abadi and Lamport 1991;
  Lamport 2002). A refinement mapping is a function a person writes; checking it is a program's.
- **A generator is trusted by checking each output, not by proving the generator** (Pnueli, Siegel and Singerman 1998;
  Necula, PLDI 2000). Where the output is data a fixed interpreter runs, checking the output is comparing data.
- **Composition is by assumption and guarantee** (Abadi and Lamport 1995): each component is proved under what it
  assumes of its environment, and the components' guarantees discharge each other's assumptions. Circular discharge is
  sound for safety and not for progress.
- **A few values can stand for all** when a system only copies and compares them (data independence, Wolper 1986;
  Lazić, Newcomb and Roscoe 2003), and **a few instances for many** when they are interchangeable (symmetry, Ip and Dill
  1996; cutoffs, Emerson and Kahlon 2000). Each is a theorem with conditions, and the conditions are decidable from the
  text of the system.
- **An inductive invariant is found by no procedure in general**; the largest inductive subset of a finite set of
  candidates is computed by a fixed point of step checks (Houdini; Flanagan and Leino, FME 2001), and what remains is a
  counterexample to induction a person reads.
- **A function's contract is a precondition and a postcondition** (Hoare 1969), proved deductively (Verus) or, for code
  whose loops are bounded, by bounded model checking that also proves its bounds sufficient (CBMC, Clarke, Kroening
  and Lerda, TACAS 2004; Kani, its front end for Rust).
- **A tool whose output is verified need not be qualified as a development tool; the tool that verifies it is
  qualified as a verification tool.** That is how DO-178C section 12.2 with DO-330, ISO 26262-8 clause 11 (where
  detecting a tool's errors lowers its confidence level) and IEC 61508-3 7.4.4 are commonly read; this record did not
  read them (Sources).
- **A standard is a specification that a second, independent implementation can be held to**, not a program.
- **A test is a function of its script and its seed.** Every choice that is not the program's own (the time, the
  order of messages and of threads, a loss) is drawn from one seed or given by a script, so a failing run is
  reproduced by its seed, and a test that sometimes fails is a defect of its structure, not a rate to be lowered by
  retries, longer timeouts or sleeps (deterministic simulation testing, as FoundationDB and TigerBeetle describe it).
- **A test derived from the specification is sound**: it fails only where the implementation does not conform
  (Tretmans 1996, checked by ADR 0115), and its expected values are the specification's, never a second statement of
  them written by hand.

## Decision

### D1. The goal

A system is written as **documents**, which hold every decision it makes, **seams**, which move bytes, readiness and
time between the documents and the world and decide nothing, and a **deployment**, which names the documents, their
connectors and their seams. From these alone the code of every lane, the model of every document and of the
deployment, the proof obligations, and the traces are generated, and `sce-codegen formal` judges all of it at the SCE
revision a repository pins, on that repository's own manifests (ADR 0146, the formal judge, D7). The theorem it
judges is:

> the deployment refines its promise, under the assumptions it names.

It is the conjunction of four judgements, each of one level and each mechanical:

1. **The model refines the promise.** The promise is a short module a person reads (ADR 0115 D1). That the model of
   the deployment refines it is TLC's at a size, Apalache's for every length, and for every size by D5 or by TLAPS.
2. **The code is the model.** Each lane's run is a behaviour of the model and each behaviour the model reports is a run
   of each lane (ADR 0115 D8 and its converse), and each output's tables are the model's (D11).
3. **Each seam meets its contract**, and is thin enough that a bounded proof of it is complete (D7).
4. **What lies below is assumed, by name**: the compilers, the operating system, the drivers and interrupts, the
   hardware and the memory model its atomics are judged under, cryptography, and the checkers themselves (D14).

What a person writes is the promise, the documents, the seam bodies, the refinement mapping and, for the few theorems
that need one, an inductive invariant. Everything else is generated, and every judgement is a program's. The structure
is any repository's: this repository is one user of it (ADR 0146, the formal judge, D6), and a downstream consumer is
the first reference case.

### D2. The semantics of the dialect is one public, versioned specification

- **Status.** `AppendixD.tla` is the core of the recommendation over tables, the integers and the booleans, and is
  the model generator's only place of SCXML (ADR 0115 D7). The rest of the dialect is specified in prose
  (`docs/SCE_ACCEPTED_SUBSET.md`) and by grammar (`schemas/sce-forge.xsd`, `schemas/sce-forge-ext.xsd`,
  `pre-release`). SCE's own constructs (`<sce:call>`, an `algorithm`, a codec's values and refusals, a link, a
  `queue`, a map, a `broadcast-log`) have no module, and `AppendixD.tla` is no registered surface.
- **Decision.** The semantics is `AppendixD.tla` and one module per construct of SCE and per kind of connector beside
  it, each written once, citing the text it formalises, and the only definition the model generator reads. Together
  they are registered in `SCE_WIRE_CONTRACTS.md` as one spec-bearing surface with a version; a prose document that
  states the same rule points at it. A construct with no module has no model and is refused by name, as today.
- **Amends** ADR 0115 D7 ("One semantics"). **Depends on** nothing.

### D3. The model of every document, and of a deployment

- **Status.** As in the Context: built for a fragment.
- **Decision.** ADR 0115 D7 as written, in this order: the finite domains an exploration names for a string or a
  number; `<invoke>` and `<donedata>`; `Refuses_C` and `StoreRefuses_{C,n}`; the promise modules of the connectors
  (D2); the faults of a channel; the composition of a deployment (D8 changes how it is judged).
- **Amended 2026-11-29.** Before the first item of that order stands D17, the typed values of a `sce-static`
  document, which every later item reads; "the finite domains an exploration names for a string or a number" is
  D17's, for a text and an integer of any width.
- **No new record**: ADR 0115 D7 and its order step 4. **Depends on** D2, and from 2026-11-29 on D17.

### D4. The proof obligations of a document are generated

- **Status.** Generated for every document with a flat module, and checked by TLC for the three W3C models
  ("Amended: D4 as built (2026-12-04)"): `TypeOK`, one bound invariant per bounded structure, and `Next` written one
  disjunct a named action; the constants' types are assumed in a generated assumptions module the flat module
  extends. The run that proves them inductive per action is D9's.
- **Decision.** For every document with a model the generator writes: `TypeOK`, each variable in the type and bounds
  the document declares, which it already must (ADR 0050, ADR 0077); one bound invariant per bounded structure (each
  queue's and list's length at most its bound, each counter in its range); the configuration invariants instantiated
  for the document; and, per row of the transition table, the obligation that its step keeps them. They are checked as
  invariants by TLC and are D9's first candidates.
- **Amends** ADR 0115 D7 (what the module holds) and D3. **Depends on** D3.

### D5. For every size, by conditions the generator decides

- **Status.** ADR 0115 D15 says that a document that only copies and compares a type is data independent in it, and
  that "no verdict uses it before it is read and stated here". It has not been read; Wolper 1986 is among the sources
  ADR 0115 did not reach. No symmetry is declared by any generated configuration.
- **Decision.** The generator decides, per type of a document, whether the document only copies it and compares it for
  equality, and, per set of instances in a deployment, whether they are interchangeable (one document, no behaviour
  that reads an instance's identity but to compare it). Where the theorem's conditions hold, as read from its text
  and stated in this repository with the threshold it gives, the exploration is generated at that threshold and its
  verdict is *holds for every size* by the theorem, beside *proved* (TLAPS) in ADR 0115 D15's table. A symmetry is
  used only for safety: ADR 0115 D9 refuses one beside a temporal property.
- **Amends** ADR 0115 D15 (the paragraph "A bound is not an assumption" and the verdict table). **Depends on** D4.

### D6. A refinement is declared, and its check generated

- **Status.** `Refines` exists for seven hand-written protocols, and every generated module refines `AppendixD`
  with all its parts. Nothing declares that a document refines a promise written by its user.
- **Decision.** A properties document (ADR 0115 D15) may name a promise module and map each of its variables to an
  expression over the machine's observations and its observers' states (an observer is a history variable, D15; a
  prophecy, where one is needed, is named as one). The generator writes the instance and `Refines`, TLC checks it at
  the exploration, and D5 and D9 extend it.
- **Amends** ADR 0115 D15 and D1. **Depends on** D3.
- **Amended** 2026-12-02: the element, the mapping, the prophecy and the verdicts, section "Amended: D6 as built".

### D7. A seam declares its contract, a harness proves it, and a rule keeps it thin

- **Status.** None of it exists. Verus is pinned and proves Rust files a person separated from the shell (ADR 0115
  D13); an algorithm's contract (D10) has its precondition and no postcondition; ADR 0111's unlanded amendment adds a
  seam that reports a contract's violation.
- **Decision.**
  - **A seam is declared where the document or the deployment already names it** (a host operation of `<sce:call>`, a
    host invocation, a link's driver, a C11 seam the runtime declares and the deployment defines), with a
    precondition and a postcondition in the expression language of ADR 0115 D10, so the contract is one text every
    lane reads.
  - **The generator writes the harness.** For Rust, a Kani harness per seam: inputs any value the precondition admits,
    the postcondition asserted, unwinding assertions on; and a Verus specification where the seam is a pure function.
    For C11, a CBMC harness of the same contract. One contract has its back ends; a seam has no hand-written harness.
  - **Thin is a rule a program checks.** A seam body is refused when it keeps state across calls other than the handles
    it declares, holds a loop whose bound is not a constant, or branches other than to turn an outcome of the world into
    a value of an enumeration the contract declares. A body that keeps the rule is one whose bounded proof is complete,
    which is why the rule is what it is.
- **New record**, which amends ADR 0115 D10 and D13. **Depends on** D2 (what a host call means) and on D10's
  expression language. Its first seam is the link's lending operation of ADR 0111 order step 3, written before the
  contract form exists and given one after (section "Order of work").

### D8. A machine is proved alone against the promises of its connectors, and a deployment by composition

- **Status.** ADR 0115 D15 states an assumption and a guarantee with Abadi and Lamport's meaning, and discharges an
  assumption by checking the composition whole; D7 composes a deployment into one model. None is built for a
  deployment. ADR 0111 D3 gives a link's outcomes, and `LinkChannel.tla` is in its unlanded amendment.
- **Status, amended 2026-12-17.** The paragraph above reads the tree before ADR 0214. As the tree stands, a machine
  is judged alone against the weakest environment, any input at any moment, its sends out of its session being its
  outputs, and what it assumes beyond that is named in its properties and reported with its verdict (ADR 0214 D1 to
  D4). A deployment is judged by both routes of this decision (ADR 0214 D9): its product at a cutoff an exploration
  of the deployment names (D6 to D8), the cross-check; and assume-guarantee, each assumption of a machine discharged
  by a peer's guarantee over the wire's promise, a circle allowed for safety and refused for progress (D9, and the
  amendments of 2026-12-09, D12 to D19), each discharge an obligation of the kind `composition` in ADR 0169 D3's
  manifest (D15). The connectors enter the product as promise modules: a link a member imports as the receive side
  of `LinkChannel.tla`, a journal a member follows as `JournalService.tla`, and a causal group as `CausalGroup.tla`
  (ADR 0214, order of work, step 6, and its amendment "a link a member imports is composed into the product"). The
  judges are `sce-build/src/formal/properties/deployment.rs` and `composition.rs`, with the verdicts of
  `sce-build/src/formal/verdicts/`. A machine's own `<sce:refines>` is D6, built ("Amended: D6 as built").
- **Decision.** Each machine is checked once against the promise modules of the connectors it uses and its
  environment's assumption. A deployment is judged by the composition theorem: each connector's obligation that one
  side's guarantee implies the other side's assumption is checked over the connector's promise, never over the product
  of the machines. Discharge may be circular for safety and must not be for progress. The whole product is still
  checked at one small size, so the compositional verdict is shown not to hold for nothing (ADR 0115 D5's rule).
  `LinkChannel.tla` is written as a promise module, with the link's implementation refining it.
- **Amends** ADR 0115 D7 (the paragraph that composes a deployment into one model) and D12, and ADR 0111's amendment.
  **Depends on** D3 (connectors) and D6.

### D9. Candidates are pruned to an inductive invariant, and TLAPS proves what needs every size

- **Status.** Apalache is approved and pinned and judges three hand-written invariants for every length at fixed
  sizes. TLAPS is not a dependency; `docs/formal/README.md` decides per theorem and names the follower of ADR 0114 as
  the first worth proving. Houdini is built: the judge prunes a model's candidates to their largest inductive subset
  and holds the manifest to it ("Amended: D9 as built (2026-12-06)").
- **Decision.** D4's obligations and a property itself are the candidates. The judge computes their largest inductive
  subset by repeated Apalache step checks (Houdini) and reports a property it implies as holding for every length at
  the size named, and a property it does not as not judged, with the counterexample to induction. A person
  strengthens it by a candidate, which is then checked as any is. TLAPS proves a theorem for every size where
  `docs/formal/README.md` says it is worth its upkeep, first the follower; a proof is refused with an `OMITTED` step or
  an axiom, as the models judge (`models.rs`) already refuses them (ADR 0115 D11).
- **Amends** ADR 0115 D3 and ADR 0146, the formal judge, D4 (a TLAPS runner). **Depends on** D4.

### D10. Traceability is generated from the surfaces that exist

- **Status.** Each link exists and no chain does: a requirement on a node (`sce:req`, `sce-codegen requirements`,
  the transition table), a node to the code of a lane (the sourcemap, `addr2sce`), a property named by the
  requirement it states (ADR 0115 D15), a verdict with the digests it is of (the verdicts record), an acceptance (ADR
  0008), and the bindings of a ledger.
- **Decision.** A matrix of requirement, promise clause, document node, generated code per lane, scenario, run and
  verdict or proof, each with its digest, generated from those surfaces and from no annotation of its own, and
  registered as a `pre-release` surface.
- **New record. Depends on** D6 (the promise clauses) and on every verdict surface.

### D11. The generator stays outside the trusted base by checking each output

- **Status.** ADR 0115 rejects proving the generator; D8 checks its outputs by runs, which show agreement on the
  behaviours run and no further.
- **Decision.**
  - Where a lane runs Appendix D once over a document's tables (ADR 0064, ADR 0135), the tables its code holds are
    compared with the model's tables, entry by entry, for every output: total, for the control of the machine. The
    walker of a lane is one program, judged once: by D8's runs now, and by a proof of it against `AppendixD.tla` where
    the walker's language has a checker.
  - The operators a document brings (its conditions, its actions, its algorithms) stay judged by D8's runs and by D7's
    contracts where they are seams.
  - No claim of qualification is made here. The structure is chosen so that, under DO-178C and DO-330 and under ISO
    26262-8, the generator is a tool whose output is verified and the tools that qualify are the checkers (TLC,
    Apalache, TLAPS, Verus, Kani, CBMC, Storm and SCE's judges), each pinned and each with runs that show it can refuse
    (ADR 0115 D5). The reading of the standards is not checked against their texts in this record, and is checked
    before anything is claimed to an authority.
- **Amends** ADR 0115 D8. **Depends on** D3.

### D12. The standard is the specification, and a second checker must be able to recompute every verdict

- **Status.** `SCE_WIRE_CONTRACTS.md` registers the grammar, the formal manifests, the toolchain and the verdicts
  record, all `pre-release`, with a flip procedure. The semantics (D2), the seam contract form and its ABI (D7) and
  the matrix (D10) are not registered.
- **Decision.** What a standard would name is the set: the grammar, the semantics, the connector promises, the seam
  contract form and ABI, the manifests and the verdict formats, each a registered surface with a version, flipped to
  `stable` by the registry's procedure. That set must suffice for an implementation that shares no code with SCE to
  recompute every verdict; a corpus of documents, manifests and expected verdicts, as the W3C corpus is for SCXML,
  holds this repository to it.
- **New record** for the corpus. **Depends on** D2 to D10 having settled their formats.

### D13. The tools, and the owner's approval

The owner's sentence that accepted this record approves the installation of the tools below that were not yet
approved, for the use named. A tool joins `sce-build/src/formal/toolchain.json`, pinned by digest with what it runs
on (ADR 0146, the formal judge, D3), in the change that builds its step, as ADR 0115's Consequences say.

| Tool | Approval | Pinned | For |
|---|---|---|---|
| TLC | ADR 0115 D5; its 1.8 line on 2026-12-10, by the owner's instruction | the commit `932d35ec2b9f` of its source (1.7.4 until 2026-12-10) | every bounded level, D3 to D6, D8 |
| Java runtime (Eclipse Temurin JDK 21; its JRE until 2026-12-10) | ADR 0146, the formal judge, amendment of 2026-11-27 | yes | TLC and Apalache, and the build of TLC |
| Apache Ant | 2026-12-10, by the owner's instruction that took TLC to its 1.8 line | 1.10.15 | the build of TLC, and of the SANY TLAPS is given, from their source |
| Apalache | 2026-11-27 (ADR 0115) | 0.63.0 | D9's step checks; ADR 0115 D3 |
| Verus | 2026-11-23 (ADR 0115 D13) | yes, with its Rust release | ADR 0115 D10 and D13; D7's specification of a pure seam; D11's proof of the Rust walker |
| Storm | 2026-11-28 (ADR 0119) | 2.0.0 | ADR 0119 |
| TLAPS, built from the source of tlapm commit `8759f9cb99d3b52d2ba8b7b904b9fd73438f5de0` with its back ends, every input pinned (amended 2026-12-02 by ADR 0179: the release 1.5.0 cannot parse `Apalache.tla`) | 2026-11-28, by this record | not yet | D9: theorems for every size, the follower of ADR 0114 first; the candidates of ADR 0157 (the full policy), its order step 7 |
| Kani, with the Rust toolchain and CBMC it pins | 2026-11-28, by this record | not yet | D7: the harness of each Rust seam |
| CBMC | 2026-11-28, by this record | not yet | D7: the harness of each C11 seam, the same contract |

GenMC judges atomics in its own lane (ADR 0147 D5) and is outside the judge's toolchain; this record changes nothing of
it. Not approved, and not asked for: a verified or qualified compiler (CompCert for C11, Ferrocene for Rust). A
compiler is below the seam and is a deployment's choice under its own licence (D14).

### D14. The limits

- **Mathematical.** No procedure finds an inductive invariant in general, so D9 automates a fixed point over
  candidates and leaves a counterexample to a person. Progress holds only under a fairness or a partial synchrony that
  is named, and consensus with one crash cannot promise to end (Fischer, Lynch and Paterson 1985); a liveness verdict
  is not reduced by symmetry, not discharged circularly and not given where a bound was reached. A proof is as right as
  its promise, which a person reads (ADR 0115 D14).
- **Below the seam.** The operating system, the drivers, interrupts, the hardware, timing and the memory model the
  atomics are judged under are assumed. Compression, cryptography and numerics are no part of a state machine: they
  are seams or verified libraries.
- **Compilers.** The generated code is compiled by compilers that are not verified. A C11 deployment can narrow that
  with CompCert; Rust has no verified compiler, and a qualified one (Ferrocene) is qualified, not proved.
- **Checkers.** TLC, Apalache, TLAPS's back ends, Verus, Kani, CBMC, Storm, Z3 and SCE's judges are trusted. A second
  encoding (ADR 0119 D4) and a second checker (D12) make their errors detectable; nothing makes them impossible.
- **Simulation.** A run of D15's host shows what the code does under the behaviours a promise allows and a seed
  chose, and D16's paths what it does on the behaviours chosen; neither shows that a real transport, scheduler or
  clock keeps the promise, which its conformance kit, GenMC and the assumptions of D1 answer.
- **Cost of the code.** A construct whose generated code is slower than hand code limits adoption and not proof; it
  is the business of the records that measure the generated code.
- **Standardisation.** A tool from one repository is not a standard. A public specification, an implementation or a
  checker independent of SCE, a community that keeps it, and an authority that accepts its evidence are needed, and
  the last is a matter of years. This record decides what this repository can make true: a specification sufficient
  for an independent checker (D12), and the evidence an authority would read (D10, D11).

### D15. A simulation host runs generated machines from one seed, behind seams that keep their contracts

Added by the amendment of 2026-11-28.

- **Status.** Part of it exists, for one lane and one kind of connector. `backends/rust/world` runs several generated
  Rust machines on Mesh endpoints over a network it owns: every engine on `SceClock::Manual` and one shared clock that
  only the world moves, every random choice (a delay, a loss, a duplicate, a reordering, an endpoint's ids and jitter)
  drawn from one seed by SplitMix64, guards that count steps (`PUMP_LIMIT`, `SETTLE_TICKS`) and never wait, and a run
  read back as the replay scenarios of every backend. Each lane has a manual clock (the Rust `SceClock::Manual`, C11's
  `sce_clock_manual`, Go's `clock.go`), and the C11 tests link `no_wall_clock.c`, which ends a test whose machine
  reads the wall clock. What is missing: the world runs every machine on one thread, so the door's interleavings (ADR
  0084) are not among its choices, and the inbox histories of ADR 0147 come from stress runs of real threads, judged by
  linearizability for whatever schedule occurred; there is no in-memory link of ADR 0111, whose transmit side has not
  landed; a host invocation is completed by each test's own code; nothing holds a simulated seam to the contract of
  the seam it stands for; and no lane but Rust has a host of this kind.
- **Decision.**
  - **One host per lane, for any deployment.** The simulation host is a product surface, generated or written once per
    lane runtime, and runs the machines of any deployment a repository gives it. It owns the clock, which only it
    moves, the in-memory implementation of every connector and seam the deployment uses (a link, ADR 0111, with its
    lending and the drive's wait; the door, ADR 0084; a Mesh binding; a host invocation, completed by a script), and
    the schedule: which machine or poster takes the next step, the order of each queue, and every loss, duplicate,
    reordering and delay.
  - **Its choices are exactly the promise's.** Each choice is one the connector's promise module allows (D2, D8) and
    nothing else, so a simulated link loses only where its promise lets a link lose, and a run of the host is a
    behaviour the composed model can take. The choices come from a seed, drawn as the world draws them now, or from a
    script, which is how D16 replays a path of the model. A failing run prints its seed, and the seed reproduces it on
    every run.
  - **A guard is a count.** A test waits for a number of steps, deliveries or ticks, never for a duration, and a
    machine in the host that reads the wall clock ends the test, as `no_wall_clock.c` makes it do in C11.
  - **One body with D7.** A simulated seam is held to the contract of the seam it stands for by the same generated
    harnesses (Kani, CBMC) and its runs by trace validation against the connector's promise (ADR 0115 D4), so what a
    test learns in simulation is what the shipped seam is proved to do. A simulated seam that models less than the
    engine relies on (a link with no wait at the drive) passes defects through, which this rule refuses.
- **Record.** The seam-contract record of D7, which takes the simulation host as its second half, and amends
  `backends/rust/world`, whose rules become the Rust lane's host. **Depends on** D7 (the contracts), D2 (the
  connectors' promises the choices are drawn under) and, for the link, ADR 0111 steps 3 and 3a.

### D16. The paths of a generated model are exported as tests, and a test that runs none fails

Added by the amendment of 2026-11-28.

- **Status.** The converse of ADR 0115 D8 is built for the behaviours a property picks: a violation and a witness
  of ADR 0115 D15 are written as scenarios in the run trace format (`behaviour.rs`) and each of the seven lanes
  replays them, judged step for step (`replay.rs`,
  `sce-build/tests/a_scenario_is_the_run_of_every_lane.rs`). The behaviours drawn at random from the model that the
  converse also names (TLC's simulation) are not built, no criterion chooses paths for what they cover, and nothing
  refuses a test that replayed nothing.
- **Decision.**
  - **A test's expected values are the model's.** The generator chooses paths of a document's model (ADR 0115 D7) by a
    stated criterion: every row of the transition table taken, and every clause of the promise a refinement declares
    (D6) brought into play. It writes each in the run trace format with its inputs, as ADR 0115 D15's scenarios are, so
    the same harness of each lane replays it and the same judge reads it. No expected value is written by hand.
  - **What cannot be covered is named.** A row or a clause no path within the exploration reaches is listed with the
    bound that cut it, as a verdict names a bound (ADR 0115 D15).
  - **A test that runs zero paths fails**, as a check that cannot fail shows nothing (ADR 0115 D5): a suite whose
    selection came back empty, or whose lane replayed none of it, is refused by name.
  - **Where it runs.** A path of one machine runs on a lane's scenario harness as it is. A path of a deployment fixes
    the choices of its connectors, and runs on this record's D15 host, given as a script.
- **Amends** ADR 0115 D8 (its converse, "What is replayed"). **Depends on** D3 (what has no model has no paths), D6
  (for the clauses) and, for a deployment, D15.

### D17. The `sce-static` data model is translated

Added by the amendment of 2026-11-29, accepted the same day with the review's amendments ("Amended on acceptance
(D17)").

- **Status.** `sce-codegen model` writes a module for a document whose `<data>` start as integers and booleans, and
  refuses every `sce-static` document whole before it reads a construct of it (`whole_document`,
  `Construct::Datamodel("sce-static")`, `sce-build/src/formal/document_model.rs`). Its terms are integers, booleans
  and event names (`Ty`); a literal past `LARGEST_INTEGER` (`i32::MAX`, the largest integer TLC holds) is refused; its
  blocks are an `<assign>` of a whole variable, a `<raise>` and a `<send>` with no data to the session's own queue; and
  the events of `AppendixD.tla` carry names and no data. `AppendixD.tla` declares `Guard` and `Execute` as operator
  constants, uses `RECURSIVE` operators throughout and carries no type annotation, so Apalache reads none of it: the
  pinned Apalache 0.63.0 refuses a recursive operator ("Apalache does not support recursive operators") and an
  operator constant ("If you need support for n-ary CONSTANTS, write a feature request"), and D9's Apalache runs are of
  hand-written modules. A lane's run trace carries no value of the datamodel (`sce-build/src/run_trace.rs`, version 1,
  whose reader refuses any other version), so D8 judges a run's control and none of its data. ADR 0115 D7 names the
  generator's input as a `sce-static` document with its typed variables, its `<sce:call>` and its algorithm bodies; D3
  here orders breadth after that and never names the typed values themselves, so the records that read such a model
  (ADR 0151 D7, ADR 0162, 0164, 0165 and 0167) waited for a step that did not exist.
- **Status, amended 2026-12-17.** The paragraph above reads the tree before order step 2a; it no longer holds.
  `sce-codegen model` translates a `sce-static` document, and nothing refuses the data model whole: `whole_document`
  (`sce-build/src/formal/document_model.rs`) refuses late binding, feature conditions, a test component, a global
  script and what a state carries that the model does not run, and `Construct::Datamodel` names only a data model
  other than `null`, `ecmascript` and `sce-static`. Steps 2a and 2b are built: `AppendixD.tla` and the value
  modules, which TLC and Apalache both read, and the translation of the values this decision and its amendments
  name (the integers of every declared width, the booleans, enums, records, unions, optional values, texts and byte
  strings, lists, maps and sets, an event's data, a delayed send and its cancellation, an algorithm called in an
  expression, a lift as a choice made as a turn opens). A `<send>` out of the session is an output of the model and
  a fact said into the journal is an output and the event it raises (ADR 0214, D1, D2 and D5). Of step 2c, the run
  trace carries each step's data (version 3, `sce-build/src/run_trace.rs`), and the recorded runs of three
  `sce-static` fixtures by seven lanes are judged against their models, with an altered run of each kind of step
  refused (`docs/formal/traces.json`, `docs/formal/README.md` row 5). What is still not translated is refused by
  name, and the document then has no model, by the closed list `Construct`: among others a `float32` or `float64`
  (`Real`), a `<sce:call>` statement, a value of an inductive document, a text codec, a
  `<donedata>`, an `<sce:on-sample>`, and an `<invoke>` the model neither composes as a child nor reads as the
  call of a seam.
- **Decision.** The model of a `sce-static` document holds every value its `<data>`, its events' data and its
  algorithms' slots may hold, one canonical form per kind; computes every expression and statement as every lane
  computes it, failures included; is one text that TLC and Apalache both read; and refuses by name what it does not
  translate. A document so refused has no model, never a model of part of it (ADR 0115 D7). The parts follow.

**The values.** Each kind has one form, so two values of the model are equal exactly when the lanes' values are, one
predicate, which is the kind's part of D4's `TypeOK` and its bound invariant, and one type in Apalache's type system
(Snowcat), written as an annotation on every constant, variable and operator the generator writes.

| Kind | In TLA+ | Its predicate | Why this form |
|---|---|---|---|
| an integer of any width, `int8` to `uint64` | an integer | in the width's range, under TLC its intersection with TLC's integers (below) | a lane computes the mathematical integer and refuses what leaves the width (SCE_FORGE.md section 3.4.1), so the model holds the number, never a wrapped one |
| `bool` | `TRUE`, `FALSE` | `BOOLEAN` | |
| a value of an enum | the variant's name, a string; the enum's declared order a sequence of its names | one of its names | a variant is compared by equality, and by its declared order where ADR 0151 D2 orders it |
| a record of an event schema | a record of the schema's fields | each field of its type | |
| a union (ADR 0092) | a variant of the `Variants` module, read only through `VariantTag`, `VariantGetUnsafe` and `VariantGetOrElse`, never by its fields | its tag one of the union's cases, its value that case's record | Apalache types a variant; the module's untyped definitions are what TLC evaluates |
| an optional value (ADR 0055) | a variant of two cases, `Absent` with `UNIT` and `Present` with the value | absent, or `Present` of a value of `T` | the sum `none \| some(T)` that ADR 0151 D2 orders; named apart from `AppendixD.tla`'s `None` |
| a list `list<T>[B]` | a sequence | its elements of `T`, its length at most `B` | |
| a text `string[N]` | a sequence of Unicode scalar values, as integers | each a scalar value, its UTF-8 length (`Utf8Length`) at most `N` | the bound counts UTF-8 bytes on every lane (docs/SCE_ACCEPTED_SUBSET.md section 2.15, "String variables") and a comparison is by code point (ADR 0151 D2); TLC holds a TLA+ string as an atom with no code points, and Apalache's strings are uninterpreted constants, so neither could measure or order one |
| a byte string `bytes[N]` | a sequence of integers in `0..255` | its length at most `N` | |
| a map `map<K, V>[B]` | a sequence of pairs `<<k, v>>`, in the order their keys were first put (ADR 0108 D2) | no two keys equal, at most `B` pairs, keys of `K`, values of `V` | a walk, the saved form and the snapshot read that order on every lane, so a model that forgot it would accept a run walked in another |
| a set `set<K>[B]` | a sequence of keys in the order they were first put | as a map's keys | a set is a map whose entries carry no value (ADR 0108 D1) |
| a map of maps, lists or records that hold a list (ADR 0108 D12) | the forms above, composed | each level its own predicate | |

- **Two maps are never compared** (ADR 0108 D2), so the order a map holds is observed only through a walk. A record
  that reads a map by its contents (a view, a graph, an order of keys) reads it as a set (`Map.tla`'s `AsSet`) or
  through `docs/formal/Compare.tla`, ADR 0151 D2's one total comparison written once for every type this decision
  translates (a binary real is refused by name, below, so its totalOrder is not among them), which takes a map as its
  entries in the order of their keys and never in the order they were put.
- **A text's scalar values are an obligation**, not an assumption of the form: a payload text that is not valid
  Unicode is refused at the codec, so `TypeOK` states it and TLC checks it. A text that is only copied and compared
  keeps this form here; whether a few symbolic values may stand for all of its values is D5's question.
- **Composite values have one type each**, so Apalache can check them:
  - an event on either queue is `Variant(name, data)`, its tag the event's name as the generator's table of names gives
    it and its value the record of its schema's fields, or `UNIT` for an event whose schema declares none (a
    `<raise>`, a done event, `error.execution`); Appendix D's `NameMatch` reads an event's tokens through that table;
  - a host call is `Variant(action, args)`, its value the record of its arguments;
  - a computation answers `Ok(v)`, `Fail(name)` or `Beyond`, a variant per type of `v`;
  - an `Effect` carries the datamodel after it, never a list of writes, whose places would mix types.
- **Integers past TLC's range.** TLC holds an integer in 32 bits; Apalache's integers are its solver's, unbounded. The
  model is written over the integers, one text for both checkers, and one constant, `CutToTLC`, is `TRUE` in TLC's
  configurations and `FALSE` in Apalache's:
  - Under `CutToTLC` an operation whose exact result, or any intermediate it would form, leaves TLC's range answers
    `Beyond`. `Beyond` is never a failure: no condition becomes false by it and no `error.execution` is raised. The
    generator writes `CutHere`, true where the step Appendix D would take next computes `Beyond`, and every step
    action is conjoined with `~CutHere`, so the whole step is not taken. `StepEnabled` stays uncut, so a behaviour
    stopped by a cut is unfair and drops out of `LiveSpec`.
  - The properties writer (`sce-build/src/formal/properties.rs`) gains `WithinIntegerRange == ~CutHere`, an invariant
    of its own, so a verdict that reached it is *holds within* and names `integer-range`; `BoundReached` becomes
    `<>(arrived = MaxOutside \/ CutHere)`, `MacrostepsEnd` takes the same escape, and `possible_verdict` demotes an
    `<sce:possible>` that reached it as it demotes one that reached any bound. A cut is never a wrapped value, never an
    `error.execution` the lanes would not raise, and never an error of TLC that ends the search.
  - `Checked.tla` forms no intermediate larger in magnitude than its operands or its result: a wrapping operation adds
    or subtracts `2^W` only on the branch where the exact result leaves the width; a shift doubles or halves one bit at
    a time; `&`, `|` and `^` take each operand's binary digits by repeated floor halving and recombine them by Horner's
    rule. Under `CutToTLC` a width's limits past TLC's range are not written, since every value TLC holds is inside
    them, and the generator's own width constants are not literals the refusal below reads.
  - A literal of the document TLC cannot write (a `uint64` constant past `i32::MAX`) refuses TLC's run of the module by
    name, naming the literal; the model itself is not refused.
  - Apalache judges the same module with `CutToTLC` false, so its verdicts, and D9's, are of each width's whole range:
    the route to a verdict on a value TLC cannot hold.

**The expressions** are the forge expressions docs/SCE_ACCEPTED_SUBSET.md section 2.15 admits, typed by the one scope
every lane reads (`crate::forge::type_ctx::StaticScope`) and written by the one translation (`Term`, which gains the
kinds above), which prints TLA+ for this module and JANI for ADR 0119's:

- literals of every kind above; a read of a variable, of a field at any depth, of an element (`xs[i]`), of a map's
  value (`m[k]`, `m[k].f`), `len` (a text's in UTF-8 bytes, a byte string's in bytes, a list's and a map's in
  entries), `has`, the payload (`_event.data.f`), a variant of an enum, a union's tag and a field its tests prove, and
  `In(id)`, in a condition and in executable content alike (`Execute` is handed the configuration, below);
- `+ - * / %` and unary `-` at the width SCE_FORGE.md section 3.4 types them at, with section 3.4.1's results: a
  quotient truncated toward zero and a remainder of the dividend's sign, written once over TLA+'s `\div` and `%`,
  which round toward minus infinity; the eight wrapping and saturating names of section 3.4.2; the bitwise operations
  and the shifts at the width section 3.4.1 gives them, written as above, since TLA+ has none; the comparisons; `===`
  and `!==` as equality of canonical forms; `&&`, `||` and `? :`, each evaluating only the side that is reached; a
  text joined to a text or to an integer's decimal digits; and the other names of the expression vocabulary
  (docs/SCE_ACCEPTED_SUBSET.md section 3.4.1);
- **each checked as the lanes check it** (ADR 0133). An expression answers `Ok` with its value or `Fail` with its
  failure, named as every lane names it (`overflow`, `divide-by-zero`, `out-of-range`, `capacity-exceeded`,
  `precondition`), or `Beyond` (above). A failure ends the computation where it occurs, and what the statement around
  it then does is section 2.15's rule ("Integer operations", "List variables"), written once in `Effects.tla`: an
  `<assign>`, a `<log>`, an `<sce:append>` or a host action whose expression fails does nothing, a condition that fails
  is false, `error.execution` is raised on the internal queue where the document declares it, and the block ends at
  the element that raised. The model writes every operation checked, those the build proves total included, and for
  each statement the build classifies as total (`Action::native_fails`, ADR 0133 D2) states the obligation that it
  never fails, beside D4's: TLC judges the interval analysis on every state it explores, and a failure the build said
  could not occur is a defect of the analysis, reported with the run that reaches it.

**The statements.**

- `<assign location>` into a variable or a place below it (a record's field at any depth, a union's field written in
  place, ADR 0133 D1), checked as a store is (an integer into a narrower width, a text past its bound).
- `<if>`, `<elseif>` and `<else>` as a chain of conditions in document order.
- `<foreach>` over a list, a map or a set: a fold over the copy the loop began with, in its order (put order for a map
  or a set), binding the item, the key (`sce:key`) and the index, a `uint32`; each pass's effect is composed onto the
  one before, its writes in sequence and its events and calls appended, so a loop's model is its sequence of effects.
  The bindings are the body's own (docs/SCE_ACCEPTED_SUBSET.md section 2.15): they are in neither the datamodel nor
  the trace.
- `<sce:append>` and `<sce:clear>` of a list, an append to a full list failing `capacity-exceeded`; `<sce:put>`,
  `<sce:remove>` and `<sce:clear>` of a map or a set, at a nested target too (ADR 0108 D12), each an operator of
  `Map.tla`: a put inserts its key last or replaces its value where it stands, and answers `inserted`, `replaced` or
  `full`; a put with no `expr` into a map whose value is a map, a set or a list holds that container's empty value (ADR
  0108 D12, item 4); a remove answers `removed` or `absent`; the answer is written to the `outcome` variable as the
  variant of `sce:std/collection/put_outcome.scxml` or `remove_outcome.scxml`; a put with no `outcome` that finds its
  map full fails, and so does a nested target whose outer key is absent (`out-of-range`).
- `<raise>`; a `<send>` to the session's own external queue or to `#_internal`, with its `<param>`s and its
  `namelist` as the event's data, a record of the fields its schema declares; a `<log>`, computed for its failure and
  shown to no one, a join of texts as its operands ("Amended: a log keeps only whether its expression fails
  (2026-12-09)").
- **An event is a name and its data**, the variant above. An event from outside takes its data from the values the
  exploration names for its schema's fields (ADR 0115 D7 and D15); an event the document raises or sends carries what
  its parameters computed.
- **Every `<data>` is bound when the session starts**, under early binding, in document order across the root's
  `<datamodel>` and each state's (`model.variables` and each `state.datamodel`); an id declared in two of them is
  refused by name.

**Host calls.**

- **A `<sce:action>` is an output with no answer.** Every generated lane's interface method returns nothing (Go's
  `ShowAttempts(count uint32, exhausted bool)` for `static_host_call.scxml`, and Rust's and Kotlin's alike), so the
  model gives it none. A block's effect gains the sequence of the calls it makes, each `Variant(action, args)`, in the
  order run; a step's calls are what a lane's run reports, and D8 compares them call by call. That the host performs
  it is the assumption named with every verdict (D1, item 4; ADR 0038's `performs`). The Interpreter's
  `INativeActionHost` answers whether it performed (docs/SCE_ACCEPTED_SUBSET.md section 2.11); a run in which it
  answers that it did not is outside that assumption and is not read against the model.
- **A host operation that answers a value is a host-run `<invoke>`** (ADR 0109 D5 and D6: `sce-host-random-bytes`,
  `sce-host-mac` and the rest). Its start is an output; its completion is an `Arrive` of the environment while the
  invocation is outstanding, with the data the exploration names for its result (ADR 0115 D15). It is translated with
  D3's `<invoke>` item, and refused until then by `Construct::Invoke`.
- `Construct::HostAnswer` refuses a host-run `<invoke>` whose completion data the exploration does not name, and the
  document has no model.

**Algorithms.** An algorithm a document calls (`<sce:call>`, or a call in an expression) is translated once, into a
module named by it, as an operator from its arguments to its value or, where it declares `may-fail`, its failure. Its
body is written by the statements above and its own (`<sce:var>`, `<sce:assign>`, `<sce:append>`, `<sce:if>`,
`<sce:foreach>`, `<sce:require>`, `<sce:return>`, an `inout` map, ADR 0108 D6), and every document that calls it
extends that module. A `<sce:while>`:

- **with a measure** (`<sce:decreases>`, which ADR 0115 D10 adds to the kind and which is in neither the grammar nor
  docs/SCE_ACCEPTED_SUBSET.md yet) is one fold both checkers read, of the length the interval analysis bounds the
  measure by, with the obligation that the measure is at least 0 and decreases on every pass;
- **without one** is a recursive operator of TLC's with a count of passes, and a run whose count reaches the static
  bound the build gives the loop is *holds within* the bound `loop-passes`, named, so a loop that does not end does
  not hang TLC; an Apalache run of a document that calls such a loop is refused by name, and TLC's stands. The measure
  depends on ADR 0115 D10.

**The modules written once**, beside `docs/formal/AppendixD.tla`, each citing the text it formalises and the only
definition the generator reads. They are part of D2's surface: D2 registers them with `AppendixD.tla`, and where they
land first, the step that lands D2 registers them. Every one is read by both checkers: a Snowcat type on every
constant, variable and operator; no `RECURSIVE`, a recursion written as a fold of `Apalache.tla` (`ApaFoldSeqLeft`,
`ApaFoldSet`, `Repeat`), whose definitions TLC evaluates from the pinned module directory; and no operator constant.

| Module | Holds |
|---|---|
| `AppendixD.tla`, amended by a commit of its own (ADR 0115 D11) | its recursions as folds and its types annotated; `Guard` and `Execute` no longer constants, but parameters a document's module gives by `INSTANCE AppendixD WITH Guard <- DocGuard, Execute <- DocExecute, ...`; an event as the variant above; `Execute` handed the configuration at the moment the block runs, as `In()` reads it there; an `Effect` that carries the datamodel after it and its host calls; `CutToTLC` and `CutHere`; and `ExitStates` and the exit of the interpreter removing each state from the configuration right after its own `<onexit>`, as Appendix D does, where today every `<onexit>` runs with the whole exit set still active |
| `docs/formal/Values.tla` | each kind's form, type and predicate: the widths' ranges, a text and its `Utf8Length`, a byte string, a bounded sequence, `Absent` and `Present` |
| `docs/formal/Checked.tla` | every operation of SCE_FORGE.md sections 3.4.1 and 3.4.2, each answering `Ok`, `Fail` or `Beyond`, written as above |
| `docs/formal/Decimal.tla`, by ADR 0162's step 9 | each operation of a decimal on its coefficient, answering as `Checked.tla`'s do, one rounding by five modes, the order of two numbers and the canonical text |
| `docs/formal/Map.tla` | a map and a set in put order: `Has`, `Get`, `Put` and its outcome, `Remove` and its outcome, `Clear`, `Len`, `AsSet` and the walk; the module of a map ADR 0165 D9 waits for |
| `docs/formal/Compare.tla` | ADR 0151 D2's one total comparison of every type D17 translates, read by ADR 0151 D7 and by every record that orders values; built by whichever of order step 2a here and ADR 0165's step 2 lands first, the other citing it |
| `docs/formal/Effects.tla` | a block as the composition of its statements' effects, section 2.15's rule of a failure, the fold of a `<foreach>`, a write at a place, a call appended |

The variants come from Apalache's `Variants.tla`, which the pinned release carries inside `lib/apalache.jar`
(`tla2sany/StandardModules/`) and not in its module directory, which holds `Apalache.tla` alone: the judge stages it
with `Apalache.tla` for TLC's runs too, `admitted_apalache_modules` (`sce-build/src/formal/toolchain.rs`) checks that
every module a model extends from that library is present, and the test of a model that extends one
(`EXTENDS_APALACHE`, `sce-build/src/formal/models.rs`) reads every module of the library, not `Apalache` alone.

Each module has its laws checked by TLC over small domains, the operations of `Checked.tla` among them on `uint32` and
`uint64` operands near 0 with no bound reached, and parts taken out that TLC must find (ADR 0115 D5): a `Put` that
appends a present key again, a quotient rounded toward minus infinity, a text's bound counted in code points, a walk in
the order of the keys, an addition that wraps, a comparison decided by the last field.

**What each document generates.**

- `<machine>.tla`: its tables, `Data0`, `DocGuard` and `DocExecute`, and the instance of the semantics; each variable's
  type as a predicate and a Snowcat annotation of `Values.tla`; the declared order of each enum it imports; its
  events' schemas and the table of their names; each condition and block over the modules above; `CutHere`; and the
  obligation of each statement the build classifies as total.
- `<algorithm>.tla`, once per algorithm a document set reaches, shared by every document that calls it.
- `<machine>.cfg` for TLC (`CutToTLC = TRUE`) and the same constants for Apalache (`CutToTLC = FALSE`), from the
  exploration (ADR 0115 D15), which names each field's values (an integer's within its width, a text's as texts read
  into code points, a record's, a union's and a list's built from them), each host-run invocation's results and the
  counts. A value the field's type does not hold is refused, as ADR 0115 D7 refuses one.
- **The second encoding** (ADR 0119 D2) holds what JANI's core holds: a bounded integer of its width's range, a
  boolean, and an enum as the position of its variant. It prints `Term`'s quotient truncated toward zero and its
  remainder of the dividend's sign explicitly, and carries the same cut as a guard on each edge, so the graphs of ADR
  0119 D4.1 stay equal. A document whose data hold another kind, or a `uint64`, whose range passes a signed 64-bit
  integer, has a TLA+ model and no JANI model, refused for JANI by the name of the kind, until an amendment of ADR
  0119 writes them; ADR 0119 D4's checks are of the documents both encodings hold, and its D4.2 replays the runs below
  over Storm's state space with their data.

**The formal level.** TLC and Apalache check the translation's agreement with the lanes through D8's replay:
translation validation of each output, never a proof of the generator (D11).

- **A run carries its data.** After every step each lane's trace port writes the variables' part of the saved form
  every lane already writes (a map as the array of its entries in put order, ADR 0108 D8; a 64-bit integer as the text
  of its digits), computed after the step and not by `save()`, which is valid only between macrosteps; the data of the
  event the step took; and the host calls it made. The seven lanes are Rust, C11, C++, Go, Kotlin, Python and Swift.
  It is a new `TRACE_FORMAT_VERSION`: the reader refuses any other, so the change that lands it records every
  version-1 run and scenario again, and moves `tests/forge/conformance/run_trace.schema.json` and
  `schemas/sce-formal-traces.v1.schema.json` with it.
- **The judge holds each value to the model's.** The fields every step of a kind says (`fields_of`,
  `sce-build/src/run_trace.rs`) and the traces manifest gain the datamodel, the event's data and the host calls, so
  the rule that an altered run is refused covers each. The trace module's `Outside` is the events, with their data,
  that the run's external steps name, each checked against its schema's type. A trace does not hold a whole state
  (the internal queue, the delayed sends, the history and the current event's data are not in it), so a run is read
  as the trace module's behaviours (`TraceInit`, `TraceNext`, `TraceUnfinished`) to its length and the environment's
  steps. The judge, not a manifest, decides the checker: a run that holds any integer outside TLC's range is read by
  Apalache.
- **The environment a run was driven in is a fact of the run** (amended 2026-12-05). A run whose host gave each event
  from outside to a settled machine, as each lane's driver of a scenario gives it (ADR 0115 D8), is declared so in
  `docs/formal/traces.json` (`"arrival": "settled"`), and the judge gives the model `ArriveSettled` TRUE in the
  configuration TLC reads the run under and in the one Apalache reads, as it gives `MaxOutside` the number of the
  run's external steps. A run refused there is judged again with events arriving at any moment, and one that goes
  further there broke the assumption at the step refused (ADR 0115 D15). The model's own configurations keep the
  environment their search is bounded by, events at any moment up to `MaxOutside`: under the one that waits,
  `static_overflow.scxml` counts its refusals without bound, and the counter of `static_wrapping_counter.scxml`
  walks all its values, deeper than Apalache's bound reaches. Judged with events at any moment, a lane's run of four
  events could put more on a queue than its two slots hold, which the judge answers with no verdict.
- **The converse carries data too.** A scenario the model writes (ADR 0115 D8's converse, D16) states its inputs with
  their data (`run_trace::Input`); `behaviour.rs` reads TLC's records, code-point sequences, variants and pair
  sequences back into the saved form, and `replay::same_step` compares the data as it compares the control.
- **Each module can refuse a run.** Fixture documents are entered in `docs/formal/models.json` with a run that holds,
  and in `docs/formal/traces.json` with every lane's runs of their scenarios, and each part taken out of a module
  makes a lane's recorded run refused: of `static_overflow.scxml`, an addition that wraps; of
  `static_wrapping_counter.scxml`, a wrapping addition that fails; of `static_string_capacity.scxml`, a bound counted
  in code points; of `map_faces.scxml`, a walk in the order of the keys and a put that appends a present key; of
  `static_host_call.scxml`, a call dropped.
- **The verdicts** are ADR 0115 D15's: *holds within* the exploration's bounds, `integer-range` and `loop-passes`
  among them where they were reached; for every length, Apalache's (D9).

**What is refused, by name, and what lifts it.**

| Refusal | Of | Lifted by |
|---|---|---|
| `Construct::Real`, new | a `float32` or `float64` value or operation | no record: neither checker holds a binary floating number, ADR 0115 D15 refuses a real by name, and a model of IEEE 754 arithmetic would be a decision of its own; an exact number is the decimal of ADR 0162 |
| `Construct::Decimal`, new | a decimal | ADR 0162, its step 9, which lifted it (2027-01-02) |
| `Construct::Inductive`, new | a value of a recursive type | ADR 0164, its step 5b |
| `Construct::View`, new | a variable that holds a view's value | ADR 0151, its step 4 |
| `Construct::Action`, naming the statement | a graph statement | ADR 0165, its step 7 |
| `Construct::HostAnswer`, new | a host-run `<invoke>` whose completion data the exploration does not name | the exploration that names them |
| `Construct::Invoke`, `Construct::DoneData`, and `Construct::Send` for a target other than the session's own queues | a child session, a host-run invocation, its done data, a send to another session | D3, its second item, and for a send between machines D3's composition of a deployment |
| `Construct::OnSample` | a link's sample | the link's promise module (D2, D8; ADR 0111's amendment) |
| `Construct::Send` for a `delayexpr`, an `idlocation` or a `sendidexpr`, and `Construct::Action` for `<cancel>` | a computed delay, a send's id and its cancellation | lifted by order step 2b ("Amended for delayed sends and their cancellation"); ADR 0115 D15 times them |
| `Construct::Send` for an `eventexpr`, a `typeexpr` or a `<content>` | a computed name or type, a body as content | no record |
| `Construct::Action` for a native `<script>` block | code of a backend's language | none: native code has no model; what it does belongs in a host action or in a seam with a contract (D7) |
| `Construct::LateBinding` | `binding="late"` | no record: `AppendixD.tla` binds early |
| `Construct::FeatureConditions`, `Construct::TestComponent` | a product line, a test component | none, by design: a variant is projected to a plain document first, and a test component is judged by its profile (ADR 0091) |
| `Construct::Datamodel` | a data model other than `null`, `ecmascript` (whose integers and booleans stay as they are) and `sce-static` | no record |
| `Construct::Unspellable`, `Construct::Name`, `Construct::DottedStateId`, `Construct::EventName` | an id or a name TLA+ cannot spell | none; a text value is a sequence of code points and no longer meets `Unspellable` |
| for Apalache alone, by name | a document that calls a `<sce:while>` with no measure | ADR 0115 D10 (`<sce:decreases>`) |
| for JANI alone, by the name of the kind | a value other than a bounded integer, a boolean or an enum, and a `uint64` | an amendment of ADR 0119 |

Lifted by this decision: `Construct::Datamodel("sce-static")`; `Construct::StateDatamodel`, by the binding above;
`Construct::Send` for a `<param>`, a `namelist` and the target `#_internal`; and `In()` in executable content. Each new
arm joins the closed list of `Construct` with its message, and a construct that is neither translated nor named stays
refused as an action or an expression with no translation.

- **Amends** ADR 0115 D7, D8 and D15, ADR 0119 D2 and D4, and the properties writer's bounds (header, "Amends"), and
  is what ADR 0151 D7's model per document rests on. **Depends on** nothing but `AppendixD.tla` and, for a loop's
  measure, ADR 0115 D10. Every step that reads a model of a `sce-static` document depends on it: D3's later items, D4,
  D5, D6 and D16 for such a document, ADR 0151's step 4, ADR 0162's step 9, ADR 0164's step 5b, ADR 0165's step 7 and
  ADR 0167's step 6.

## Consequences

- Every formal record names the part of D1 it serves, and a request for proof is answered by the step of the order it
  belongs to.
- The proof of a system becomes four kinds of judgement a program runs, and what a person writes is listed (D1).
- The trusted base is the list of D14 and nothing else; a verdict that rests on more says so.
- Three tools join the toolchain as their steps land (D13), each with its runner in the one judge and its runs that
  show it can refuse.
- The generator gains outputs (obligations, harnesses, a matrix, paths) to keep right, and D8, D11 and the judges are
  what keep them so.
- A test of a generated machine is a function of its script and its seed (D15), and its expected values are the
  model's (D16), so a test that sometimes fails points at a defect of the structure, which is fixed there.
- (2026-11-29) A `sce-static` document, the class every lane generates, has a model and its runs are read against
  it value by value (D17), so a property of its data, and every record that reads its model, can be judged; what is
  refused is refused by name, with the record that lifts it.

## Alternatives rejected

- **Amending ADR 0115 in place.** ADR 0115 is the levels of one check; this record is the goal of every check and the
  order across ADR 0111, 0115, 0118, 0119, 0146 and 0147. Each of its decisions amends the record it belongs to.
- **TLAPS for every theorem.** A proof of every theorem for every size costs upkeep at every change; D5 and D9 give most
  properties every size or every length mechanically, and TLAPS proves only what they cannot.
- **Proving the generator, or qualifying it as a development tool.** It moves with every construct; D11 checks each
  output and leaves the qualification to the checkers, which move less.
- **A deployment checked only as one product.** Its state grows with the product of its machines; D8 checks each
  machine once and keeps the product for one small size.
- **Seams proved by hand-written harnesses.** A harness would be a second statement of the contract, written by whoever
  writes the seam.
- **A seam rule by convention.** Thinness that no program checks is the boundary the request says must be the
  machine's to keep.
- **Lowering a flaky test's rate** by retries, longer timeouts or a sleep before a check. It hides the defect a
  schedule exposed; a seed that reproduces it shows it (D15).
- **A simulated seam written per test.** It models what its author thought of, and a seam that models less than the
  engine relies on lets a defect through; D15 holds it to the shipped seam's contract.
- **Expected values written by hand beside a model.** They are a second statement of the model, written by whoever
  writes the test; D16 takes them from the model.
- **Naming the first consumer's system as the scope.** The goal is any repository's (the owner's "범용적으로",
  generally); a consumer is a case that tests it.
- **(2026-11-29) A text as a TLA+ string.** TLC holds a string as an atom, and Apalache's strings are uninterpreted
  constants: neither has a length in UTF-8 bytes or code points, so neither a text's bound nor ADR 0151 D2's comparison
  could be stated (D17).
- **(2026-11-29) A union as a native record of its tag and its value.** Apalache gives a record one type for all its
  values, so a record whose value field holds a different record per case does not type check; `Variants` is the form
  it types (D17).
- **(2026-11-29) A map as a function from its keys.** It forgets the order a walk reads on every lane (ADR 0108 D2),
  and a model that forgot it would accept a run walked in another order (D17).
- **(2026-11-29) Refusing a document whose integers pass TLC's range.** Every `uint64` and `int64` variable would
  refuse its document though most never leave 32 bits; D17 cuts the step TLC cannot compute, names the bound, and
  leaves the whole range to Apalache.

## Order of work

Two tracks, each step landing with a test that fails without it. Track A is the model's, track B the code's; they
share only ADR 0115 D10's expression language.

1. This record.
2. (A) D2: the semantics registered, and the modules of the connectors as promises. A specification precedes what
   refines it, and every later step of A reads the model; it unblocks D3 to D10.
2a. (A) D17's semantics, read by both checkers, and its modules, accepted 2026-11-29: `AppendixD.tla` amended by a
   commit of its own as D17's table says, and `Values.tla`, `Checked.tla`, `Map.tla`, `Compare.tla` and `Effects.tla`,
   with `Variants.tla` staged from the pinned release and admitted. Red without it: Apalache refuses `W3CTest388`;
   with it, Apalache and TLC agree on the invariants of `W3CTest388`, `W3CTest570` and `W3CTest403c` and both accept
   their recorded runs. Each module's parts taken out are declared in `docs/formal/models.json` and TLC must find each;
   for `AppendixD.tla` a hand-written instance in which `In()` and `_event.data` read the configuration and the data
   Appendix D gives at that moment, refused under a semantics that removes the exit set after every `<onexit>` has run
   (`In(child)` read in its parent's `<onexit>` is false). It needs nothing of step 2 and may land before it.
2b. (A) D17's translation in `sce-codegen model`: the values, the expressions checked, the statements, the host calls,
   the algorithms, the second encoding's refusals, and every refusal of D17's table by name, held by the tests of
   `sce-build/src/formal/document_model.rs`, one per kind, per statement and per refusal; one per construct D17 lifts
   (`StateDatamodel` with an id declared twice refused, a `<param>`, a `namelist`, `#_internal`, `In()` in executable
   content); JANI's refusal by kind and of a `uint64`; the exploration's new value domains with their refusals; a
   `uint32` counter that passes `2^31 - 1`, which answers *holds within* `integer-range` and does not violate
   `MacrostepsEnd`, with a configuration that reads `Beyond` as a failure, which TLC must find; and a loop with no
   measure that reaches `loop-passes`. Red without it: a `sce-static` document is refused as
   `Construct::Datamodel("sce-static")`.
2c. (A) D17's replay: the run trace's new version, written by the trace ports of Rust, C11, C++, Go, Kotlin, Python and
   Swift, every version-1 run and scenario recorded again, and both schemas moved; the judge that holds each step's
   data to the model's and chooses the checker from the run's values; the converse with data, a scenario with data
   replayed on every lane and a lane's altered value refused; the fixtures D17 names entered in
   `docs/formal/models.json` and `docs/formal/traces.json`, among them one whose variable is declared in a state's
   `<datamodel>` and bound from the first step on every lane. Each of these must refuse a recorded run: a walk of the
   live collection in place of its copy, a failure that does not end its block, an `&&` that evaluates the side not
   reached, a text ordered by UTF-16 units (U+1F600 against U+FF61), a union's tag confused, the cut removed, and a run
   read by Apalache and altered. Red without it: a lane whose data differ from the model's is accepted. Every later
   step that reads a model of a `sce-static` document comes after 2c: step 3's later items, 3a, 4, 5 and 6 for such a
   document, ADR 0151's step 4, ADR 0162's step 9, ADR 0164's step 5b, ADR 0165's step 7 and ADR 0167's step 6.
3. (A) D3: the breadth of ADR 0115 D7 in its order. What has no model has no verdict of any later step.
3a. (A) D16 for one machine at a time, as each document gains its model. It needs nothing but D3 and the harnesses
   and judge that replay ADR 0115 D15's scenarios now, and it makes every expected value of a machine's tests
   mechanical. The clauses of a promise join it with step 5, and a deployment's paths with step 10a.
4. (A) D4: the obligations. They are mechanical once every bound is declared, which it is, and they are D5's types and
   D9's candidates.
5. (A) D6: the refinement declared. It ties a document to the promise a user reads, which D8 composes by and D10 cites.
6. (A) D5: every size by data independence and symmetry, which takes most safety properties to every size with no
   person's proof.
7. (A) D8: a deployment by composition. It needs the connectors of step 2 and the refinements of step 5, and is what
   keeps a large system's check finite.
8. (A) D9: Houdini over D4's candidates, and the TLAPS lane, whose first theorem (the follower) needs nothing of this
   order and may land as soon as TLAPS is pinned.
9. (B) D11: the tables of each output held to the model's. It needs only what exists, and closes the generator's part
   of the trusted base for the control of every machine.
10. (B) D7: the seam contract, the harnesses and the thinness rule, after ADR 0115 D10's postcondition.
10a. (B) D15, in the same record as D7: the host's rules (a clock only it moves, one seed, counted guards) on every
   lane for the seams that exist (the clock, the door, a Mesh binding, a host invocation), starting from
   `backends/rust/world`; then each simulated seam held to its contract as D7 gives the real one its own; the link's
   once ADR 0111 steps 3 and 3a land. It makes a test's schedule mechanical, and is what D16 runs a deployment on.
11. D10, then D12's corpus and the flips to `stable`, once the formats of the steps above have stopped moving.

**Where this meets ADR 0111's order** (its order of work, with its amendment of 2026-11-28 on a branch):

- Its step 3 lands a seam, the link's lending operation, before D7 gives seams a contract. This record does not
  reorder ADR 0111, which was agreed with a consumer and confirmed by the owner: that operation is D7's first seam, and
  is given its contract when D7 lands.
- Its amendment writes the steps of `LinkChannel.tla` with step 3. D8 needs that module as the link's promise, with
  the implementation refining it; written so, the two orders agree, and written as a mechanism it is written twice.
- Its steps 3 and 3a give the link a lending driver on the loopback fixtures of `tests/forge/conformance/link_events/`.
  D15's in-memory link is that driver with its choices drawn from a seed, held to the same contract, and comes after
  them; it reorders nothing of ADR 0111.
- Its step 7 (the drive and the ask) changes ADR 0084's door, which ADR 0147 proved: `InboxService.tla` changes by a
  commit of its own (ADR 0115 D11), and the Verus proof of the Rust drain and the inbox histories follow. D8 reads the
  door as a connector, so step 7 comes before D8 treats it as one.

ADR 0115's own order (D7, then D4, then D10, D13, D3 and D12) is kept; this record orders what comes after it and
widens D7 first.

## Amended on acceptance (D17)

The amendment of 2026-11-29 was reviewed independently, and each of the review's fifteen amendments was accepted by
the main session under the owner's standing rule, as D17 and order steps 2a to 2c now read.

1. TLC's integer range: an expression answers `Beyond`, which is never a failure; `CutHere` withholds the whole step;
   `StepEnabled` stays uncut; `WithinIntegerRange`, `BoundReached`, `MacrostepsEnd` and `possible_verdict` read the
   cut; the `uint32` counter of step 2b, and a configuration that reads `Beyond` as a failure.
2. One text for both checkers: `AppendixD.tla` and the new modules carry Snowcat types, write their recursions as
   folds of `Apalache.tla`, and take no operator constant; `CutToTLC` switches the cut; step 2a's red is Apalache's
   refusal of `W3CTest388`. The pinned Apalache 0.63.0 refuses recursive operators and n-ary constants, by its own
   messages.
3. Types Apalache can check: an event `Variant(name, data)` with `UNIT` where there is no field, `NameMatch` through
   a table of names; a host call `Variant(action, args)`; `Ok`, `Fail` and `Beyond`; an `Effect` that carries the
   datamodel; the optional's cases `Absent` and `Present`, apart from `None`.
4. Host answers: a `<sce:action>` answers nothing on every generated lane, and its performance is the named
   assumption; a value-answering host operation is a host-run `<invoke>` (ADR 0109 D5 and D6), translated with D3's
   `<invoke>` item; `Construct::HostAnswer` refuses one whose completion data the exploration does not name.
5. The replay: a trace is read as the trace module's behaviours, not as whole states; the judge chooses the checker;
   `Outside` is the run's events with their data; `fields_of` and the traces manifest gain the data; the converse
   (`run_trace::Input`, `behaviour.rs`, `replay::same_step`) carries data; every version-1 run and scenario is
   recorded again with both schemas; ADR 0119 D4.2 replays the runs with their data.
6. `Checked.tla` forms no intermediate past its operands or result; a width's limits past TLC's range are not written
   under `CutToTLC`; its laws hold on `uint32` and `uint64` operands near 0 with no bound reached.
7. JANI: the same cut as an edge guard; a `uint64` refused for JANI; truncated division and the remainder written
   explicitly; ADR 0119's header gains its line.
8. `Variants.tla` is staged from the pinned release, `admitted_apalache_modules` and `EXTENDS_APALACHE` read the whole
   library, a variant is read only by the module's operators, and a union as a native record is rejected.
9. `ExitStates` and the exit of the interpreter remove each state after its own `<onexit>`, and step 2a's instance
   holds it.
10. A `<sce:while>` with a measure is one fold for both checkers; one without is TLC's with the bound `loop-passes`,
    and Apalache's is refused; the measure waits on ADR 0115 D10.
11. The tests of steps 2a to 2c, each with the change that must turn it red.
12. `Compare.tla` is of the types D17 translates, a binary real not among them; `Map.tla` gives `AsSet`; a put with
    no `expr` holds a container's empty value (ADR 0108 D12, item 4).
13. Every `<data>` is bound at the start in document order across every `<datamodel>`, an id declared twice is
    refused, and a fixture holds a nested variable from the first step on every lane.
14. A text's scalar values are an obligation of `TypeOK`; Apalache's strings are uninterpreted.
15. The trace port writes the variables' part of the saved form after each step, not `save()`; the seven lanes are
    named; a `<foreach>`'s bindings are the body's own.

## Amended: D6 as built (2026-12-02)

D6 left open how a refinement is written, what a mapping may read, how a prophecy is checked and what each outcome
is called. Each is decided by the textbook reading named with it.

1. **The element.** A properties document holds at most one `<sce:refines req src spec>`, beside its
   `<sce:guarantee>`, which may then be absent. `src` is the promise module, relative to the document; its user
   writes it, and nothing generates or edits it. Its `MODULE` name is its file's stem, as TLC finds a module, and is
   none of the modules the judge writes. The modules it extends or instantiates that lie beside it are staged with it;
   any other name is a standard module of TLC. `spec` names a definition of the promise, or of a module it extends
   beside it, that takes no parameter. `req` is a token the document's properties do not state.
2. **The mapping** (Abadi and Lamport 1991). One `<sce:map name>` per constant and per variable of the promise, with
   `expr` (an expression of ADR 0115 D15's condition language) or `value` (a text, written as its code points since
   ADR 0214's amendment of 2026-12-11, D21; a TLA+ string before), or with
   one or more `<sce:case when>`, each with `expr` or `value`, and a last `<sce:otherwise>`: the first case whose
   condition holds. A refinement mapping is a function of the implementation's whole state, so a map reads every
   `<data>` of the machine, published or not, its states, its observers, `_event.name` and its prophecies; it never
   reads `previous(...)`, the history the observers already hold. A constant's map reads nothing of the machine. The
   module writes each map as an IF/ELSE chain, never as `CASE` arms that may overlap, and the cases of one map are of
   one type. Before the first observation the map is taken of the observation that is not yet made (no state, the
   initial data, no event), and the promise's initial predicate must hold there.
3. **The prophecy** (Lamport and Merz 2022, the simple prophecy). `<sce:prophecy id predicts when>` is a boolean
   variable `prophecy('id')` reads: chosen at the start, and again at each observation where `when` holds (each
   observation, where `when` is absent), and at that observation it must equal `predicts`. A step that would break the
   guess is not taken. The guess ranges over the booleans, so a right one always exists, which is the condition under
   which the variable adds no behaviour of the machine and takes none away; a behaviour a wrong guess stops leaves a
   step of the interpreter enabled and never taken, which its fairness excludes. A map that reads a prophecy no
   `<sce:prophecy>` declares is refused.
4. **The refusals**, each `formal/declaration`, each by name, all at once: a constant or variable of the promise no
   map gives, a map of a name the promise does not declare, a prophecy no element declares, a `spec` or a clause's
   `action` that is no definition or takes parameters, a module named otherwise than its file or as one the judge
   writes, a constant's map that reads the machine, and a promise that declares no variable.
5. **The check.** The generator writes `P == INSTANCE <Promise> WITH ...`, `PRefines == P!<spec>`, and `Clause_<A> ==
   <<P!<A>>>_RefinementMapped` for each `<sce:clause action>`, the steps D16 exports. The properties module extends
   the machine's module, which defines `Refines` as its own refinement of Appendix D (D17), so the promise's is named
   apart from it. TLC checks `PRefines` as a property of the machine with its observations and its fairness, where
   arrivals are counted, of the behaviours that do not end at the most events from outside (`[]<>~BoundRefuses`):
   `[][A]_v` cannot stand under a disjunction with `BoundReached`, and the safety part is checked over every
   reachable step whatever the specification's fairness says. The verdict is one of ADR 0115 D15's: it holds of the
   whole space, holds within the bound reached, or is violated, with the behaviour as the scenario every lane replays.
6. **Vacuity.** A mapping no step changes refines any promise whose initial predicate it meets. The generator writes
   `RefinementStill == [][RefinementMapped' = RefinementMapped]_pvars`, and a refinement that holds is vacuous where
   TLC finds that this holds too: the steps of the promise replaced by false. A TLC run must find a mapped state
   changing.
7. **Limits.** A fairness of the promise asks TLC for `ENABLED` of an instantiated action; where TLC cannot compute
   it, the run says so and the refinement is not judged. A clause's action takes no parameter; a promise quantifies
   inside one definition instead. The digest of the properties covers every module of the promise.

## Amended in building D16

D16 decides that a machine's paths are chosen by a stated criterion, written as scenarios every lane replays, and
that a suite of none or a lane that replayed none is refused. Where it is silent, building it for one machine
(`sce-codegen formal paths`, `sce-build/src/formal/paths.rs`) decided as follows.

1. **The criterion is a set of trap properties.** Each goal (a row of the transition table) has a trap, the invariant
   that the goal is never met; the run TLC gives of its violation is a path that meets it (Gargantini and Heitmeyer,
   ESEC/FSE 1999; the survey of Fraser, Wotawa and Ammann, STVR 2009). TLC searches breadth first with one worker, so
   the run is a shortest one and the same on every machine. The goals are taken in the order of the table, and a goal
   a path already chosen meets gets no search: the suite is chosen greedily, and is not claimed to be the smallest,
   since the smallest is a set cover (Karp 1972).
2. **A path ends where a lane's run ends.** Each lane's harness gives an input once the machine has taken every step
   it can, and runs it to rest, so a path ends at a quiet state: the machine has settled (Appendix D's `Settled`) or
   its session has ended. What a path meets is kept by a history variable `met` (Abadi and Lamport, TCS 1991), the
   goals met since the machine was last quiet, which takes every step and refuses none. It is written into the
   properties module only when paths are chosen, so the module the properties judge reads is unchanged.
3. **The paths are drawn under the assumptions.** The search runs over the properties module's `PSpec`, whose
   arrivals the properties document's assumptions restrict (D1; Abadi and Lamport, TOPLAS 1995), within the
   exploration of the same machine. So `formal paths` reads the properties document beside the exploration, and a
   path is a behaviour the environment the document names can give.
4. **The bound that cut a goal is the one a verdict names.** A trap that holds is the search's answer that no path
   within the exploration meets the goal: the goal is listed with each bound the search reached (the most events from
   outside, or a queue's capacity), or as met by no path in the whole space where none was reached (ADR 0115 D15).
   A trap the search does not answer is `formal/verdict`, and no suite is written.
5. **The suite is a committed record.** A directory holds `suite.json`
   (`schemas/sce-formal-paths.v1.schema.json`, pre-release): each goal and what became of it, each path with its
   length and the goals it meets, and the digests of the machine, the properties and the exploration; and beside it
   each path as `<name>.scenario.json`, which every lane replays and `replay.rs` judges as it judges D15's
   scenarios. The record carries no `generator` stamp and no digest of the judge: a stamp would move every committed
   suite with each change of the generator's sources though no path moved. A judge that would choose other paths is
   found by writing the suite again and holding it to the committed one, which the formal gate does.
6. **None is refused by one code.** `formal/no-paths` (exit 1) refuses a selection that came back empty (a machine with
   no row, or no row any path within the exploration meets), before anything is written; and a lane whose runs of a
   suite are none. A path one lane did not replay, or replayed otherwise, is `formal/verdict`, as `replay.rs` says.
7. **The clauses of D6 join as a second kind of goal.** `met` is a record with a field per kind of goal, now `rows`.
   A clause brought into play adds a field `clauses` and a trap `~(Quiet /\ c \in met.clauses)` per clause; the goal
   enum of `paths.rs` gains its variant, and the record's goals name their kind. Nothing of the rows' traps, the
   selection or the record changes.
8. **Not built here.** The behaviours drawn at random from the model, which D16's Status names, are not chosen by a
   criterion of coverage, and are left out; so is a deployment's paths, which wait on D15's host.

**Not checked against their texts for this amendment:** Gargantini and Heitmeyer 1999; Fraser, Wotawa and Ammann
2009; Karp 1972; Yu, Manolios and Lamport, CHARME 1999, for TLC's breadth-first search giving a shortest run.

## Decided in order step 2a (D17)

Where D17 and its amendments are silent, step 2a decided as follows; each decision names what it stands on.

1. **The modules and how a document reaches them.** `DocumentTables.tla` holds the words of the tables and takes no
   parameter; `Values.tla`, `Checked.tla`, `Map.tla` and `Effects.tla` each extend the one before, and `Values.tla`
   extends `Apalache` and `Variants`. `AppendixD.tla` declares every table, every part and `Guard` and `Execute` as
   its parameters and reaches the words and the values by `LOCAL INSTANCE`, so a module that extends them and
   instantiates it defines no name twice (Lamport 2002, the chapters on instantiation and the meaning of a module). A
   document's module extends `DocumentTables` and `Effects`, defines its tables, declares each as a constant of its
   own that its configuration gives by that definition (item 11), instantiates `AppendixD` with `Guard` and
   `Execute` and reads the tables and its parts by name, states `ASSUME TablesHold`, and promises the instance with
   every part `TRUE` (`Refines`). `Guard` and `Execute` are operator parameters of the instantiated module, which
   flattening substitutes before typing, never constants of the module a checker is given; that is how amendment 2's
   "no operator constant" is read.
2. **A condition and a block see the moment they run in.** `Guard` and `Execute` take the configuration as well as
   the datamodel and the event, since the recommendation's `In()` reads it there (ADR 0115 D7); a
   condition answers `[holds, raise, cut]` and a block an `Effect`, the datamodel carried in it (amendment 3).
   `OnEntry` and `OnExit` give each state a sequence of blocks, one per handler in document order, since each
   handler is a block of its own whose failure ends only it, as the recommendation says of `<onentry>` and `<onexit>`.
3. **An event's name.** An event is `Variant(tag, data)`; its tag is `Ev_` and the name's bytes, a letter or a digit
   kept, `_` written `__` and every other byte `_` and two hex digits, so two names never share a tag and the tag
   is a TLA+ identifier Apalache's variants accept. `NoEvent` is the empty name's tag. The table of names
   (`EventTags`, `EventName`) holds every event the document raises, sends or is done with and every event the
   model is written to take from outside: `sce-codegen model --outside <name>` writes such a model, and the judges
   refuse an `outside` name the table does not hold, since Appendix D reads every name through it.
4. **Exit one by one.** Amendment 9 is a part, `ExitOneByOne`, taken out by the hand-written model
   `docs/formal/ExitMoment.tla`, whose parent's `<onexit>` reads its child as gone and the event's data as given:
   without the part, `MomentRead` and the promise break. The three W3C models do not declare it, since none of
   their blocks reads the configuration (`In()` is refused there until step 2b), so no run of theirs could find it.
   The JANI encoding (ADR 0119) removes each state after its own `<onexit>` too, so the two encodings stay one
   semantics.
5. **The data are bound at the start.** `BindData` is one block, every `<data>` whose value is computed in document
   order across every `<datamodel>` (amendment 13), run before the first state is entered; `Data0` is the datamodel
   it starts from.
6. **The laws.** Each value module has a module of laws over small domains, `ValuesLaws`, `CheckedLaws`, `MapLaws`
   and `EffectsLaws`, run by TLC as `Compare` is (ADR 0165, C0): one configuration in which every law holds, and
   one per part taken out, which TLC must find. `Compare.tla` is the one comparison, built by ADR 0165's step 2 of
   the types D17 translates (amendment 12); step 2a cites it and stages it into no semantics, since nothing 2a
   translates orders values, and `MapWalk` takes the order as an operator argument that step 2b gives.
7. **Apalache and TLC agree.** A model's `symbolic` (`docs/formal/models.json`) names runs that hold, which Apalache
   checks again for the invariants their configuration names, searching every behaviour of at most `states - 1`
   steps, `states` being the count TLC recorded: no reachable state is farther from an initial one, so the bounded
   search is complete (a completeness threshold at the reachability diameter: Biere, Cimatti, Clarke and Zhu, TACAS
   1999; Kroening and Strichman, VMCAI 2003). A run with no recorded count is a failure, never a guessed length. A
   recorded run TLC accepts as a behaviour is searched by Apalache to the length of the behaviour TLC printed, and is
   accepted only where Apalache too finds a behaviour that finishes it. Item 14 bounds the search of a run that holds
   by the depth of TLC's search in place of its count of states. Item 16 has Apalache validate the behaviour TLC
   printed of a recorded run in place of searching for one.
8. **No recursion.** Each recursion of the recommendation is a fold of `Apalache.tla` over a sequence the tables fix.
   What the tables fix alone (each state's ancestors, the rows it writes, its initial and default row) is folded
   once, by `StructureOf` in `DocumentTables.tla`, in a document's own module, and given to `AppendixD` as
   `Structure`, which `TablesHold` holds to be so: TLC evaluates a definition of a module instantiated with
   parameters again wherever it is read, and a fold there ran at every test of ancestry. `Structure` is a constant
   of the document's module, as each table is, which its configuration gives by the definition (item 11), and
   `AppendixD` reads it by name. The set a microstep enters
   is computed in closed form, one fold over the document order deciding each state from its parent's decision, an
   attribute evaluated in preorder (Knuth 1968): a state is entered where a target, a history's value or default, or
   an initial target reaches it, where it lies between one of those and the state they are entered under, or where it
   is a child of an entered parallel state none of whose descendants is otherwise entered. It is the recommendation's
   set given `TablesHold` and a selection without conflicts, and the runs that take `EnterAncestors` and
   `FillParallel` out must still find what they break.
9. **The library is staged whole.** `Variants.tla` is fetched with `Apalache.tla` from the pinned release (amendment
   8); `sce-codegen formal install` refuses a place that holds the release without both, and the CI caches of the
   pinned tools are keyed by the script that unpacks them, so a cache made before this step is not reused.
10. **The effects are typed by the document.** Every operator of `Effects.tla` reads the document's aliases `$data`,
    `$event` and `$call`, as `AppendixD` does, and only `Computed` (the value an expression answered) and `ForEach`
    (an item) take a type variable. Apalache inlines an operator by substituting its type variables, and operators
    that call one another with the same variables (`d`, `e`, `c`) looped that substitution past its bound.
    `EffectsLaws` defines the three aliases of its own datamodel of one integer.
11. **The tables are constants of the document's module.** A document's module declares every table `AppendixD`
    reads, `Structure` among them, as a constant of its own with its type, and instantiates `AppendixD`, and the
    promise, with `Guard` and `Execute` alone besides the parts; its configuration gives each table by the
    module's definition (`Kind <- DocKind`). TLC evaluates such a definition once, before it explores. Apalache
    writes a definition out at every use, a table substituted into an instance among them, before it drops what no
    check reads, and the module it inlined grew past every heap it was given; a constant is read by its name, and
    `InlinePass` then ends. Apalache is given each such table in the predicate it starts from (`--cinit`,
    `Kind = DocKind`); a definition may read any constant and that predicate reads only what it assigns, so a
    configuration that gives a definition gives there every constant whose value holds no model value, and one that
    gives a model value beside a definition is refused by name (`formal/declaration`), as is a model value Apalache
    cannot type. A configuration that gives no definition gives the predicate only the values Apalache cannot type,
    so the bounds of the inductive runs stay constants of the configuration. An observer of a properties module,
    which TLC alone runs, keeps its tables as definitions substituted into its instance. A model's constants are the
    model's and its instances what its promise reads, so a change of both is committed in two (`formal/isolation`).
12. **A document is two modules, and Apalache reads the one evaluated over its tables.** Amends items 1, 8 and 11. Over
    tables Apalache cannot see as literals, every fold of `AppendixD.tla` unrolls to the capacity of its sequence, not
    its length, and every set built under a condition merges both branches: given the tables as constants, the
    translation of one step of `ExitMoment`, a document of three states, did not finish in a heap of 5 GB, and
    `W3CTest388` has sixteen. `<Doc>Flat.tla`, written by `sce-codegen model --flat`, holds the document's tables as
    definitions and `AppendixD.tla` evaluated over them ahead of the checker: the first Futamura projection, a partial
    evaluation of the interpreter over its static input (Futamura 1971; Jones, Gomard and Sestoft 1993). What the tables
    fix is computed there: each state's ancestors, the rows each atomic state may select and in which order, the events
    each row matches, each row's domain under each history value it may read, the states each row may exit and enter,
    the default entries, and the document order. What reads the state stays for the checker: the configuration as the
    characteristic function `active` of the states, each history's value as one too (`recorded`), the datamodel, the
    queues, and the document's conditions and blocks, which read the configuration as `active` holds it. Each step is a
    fixed chain of definitions, with no fold, no sequence a filter derives, no set built under a condition and no row
    read through a symbolic index; a selection is a row or 0 of each atomic state in document order. `<Doc>.tla` extends
    it, derives `Structure` (item 8), and instantiates `AppendixD` over the same tables by substitution, as the
    reference `Ref` and as the promise: a document's module declares no table and its configuration gives none, so item
    11 holds no longer of a document's module, and `AppendixD`'s `configuration` and `historyValue` are the flat
    module's definitions of the same names, the sets its functions are, which is the refinement mapping (Abadi and
    Lamport 1991). The evaluation is not trusted: `Refines` is the promise's `Spec`, and at every state TLC reaches,
    each step's guard, its result, the cut and the predicates of the state are the reference's, the flat module's lifted
    from functions to sets (`Agrees`; translation validation, Pnueli, Siegel and Singerman 1998), so a fault of the
    generator is a red run of the document. The parts are constants of the flat module that the reference reads by name,
    so a run that takes one out takes it out of both, and the promise sees it. Apalache reads the flat module alone: a
    model's `symbolic` names a run and the module and the configuration Apalache reads in its place, which gives the
    run's constants and checks no invariant the run does not (item 7), and a recorded run's `symbolic`
    (`docs/formal/traces.json`) names the same of it, TLC replaying the run over the document's module. `ExitMoment` has its flat module written by hand in the generator's form,
    `ExitMomentFlat.tla`, and states `MomentRead` there, so Apalache checks it.
13. **A queue is held in the slots its cutoff asks for, and each run gives the capacity it judges.** Amends item 12.
    The flat module holds the configuration and each history's value as a record of one boolean field per state
    (`s_<id>`), and each queue as a record of its length, a flag `over` and the slots `s1` to `sN`, a slot past the
    length holding `NoEvent`: Apalache types a record of fields where it unrolls a function or a sequence to its
    capacity. A push that would take a queue past its capacity sets `over`, the queue then lifts to its first events up
    to the capacity, which is no longer the reference's, and `NoOverflow` states that no queue's flag is set. Every run
    of a document's module checks `NoOverflow`, so no run counts a step the runtime refuses (`capacity-exceeded`). The
    capacities are constants of the flat module, `QueueCapacity` and `DelayedCapacity`, which each run's configuration
    gives, and an `ASSUME` holds each at most its slots. The slots are fixed when the module is written
    (`sce-codegen model --queue-slots N --delayed-slots M`; a model's `queue_slots` and `delayed_slots` in
    `docs/formal/quantities.json`), at most the document's capacity (its `sce:capacity`, else the runtime's 64 events
    and 32 delayed sends; ADR 0076), and the generator refuses more, or none. The width of a record is the module's,
    and a symbolic run's cost grows with it: at 64 and 32 slots Apalache ran out of heap on the W3C flat modules, and a
    capacity a run's constant gives cannot narrow a record the module declares. So the slots are an input of the
    generator, and the capacity an input of the run.

    A small capacity judges the runtime's by a cutoff. Let every state a run reaches at capacity B hold
    `NoOverflow`. No step of that space then takes a push past B, so none takes a push past any C at least B, and
    from the same initial state the steps at C are the steps at B; by induction on the length of a behaviour, the
    states reachable at C are those reachable at B, each slot past B holding `NoEvent`. Every property a run checks
    at B therefore holds at the document's own capacity, the only one the runtime runs, and every W3C run, TLC's
    among them, runs at B: a run at the runtime's capacity adds no state, and would read a module of 64 slots that
    Apalache, reading the same module, cannot. The argument is direct, an induction over the steps of the space the
    run explored; it is neither Wolper's data independence (1986), which is of a domain of values a program only
    copies, nor Emerson and Kahlon's cutoffs (2000), which are of the number of copies of a process, and neither is
    cited for it. The cutoff of a document is the least B at which its run holds `NoOverflow`. A run at a capacity
    one below shows the cutoff is the least: each W3C model has, beside its runs at B, one run at one event fewer and
    one at one delayed send fewer, each expected to violate `NoOverflow`, and their promise runs are expected broken,
    since there the flat module's queue is the reference's cut short and `Agrees` fails, which TLC reports as an
    invariant violated (status 12), not a property. A capacity of 0 is no cutoff: `Agrees` fails in the first state
    of each W3C document, whose start queues an event.

    The cutoffs, read from the documents. `W3CTest388` (`test388.scxml`) raises one event at each entry and takes it
    before the next, and sends one delayed event, the timeout: B is 1 event and 1 delayed send. `W3CTest570`
    (`test570.scxml`) raises `e1` and `e2` entering `p0`; taking `e1` enters `p0s1`'s final state and queues
    `done.state.p0s1` behind `e2`, and taking `e2` enters `p0s2`'s final state and queues `done.state.p0s2` and
    `done.state.p0` behind it, three events; it sends one delayed timeout: B is 3 events and 1 delayed send.
    `W3CTest403c` (`test403c.scxml`) raises `event1` entering `s0` and `event2` only in taking it, one held at a
    time, and sends one delayed timeout: B is 1 and 1. A static bound of the internal queue
    (`sce-build/src/internal_queue_bound.rs`) could give B where a document is too large to read; until a step uses
    it, B is a number a model states and its runs below it check. Apalache's run reads the capacities of its partner
    TLC run, since their constants are equal (item 12); where the module Apalache reads defines `NoOverflow`, the
    judge refuses a symbolic run whose partner does not check it, so Apalache is never given a capacity at which no
    TLC run found every queue within it.
14. **A symbolic run is bounded by the depth of TLC's search.** Amends item 7. Apalache searches every behaviour of at
    most `depth - 1` steps, `depth` being the depth of the holding run's complete search, which TLC reports ("The depth
    of the complete state graph search is N.") and the run records beside its count of states (`--record`). TLC
    searches breadth first and numbers an initial state 1 and a state first reached from one of depth n with n + 1, so
    every reachable state ends a behaviour from an initial state of at most `depth - 1` steps. An invariant is a
    property of each reachable state, so the bounded search checks every invariant of every state TLC reached:
    `depth - 1` is the eccentricity of the initial states, a completeness threshold for invariants, where the
    reachability diameter is the threshold of every property (Biere, Cimatti, Clarke and Zhu, TACAS 1999; Kroening and
    Strichman, VMCAI 2003). That holds of a search by one worker alone: with more, a state may be reached first along a
    longer path, so the depth TLC reports is only an upper bound, and it moves from run to run with the cores a judge
    is granted (as the violation TLC reports first of a level does, which is why `scripts/gates/formal-models.sh` asks
    one worker for it). So TLC searches a run a symbolic run names (`symbolic[].run`) by one worker whatever the judge
    was given; that run, and no other, records its depth, judged exactly as its count is; the declaration is refused
    where such a run records no depth, and where a run no symbolic run names records one, a measurement nothing reads.
    The runs a symbolic run names are today `W3CTest388.cfg`, `W3CTest570.cfg`, `W3CTest403c.cfg` and
    `ExitMoment.cfg`. `states - 1` bounds the same search, since a shortest behaviour visits no state twice, but it is
    loose by as many steps as the graph is wide, and each step is one more copy of the step relation Apalache encodes:
    at 16, 18 and 12 steps (the 17, 19 and 13 states of `W3CTest388`, `W3CTest570` and `W3CTest403c`) Apalache ran
    past 40 minutes, past 40 minutes and about 39 minutes, and the models run timed out. So `depth - 1` replaces it,
    and no run keeps both.
15. **The symbolic runs are judged in a lane of their own.** Amends item 7 where it places them. A symbolic run's cost
    is the SMT solver's at its bound, which follows neither the count of states nor the depth its run records: each
    step is one more copy of the step relation Apalache encodes, and what a step costs is the module's. Measured
    2026-12-04 on a build machine, one core each, the TLC search of each run a symbolic run names took about a
    second, and Apalache at the bound about 95 minutes for `W3CTest388Flat` (8 steps), about 30 for `W3CTest570Flat`
    (8), under 10 for `W3CTest403cFlat` (6) and under one for `ExitMomentFlat` (2). The plan of the formal-models
    lane weighed each symbolic run one beside the TLC runs and mixed them into its three jobs of 75 minutes each, so
    one part held two of the four and never ended. So `sce-codegen formal models --units runs|symbolic` takes one
    kind of unit alone (`all`, both, by default), and a shard is a part of the units the judgement takes: the parts
    of each kind hold every unit of that kind once and none of the other. The gate `formal-models` judges
    `docs/formal/models.json` with `--units runs`, the TLC search of each run a symbolic run names among them, which
    holds the recorded depth to the one TLC finds; the gate `formal-symbolic` (`scripts/gates/formal-symbolic.sh`)
    judges it with `--units symbolic`, in the lane `formal-symbolic.yml` of its own, one part per symbolic
    run, each with a ceiling of 200 minutes; a lane apart also runs only on a change to what a symbolic run reads. A symbolic run judged alone reads the depth its run records in the
    manifest, since that judgement searches no run of TLC, and a run that records none is refused as before;
    `--record` with `--units symbolic` is a usage error, since a record is of TLC's searches.
16. **Apalache validates the behaviour TLC printed of a recorded run.** Amends item 7 where it searches a recorded run
    TLC accepts. Measured 2026-12-06 on build machines (Apalache 0.63.0, JRE 21): the lane Formal Traces
    (`formal-traces.yml`) had not ended green since 39e4524c809 (2026-12-03), since the first run it judges,
    `W3CTest388` of the Rust lane, never ended: Apalache on `W3CTest388FlatTrace` (`--cinit=ConstInit
    --inv=TraceUnfinished --length=7 --discard-disabled=false --no-deadlock`) ran four hours on one core, z3 holding 18
    GB. Each query whose answer is unsatisfiable (an invariant that holds at a state) took about 5 seconds; the
    satisfiable query that must produce the behaviour grew exponentially with the steps: with `TraceWithin` at
    `TraceStop` 1, the first step alone, in 0.1 second; at 2 in 4 minutes; at 3 past 10 minutes; at 6 and 7 never in 20
    to 25 minutes. The cause was none of the environment's disjunct of `TraceNext` (taken out, the search still ran past
    600 seconds at 7), the SMT encoding (arrays and funArrays stalled alike, arrays worse) or `--discard-disabled=true`
    (each query of enabledness slower, step 5 alone 8 minutes). A recorded run fixes only what a lane's trace port tells
    (`told`, `configuration`, `currentEvent`, `outcome`, the data where stated), so the solver must construct every
    other part of each state (the queues, the histories, the delayed sends, the rest of `told`) at every step, and the
    choices compound with each step the search adds. So Apalache no longer searches for a behaviour of its own: it
    validates the one TLC found, as a violation witness is validated (Beyer, Dangl, Dietsch, Heizmann and Stahlbauer,
    FSE 2015; Beyer et al., "Verification witnesses", TOSEM 2022): one checker produces the behaviour, and another,
    independent of it, decides that it is one. The judge reads the behaviour TLC printed, every variable at every state,
    and writes a module (`sce-build/src/formal/witness.rs`) that extends the run's trace module, declares the place it
    is at, and holds every variable to the state TLC printed there: its start is TLC's first state and `TraceInit`, and
    its step TLC's next state, the place advancing by one, and `TraceNext`. Each value is written as Apalache reads a
    value of the type the variable's annotation gives it: a variant as `Variant(tag, value)`, a function as `SetAsFun`
    of its pairs, and an empty set, sequence or function typed by the record of the states that holds it. Apalache looks
    for a violation of `TraceUnfinished` in exactly as many steps as the behaviour has, and leaves out at each step a
    transition that cannot be taken between the two states (`--discard-disabled=true`, `apalache::Disabled`), so every
    query evaluates the step relation at two given states and the cost is linear in the run's length. Measured
    2026-12-06 on `W3CTest388`'s 7 steps: with every transition kept (`--discard-disabled=false`) each step took 25 to
    30 seconds and the last query, which chose the transition of every step together, had not answered in 25 minutes;
    with a transition that cannot be taken left out, one of the 8 remained at each step and the run was validated in
    400 seconds, 150 of them reading the modules. A search keeps every transition, where leaving one out was slower, as measured above. Which run decides
    what: TLC searches
    the trace module over the document's module, and its finding the run finished is the run accepted, D12's first
    checker; the document's module extends the flat module and declares no variable of its own, so each state TLC
    printed is a state of the flat module Apalache reads at the run's constants, held to it with no refinement mapping;
    Apalache decides, under its own semantics of that one text, that each step TLC took is a step of `TraceNext` and
    that the last finishes the run, which keeps it the second checker D12 asks for. A behaviour whose variables are not
    those the module Apalache reads declares, a value of no type its variable has, a behaviour that ends in a cycle, and
    Apalache finding the invariant holding are each the two checkers disagreeing, reported as such and never as an
    acceptance. A run that holds an integer TLC cannot hold has no behaviour of TLC's, and Apalache alone still searches
    it by the place of the cursor, as before.
17. **The recorded runs are judged in parts.** Amends item 16 where the lane runs it. Apalache's validation, not TLC, is
    the time of a judgement of `docs/formal/traces.json`. Measured 2026-12-06 on build machines (Apalache 0.63.0, one
    run of a document per manifest, eight at a time on twelve cores): `W3CTest388` about 400 s alone and 700 s beside
    another run, and its heap of 3600 megabytes (a total of 6000) ran out where 8400 (a total of 14000) passed;
    `W3CTest570` 530 to 1300 s and about 6 GB resident; `W3CTest403c` 180 to 290 s and 3.4 GB; `StaticOverflow` 93 to
    125 s and 2.5 to 3.2 GB; `StaticWrappingCounter` 296 to 407 s and 4.5 GB; `StaticHostCall` about 150 to 210 s, its
    heap run out at 3600 megabytes and passing at 8400; a run of TLC takes a second or two. The seven lanes' runs of a
    document are the same run, each a declaration of its own, and one judgement makes each run of a checker once for
    everything that decides it (`Answers` in `sce-build/src/formal/traces.rs`), so a judgement whole validates each
    document once: six validations, 46 to 51 minutes at the upper figures, beside the generator's build, past the 45
    minutes the lane's one job had. So `sce-codegen formal traces --shard k/N` judges the k-th of N parts, as the models
    judge does (ADR 0120, D3), by the same plan (`sce-build/src/formal/shards.rs`, which both judges call). The parts
    follow the memo: a unit is every run, recorded or observed, of one model under one of its configurations, with its
    altered runs, so a part holds every lane's run of its document and validates the document once, as the judgement
    whole does. Each unit weighs one, since its cost is Apalache's and follows no count the manifest records; every
    part checks the declaration of the whole manifest before it judges, and its report says which part it judged and
    how many of the manifest's runs. A plan that parted the lanes' runs of one document would validate it once in each
    part, seven times in all. Today's manifest has eight units: the six documents, the run of `StaticOverflow` declared
    without `AdditionChecked`, and the observed runs of `ObservedCalls`; the lane `formal-traces.yml` runs them as
    eight jobs of 75 minutes, one unit each, the longest about 22 minutes of Apalache beside the generator's build, and
    `the_parts_of_this_repositorys_traces_manifest_hold_every_run_once` (`sce-build/tests/formal_judge.rs`) turns red
    when the manifest gains a unit the eight cannot give a part of its own. The gate gives the judge 14000 megabytes,
    an Apalache heap of 8400, and not `auto`, which on a hosted runner of 16 GB after the build can leave less than 8 GB
    of heap.
18. **A symbolic run leaves out what a step cannot take, and gives its solver the larger part of its memory.** Amends
    item 15 where it runs a symbolic run, and item 16 where a search keeps every transition. Measured 2026-12-06: the
    lane `formal-symbolic.yml` ended red on main from b3d7400693a (run 47663721784), its part 7 reporting that Apalache
    did not judge `W3CTest388Flat.cfg` (status -1, a signal) about 2 hours 40 minutes into the job, on a hosted runner
    of 16 GB; on a build machine, one core, the same run held within 8 steps in 3 hours 25 minutes with at most 18.4 GB
    resident (`/usr/bin/time -v`), where on 2026-12-04 (81a75bb0dbb) it took about 95 minutes and passed on the hosted
    runner. Neither what it asks nor its bound moved: `W3CTest388Flat.cfg` checks the same five invariants, which
    Apalache splits into conditions numbered 0 to 17; the depth its run records is 9, as before; and the candidates
    Houdini prunes (`TypedActive` and the other parts of `VariablesTyped`, d517b88caeb) are no invariant the
    configuration names. Two things moved. The heap: since 378bac59129 (2026-12-05) Apalache's heap is two thirds of
    what the overhead leaves of the memory the judge was given, where on 2026-12-04 the launcher gave it 4096; Z3 runs
    in the same process outside the heap, and a virtual machine frees no memory until its heap reaches its limit, as
    Apalache's launcher says of the periodic collection it asks for. The step: since 81a75bb0dbb the flat module's step
    gained the timers that run on the sends pending (f02d11a26cb), the calls a chart makes of a seam (7bdb51e83ff: the
    action `Call` and two variables) and entry that skips active states (fcf01c8f28c). The search kept every transition
    (`--discard-disabled=false`), and Apalache checks the invariants of a step on each transition's successor apart (its
    invariant mode `before`), so at each of the 8 steps every transition of `Next`, those no state at that depth takes
    among them, was asked every invariant, each query proving again that no execution takes it, and was joined into the
    state every later step starts from: at step 7 the fifteen queries of one transition took 91 minutes, one of them 33.
    TLC's search of `W3CTest388.cfg` reaches 17 states over a depth of 9, so at each step most transitions cannot be
    taken. So a symbolic run leaves out a transition a step cannot take (`--discard-disabled=true`, Apalache's own
    default, "to make SMT queries smaller"): each is asked once whether it can be taken, and one that cannot is asked no
    invariant and joined into no state; every execution is left, so the run checks the same states. Item 16's
    measurement was of a search of a trace module, whose states the solver constructs at every step, and stands for that
    search; a check of one step from every value of a type (inductive invariants, Houdini) keeps every transition, since
    any may be taken. A symbolic run's memory is split for a virtual machine beside a solver
    (`tlc::Memory::solver_first`): a third of what the overhead leaves is the heap, and the rest is left to Z3; on a
    hosted runner after the build that heap is about the launcher's own 4096 megabytes. A run that judged nothing is
    reported with the signal that ended it, by number and name, and the heap and the total it was given
    (`apalache::Answer::ending`, `sce-build/src/formal/signals.rs`), so a run ended from outside for the memory it took
    is told from one that failed of itself. Memory is no weight of the plan: a part runs its units one after another,
    and each part of the lane holds one symbolic run, so a part's peak is its run's, a need of the runner the part runs
    on and not a load the plan spreads; the plan keeps one part per symbolic run. Splitting a run by its invariants was
    weighed and not taken: Apalache asks each condition in a query of its own already, and each run would encode every
    step again.

## Amended for delayed sends and their cancellation (2026-12-04)

Decided by the main session under the owner's standing rule (the most long-term correct structure, textbook in its
foundations, cost ignored), at a consumer's report that its transport statechart has a model refused for one construct
alone: 18 `<send>`s with a `delayexpr` and 13 `<cancel>`s, every timer of a handshake, a lease and a keep-alive.
D17's table defers them to ADR 0115 D7 and D15; this amendment lifts that row into order step 2b, and ADR 0115 D15's
amendment of the same day decides time.

1. **A delayed send is held with its id.** An entry of `delayed` is `[event, id]`, `id` an optional text: the text
   the send's `id`, `idlocation` or the session gives it, `Absent` where no document can name it (no `id` and no
   `idlocation`), which no `<cancel>` can then reach. `AppendixD.tla`'s `Effect` carries the delayed sends and the
   cancellations of a block as one sequence of operations, `Delay(entry)` and `Cancel(id)`, applied in the order the
   block ran them, so a block that sends and then cancels the same id leaves nothing pending (§scxml-6.2, §scxml-6.3).
2. **`<cancel>` removes what is pending under its id.** `sendid` or the value of `sendidexpr`; an id with no entry
   pending, one delivered or one never made, changes nothing (§scxml-6.3). A `sendidexpr` that fails raises
   `error.execution` and cancels nothing.
3. **A `delayexpr` is evaluated where the send runs**, in the order Appendix D evaluates a send's attributes. A failure,
   or a value that is no duration (§scxml-6.2.4, the CSS2 form), raises `error.execution` and sends nothing. The untimed
   module keeps no value of it: the entry is due at any moment after it is made, as a `delay` is today. ADR 0115 D15's
   timed module keeps it.
4. **An `idlocation` is given a fresh id, chosen among finitely many.** A generated id is only copied and compared for
   equality, so its values are data independent (Wolper 1986): the model gives the least of `K` ids that is *live*
   nowhere, neither in an entry of `delayed` nor in any text place of the datamodel, and two runs that differ by a
   renaming of ids agree on every observation. `K` is one more than `DelayedCapacity` and the number of text places the
   datamodel has at its bounds, so a free id always exists; the model reaches no cut for it, and a machine that arms the same
   timer forever is explored whole. The runtime's ids (`send_<time><counter>`) are not the model's: the model spells
   its ids by a prefix no literal text of the document begins with, so an id never equals a text the author wrote, as
   the runtime's never does, and D17 2c's replay maps the ids of a run to the model's by the renaming above.
5. **Every pending entry is delivered eventually.** For liveness the environment is assumed weakly fair to each entry
   by its identity (the place it was made at, not its index in `delayed`, which moves): an entry that stays pending is
   delivered, as a finite delay is. This is the only assumption a delayed send adds; a property that holds under it
   holds of every timing, so it is sound for every run of the runtime, and safety needs no assumption at all. Strong
   since ADR 0115's amendment of 2026-12-11: an entry held for ever is from some point never one that may come due,
   so steps between that take its turn away each time it comes cannot keep it waiting.
6. **Order.** Step 2b's last part, after records, unions and optional values, and before 2c, so that 2c's replay holds a
   lane's delivered and cancelled timers to the model's. Its tests, one per item: a send then a cancel in one block
   leaves nothing pending; a cancel of an id never made changes nothing; a failing `delayexpr` and `sendidexpr` raise
   `error.execution`; a keep-alive armed forever is explored whole with no cut; a liveness property that needs a timer
   to fire holds under item 5 and is violated without it. Red without it: a document with a `delayexpr` or a
   `<cancel>` is refused as `Construct::Send` or `Construct::Action`.
7. **A delayed send to `#_internal` is covered the same way.** Its entry is the same `[event, id, mark]` with a
   tag of the queue it comes due onto (`internal`): `Effects.tla`'s `RaisedLater` sets a `DelayInternal` timer
   beside `SentLater`'s `Delay`, so the entry waits under its id, a `<cancel>` of that id removes it, it takes a
   mark and is owed its coming due by it (item 5) as any other. `Due` stays one action of the environment: it puts
   the event of a tagged entry on the internal queue, and only between macrosteps (`DueReady`: the macrostep done),
   which is when the Rust runtime takes a due entry in: as a turn begins, running the macrostep it starts at once.
   The bare-metal Rust profile raised such a send at once, losing its delay and its id; it keeps it pending now, as
   the hosted profile does, so the model judges the machine every profile runs. Red without it: the static model
   refuses the send as `Construct::Send("a delay to the internal queue")`; and a properties run whose document needs
   the event before an external one it sent later finds no such run when the send goes to the external queue.

## Amended: D4 as built (2026-12-04)

Decided by the main session under the owner's standing rule (the most long-term correct structure, textbook in its
foundations, cost ignored), in building order step 4 for the generated models of `docs/formal`.

1. **"Per row" is per action of the flat module.** A row of the transition table is no action of its own: its step is
   an instance of `Macrostep` or `External` at the selection the tables fix. The generator writes `Next` one
   top-level disjunct a named action (`Start`, `Macrostep`, `External`, `Stop`, `Due(i)`, `Arrive(e)`), so the
   obligation "action A keeps `TypeOK` and the bounds" is one inductive-step obligation per action, and a proof
   (ADR 0179's skeleton, one module per action) reads them apart. `Step` stays defined, the machine's own steps,
   which `LiveSpec`'s fairness reads; `Next` does not nest it.
2. **The assumptions of a document are a module of their own.** `<Doc>Assumptions.tla`, written by
   `sce-codegen model --assumptions`, declares the constants a run gives the flat module but `Root` and `Outside`
   (whose types name the flat module's aliases): `MaxOutside`, `ArriveSettled`, each part of Appendix D, and the two
   capacities; it assumes the type of each and the capacities' range (at most the slots each queue is held in). The
   flat module extends it and assumes nothing itself, so ADR 0179's rule of one assumptions module a theorem rests on
   stands for a generated model with no module a person writes. `ASSUME Ref!TablesHold` stays in the document's
   module beside `Ref`: it is a checked fact of the reference instance, not an assumption of the flat module. A
   module a declared module reads is declared by it, so the manifest needs no entry for the assumptions module.
3. **`TypeOK` types every variable and holds every bound.** `VariablesTyped` puts each variable of `vars` in its
   type: the configuration and each history's value are records of a flag a state (`FlatConfigurations`,
   `FlatHistoryValues`), the datamodel is the document's (`DocDataOK`: each `<data>` at its type, a `sce-static`
   one at its kind), each slot of a queue holds an event of the document's table of names (`DocEventOK`, with the
   fields a payload's schema declares at their kinds), each send pending one too (`PendingTyped`), what a step tells
   names states, rows and calls the document has (`DocCallOK`), `arrived` is in `0..MaxOutside` and the outcome is
   none or a top-level final state. The bound invariants are one per bounded structure: `QueueBound` (the internal
   and the external queue at `QueueCapacity`) and `DelayedBound` (the delayed sends at `DelayedCapacity`).
   `TypeOK == VariablesTyped /\ QueueBound /\ DelayedBound`.
4. **Each is shown able to fail.** A type alone no honest run violates; the bounds are what a run one below a
   document's cutoff breaks (item 13 of "Decided in order step 2a (D17)"). So the holding run of each W3C model checks
   `TypeOK`, `QueueBound` and `DelayedBound`, and three runs below the cutoff show each violated: the queues' bound
   at a capacity of events one below the cutoff, the delayed sends' at a capacity of 0, and `TypeOK` at the first.
   No count of states moves, since an invariant takes no state away.
5. **The inductive run waits for D9.** `TypeOK` with the bounds is no inductive invariant alone: a state it admits
   with a full queue steps past the bound, and what keeps the reachable states below it is the cutoff and
   `NoOverflow`, facts of the reachable states. Strengthening the candidates to the largest inductive subset is D9's
   Houdini; its runs then take each action of item 1 as one obligation. `ExitMomentFlat.tla`, written by hand as the
   generator writes a flat module, holds none of these until it is generated.

## Amended: D9 as built (2026-12-06)

Decided by the main session under the owner's standing rule (the most long-term correct structure, textbook in its
foundations, cost ignored), in building order step 8: D9's Houdini half. Its TLAPS half is ADR 0179's.

1. **Houdini, as Flanagan and Leino give it.** A model's `houdini` entry names candidates, each an operator of no
   argument of its module, and the actions whose disjunction `Next` is. The judge drops each candidate an initial
   state violates, then, round by round, each candidate a step of some action breaks from a state that satisfies every
   candidate left at the start of the round, until a round drops none. A candidate refuted relative to a set is in no
   inductive subset of it, and the union of inductive subsets is inductive, so what is reached is the largest inductive
   subset, whatever the order of the candidates or of the checks (`sce-build/src/formal/houdini.rs` gives the argument).
   A check asks first whether the candidates hold together, and each alone only where they do not.
2. **One obligation per action, and `Next` once more.** Each round checks each action of item 1 of "Amended: D4 as
   built" apart, and the subset reached is checked against `Next` itself once, so an action list that is not
   `Next`'s is refused where it would change the answer, never read as a fixed point.
3. **Apalache decides each obligation, and an answer that judged nothing is no refutation.** Each check is one run at
   the CONSTANTS of the entry's configuration, which takes no part out, of a module the judge writes beside the model
   (`<Module>Houdini`: `HoudiniStart`, the entry's `types` and the candidates assumed; `HoudiniChecked`, the
   candidates checked; one `HoudiniStep<A>` per action, its parameters quantified as `Next` quantifies them): the
   base from `Init` in no step, a step from `HoudiniStart` in one. An answer other than holds or violated leaves the
   entry unjudged and refused: read as a refutation it would shrink the subset in silence.
4. **The manifest records the subset, and the judge holds it to the fixed point.** `formal models` refuses an entry
   whose recorded subset is not the fixed point it reaches, with `formal/verdict`, and `formal models --record`
   writes it, moving nothing else of the manifest. An entry is a unit of its own for the shards
   (`<config> [Houdini of <module>]`), weighed by its obligations. No diagnostic code is added: what is wrong with
   the declaration is `formal/declaration`, a stale record or an obligation judged nothing of `formal/verdict`.
5. **Each candidate taken out shows what it holds up (ADR 0115, D5).** An entry names runs with one candidate of its
   subset taken out; each records the fixed point of the others, which must lack another candidate of the subset,
   or the candidate is needed by none and the run is refused. The fixture `sce-build/tests/fixtures/formal_houdini`
   is a counter whose `YAtMostThree` is inductive only beside `Same` (y equals x, which the guard bounds); its
   other three candidates fall in the base, the first round and, once the first is gone, the second.
6. **A property is told as D9 says.** A candidate a holding run of the model checks, named among the entry's
   `properties`, is reported as holding for every length at the size its configuration names where it stays in the
   subset, and as not judged, with the counterexample to induction Apalache printed, where it is dropped. A person
   strengthens the candidates, and the new one is checked as any is.
7. **A generated flat module carries its candidates.** `VariablesTyped` is the conjunction of sixteen definitions,
   one a variable and one a sequence of what a step tells (`TypedActive` ... `TypedServices`), so one can be dropped
   alone. The candidates are those, `QueueBound`, `DelayedBound`, `NoOverflow`, the five parts of
   `LegalConfiguration`, `ChildrenExitFirst`, `ParentsEnterFirst` and, with the W3C verdict, `NeverFails`; the
   bounds, the orders and the verdict are the properties. `AnyState` gives each variable any value of its type by
   Apalache's `Gen`, bounded by the longest text the data, an event's data or a call's arguments may hold and by the
   states that invoke; a step reads no sequence of `told`, which it writes anew. `sce-codegen model --houdini` prints
   the entry of a document's flat module.
8. **What is not yet recorded.** The W3C models of `docs/formal/models.json` gain their entries once their flat
   modules are generated again: an entry is recorded by a run, and its run without a candidate is chosen from what
   that run finds. Item 5 of "Amended: D4 as built" is then met, and ADR 0179's step 5 reads the subset.
9. **Limits.** A subset is inductive at the sizes its configuration fixes, as D3's inductive runs are; every size is
   ADR 0179's. `AnyState` generates no sequence longer than its bound: a state past it holds a text past its bound,
   which `TypedData` excludes, so where `TypedData` is dropped the subset is inductive over the states whose texts
   are within their bounds.
10. **The checks of a round are made at once** (2026-12-06, after `formal models --only W3CTest388 --record` did not
    finish in 3 h 10 min with one check after another). Every action of a round is asked of the whole set the round
    starts from, so no check of a round waits on another: the checks of every action of the candidates together are
    made at once, then the checks of each candidate alone where an action refuted them together, `--jobs` of them at
    a time (`auto`: as many as `--workers` gives processors and 4096 megabytes of `--memory` are there for, with
    `--memory` divided among them; `houdini::Budget`). What a round drops is what some action refutes, which no order
    of the checks moves; a candidate more than one action refutes is dropped by the first of them in the actions'
    order, and an entry is unjudged at the first check, in the order the checks are begun, that judged nothing, after
    which none is begun. So the subset, the rounds and what dropped each candidate do not depend on the scheduling,
    which the unit tests of `houdini.rs` hold at one to eight checks at once. A round asks more checks than one that
    asks each action only of what the actions before it left: that is the price of their independence.

## Amended: D17's byte strings, values given and algorithms as built (2026-12-07)

A consumer's ISO 15765-2 transport machine (frames of bytes, a request read by an algorithm in a guard, a flow
control frame an algorithm builds, a value of its deployment and an input of its host) was refused with sixty
constructs that had no translation. Four of D17's items are built for it, and one is built otherwise than D17 wrote it.

- **A byte string** is a sequence of integers in `0..255`, as the table of kinds says: a literal is its bytes, `len` is
  `Len`, `b[i]` is `ByteAt` (`out-of-range` outside it), `=` compares the sequences, and a store past the bound
  fails `capacity-exceeded` (`StoreBytes`), as every lane fails it (`docs/formal/Checked.tla`).
- **The values the environment gives** (ADR 0115 D15, its amendment of 2026-12-07): the data of an event from outside,
  a value the deployment supplies (ADR 0109 D12) and an input (ADR 0172 D6) are chosen by the document's `DocSample`,
  which Appendix D reads as `Sample`: at `Init` for both, and as each turn opens (`TurnOpened`) for an input alone.
- **An algorithm a condition or a block calls** is the operator its body is, and a call is that operator's answer of
  the arguments (`Computation::Call`). Its body is read as every lane's route reads it: its imports resolved and the
  judges passed (`static_js_algorithm::judge`), each expression typed in the scope the backends type it in
  (`AlgorithmTypes`), and translated by `static_terms`, as a guard is. Its state is a record (whether it has
  returned, what it returned, and each parameter and local), each statement answers the state after it or its
  failure, and the operator answers `Ok` of the value, `Fail` of the failure, or `Beyond`.
- **Built otherwise than D17 wrote it.** D17 writes an algorithm into a module of its own that every caller extends, and
  a `<sce:while>` with no measure as a recursive operator of TLC's. As built, the operator is written once into the
  flat module of the document that reaches it, before the tables, its names prefixed as every other definition's, so
  the one module both checkers read holds it; and no operator is recursive. A `<sce:while>` is read only where it
  states `max-iter` (ADR 0169 D2.3), as a fold of Apalache's `Repeat` of one pass more than `max-iter`, the last
  failing `loop-passes` (`LoopPasses`), the failure D2.3 declares; a `<sce:foreach>` over a byte string is a fold of
  as many passes as the string's bound. A module per algorithm, shared by the documents of a set, is left to the step
  that judges a set of documents together; until then each document's module carries the algorithms it calls.
- **Refused by name**, each the reason a call of the algorithm gives where it is written: a `<sce:while>` that states no
  `max-iter` (ADR 0169's `algorithm/while-unbounded` refuses it in the grammar's later step); a `<sce:foreach>` over
  anything but a byte string, or over a parameter that states no bound; a record or union local, a write of a map, a
  `<sce:call>` statement, a constant, a text appended as its bytes, a return of no value; an algorithm that calls
  itself; and a callee that is no algorithm (a codec, a host operation). A byte string or a text parameter that states
  no bound takes an argument of any bound until ADR 0169 D2.4 bounds every parameter. Observers call no algorithm.
  A record local and a walk over a list a parameter takes are written since 2026-12-08 (the amendment below).
- **What the lanes do not yet do.** No lane fails a pass past `max-iter`: the lanes run the loop on, so a model whose
  algorithm reaches `loop-passes` and a lane's run of it part there, which the replay reports. No lane's harness gives
  a deployed value or an input from a scenario (ADR 0115 D15's amendment).
- **The fixture.** `cantp.scxml`, `cantp_properties.scxml` and its two explorations under
  `sce-build/tests/fixtures/formal_properties`, judged by the formal-models gate: four guarantees hold within the
  exploration's bounds, and the variant built with `relay-every-request` breaks CANTP-1. The algorithms it calls
  (`cantp_pci_type.scxml`, `cantp_tester_present.scxml`, `cantp_flow_control.scxml`) hold a byte read, a walk over a
  byte string and a loop of a stated `max-iter`.

## Amended: D17's lists, maps and sets, a limit as a cutoff and an algorithm's records and lists as built (2026-12-08)

A consumer's machines (one holder per key, and a license with its seats, users and entitlements) were refused whole:
every table they keep is a map, a set or a list, they bound each by a name, and they ask algorithms that build a
record or walk a list. D17's forms for the three kinds are built for them, a named bound is cut by the build's limit,
and two items are built otherwise than D17 wrote them.

- **A list, a map and a set** are the sequences D17's table of kinds gives: a list its elements, a map its pairs
  `<<k, v>>` in the order their keys were first put, a set its keys in that order (`Held::List`, `Held::Map`,
  `Held::Set`). A `<data>` of one starts empty. Its predicate is `Values.tla`'s `IsList` and `Map.tla`'s `IsMap` and
  `IsSet` over its bound and its element's, key's and value's predicates, composed at every depth, and its type
  `Seq(T)`, `Seq(<<K, V>>)` or `Seq(K)`.
- **Read** by `len` (how many it holds), `has(c, k)` (`MapHas`, `SetHas`), `m[k]` (`MapGet`, which fails where the key
  is absent) and `xs[i]` (`Checked.tla`'s `ElementAt`, `out-of-range` outside the list). A list, a map or a set, and a
  value that holds one, is no operand of a comparison (ADR 0108 D2), which is named.
- **Written** by `<sce:append>` (`Checked.tla`'s `ListAppended`, `capacity-exceeded` where the list is full),
  `<sce:clear>`, `<sce:put>` (`MapPut`, `SetPut`) and `<sce:remove>` (`MapRemove`, `SetRemove`). A put with no
  `outcome` that finds its map full fails and ends the block; with an `outcome` it writes what it did to that
  `<data>`, a value of the standard enum, and raises nothing (ADR 0108 D4), as a remove does. A put with no `expr`
  into a map of lists, maps or sets puts the empty one (ADR 0108 D12, item 4). A list, a map or a set is assigned
  whole only from a place of exactly its kind.
- **A `<foreach>`** is `Effects.tla`'s `ForEach` over the sequence the loop began with: a `<data>`, a field of a
  record or of the event's data. The item (a map's value), the key (`sce:key`) and the index, a `uint32`, are names
  of the body alone, typed as every lane's judge types them (`forge::static_datamodel::loop_walk`).
- **A key is of the map's kind as it stands**, or a literal of it. A key that would have to be held to the kind where
  it is read (an integer of another width, a text of a longer bound) is refused by name: a key is compared with the
  keys held, and no lane's rule says what a key outside the kind compares as.
- **A bound a name carries is cut by the build's limit.** `sce-codegen --limit NAME=N model ...` builds the document
  with `N` where an element writes `[NAME=...]` (ADR 0050), in the document and in what it imports, and
  `_x.limits.NAME` reads the same number, so the model is of the machine as built with it. Each name an element took
  is written with its number among the bounds of the model's tables (`crate::limits::applied`), so a verdict that
  holds, holds within it and names it, as `--queue-slots` is named. D5's conditions for every size are not built.
- **The values an exploration names** for a list, a map and a set are their saved form (ADR 0108 D8): an array of
  the elements, an array of `[key, value]` pairs and an array of the keys, in order; a run's trace writes them so too
  (`behaviour::saved`).
- **An algorithm's record local** is the record its `<sce:set>` children build, each field in the schema's order and
  held to its kind, or the record a call answers; an assignment to a field of it keeps every other field. **A list a
  parameter takes** is the sequence of its argument's elements, of the bound it states or of any, and a
  `<sce:foreach>` over it is a fold over the list itself (`ApaFoldSeqLeft`), which needs no bound of its own since no
  statement of a body writes a parameter. This amends the list of 2026-12-07 above, which refused both.
- **Built otherwise than D17 wrote it.** D17 writes a statement at a nested target (ADR 0108 D12); as built, a
  statement that writes a list, a map or a set held inside another value is refused by name, and only a `<data>` is
  written. D17's second encoding holds none of the three: `--jani` refuses each by its kind.
- **A list of a lower count** (ADR 0086, section 15; written 2027-01-02, refused by name until then) is the same
  sequence, held between its two counts: the type invariant asks both, a value the exploration names with too few
  elements is refused as one with too many is, and a list stands in every place its type fits, its elements' bounds
  among them (`Held::stands_as`, the rule of `value_type::fits`), where a place took only a list of its own type
  before. No variable states a lower count (section 15, item 7), so a list a variable holds proves none, and the one
  statement that may ask for more than the place proves is a send (item 6): the model holds the count as the send
  runs (Checked.tla's `HoldsAtLeast`), and a list short of it fails `precondition`, the event not sent and
  `error.execution` raised, as each lane's `holds_at_least` does. A seam's parameter of a lower count stays refused: a
  call hands over a list variable, which proves none. The fixture's `tray.scxml` is judged under TLC to hold.
- **Refused by name**, each lifted by its own step: an append with
  `on-full`, `limit` or `outcome` (ADR 0157 D4); a put with no key, of a value into a set, or with no `expr` into a
  map of values that are no list, map or set; an `outcome` that names no `<data>` of the standard enum; a host
  action's argument and a seam's parameter or result that holds a list, a map or a set; a send whose id the machine
  generates inside a `<foreach>`; a `<sce:lift>` (ADR 0163 D15, lifted by the amendment below); and, in an
  algorithm's body, a list, a map or a set a local holds or the body returns, a walk's key, a union local and a
  `<sce:call>` statement.
- **What a consumer's machine still waits for**: a `<send>` to another machine or to a journal (D3's second item and
  D8), which this amendment does not lift.
- **Tests**, in `sce-build/src/formal/document_model.rs` unless named:
  `a_list_is_its_elements_appended_within_its_bound`, `a_map_is_its_entries_put_read_and_removed_by_key`,
  `a_put_says_what_it_did_where_an_outcome_names_a_variable`, `a_set_is_its_keys_and_a_foreach_walks_them`,
  `a_foreach_folds_its_body_over_the_list_it_began_with`,
  `a_list_and_a_map_are_read_by_index_and_by_a_walk_of_entries`,
  `a_statement_over_a_collection_with_no_form_is_refused_by_name`,
  `an_event_from_outside_carries_a_list_a_loop_walks`,
  `a_collection_the_exploration_names_is_its_saved_form_in_order`,
  `a_limit_the_build_gives_is_a_cutoff_a_verdict_names` and
  `a_document_hands_an_algorithm_a_record_and_a_list_it_keeps`; in `static_terms.rs`,
  `a_value_that_holds_a_list_a_map_or_a_set_is_not_compared` (replaced on 2026-12-09, below) and
  `a_key_is_one_of_the_kind_as_it_stands_or_is_named`;
  and in `algorithm_terms.rs`, `a_record_local_is_built_whole_and_written_by_field`,
  `a_list_a_parameter_takes_is_walked_by_a_fold_over_it` and
  `a_list_a_body_returns_is_refused_by_name_beside_the_ones_written`.

## Amended: a lift is a choice made as a turn opens (2026-12-08)

A consumer's machines read each text they are handed (a token, a request, an index of releases) by `<sce:lift>`, and
the lift alone refused each of them whole. Two devices of this record could carry it, and one stands.

- **The device that stands is the environment's choice.** A lift reads a text the model holds no reader of, so what
  the text reads as is given as every value from outside the machine is: chosen from a finite domain the exploration
  names, the device of an input, a value the deployment supplies and the turn's instant (ADR 0172 D6). It is ADR 0163
  D15's nondeterministic choice of a value of the variable's type or of a refusal, and D15's "As built, 2026-12-08"
  says what is built of it.
- **An algorithm's operator does not carry it.** An operator is written from a body the build holds, statement by
  statement (the amendment of 2026-12-07). A lift by a schema has no body: each lane's payload reader reads it. A lift
  through a text codec is a plan a walker reads (ADR 0163 D8). Neither is a body the model translates, and a text of
  its bound ranges over more values than a run enumerates. The build does walk a text codec's plan itself, to read
  the texts an exploration names before the search (ADR 0163 D15, "A violation through a lift"); the model still
  holds no reader. The step that replaces the choice is ADR 0163 D15's `Parse_C`, a function the model does not
  interpret, once it is written.
- **The choice is made as a turn opens**, not where the lift is written: a block is a function of the datamodel
  (`Effects.tla`), and `DocSample` is where the model chooses. It is held under a field of the model's own for each
  variable a lift writes (`Chosen::Lifted`, `_x_lift_<variable>`), no `<data>` of the document and no part of what a
  run's scenario states. Every lift into the variable through that turn reads it, which each verdict names as a
  bound beside the values and the refusals the exploration names.
- **The failure branch is the refusal variable.** A lift raises nothing (ADR 0087, section 2.1), so a refused text
  reaches no transition on `error.execution`; the model writes the refusal present and leaves the variable.
- **A run that takes a lift's choice is not judged** where TLC finds one that breaks a property: it is no scenario a
  lane replays, since no text is shown to read as the model chose. A lift takes none on a text the build knows the
  reading of, the text printed of a value the exploration names or one written to be refused, so a run through such
  a text is a scenario and its violation is judged; the verdict of any other names what was taken, the texts known
  and what the build writes no text of (ADR 0163 D15, "A violation through a lift"). Through a text codec the build
  prints and reads by the codec's plan, and knows besides the reading of each text the exploration names in an
  event's data or a deployment's value. The validation of a lane's recorded run
  compares the datamodel whole, and a lane's holds no field of the choice, so a recorded run of a document that
  lifts waits for its own step.
- **A document is read as its build reads it.** `model` and each judge take the build's `--limit`, and one function
  judges an argument against the bound of its parameter for the generator and for the model
  (`forge::expr::judge_bounded_argument`); a refusal that rests on a bound a name carries says the name and the
  option that moves it. `sce-build/tests/a_document_is_judged_alike_by_generate_and_by_model.rs` holds the two to one
  answer over a bundle of documents and over every fixture of the static data model.
- **The inputs that move a statechart are given to every command that reads one.** A judge reads a statechart
  through one function (`formal::document_model::read_document`), which reads it with the parser a build reads its
  own statechart with (`statechart_parser` of the crate root: the fragment path and the variant) and declares it
  the host surfaces every build declares (`HostDeclaration::declare`), so the events a call of a seam raises are
  the machine's in the model as in the code, named by the document or not. Before 2026-12-08 the function built a
  parser of its own that searched no directory and declared nothing. The flags of `generate` that move a verdict
  (`sce-build/tests/cli_check_generate_parity.rs`, `GENERATE_FLAGS`) are each decided for the model in the same
  file (`MODEL_FLAGS`), and a flag added to `generate` fails that file until it is decided:

  | Input | `generate`, `check` | `model`, `formal obligations` | `formal properties`, `paths` | `formal quantities` |
  |---|---|---|---|---|
  | `--limit` | flag | flag | flag | flag |
  | `--limits`, the build's limits file (ADR 0050) | flag | flag | flag | flag |
  | `--features` | flag | flag | the exploration's `<sce:machine features>` | the manifest's `features` |
  | `-I/--include-dir` | flag | flag, from 2026-12-08 | flag, from 2026-12-08 | flag, from 2026-12-08 |
  | `--host-processor` | flag | flag, from 2026-12-08 | flag, from 2026-12-08, and the exploration's `<sce:machine host-processors>` (ADR 0214, D2) | flag, from 2026-12-08 |
  | `--host-invoker` | flag | flag, from 2026-12-08 | flag, from 2026-12-08 | flag, from 2026-12-08 |
  | `--deploy` | flag | flag, from 2026-12-08 | flag, from 2026-12-08, for one machine; a judgement of a deployment names its own (ADR 0214, D6) | flag, from 2026-12-08 |
  | `--error-format` | flag | flag | flag | flag |

  An `<invoke>` of another type than `sce:seam` stays refused by name, declared or not: the declaration is read so
  the refusal is of the construct and never of the flag. A `<send>` of a host's type was refused the same way until
  ADR 0214 (D2): a `sce-static` document's `<send>` of a type the build declares its host serves is an output of the
  model by that processor, and one of a type no processor of the build serves is refused, naming the type. The
  command line's declaration and the exploration's are of one build and reach the statechart as one
  (`Reading`, `HostDeclaration::declare`), so a type either names is served. What moves a verdict of
  `generate` and is not the statechart's is left to the build, by its reason in `MODEL_FLAGS`: the lane and what a
  lane is given (`--language`, `--script-engine`, `--no-std`, `--platform-class`, `--extern`,
  `--go-module-prefix`, `--const-fold-budget`), the gates a build adds over the design (`--lint`, `--profile`,
  `--strict-unresolved`), and the instance of a generic document (`--type-arg`, `--bound-arg`,
  `--algorithm-arg`), which no statechart is. **The deployment that places a machine reaches its model
  from 2026-12-08** (`--deploy`): `read_document` applies the deployment's mutations of the model by the function
  the build applies them with (`apply_deploy_model_mutations`), after the same steps and with no partition named,
  so the model is of the machine `generate --deploy` renders. A document that declares no `sce:capacity` is then
  modelled at the capacity the deployment's scheduler gives its event queue
  (`scheduler.default_event_queue_capacity`) and not at the runtime's: a declared capacity, which a step that would
  pass violates, and which each text that names it names the deployment's. A document the deployment places no
  machine on is refused as `generate --deploy` refuses it, by the function the build's transport asks
  (`mesh::topology::find_machine_bindings`), and is not modelled as written; what else the transport refuses is the
  build's judgement and no judge's. `a_deployed_machine_is_modelled_at_the_capacity_it_is_generated_with` holds
  `generate` and `model` to one capacity, and the properties fixture `volley` is judged as written and under two
  deployments, one its volley fits and one it passes (`scripts/gates/formal-models.sh`). **What stands**: which
  part of a deployment is generated (`--partition`, `--target-machine`, `--transport-only`) is left to the build,
  and the model is of the machine in one session; and a record of a judgement and a suite of paths name their
  documents by digest and nothing the command line gives the build, so `--record` and `--recorded` are refused
  beside `--deploy`, and a suite chosen under a deployment is that build's alone. What a judge reads of a
  deployment of machines is its documents' to name and no flag's: a properties document and an exploration of a
  deployment (ADR 0214, D6 to D8) are judged over the product of its machines, which reads the deployment for the
  machine each member is and for what each sender's binding promises of a wire (`ordering:`, `receipt:`), and
  nothing else of it. Each member is read as its document writes it: a build places a statechart by its name or
  its `source:`, so two members of one document (`first` and `second` of `holders_desk.scxml`) are one machine to
  it, and `--deploy` beside the documents of a deployment is refused by name.
  **`--input-root` is no input of a model**, by decision and not as a gap. It is taken by the commands that head a
  unit with a source hash or compare one (`generate`, `orchestrate`, `verify` and the tables written with a header):
  it names the directory a document was written in to a run that reads a copy staged elsewhere, whose source hash is
  rooted there and, in `generate`, whose relative imports and whose hybrid invoke's candidates are read there
  (`SCXMLParser::with_candidate_roots`, ADR 0094). A copy is staged so that what `generate` writes beside its input
  stays out of the source tree. `check`, `model` and each judge write nothing beside a document and are given it
  where it was written, so none takes the flag, and the file of the table holds it to no verdict
  (`Reach::Emission`, by its probe). A document that exists only away from its imports has no `check` and no model;
  to give one of these commands the flag is to give it to `check` and to each judge together, with the flag decided a
  verdict's in that file, which is not built.
  `formal seams` reads the statecharts its manifest names for the premises no seam covers and for no model, by the
  parser a build reads its own statechart with, and takes `-I/--include-dir` (from 2026-12-08): a premise a spliced
  fragment holds is listed, and a statechart whose fragment no directory holds is a problem of the declaration. It is
  told no type a host serves, since a host-run `<invoke>` is a premise declared or not
  (`a_premise_a_spliced_fragment_holds_is_listed_where_the_build_searches_it` in `seams.rs`,
  `the_judge_of_seams_is_told_where_a_fragment_is_searched` in the file of the table).
  `the_commands_judge_a_document_alike_under_each_input_of_their_command_line` gives each input
  of the table to `check`, `model` and `formal obligations` and holds the three to one refusal.
- **Tests**: those ADR 0163 D15 names under "As built, 2026-12-08".

## Amended: an event step's data is one value (2026-12-09)

D17 had an event step say the data of the event it took as the object of its schema's fields, and a scenario's input
the same. An event whose data is one value (a `<send>` whose `<content>` is no record, docs/adr/0086 section 5.2)
has no schema of fields, and the model now carries the value (docs/adr/0214, D2 and order step 10). So `data` is one
value in the saved form: the object of a record's fields as before, or the value the model's type of the event's data
reads otherwise (an integer, past 32 bits the text of its digits; a boolean; a text; a byte string as the Latin-1
text of its bytes, each byte the character of that code point, as every lane's saved state writes it and the wire
carries it, docs/adr/0005 decision 2; the name of an enumeration's case). `null` is still none. The writer of
scenarios had written a byte string as the array of its bytes, the form the saved-state schema's description named,
which no lane writes; it writes the text, and a judge that reads a text of bytes reads its code points, which are the
bytes. Every lane's trace port says the data of an event
whose data the model gives a type as the JSON its delivery carried, which is the value as it is, so no writer changes;
the list of those events (`events_with_data`) names each event a document sends as one value, and so moves the
generated table of each document that sends one. The format keeps version 3: a run written before reads as it did, and
a reader of version 3 written before this refuses a run that says one value, as it refused an op it did not know (the
run trace's row in SCE_WIRE_CONTRACTS.md, as amended 2026-12-08).

## Amended: a log keeps only whether its expression fails (2026-12-09)

Decided by the main session under the owner's standing rule (the most long-term correct structure, textbook in its
foundations, cost ignored), at a consumer's report that a machine of its with 19 `<log>`s, each joining texts
(`'id=' + cfg.id + ' step: a'`, `'id=' + cfg.id + ' n=' + n`, `cfg` a record the deployment supplies), had its model
refused for that construct alone, a concatenation of texts having no form in D17's translation yet.

1. **What a `<log>` is in the model.** The SCXML recommendation leaves the form and the destination of a logged value
   to the processor, and a `<log>` changes no value of the datamodel and puts nothing on a queue. What every lane does
   that a run can observe is to compute the expression and, where that fails, raise `error.execution` on the internal
   queue and end the block (docs/SCE_ACCEPTED_SUBSET.md section 2.15). So the model keeps of a `<log>` exactly that: a
   step whose datamodel after it is the one before it, and whose one other outcome is `error.execution` where computing
   the expression can fail. The text is never formed; the model has no reader for it.
2. **A join of texts is its operands.** The text of a text is itself and the text of an integer its decimal digits
   (`forge::expr`'s `concat_operand`), neither of which fails, and no lane bounds a logged text: the C11 lowering joins
   into a buffer sized from its operands' bounds, and refuses at build a join whose operand has none. So a join fails
   exactly where an operand fails, and its model is its operands, each a join among them taken apart in turn, computed
   in the order every lane computes them, left to right (`static_terms::logged`, `Computation::Evaluated`, whose value is
   `UNIT`). A join of operands that cannot fail is `Unchanged`; one with a checked operation among them is `Computed`
   of the operations' answers in order, and raises `error.execution` at the first that fails.
3. **What is still refused, by name.** An operand a join does not carry (a boolean, a real, an optional value, a byte
   string, a record, a list), in the words every lowering refuses it by; an operand whose computation the model has no
   translation for (a function of texts, an input), as before. A join whose value a place reads (an `<assign>` to a
   text, a `<param>`, a comparison) is not a `<log>`'s and keeps D17's refusal until the join's form is written, which
   needs a text's decimal digits of either sign (Values.tla's `DecimalText` spells a natural number) and the bound of
   the place it lands in.
4. **A log of a marked value computes nothing.** Every lane writes a `<log>` that reads a field its schema marks
   (docs/adr/0109, Open question 9) as the mark's marker, the expression lowered being the marker's literal, so it never
   fails there; the model reads the same expression (`forge::sensitivity::logged_marker`), and its step is `Unchanged`.
   Held by `formal::document_model`'s `a_log_of_a_marked_value_computes_nothing`.
5. **Tests.** `formal::document_model`'s `a_log_that_joins_texts_is_computed_for_its_failures_alone` (a join of a
   record's field and a variable with texts is `Unchanged`, a join of checked operations, one in a nested join, is
   computed in order) and `a_log_that_joins_a_boolean_is_refused_by_what_it_joins`; `formal::properties`'s
   `a_machine_that_logs_joined_texts_has_its_model`, over the fixture `logged_joins.scxml`, which the formal-models
   gate also judges under TLC with its deployed record.

## Amended: an algorithm's constants, a record's text writes, identity and start (2026-12-09)

Decided by the main session under the owner's standing rule (the most long-term correct structure, textbook in its
foundations, cost ignored), at a consumer's report that four constructs the generator accepts on every lane refused the
models of its machines: a constant an algorithm declares, a record's text field read as the value written to another,
one record schema imported under two aliases, and a record `<data>` declared with no value. Each is modelled by the one
rule the lanes already read, so the model cannot hold a value no lane holds.

1. **An algorithm's constant** (`<sce:const>`) is the value `forge::const_fold` folds it to
   (`evaluate_scalar_init` for a scalar, `evaluate_fold` for a table), the one evaluator every backend and the
   Interpreter fold a constant by. It is written as a definition of its own before the algorithm's operator, typed as
   its kind (`Int` or `Bool`, a table `Seq` of its element), and the body reads it by that definition
   (`static_terms::Local`); a table is read by index as a list is (`ElementAt`, `out-of-range` outside it). No
   statement writes a constant, so none is a value of the body's state. An integer TLC cannot hold refuses TLC's run as
   a literal of the document does. Refused by name: a constant of a binary floating number, which has no form here as
   no value of its type has, and a fold the build refuses, in the build's words. This lifts "a constant" from the list
   of 2026-12-07 above.
2. **A write to a record's text field** (a `<sce:set>` of a record local, an `<sce:assign>` to `r.f`) is judged by
   `generator::judge_text_write`, the rule every lane's route judges it by: a string literal is the text it spells,
   the text field of a record its value, the present value of a record's `optional<string>` field, where a test proves
   it present, that value, and `null` the absent value of an optional field. Any other value is refused in the words
   the lanes refuse it by (`TEXT_WRITE_SOURCES`), and so is a text whose bound is past the field's. The model typed
   such a value as an expression before, which refuses a record's text field read as a value: a rule for the places
   an expression is read, not for a write the lanes judge by the field.
3. **A record is one kind by its schema's document**, never by the alias a document imports it under. The model's kind
   of a record (`Held::Record`) carries the identity of its schema's document, as the statechart's or the algorithm's
   scope reads it (`ScopedRecord::identity`), and two kinds of record are one where their identities and their fields
   agree, as every lane's judge holds a record by the document its `RecordId` is interned by. The data of an event
   carries its schema's identity. A record the model makes of its own (a lift's, a union case's within its predicate)
   is named by what it is. So a `list<record:Tag>` sent as a field the event's schema types `list<record:Grant>`,
   both aliases of one document, fits it, as it does on every lane. An enum and a union are one kind by their documents
   too, by the one rule every lane's judge and the model hold all three to (`value_type::same_declaration`): the
   model's kind of an enum (`Held::Enum`) carries the identity of its document, and its kind of a union
   (`Held::Union`) the identity of the union's document and of its tag enum's, each read as a record's is
   (`static_terms::enum_identity`, `union_identity`); a lane's judge reads an enum's document
   (`ScopedEnum::identity`, `ScopedEnum::is`) where it read its values alone before, as an enum is identified in
   `docs/SCE_ACCEPTED_SUBSET.md`. So an `enum:Kind` and a `list<union:Outcome>` sent as the fields the event's schema
   types `enum:Mark` and `list<union:Result>`, aliases of the same two documents, fit them, and an enum or a union of
   the same values another document declares is another kind.
4. **A record `<data>` with no value starts where every lane starts it.** `FieldStart::of` (`forge::model`) is the
   one rule of a field's start, which `SchemaField::start` reads, so the judge that refuses a field with no start
   (`static_datamodel::composed_record`), each lane's lowering that spells each start and the model read one rule. A
   record `<data>` with no `expr` is built from its `<sce:set>` children, none where every field starts without one
   (ADR 0087, "Decided while landing item 8", decision 10): a field of one entry is given by its `<sce:set>`, a
   composed one starts absent where it is optional and empty where it is a list of no lower count, a map or a set,
   each read from the field's type in the statechart's scope and not from the model's kind of it. A field with no
   start is refused, as the judge refuses it.
5. **Tests.** `formal::algorithm_terms`'s `an_algorithms_constants_are_the_values_the_build_folds` and
   `a_record_locals_text_field_is_written_from_a_text_field_and_a_literal`; `formal::document_model`'s
   `a_record_is_one_kind_by_its_document_whatever_alias_names_it`; `formal::properties`'s
   `a_machine_that_holds_constants_text_fields_and_one_schema_twice_has_its_model`, over the fixture
   `held_values.scxml` and the documents it imports, which the formal-models gate also judges under TLC. For an enum
   and a union: `formal::document_model`'s
   `an_enum_and_a_union_are_one_kind_by_their_document_whatever_alias_names_them`, `forge::value_type`'s
   `an_enum_is_its_document_whatever_alias_names_it`, `forge::static_datamodel`'s
   `a_returned_list_fits_by_the_document_its_element_names`, and `formal::properties`'s
   `an_enum_and_a_union_sent_under_other_aliases_of_their_documents_have_their_model`, over the fixture
   `aliased_kinds.scxml`, which the gate also judges under TLC.

## Amended: D17's texts joined, ordered and tested (2026-12-09)

A consumer's machines were refused at fifty joins of texts (a claim's key built of a word and the ids it names, a
refusal's name built of a word and the state an answer reports), and its algorithms at the two text functions they
read: `matches` of an id's shape and of a code's, and `<` between two texts (an order of versions, and a prefix test
written as two comparisons). Each has one meaning on every lane that builds it, and D17's form of a text, its code
points, holds that meaning exactly, so the model computes each.

- **A join** `a + b` of a text with a text or an integer is the text of the first followed by that of the second
  (`\o`), an integer read as its decimal digits after a minus sign below zero (Values.tla's `IntegerText`), as every
  lane spells it. The operands a join takes are the lanes' own (`forge::expr`'s `concat_operand`): every other
  operand, a boolean, a real, an optional value, a byte string, a list, a record or a buffer, is refused by the same
  name. A chain `a + b + c` is one join of its operands in order, and a join of literals alone is the literal it
  spells. A join never fails where it is computed; where it is stored it is held to the place's bound and fails
  `capacity-exceeded` past it (`StoreText`), as every lane fails it.
- **The texts a run reaches are finitely many.** The model computes each text exactly, in the state it is computed
  in, and abstracts no operand: a text a place keeps is held within the place's bound, and every text a run starts
  from is one of finitely many, a literal, a value an exploration names (ADR 0172), a text a lift reads (ADR 0163
  D15) or the text of an integer of a width. The product of the values the operands may take is what the checker's
  search enumerates, restricted to what a run reaches, so no domain is written beside it.
- **The order of two texts** (`<`, `<=`, `>`, `>=`) is ADR 0151 D2's: by code point, the first that differs deciding
  and a text before every text it begins (Values.tla's `TextOrder`), which is the order of their UTF-8 bytes every
  lane compares by (`Compare.tla`'s `CmpText`). An optional text is ordered by no lane and stays refused, and so is a
  text ordered against a value that is no text.
- **`matches(t, r)` and `search(t, r)`** are read by the automaton the build compiles `r` into (ADR 0149 D2):
  `sce-rust-regexp`'s Thompson automaton over code points with each class expanded from the pinned Unicode data into
  ranges of code points (`Compiled::expanded`), the construction every lane's walk is built from. The model prints its
  states, the ranges each reads, the state each goes on to and the states each reaches reading nothing, and
  Values.tla's `RegexpTest` simulates it over the text's code points (ADR 0149 D3), so the language the model tests is
  the lanes' by construction. A regular expression the build refuses is refused where it is written, as every lane
  refuses it.
- **A generated id stays apart from every text a document computes.** Item 4 of the amendment for delayed sends spells
  an id by a prefix no literal begins with. A join builds texts no literal is, so a document that joins a text that is
  no literal has the prefix hold a code point no literal holds: the prefix as before where one of its own code points
  is in no literal, and that prefix with the least such printable code point after it otherwise, never a digit or a
  minus sign. No text joined of literals, integers' texts and texts so joined holds that code point, so none is an
  id. A document that joins no such text keeps the prefix it had.
- **What stays refused.** The order of byte strings, the normal forms of a text and their tests (`nfc`, `nfkc`,
  `is_nfc`, `is_nfkc`, `is_stabilized`; read since the amendment below), and a member of a text. An id is data
  independent only where it is copied and compared for equality (item 4); a document that joins, orders, tests or
  measures a text an id was copied into leaves that condition, which the model does not yet check, as it did not for
  `len` before.

## Amended: D17's normal forms of a text (2026-12-09)

A consumer's machine was refused at the stability test and the NFKC of a password an event hands it, and its algorithm
that judges a new password at the same test of its parameter. Each of `nfc`, `nfkc`, `is_nfc`, `is_nfkc` and
`is_stabilized` has one meaning, the Rust lane's, which alone serves them (ADR 0188, D5), over the pinned Unicode data.
The model does not compute them itself: a normaliser written again in TLA+ would be a second implementation of UAX #15
whose agreement with the lane's nothing checks.

- **The build computes, the model reads.** The build computes each form with the function of `sce-rust-regexp` a Rust
  machine calls (`forge::normal_form`'s `NormalForm::of`: the same crate, the same pinned data), over every text the
  form can be applied to. The module holds, for each form the document or an algorithm it calls applies, a table: a
  function from those texts and the empty text to what the form answers of each (`DocTextForm_nfkc`, of type
  `Seq(Int) -> Seq(Int)`; a test's `Seq(Int) -> Bool`), defined before the algorithms, and an application reads it
  (`DocTextForm_nfkc[t]`). It is the principle the automaton of a regular expression follows (the amendment above):
  the lanes' meaning is the build's, printed, and never restated. A form of a literal is folded where it is written, as
  a join of literals is.
- **The texts a form is applied to are found, and a superset of those a run reaches.** The build reads, with no regard
  to order, where each operand's value can come from (`formal/text_forms.rs`): a literal; a join, each text of every
  part after each text of the part before it; either side of a choice; a text held to a bound, those within it; a
  normal form, its answer of each; a place of the document, each value every write of it computes (its `expr` or
  `<sce:set>` where it is declared and each `<assign>` to it or to a record around it), each value an exploration
  names for a place the deployment supplies or for the variable a `<sce:lift>` reads into, and each value a lift
  through a text codec reads a text the exploration names as (ADR 0163, D15); a field of an event's data, each value
  an exploration names for an event from outside, each value a send of the document to its own queues gives it (in a
  product, and from a child, the amendment below), and the empty text the data of another event is read as; a
  parameter of an algorithm, the texts of the argument each call hands it, read where the call is; and a local of
  one, each value its body writes it in the same call. A run applies a table only
  inside its domain, and one that left it would stop TLC with an error rather than answer, so the checker that reads
  the table checks the reading too.
- **What is refused, by why, where the form is written.** A source the build holds no finite set of: a place the host
  gives as an input, the journal holds, whoever opens the machine gives, a lift the model holds no choice for or a
  statement other than an `<assign>` and a lift writes, or an `<invoke>` writes an id into; the refusal a lift writes;
  the data of an event another session sends where the model reads no document of the sender (a member of a
  product, a child, a parent: the amendment below), a call of a seam answers, or the platform gives (`done.`,
  `error.`); a variable a walk binds; a value an algorithm answers; a value written from a value read from itself;
  and the text of an integer that is no literal. And a set of more than 4096 texts (`TEXTS_HELD`), a cutoff by its
  name rather than a table no checker reads in time.
- **A generated id stays apart from every answer.** Each text a table answers is a text the machine may hold, which
  no id it generates may begin as (item 4 of the amendment for delayed sends).

## Amended: a peer's event data and a value that holds a list, as a consumer's census read them (2026-12-09)

A consumer's census of what keeps its machines from a model (taken at `330b5ce0833`) named two gaps of D17 that the
translation of a send out of the session (ADR 0214) does not close. Each is decided here under the owner's standing
rule (the most long-term correct structure, textbook in its foundations, cost ignored).

- **A peer's event carries the data the receiver's own import of its schema declares, at every depth.** The census
  found every read of the data of some events a machine follows or is answered with refused, 28 in four machines (for
  one, `_event.data.version` and `_event.data.terms` of `policy.terms`). Each such event's schema imports an enum
  the receiving document does not import under the schema's name for it (a fact's `change`, an answer's
  `refusal`). The model read the schema's fields as the receiving document names them, its own name for each enum and
  record (docs/adr/0054), in the scope of the schema's imports, which holds none of those names; so the event's data
  was unheld and each read of it refused. The fields are now read from the record the document imports, type and
  scope together, at every depth: a list of records of a schema the receiver does not import, each holding an enum it
  does not import, is held as the schemas write it. That record is the source ADR 0214 D6 names for a wire, the
  receiver's own import of the event's schema, so a peer's event judged alone (ADR 0214, D3) and over a product (D6)
  carries one data. No translation is added: the fix landed after the census was taken, and
  `a_peer_s_event_is_read_by_the_schema_the_receiver_imports` holds it over a member's event of a product.
- **A value that holds a list, a map or a set is compared as the value it is.** The language admits one comparison
  of a composed value (a list, a record, a union, or an optional value of one): an optional value tested against
  `null` (docs/adr/0086, section 6.1; docs/adr/0055). The model refused every comparison that had a value holding a
  list, a map or a set on a side, reading ADR 0108 D2's "two maps are not compared, as two lists are not" of the model
  too, and so refused `device_file === null` of an `optional<record:DeviceFile>` whose schema holds a
  `list<string[32]>[32]`. Decided:
  - A test against `null` asks whether the other side is present (`IsPresent`) and reads nothing of what it holds,
    whatever that is.
  - Equality and inequality of two values that hold a list, a map or a set are the equality of the two values as the
    model holds them (`=`, `#`), every kind they may hold having one form. A list is the sequence of its elements
    within its bound. A map and a set are the sequence of their entries in the order their keys were first put (D17's
    table of values), the order a walk, the saved form and a snapshot read on every lane (ADR 0108, D2): that order
    is part of the value, so two are equal exactly when they hold equal entries in one order. No document writes such
    a comparison today, since the language refuses it (ADR 0108, D11); the model translates it as it is, so that a
    later admission of one is not translated otherwise.
  - What the lanes mean by it, read from their code on 2026-12-09: the one equality of two maps a lane defines is the
    Rust runtime's (`BoundedMap` and `BoundedSet`, `backends/rust/portable-bytes/src/map.rs`, what a host compares
    two snapshots by): equal entries in one order, whatever their seeds and storage, which is the model's `=`. The
    Interpreter (an array of entries) and C11 (`sce_map_t`) hold maps and define no equality of two, and the other
    lanes hold none yet (ADR 0108, D10). No two lanes disagree. A map walked in the order of a comparison (ADR 0207)
    has no form in the model and is refused where it is declared.
  - An order of a value that holds a list, a map or a set stays refused.
- **Tests**: in `sce-build/src/formal/static_terms.rs`, `a_value_that_holds_a_list_is_compared_as_the_sequence_it_is`
  and `a_value_that_holds_a_map_or_a_set_is_compared_as_its_entries_in_order`, which replace
  `a_value_that_holds_a_list_a_map_or_a_set_is_not_compared`; in `sce-build/src/formal/document_model.rs`,
  `an_optional_record_that_holds_a_list_is_tested_against_null` and
  `a_peer_s_event_is_read_by_the_schema_the_receiver_imports`.

## Amended: D17's normal forms of a text in a product (2026-12-09)

The same consumer's machine that keeps accounts normalises a password it is handed in an event another member of its
product sends it (ADR 0214, D6). Judged alone, the machine holds no document of the sender, and the amendment above
refuses that data by name. In the product it holds every member's document, and the document of each child a member's
model composes (ADR 0214, the amendment of 2026-12-09, S20), so the texts are known the way a member's own are.

- **The parties.** The documents whose sends can reach a machine's model are its parties: each member of the product,
  a family of sessions being one party, since its sessions run one document (ADR 0214, the amendment of 2026-12-09,
  S1 and S5), and after each member each child its model composes, in pre-order over the tree of invocations (S20).
  A machine judged alone whose model composes children is the first of such a list, its children after it. Each
  party is first written alone with no event from outside given, as a member's sends already were
  (`properties::written_with_nothing_given`, which `deployment::sends_of` reads too); what that writing gathers for
  the tables, with the values its exploration names for the events its environment still gives it, is the party as
  the tables read it (`text_forms::Party`). A child is given nothing from outside (S21), so what its writing gathers
  is the whole of it.
- **What a party receives is what its senders can send.** Each party holds the sends of other parties whose events
  come to it, by the party and the way the send goes (`text_forms::Sender`, `text_forms::SentTo`). A member takes
  each send of another member to `#R` by the SCXML Event I/O Processor where `R` is the member, each send to an
  instance of it where it is an open machine the product holds as a family of instances (S17, S18), each change
  another member makes in a causal group whose view it is of (D6), and each fact a member says into a journal it
  follows (D5). A child takes each send of its parent to `#_<id>`, and a parent each send of a child it starts to
  `#_parent`. The finite set of texts a party reads from the data of an event is the union, over each such send of
  the event, of the texts that send's value for the field can be, read in the sender's document with the sender's
  own sources: its literals, the values its exploration names for an event from outside it and for a place the
  deployment supplies it, its lifts, its joins, and the data of an event another party sends it, read the same way.
  The function is the one that reads the receiver's own operands (`formal/text_forms.rs`'s `Reader`, its scope
  naming the party a place or an event is read in); no second reading is written for a product or a child.
- **A send to the session's own queues is the session's.** A send out of the session gives the data of its event
  only to the party it goes to; one to no target, to `#_internal` or to the session named by its id gives it to the
  session itself, and a fact said into the journal both.
- **Refused only where a sender's texts are not finite.** The data of an event another party sends is no longer
  refused where the parties are read. A sender's source the build holds no finite set of is refused by the same
  names, after the place or the event "of" the party that holds it ("of the member `gate`", "of the child `kid`
  of the member `gate`"); a text two parties make of what each sends the other is a value read from
  itself, refused where the reading comes back to an event it is still reading; and the data a party sends whose
  document has no model when written with nothing given is refused by name where it would be read.
- **A party and its sender hold the event's data by one schema.** Each party reads the data of an event by its own
  import of the event's schema, and the value it takes is the one its sender made by the sender's. Two members that
  hold it by different schemas are refused by name where one sends the other (`deployment::held_apart`); a child and
  its parent are refused the same way, by the same comparison (`properties::held_apart`), where the parent sends the
  child the event (S23) and where the child sends it `#_parent` (S24): "the child `kid` (...) sends the machine
  `m` the event `e`, whose data the two hold by different schemas". So a field the tables read of a sender's value
  is the field the receiver reads.
- **A send of one value is recorded for no table.** A `<content>` that is no record carries one value (ADR 0214, D2),
  and its event has no schema: one that has is refused that form. A `sce-static` document reads `_event.data` only
  through the schema an import declares for the transition's event, so a read of the data of such an event is
  refused where the document is read ("no payload is in scope"), and no model reads it. The tables are asked only of
  what a model reads, so they keep no record of such a send; were the data of one value ever read, the send would
  be recorded with its value whole, as a field is.
- **A generated id stays apart from every text of the parties.** A text one party holds can come to another over a
  wire, off a journal, in a change of a group or between a session and its child, so each party's ids stay apart from
  every text a party may hold and from every answer of a party's table, and a join of a text that is no literal in
  any party keeps them apart as one in the document's own does (item 4 of the amendment for delayed sends).
- **Joins, orders and regular tests need no such set.** The amendment for texts joined, ordered and tested computes
  each on the value the model holds, of every text, so the parties change nothing of theirs but the ids above.
- **Tests**: in `sce-build/src/formal/text_forms.rs`,
  `the_data_a_member_sends_another_is_each_text_the_sender_s_sends_give`,
  `each_way_a_send_goes_gives_its_data_to_the_party_it_reaches`,
  `texts_two_members_make_of_each_other_s_are_refused_by_why` and
  `a_sender_whose_document_has_no_model_is_refused_by_name`; in `properties/children.rs`,
  `the_parties_of_a_machine_hold_each_child_after_it_with_the_sends_between_them`; in `properties/deployment.rs`,
  `a_member_normalises_the_texts_another_member_sends_it`, over the fixture `names_deploy.yaml`,
  `a_member_normalises_the_texts_another_sends_an_instance_of_it`, over the same with the keeper an open machine,
  `a_member_normalises_the_texts_of_the_changes_another_makes_in_its_group`, over `names_group_deploy.yaml`, and
  `a_member_normalises_the_texts_of_the_facts_of_a_journal_it_follows`, over `names_journal_deploy.yaml`; in
  `properties.rs`, `a_machine_normalises_the_texts_its_child_sends_it`, over the fixture `names_parent.scxml`, and
  `a_child_and_its_parent_that_hold_an_event_by_different_schemas_are_refused`, over `names_apart.scxml`; and in
  `document_model.rs`, `the_data_of_an_event_sent_as_one_value_is_read_by_no_expression`.

## Amended: a walk over a byte string is a fold over its value (2026-12-15)

A downstream census found a machine whose algorithm walks a byte string parameter of a protocol's bound (a request of
4095 bytes, a bulk message of 262140) not judged: TLC ended 255 with its stack spent ("an incorrect recursive function
definition"), though the value the exploration gave was two bytes long, and the same bounds with no call of the
algorithm were judged. "D17's byte strings, values given and algorithms as built" wrote such a walk as a fold of as
many passes as the string's bound, each pass past the value's last byte doing nothing, and TLC evaluates that fold
(`Repeat`) by Apalache.tla's recursive definition, a level of its Java stack for each pass.

1. **A walk over a byte string is a fold over the bytes its value holds** when the walk starts (Values.tla's
   `FoldSeqLeftStrict`), as a walk over a list or a map has been since 2026-12-08: its passes are the value's bytes,
   as every lane's walk takes them, so the model's evaluation is as deep as the value is long. The bound of the
   string's type stays what a static bound of the walk reads (ADR 0169 D2.5, a `<sce:foreach>` over `x` costing
   `|x| * (1 + body)` with `|x|` at most the bound of `x`); only the model's evaluation walks the value.
2. **TLC folds the semantics by loops** (ADR 0179, "Amended 2026-12-15: TLC folds by the judge's loops"), so a value
   of a protocol's bound, 262140 bytes, is judged too, where Apalache.tla's recursion could not walk it however TLC's
   stack were sized.
3. **The fixture.** `blob_holder.scxml` and its documents under `sce-build/tests/fixtures/formal_properties`, a
   payload of two bytes of each bound, which formal-models judges and formal-parse reads.

## Sources

Abadi and Lamport 1991 (refinement mappings) and 1995 (conjoining specifications); Lamport 2002 (*Specifying
Systems*); Pnueli, Siegel and Singerman 1998; Hawblitzel et al., SOSP 2015; Fischer, Lynch and Paterson 1985; Hoare
1969; and ADR 0115's checks of them, which this record relies on as ADR 0115 does. **Not checked against their texts
for this record, and to be checked before a step relies on them:** Necula, PLDI 2000 (translation validation for an
optimising compiler); Wolper 1986 (data independence); Lazić, Newcomb and Roscoe 2003 (its thresholds); Ip and Dill
1996 (symmetry); Emerson and Kahlon 2000 (cutoffs); Flanagan and Leino 2001 (Houdini); Clarke, Kroening and Lerda 2004
(CBMC); Knuth, "Semantics of context-free languages", Mathematical Systems Theory 2, 1968; Futamura, "Partial evaluation of computation process", 1971, and Jones, Gomard and Sestoft, *Partial Evaluation and Automatic Program Generation*, 1993 (the flat module); Biere, Cimatti, Clarke and
Zhu, TACAS 1999, and Kroening and Strichman, VMCAI 2003 (the completeness threshold of a bounded search); Beyer,
Dangl, Dietsch, Heizmann and Stahlbauer, FSE 2015, and Beyer et al., "Verification witnesses", TOSEM 2022 (the
validation of a violation witness); the Kani documentation; what FoundationDB and TigerBeetle publish of their deterministic simulation
testing; DO-178C, DO-330, ISO 26262-8 and IEC 61508-3, which were not read for this record.
