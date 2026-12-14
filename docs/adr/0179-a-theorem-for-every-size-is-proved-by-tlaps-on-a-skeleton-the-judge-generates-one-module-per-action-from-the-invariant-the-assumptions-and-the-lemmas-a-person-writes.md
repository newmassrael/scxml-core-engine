# ADR 0179 — A theorem for every size is proved by TLAPS on a skeleton the judge generates, one module per action, from the invariant, the assumptions and the lemmas a person writes

- Status: Accepted (2026-12-02, by the owner): "비용무시하고 가장장기적으로 올바르고, 학술적으로 교과서적이고, 궁극적인
  구조로 설계하고 R5까지 진행해" (cost ignored, the most long-term correct structure, textbook in its academic
  foundations, the ultimate structure: design it and carry it through R5). R5 of the request below is this record.
- Date: 2026-12-02
- Requested by: a downstream consumer, 2026-12-02, R5: when the judge generates TLAPS skeletons, take as input what the
  consumer measured proving its transport (52 modules, 9,224 obligations): a file of thousands of obligations stalls
  tlapm's preprocessing for over an hour at 5 GB of memory; one module per action, six at a time, proves the same in 14
  minutes; every step needs `TypeOK` among its definitions; a refinement mapping written as overlapping `CASE` arms
  does not discharge where an `IF` chain does; `UNCHANGED` is best a flat tuple of variables; a multi-line `/\` or
  `\/` list whose bullets are not aligned parses, silently, as another formula.
- Amends, each in the landing that moves it (each amended document gains an "Amended by: ADR 0179" line there):
  - ADR 0156 D9: its TLAPS half ("TLAPS proves a theorem for every size where `docs/formal/README.md` says it is worth its
    upkeep, first the follower; a proof is refused with an `OMITTED` step or an axiom") is built by this record;
  - ADR 0146, the formal judge, D4 (a runner per tool): the TLAPS runner;
  - ADR 0115 D3 (level 3, a theorem for every size) and `docs/formal/README.md` (what is built);
  - ADR 0169 D6: a TLAPS obligation is discharged under its content-addressed cache.
- Related: ADR 0114 (the follower, the first theorem), ADR 0115 D11 (what a check says is changed alone), ADR 0156 D4,
  D6 and D9, ADR 0169 (obligations, the discharge cache, the one point that judges).
- Amended 2026-12-02 by the owner, recorded by the main session: tlapm is pinned by its source, the commit
  `8759f9cb99d3b52d2ba8b7b904b9fd73438f5de0` of `tlaplus/tlapm` and the digest of its archive, with every input of
  its build pinned beside it, since the release 1.5.0 cannot parse `Apalache.tla` ("Amended 2026-12-02: tlapm is
  pinned by its source"). It amends ADR 0156 D13 (TLAPS's row) and ADR 0146 D3 (how TLAPS is pinned and installed).
- Amended 2026-12-04 by the main session under the owner's standing rule (the most long-term correct structure,
  textbook in its foundations, cost ignored), in building ADR 0156 D4 before order step 5: a theorem of a generated
  model is a theorem of its flat module, whose assumptions module is generated ("Amended 2026-12-04: a generated
  model's theorem is of its flat module"), and the risk of the folds in that module's closure is an open question.
- Amended 2026-12-06 in building order step 5, under the owner's standing rule: a generated model's theorem rests on the
  subset its Houdini entry records, at that entry's constants, first `Door`'s ("Amended 2026-12-06: a theorem rests on
  Houdini's record"); and tlapm is built with no make variable of the installer's caller ("Amended 2026-12-02: tlapm is
  pinned by its source", "How it is built").
- Amended 2026-12-06 in building order step 5, under the owner's standing rule: tlapm stops on `Apalache.tla` and on
  any operator declared `RECURSIVE`, so no module a theorem reads holds either, and the semantics reads its two folds
  through a module the judge writes in one text for the checkers and one for tlapm, in core TLA+ and by functions
  defined by recursion, the two held to one fold by a model of TLC and the equations of each proved by tlapm ("Amended
  2026-12-06: the proof side reads core TLA+"). It amends ADR 0156's "Amended: D9 as built" (a Houdini entry gives a
  bound in place of `AnyState`) and ADR 0146 D4 (each runner stages the semantics as its tool reads it).
- Amended 2026-12-07 in building order step 5, under the owner's standing rule: tlapm writes out every `LET` of every
  definition a module reads before a back end runs, hidden ones too, so a chain of stages each read twice costs memory
  exponential in its depth; each stage of a flat module's chains is an operator of its own, and a proof opens each by a
  lemma of the skeleton's base ("Amended 2026-12-07: a stage of a chain is an operator of its own"). Changing tlapm is
  the owner's call, recorded there as an open question.
- Amended by: ADR 0221 (2026-12-10): a part of the invariant may range over a set, proved at a new element of it
  (D2's cells), the type invariant may be declared by its parts, a cell for each (D2, D3), the invariant's definition
  is held to the conjunction the entry reads before tlapm runs (D4), and a theorem may declare a bound of z3's work,
  printed into every module of its skeleton (D3).
- Amended 2026-12-11 in carrying order step 5 onto the judges of ADRs 0217, 0220 and 0221, under the owner's
  standing rule: the strict folds fold through `Iteration`, which gains `SeqOf`, so `Values` reads no operator of
  `Apalache.tla`; a line of an obligation not proved names every back end tried and a record keeps none of it; the
  types of a record are the parts of the type invariant; and a Houdini bound is recorded with the obligations
  ("Amended 2026-12-11: step 5 on the judges of ADRs 0217, 0220 and 0221"). It amends ADR 0115 (the strict folds),
  ADR 0217 (what a line of an obligation not proved names) and ADR 0221 D2 (a theorem on a Houdini record).
- Amended 2026-12-14 under the owner's standing rule, after the formal-theorems gate turned red on main: a theorem
  written and never proved whole is owed, read by SANY and proved by no run unless named, `EventJournalProof` and
  `DoorFlatProof` the first, and each run of tlapm is told as it starts and ends ("Amended 2026-12-14: a theorem
  written and never proved is owed"). It amends ADR 0146 D4 (the TLAPS runner).
- Amended 2026-12-15 after a walk over a byte string of a protocol's bound spent TLC's stack: TLC folds
  `ApaFoldSeqLeft` and `Repeat` by the judge's loops, which it loads as overrides ("Amended 2026-12-15: TLC folds by
  the judge's loops").

## Context

ADR 0156 approved TLAPS (D13) and pinned it (1.5.0, `sce-build/src/formal/toolchain.json`). Nothing runs it: there is
no runner, no manifest entry, and no theorem. Its first theorem is decided (the follower of ADR 0114), and its
discipline is decided (no `OMITTED`, no axiom). What is not decided is the shape of a proof the judge can keep: who
writes which part, how a proof is split so that the prover finishes, and what the judge counts.

The first consumer wrote such proofs by hand and measured what makes them finish. Its proofs have one shape throughout,
which is the textbook's (below): an inductive invariant written as a conjunction of named parts, the next-state
relation a disjunction of actions, one theorem per action that the action keeps the invariant, proved part by part, and
a top module that assembles them. Almost all of the text of those 52 modules is that structure repeated, and what a
person had to think of is the invariant, the constants' assumptions and a few lemmas per action.

## The textbook structure

- **An invariant is proved by induction over steps** (the rule INV1 of TLA; Lamport, *The Temporal Logic of Actions*,
  TOPLAS 1994; *Specifying Systems*, 2002): `Init => Inv`, `Inv /\ [Next]_vars => Inv'`, and `Inv => P` give
  `Spec => []P`. No procedure finds `Inv` in general (ADR 0156 D14); checking a given `Inv` is mechanical.
- **A refinement is proved by a step simulation** under a refinement mapping (Abadi and Lamport 1991): with an
  invariant `RefInv`, `Init => P!Init` under the mapping, and each step a step of the promise or a stuttering step of
  its mapped state; `Spec => P!Spec` follows for safety, and liveness by the promise's fairness under the mapping.
- **A proof is a tree whose leaves a back end discharges** (Chaudhuri, Doligez, Lamport and Merz, *Verifying Safety
  Properties with the TLA+ Proof System*, IJCAR 2010; Cousineau et al., *TLA+ Proofs*, FM 2012): the hierarchical
  proof language splits a goal into steps, and each leaf is sent to SMT, Zenon or Isabelle. Splitting the step goal of
  induction by the disjuncts of `Next` and the conjuncts of `Inv` is the standard decomposition, each cell one
  obligation small enough for a back end, and the whole correct exactly when every cell is.
- **The structure of a proof can be generated, its insight cannot.** A proof skeleton follows from the shape of
  `Next` and `Inv`; the invariant, the assumptions and the lemmas that close a cell a back end cannot are the person's
  (ADR 0156 D1: "what a person writes is ... for the few theorems that need one, an inductive invariant"). A cell that
  does not discharge is where the person looks, and the counterexample to induction Apalache gives for it (ADR 0156 D9)
  is what the person reads.
- **A proof checker is trusted because it is small and its output is checked**, not its user (ADR 0169 D8): a proof
  that omits a step or adds an axiom proves nothing, and the judge refuses it before it runs.

## Decision

### D1. What a person writes, and what is generated

| Part | Who | Where |
|---|---|---|
| the specification (`Init`, `Next`, `vars`, `Spec`) | the person, or the model generator (ADR 0115 D7) | the model module |
| `TypeOK` | the person, or the generator (ADR 0156 D4 for a generated model) | the model module |
| the invariant: named parts `C1 .. Cn` and `Inv == TypeOK /\ C1 /\ .. /\ Cn` | the person, or ADR 0156 D9's Houdini over D4's candidates | the model module or an invariant module |
| the assumptions on the constants (`ASSUME`), their types | the person | one assumptions module |
| lemmas, and which lemma closes which cell | the person | lemma modules, and the theorem's hints in the manifest (D3) |
| the refinement mapping and `RefInv` | the person (ADR 0156 D6 for a document: the generator writes the mapping) | the model module |
| every theorem statement, its case split, every leaf's default proof, the assembly | **generated** | the skeleton (D2), a build output (ADR 0097) |

- The skeleton is generated from the manifest entry (D3) and the modules it names. It is never edited: a cell that
  needs more than its default proof is given a lemma and a hint, and the skeleton is generated again.
- A generated model's theorem needs no person but for the invariant where Houdini's subset does not imply the
  property, and the lemmas where a cell does not discharge.

### D2. The skeleton

For a theorem whose specification's `Next` is declared as the disjunction of actions `A1(p..) .. Am(p..)` and whose
invariant is `Inv == TypeOK /\ C1 /\ .. /\ Cn`:

- **An assumptions base module**, `<M>ProofBase`, that `EXTENDS` the model, `TLAPS` and the person's assumptions and
  lemma modules, and nothing else.
- **One module per action** `<M>ProofStep<A>`, with one theorem
  `THEOREM Step<A> == ASSUME Inv, NEW p1 \in S1, .., A(p1, ..) PROVE Inv'`, whose proof opens with
  `USE <assumptions> DEF TypeOK, Inv` and the hints the manifest gives for `A`, proves `TypeOK'` and each `Ci'` as a step
  of its own whose default leaf is `BY DEF A, Ci, TypeOK` with the hints for the cell `(A, Ci)`, and ends `QED BY ..
  DEF Inv`. One module per action is what lets each be checked by its own tlapm process in bounded memory and in
  parallel (the consumer's measurement: one file of thousands of obligations did not finish its preprocessing in an
  hour; one per action did, all of them in 14 minutes six at a time).
- **For a refinement, one module per action** `<M>RefStep<A>`: `RefInv` kept, and the step a step of the promise
  under the mapping or a stuttering step of the mapped state (`[P!Next]_P!vars`), each with the same discipline.
- **A top module** `<M>Proof`, which `EXTENDS` every step module and proves `InitInv == Init => Inv` part by part,
  `StepInv == Inv /\ [Next]_vars => Inv'` by the case split of `Next` into the actions' theorems (`BY .. DEF Next`,
  which tlapm checks, so a declared action list that is not `Next` fails this step and never proves anything), the
  stuttering case by `UNCHANGED vars`, `InvImplies == Inv => P` for each property the entry names, and `Spec => []P`
  by the rule `PTL`. For a refinement, `Spec => P!Spec` from `InitRef` and `StepRef`.
- **The printer has one form for each construct**, which the consumer measured as the forms that discharge and parse
  as written: a mapping as a chain of `IF .. THEN .. ELSE`, never `CASE` arms that may overlap; `UNCHANGED` as a flat
  tuple of variables; every multi-line `/\` and `\/` list printed with its bullets aligned by one function, and a
  test that parses each printed form with SANY and compares the tree read with the tree meant.

### D3. The manifest entry

A theorem is an entry `theorems` of the models manifest (`docs/formal/models.json`, and any repository's manifest of
ADR 0146 D7), beside `inductive`:

- `module`, `spec`, `invariant` (its name and its parts in order), `type_invariant`;
- `actions`: each action's name and its parameters with their sets, in the order of `Next`;
- `assumptions` (the module) and `lemmas` (modules);
- `implies`: the properties `Inv` is proved to imply;
- `refines`, for a refinement: the promise's instance, `RefInv` and its parts;
- `hints`: per action, and per cell `(action, part)`, the lemmas and definitions to cite;
- `obligations`: the number of obligations tlapm reported proved, recorded as a model's state count is (ADR 0115 D5's
  rule: a proof that shrank still says "proved"). A run that proves a different number is refused until the number is
  recorded again and the diff read.

### D4. What the judge refuses, before and after tlapm runs

- **Before**: a module of the theorem, generated or the person's, that holds `OMITTED`, `PROOF OMITTED`, an
  `AXIOM`, or an `ASSUME` outside the assumptions module (`formal/proof-unsound`); a manifest entry whose action list
  or invariant parts name a definition the model does not have (`formal/declaration`).
- **After**: any obligation tlapm reports failed, omitted or not attempted (`formal/proof-incomplete`, naming each
  module, theorem and step); a proved count other than the recorded one (`formal/verdict`).
- **That a proof can fail**: each theorem has a run with one invariant part taken out of `Inv` (the part the entry
  names), which must leave at least one cell unproved; a theorem nothing can break proves nothing visible (ADR 0115 D5).

### D5. How it runs

- `sce-codegen formal theorems`: generates each entry's skeleton into the judge's work directory, runs one tlapm
  process per module, as many at once as `--jobs` says (by default the number the build machine's registry gives the
  formal lane), each under the memory bound `--memory` sets (ADR 0146's `formal/tool-out-of-memory`), and reads
  tlapm's per-obligation statuses.
- **Each module is a discharge of ADR 0169 D6's cache**, keyed by the digest of its text, of every module it `EXTENDS`
  or `INSTANCE`s, of tlapm's pinned release and of its back ends; a module whose key is in the cache is not run again.
  The cache's entry is the per-obligation status list, so a cached result is counted as a run's is.
- `--emit-skeleton <dir>` writes the skeleton for a person to read and to run tlapm on by hand; the judge never reads a
  skeleton back from a directory.

### D6. The first theorems

1. **The follower of ADR 0114** (`docs/formal/EventJournal.tla`), as ADR 0156 D9 and `docs/formal/README.md` name it:
   its inductive invariant is written by a person, checked by Apalache at three sizes first (`inductive`), then proved
   by this record's skeleton for every size.
2. **A generated document's model** once ADR 0156 D4 writes its obligations and D9's Houdini selects its invariant:
   every part of its skeleton generated, and a person only where a cell does not discharge.
3. **A consumer's own theorems** on its own manifest at the SCE revision it pins (ADR 0146 D7); the first consumer's
   transport proof is the reference case this record's forms were measured on, and moves onto its manifest when it
   chooses.

## Consequences

- A person proving a protocol writes its invariant, its assumptions and the lemmas a back end needs; the thousands of
  lines of structure are generated, cannot drift from `Next`, and are checked by the case split tlapm proves.
- A change to an action moves only that action's module's cache key, so a proof is checked again where it could have
  changed and nowhere else.
- `docs/formal/README.md`'s level 3 row becomes "yes" for the first theorem that lands.

## Alternatives rejected

- **One proof module per theorem.** Measured by the consumer not to finish its preprocessing.
- **Hand-written skeletons, checked by the judge.** The structure is mechanical, so writing it by hand is upkeep that
  drifts from `Next` with every change of an action; generated, it cannot.
- **Reading `Next` and `Inv` from the module's text with a parser of our own** to find the actions and the parts. The
  manifest declares them, and tlapm proves the declaration right in the case split, which a parser of ours could not
  promise; a second TLA+ parser would be a second reading of the language.
- **Patching the skeleton by hand where a cell fails.** A patched skeleton is no longer generated; the hint is data the
  generator reads, so the next generation keeps it.

## Order of work

1. This record; ADR 0156 D9, ADR 0146 D4, ADR 0115 D3 and ADR 0169 D6 marked amended.
2. The skeleton printer and its tests (each construct's printed form parsed by SANY and compared); the manifest's
   `theorems` entry and its reader; D4's refusals before tlapm runs.
3. The TLAPS runner (`formal::tlaps`): one process per module, `--jobs`, `--memory`, the per-obligation statuses, the
   discharge cache, the recorded count, the run with a part taken out.
4. The follower's invariant and its proof (D6, 1).
5. A generated model's theorem, after ADR 0156 D4 and D9's Houdini (D6, 2).

## Amended on landing (2026-12-02, steps 2 and 3)

**Names.** Every module a skeleton writes is named by the theorem's `module` `T`: `TBase` (the definitions every other
module extends), `TStep<Action>` one per action, `TRefStep<Action>` one per action where the theorem refines a promise,
and `T` itself, the top, last. The theorems in them are `Step<Action>`, `InitInv`, `StepInv`, `SpecInv`,
`InvImplies<P>` and `Spec<P>` for each property implied, and `RefStep<Action>`, `InitRef`, `StepRef` and `Refinement`.
The run with a part taken out is a second skeleton of the same names whose base defines `<Inv>Without<Part>` and gives
that part no cell; `--emit-skeleton <dir>` writes it under `<dir>/TWithout<Part>/`. The variables are read from the
model's module and every module it extends, in the order declared.

**What a refinement proves.** `Refinement` is the promise's safety part, `Init /\ [][Next]_vars` of the promise under
the instance the entry names; a promise with fairness is not what is proved, and the invariant the refinement steps
assume is the theorem's own `Inv`.

**The recorded count.** An entry records `obligations`, the count of obligations proved over the whole skeleton and
the modules of the person's it reads; `0`, or no count, is no record. `formal theorems` refuses an entry with no record
as a declaration unless `--record`, which writes the count by changing that number alone in the manifest's text and
holds what it wrote to the manifest it must be; `formal models` reads no count of obligations. The fixture
(`sce-build/tests/fixtures/formal_theorems`) records `0` until its first run with the pinned TLAPS.

**What is taken on trust (D4, before).** The scan reads every module the skeleton's top module reads, generated and the
person's alike, and the judge's own modules of the semantics: what a proof rests on is named in one place, whoever wrote
it. So a theorem of a generated document's model (D6, 2) meets `AppendixD.tla`'s `ASSUME`s, which step 5 must name as
that theorem's assumptions. `formal models` refuses an `OMITTED` and an `AXIOM` too, as a declaration problem. The
judge refuses, in this order and before any tool: what is taken on trust (`formal/proof-unsound`), then the declaration
(`formal/declaration`); after tlapm runs, an obligation not proved (`formal/proof-incomplete`) before a count or a run
with a part out that is not as declared (`formal/verdict`). The run with a part out is of the skeleton's modules alone,
and must finish with at least one obligation failed.

**The output is read behind the pin.** The pin of TLAPS names the form its output is read in (`"output": "toolbox"` in
`toolchain.json`), and one reader reads each form (`formal::tlaps::read_output`), versioned (`READER`) and part of every
key: a release that prints another form is a new pin and a new reader, and nothing else of the runner moves. The
toolbox form is the first version of tlapm's toolbox protocol (`--toolbox 0 0`, its default): a run with `--summary`
names the proofs a module leaves missing or omitted, which produce no obligation, and the proving run
(`--toolbox 0 0 --nofp --threads <n>`) reports the count and each obligation's statuses. A reading is complete only
when tlapm reported no error, the summary was read, a status was reported of every obligation counted, each is proved,
trivial or failed, nothing is missing or omitted, and the process ended with 0; any other status, and any status this
reader does not know, is not proved. tlapm 1.5.0 does not read the standard module `Apalache` of the pinned Apalache;
which release is pinned is the owner's to decide, and moves only the pin. The owner decided it on 2026-12-02: tlapm is
pinned by its source ("Amended 2026-12-02: tlapm is pinned by its source").

**The budget.** `--jobs auto` runs as many tlapm processes as there are processors and 4096 megabytes of the memory this
process may use for, at least one; the processors are divided among them as back-end threads. `--memory auto` divides
that memory among them, never under 1024 megabytes. The bound is `ulimit -d` on a shell that then runs tlapm, so every
back end it starts inherits it; a run that ran out is `formal/tool-out-of-memory` naming the bound of each process.

**The discharge cache is general.** `formal::discharge` is ADR 0169 D6's cache as a content-addressed store of discharge
records for any discharger, TLAPS its first: a record (`schemas/sce-discharge-record.v1.schema.json`, pre-release, a row
of `SCE_WIRE_CONTRACTS.md`) is kept under a domain-tagged, length-prefixed sha256 of its named inputs, in
`$SCE_DISCHARGE_CACHE` or `~/.cache/sce-formal/discharge`, written whole and then renamed; a record that does not read
back as written is no record. Only a discharge is kept, a module every obligation of which was proved. The key of a
module is tlapm's pinned release and its digest, the output form, the reader's version, the arguments of both runs, the
module's name and text, the text of every module it reads, and the pinned Apalache where its modules are staged; the
memory, the threads and the judge's own digest are not in it, for none changes what is proved. A key is of whole
module texts, so the Consequences' "only that action's module's cache key" holds of a change to that action's hints;
a change to the model's module moves the key of every module of its theorems. The store is local; a shared store, its
signing and the sampled recomputation of what it holds are not built.

**What changes a check (ADR 0115 D11).** What a theorem states is a check: its `spec`, what it `refines`, its
`assumptions`, the part `without` names, and each property it `implies`; its assumptions module is held whole, as a
promise is. Its invariant, the parts, the type invariant, the actions, the hints and its lemma modules are its proof,
which may change beside anything; its count of obligations moves by itself, as a run's count of states does.

**What is not yet run.** The skeletons' SANY parse, the printed forms' TLC equivalence and the fixture's proof are tests
that need the pinned tools (`sce-build/tests/formal_judge.rs`, ignored); no gate proves a theorem while the host image
carries no TLAPS.

## Amended 2026-12-02: tlapm is pinned by its source

**The decision.** The owner decided, recorded by the main session on 2026-12-02, that tlapm is built from the source of
one commit of `tlaplus/tlapm`, `8759f9cb99d3b52d2ba8b7b904b9fd73438f5de0` (2026-11-30, of the 1.6.0 line), and not
installed from a release. The commit's full hash and the sha256 of GitHub's archive of that commit are the pin
(`"tlaps"` in `sce-build/src/formal/toolchain.json`, `"version": "1.6.0-pre+8759f9cb99d3"`). ADR 0156 D13's row of
TLAPS and ADR 0146 D3 say so.

**Why.** The pinned release, TLAPS 1.5.0, cannot parse the standard module `Apalache` of Apalache 0.63.0 (`SetAsFun`,
its line 65: "Operator __x not found"), which every model here extends through `Values.tla`, so no theorem of such a
model could be proved with it, the follower of D6 first among them. The release after it, `1.6.0-pre`, is a rolling
pre-release whose asset is replaced in place, so no digest pins it, as none pins TLC's `v1.8.0` (TLC is pinned by its
source as well since 2026-12-10, ADR 0146 D3); its binary also
asks for a newer C library than a build machine of the first consumer had. That consumer proved the theorems of its
transport with tlapm built from this commit.

**A source pin is as reproducible as a release.** The sha256 admits the bytes fetched, as it admits a release's. The
archive is `git archive` of the commit, which records the commit in the archive's header; the installer reads it
(`git get-tar-commit-id`) and refuses an archive that records another, so the bytes are known to be the tree of the
commit the hash names in git's own content address. And the build is a function of its inputs, each of which is pinned
the way the toolchain pins every tool, by version, URL and sha256 in the same file (the fixed-output derivations of
Nix, Dolstra 2006, as ADR 0146 D3 says of the others):

| Input | Pin | Why it is an input |
|---|---|---|
| tlapm's source | the commit above, GitHub's archive of it | what is built; Zenon's source is in it |
| opam | 2.6.1, the release's program for Linux on x64 | installs the OCaml packages |
| the opam repository | commit `5c72e343eeec9a0b0dff77b43cdaa9653028686c`, its archive, held to that commit as the source is | holds every package's build and the digest of its source |
| the OCaml packages | `sce-build/src/formal/tlapm-switch.export`, compiled in beside the pins | the switch the commit was built in on 2026-12-01, OCaml 5.5.2 and every package at its version: tlapm names its packages and no versions, so this is its lock |
| Isabelle | Isabelle2025 for Linux on x64 | the back end whose TLA+ heaps the build makes; the commit's own `deps/isabelle/dune.mk` checks the same digest |
| Z3 | 5.4.1, x64 for glibc 2.39 | the SMT back end |
| LS4 | 1.0, its tagged source | the back end of temporal logic |
| the TLA+ Community Modules | the jar of release `202611191749` of tlaplus/CommunityModules | tlapm installs them into its standard library; the commit's `library/dune` fetches the latest release, which moves with every release, so the dated release whose jar the first consumer's build was given is pinned and given for it |
| SANY | the jar built from the pinned TLC's source, its commit `932d35ec2b9f`, with the pinned Ant and JDK (the pinned TLC's 1.7.4 jar until 2026-12-10) | the commit's makefile fetches the rolling `v1.8.0` jar of TLA+, whose digest moved between 2026-11-28 and 2026-12-02 and again on 2026-12-06; the toolchain's one SANY is given instead, built in the install of TLAPS from the same pins as TLC's, and the judge never runs tlapm with `--parser sany` |

**How it is built** (`install_tool.sh tlaps`, run by `formal install --tool tlaps` and by `bx.toml`'s table): as tlapm's
own build documents it (its `DEVELOPING.md` and its workflow `ci.yml`): opam installs the exported switch from the
pinned repository; the package is built by the build its opam file states (`dune build -p tlapm @install`: tlapm, its
back ends and its standard library, and none of the tests or the optional language server, whose packages are no
dependency of the package and are not in the switch); then `make -o build release` installs it relocatably, checks the
basic proofs and the relocation of the installation, and packs the release, which is unpacked into the place. `-o
build` keeps `make release` from running its prerequisite `build`, the developer's `dune build` of every target,
tests included, which needs the test packages; the first build here failed on exactly that (ounit2, patdiff and
eio_main not found). The makefiles
fetch the back ends by `wget`; the build is given a `wget` that answers each URL from the bytes a pin admitted and
refuses a URL no pin names, so the build fetches nothing itself. It runs in a home of its own under the installer's
scratch (`HOME`, opam's root, dune's cache and the XDG directories), and opam asks the system for no package, so nothing
of a machine's own opam, dune or Isabelle state is read or written. What it asks of the system is named in `bx.toml`.
A pin of TLAPS's form `1.6.0-pre+<the commit's first twelve hex digits>` names the commit, so the place
(`~/.local/tlaps/<version>`) and a build machine's store entry are the commit's.

**What is refused, by name** (`formal/tool-unavailable`, and nothing is put where the judge looks): a pin that names no
commit of 40 lowercase hex digits, before anything is fetched; a source or an input whose bytes are not of the pinned
digest; a source or repository archive that records another commit; a fetch of the build no pin names; a build that
failed (with the end of its log, and the whole log kept beside the place as `tlaps-<commit>.build.log`, since dune
prints each rule's output when the rule ends and the failing step is rarely last); a release without `bin/tlapm`,
`TLAPS.tla`, the Community Modules, Zenon, Z3, LS4 or the heap of TLA+.

**What moves with it.** The discharge key of D5 names the digest of every input of the build
(`TlapsBuild::digest`), so a record proved by another build of the same commit is not read back. The output is read
by the same reader: the toolbox protocol at its default version is the one both releases write, and `--summary`,
`--toolbox 0 0`, `--nofp` and `--threads` are options of the pinned commit. The standard modules of proofs are under
`lib/tlapm/stdlib` of the installation (`toolchain::tlaps_library`).

**Alternatives rejected.** The release 1.5.0: it cannot read the module every model extends. The rolling `1.6.0-pre`
asset: replaced in place, so a digest pins nothing for long. A copy of tlapm's source kept in this repository: a second
copy to keep, where a fetched archive admitted by digest and commit is the same tree. Rewriting `Values.tla` or the
models so that 1.5.0 parses them: it would change the module both model checkers read, to suit one prover. Letting the
build fetch with the machine's own `wget`: bytes no digest admits, and a rolling SANY.

**Not yet run.** No machine has run this build from the installer: the first `formal install --tool tlaps` on a build
machine is its first run, and the fixture's proof (`the_theorems_fixture_is_proved_and_needs_its_part`) the first proof
by it.

## Amended 2026-12-04: a generated model's theorem is of its flat module

1. **The theorem is the flat module's.** A generated model is three modules (ADR 0156 D4, "Amended: D4 as built"):
   `<Doc>Flat`, Appendix D evaluated over the document's tables, with `Init`, `Next` written one disjunct a named
   action, `vars`, `TypeOK` and the bounds; `<Doc>Assumptions`, which it extends; and `<Doc>`, which extends it,
   instantiates `AppendixD.tla` as `Ref` and checks `Refines`. A theorem over the model, and the model entry or the
   theorem field that names it (D3's `module`), names the flat module: its actions are D2's, and nothing in it is
   instantiated. The document's module is not proved over: `ASSUME Ref!TablesHold` there is a fact TLC checks of the
   reference instance, not an assumption of any theorem, and the refinement it checks is ADR 0156 D6's.
2. **The assumptions module is generated.** D1's row "the assumptions on the constants, their types" is, for a
   generated model, `<Doc>Assumptions.tla`, written by `sce-codegen model --assumptions`; it is D3's `assumptions`,
   and the one assumptions module of the theorem, so the rule of one module stands with no module a person writes.
3. **Order step 5** names the flat module in its entry and `<Doc>Assumptions` as its assumptions; it waits for ADR 0156
   D9's Houdini, since `TypeOK` with the bounds is not inductive alone.

**Open question: the folds in a flat module's closure.** The flat module holds no fold, filter, choice or `RECURSIVE`
(`a_flat_module_holds_no_fold_filter_or_choice`), but the modules it extends do: `DocumentTables.tla` calls
`ApaFoldSeqLeft` three times (`StructureOf`, read by the document's module alone), `Effects.tla` seven times, and
through `Map.tla` (four), `Checked.tla` and `Values.tla` (two) it extends Apalache's `Apalache.tla` and
`Variants.tla`; `AppendixD.tla`, which only the document's module instantiates, calls it fifteen times. Apalache's
`Apalache.tla` defines `ApaFoldSet`, `ApaFoldSeqLeft` and `Repeat` as `RECURSIVE` operators and `Gen(size)` as the
empty set, a stub only Apalache gives meaning. So tlapm reads a closure that holds recursive operators it cannot
expand and a stub that would be unsound to unfold in a proof. A step of the flat module does reach a fold: every
step that runs a block runs `RunBlock`, which calls `Effects.tla`'s `Timed` and `TimedPeak`, each a fold over the
block's timers, and a block that makes an id for an `idlocation` calls `FreshId`, three nested folds. So a cell `(A, Ci)` whose
action runs a block either needs a lemma per fold, stated once of the fold and proved by induction on the sequence,
or a flat form of the timers that holds no fold, as the queues were given a record of slots for Apalache; and the
stub must be kept out of every `DEF` list the skeleton prints. Which is the textbook choice is not decided here;
order step 5 meets it on its first generated model.

## Amended 2026-12-06: a theorem rests on Houdini's record

Order step 5 decided, for a generated model's flat module, first `Door`'s, what the amendment of 2026-12-04 left open.

1. **The invariant is the record, never a copy.** A theorem's `invariant` may name, in place of its parts, the
   configuration of one of its model's Houdini entries (`"houdini": "DoorFlat.cfg"`) and the candidates of that
   entry that give the variables their types (`types`). The judge reads the recorded subset each time it judges
   (`theorems::resolve`): the types the subset holds are the type invariant, which the skeleton's base defines under the
   theorem's `type_invariant`, and the rest of the subset are D2's parts, both in the candidates' order. The base defines
   `Inv` from them, and every leaf expands the type invariant and each type it is made of. The theorem is of the module
   the entry's candidates are of, its actions must be the entry's (the case split is the obligations of Houdini's last
   round), and the part it takes out must be one a run of the entry takes out. So a record that moves moves the theorem
   with it, and `formal models` holding the record to the fixed point is what keeps the theorem's invariant inductive at
   the record's constants.
2. **What is refused before tlapm runs** (`formal/declaration`): a theorem on an entry the model does not declare, or on
   a subset the manifest does not record (`run formal models --record and read the diff`); one that states parts beside
   the record, names a type that is no candidate, declares other actions than the entry's, takes out a candidate no run of
   the entry takes out, or implies a candidate the record does not hold; a hint that cites the entry's typing operator or
   Apalache's `Gen`, a stub TLAPS would read as no value; and a theorem that rests on no record and names types or states
   no part. Two of these are consequences of Houdini, not choices. A candidate an inductive subset implies is in the largest
   inductive subset (the subset with it holds initially and is kept by every step), so a candidate outside the record is
   not implied by it. And where the entry's run without a candidate loses another, the subset without the first is not
   inductive, so the run of D4 with that part taken out cannot prove every cell: the part a theorem takes out is shown
   needed by the record before tlapm shows it.
3. **The theorem is stated at the constants of the record's configuration.** Houdini judges each obligation at the
   constants of the entry's configuration, so the subset is inductive at them and is not shown to be at any other. The
   skeleton holds a module `<T>Constants` that extends the model and assumes one named fact, `<T>Configured`, the
   conjunction of `c = v` for each constant the configuration gives, and every proof of the skeleton cites it. D4's scan
   admits its `ASSUME` as it admits the assumptions module's. A configuration that gives a constant a model value of
   TLC's, or puts an operator in place of one, is refused: neither is a value of the module. A commit that changes the
   rest of that configuration (its constants) changes what a theorem assumes, and one that names another configuration
   changes what the theorem states (`formal/isolation`). The theorem is then of every behaviour at those constants, at
   any length; what carries a result at a capacity's cutoff to the document's own capacities is ADR 0156 D17's argument,
   with `NoOverflow` in the subset, and not this proof.
4. **The assumptions.** D4 reads a generated model's assumptions as its `<Doc>Assumptions` and `AppendixD.tla`'s
   `ASSUME`s. Since 2026-12-02 `AppendixD.tla` holds no `ASSUME`: `TablesHold` is a definition the document's module
   assumes of its instance `Ref`, and the flat module neither extends nor instantiates `AppendixD`. So a flat module's
   theorem rests on `<Doc>Assumptions` and on `<T>Constants`, and the scan of every module its skeleton reads confirms
   there is nothing else. `DoorAssumptions`'s `ASSUME`s are unnamed, so the entry cites no fact of it.
5. **Door's entries.** The model `Door` declares the Houdini entry `sce-codegen model --houdini --w3c-verdict` writes
   for its flat module, with the run without `InactiveBeforeAndAfter` named, and the theorem `DoorFlatProof` over that
   entry: the sixteen parts of `VariablesTyped` as its types under `InvTyped` (the flat module defines `TypeOK` itself,
   as the types with the bounds), its actions the entry's seven, `DoorAssumptions` its assumptions, and
   `OneChildOfScxml` implied. The subset is `formal models --record`'s, and the theorem records no count until order
   step 6. A property the record drops leaves `implies`.

   The entry's properties are the candidates a holding run of `Door` checks, `QueueBound`, `NoOverflow` and
   `NeverFails`, and not the six `model --houdini` prints: `Door` sends nothing delayed and has no state below
   another, so `DelayedBound`, `ChildrenExitFirst` and `ParentsEnterFirst` cannot fail there, no run can show that
   they can (`formal models` refuses a check no run shows can fail), and a property no holding run checks is refused.
   They stay candidates, and the record keeps them; for the same reason the theorem implies `OneChildOfScxml` and not
   the orders, which would show nothing of `Door`.

   **What `OneChildOfScxml` stands on.** Every state of `Door` is a child of the root, so `OneChildOfScxml` is the
   one part of `LegalConfiguration` that is not vacuous there, and the entry was first declared with the run without
   it. The first record (2026-12-06) refused that run: `OneChildOfScxml` was not in the fixed point, which kept the
   types, `DelayedBound`, the other parts of `LegalConfiguration` and the orders, and dropped `QueueBound`,
   `NoOverflow` and `NeverFails` as well. It is a property of every state the model reaches, and not inductive among
   those candidates: `Start` enters the initial state beside whatever the configuration holds, and nothing among them
   said that a state of the phase `start` holds none, so from one that held `again` the step enters `asking` beside
   it. The generator of a flat module therefore writes the candidate that says it, `InactiveBeforeAndAfter`: no state
   is active before the start or after the stop, as `AppendixD.tla`'s `Unstarted` holds none and its `StopResult`
   leaves none. With it `Start` enters one state of an empty configuration, a microstep exits the one child of the
   root it leaves and enters one, and `Stop` leaves none. The record of the regenerated flat module (2026-12-06) keeps
   both, 25 of the 28 candidates, and its run without `InactiveBeforeAndAfter` loses `OneChildOfScxml` and nothing
   else: the part the theorem shows its proof to stand on, its `without`. `QueueBound`, `NoOverflow` and
   `NeverFails` are told as not judged until a candidate that keeps each is named.

   **Why `Door` and not `W3CTest388`.** The entries were first declared of `W3CTest388`, and
   `formal models --only W3CTest388 --record` did not finish in 3 h 10 min, its checks then made one after another
   (2026-12-06; they are made at once since, ADR 0156, "Amended: D9 as built", item 10). The first record is of the
   smallest generated model that can take an entry. One needs a flat module that carries the candidates and a
   configuration of its own that gives every constant its module declares: Houdini stages no events from outside, so
   `ObservedCalls` and the three `Static` models, whose runs state `Outside` in place of their configuration, take
   none yet, and neither do `ExitMoment`, whose flat module carries no candidates, and the three history models, whose
   flat modules have no configuration. The four left have the same 28 candidates. `Door` is the smallest of them by its
   states, 4 and 7 reachable, against `W3CTest403c`'s 9 and 13, `W3CTest570`'s 10 and 19 and `W3CTest388`'s 13 and
   17, and has no compound or parallel state below the root for a macrostep to resolve; its `AnyState` bounds what it
   generates by 2 where theirs bound it by 1, since two of its states invoke. `W3CTest388`'s entries follow once
   `Door`'s record shows what the record of a generated model costs.
6. **The folds: a flat form, not lemmas.** The open question of 2026-12-04 is decided for the flat form. tlapm does not
   expand an operator declared `RECURSIVE`, so a lemma about `ApaFoldSeqLeft` could be proved only from a definition
   tlapm cannot read: it would be an `OMITTED` proof or an `AXIOM`, which D4 refuses, and rightly, since it is what a
   proof would take on trust. The flat module already gives the queues a record of slots for Apalache's sake; the same
   form, a fixed chain over the slots of each block's timers, gives `Timed`, `TimedPeak` and `FreshId` no fold, and
   Appendix D's reference is still checked against it by `Refines`, so a fault of the form is a red run. That is a
   change of the generator of ADR 0156's flat module, and order step 6 below. Until it lands, a cell whose action runs a
   block that reaches a fold does not discharge, and `formal theorems --record` reports it unproved.
7. **No lemma module yet.** D1 writes a lemma where a cell does not discharge and a lemma closes it; no cell of the
   theorem has been run, so none is written, and the entry names none.

Order of work, continued:

6. The flat form of the timers and of `FreshId` in the generator of a document's flat module, the flat modules
   regenerated in a commit of their own, and `DoorFlatProof`'s first recorded count.

## Amended 2026-12-06: the proof side reads core TLA+

**What stopped the first proof.** `formal theorems` on `DoorFlatProof` with the pinned tlapm
(`1.6.0-pre+8759f9cb99d3`, built on a build machine, 2026-12-06) proved no obligation. tlapm stopped on the standard
module `Apalache.tla` of Apalache 0.63.0, which `Values.tla` extended, in every module of the skeleton and before any
proof, at a definition whose parameter binds a tuple (`SetAsFun`, its lines 65 and 66). The defect is tlapm's, met
twice on bound tuples:

- loading the module: `M_dep.external_deps` (`src/module/m_dep.ml`, line 29), whose visitor inherits
  `E_visit.iter` (`src/expr/e_visit.ml`, lines 503, 606 and 647), fails with
  `Failure("use instead the class E_visit.iter_concrete")`, called from `M_save.complete_load` (line 221);
- with that visitor made concrete (a patch tried on 2026-12-06 and never pinned), elaborating it: `E_anon.anon#expr`
  (`src/expr/e_anon.ml`, line 308), from `E_anon.anon_sg#defn` (line 297), from `E_visit.map#defns`
  (`src/expr/e_visit.ml`, line 404), from `M_elab.normalize.spin` (`src/module/m_elab.ml`, line 1372), from
  `Tlapm_lib.process_module` (`src/tlapm_lib.ml`, line 325), fails with
  `Failure("use instead the class E_visit.map_concrete")`.

Both classes are as they were on tlapm's main branch at `290e5f01c849` (2026-12-05). A patch that grew until tlapm read
`Apalache.tla` would make the pin a fork of the prover, so the patch was dropped and the pin is the unpatched commit of
"Amended 2026-12-02: tlapm is pinned by its source". Offering the defect upstream, with the two stacks, is the owner's
call.

**What stopped the second.** With the folds read through `Iteration` (item 1 below), whose text for tlapm was at first
the two `RECURSIVE` definitions of `Apalache.tla` copied and renamed, `formal theorems --only DoorFlatProof` still
proved no obligation (main session, 2026-12-07): tlapm ended with `Failure("Expr.Anon: Recursive")` for every module it
read (each module of the skeleton, `DoorFlat`, `DocumentTables`, `Effects`, `Map`, `Checked` and `Values`). The pinned
tlapm reads no operator declared `RECURSIVE` at all, not only one it does not expand. It reads a function defined by
recursion (`f[x \in S] == e`, which it takes for `CHOOSE f : f = [x \in S |-> e]`), and the library of TLAPS justifies
one over the naturals (`NaturalsInduction.tla`, `NatInductiveDef`).

**The decision: no module a theorem reads reads `Apalache.tla` or declares an operator `RECURSIVE`.**

1. **The folds are a module of the semantics with two texts.** The semantics used two operators of `Apalache.tla`,
   `ApaFoldSeqLeft` and `Repeat`. They are `FoldSeqLeft` and `FoldUpTo` of the module `Iteration`, which the judge
   carries (`sce-build/src/formal/iteration.rs`) and stages with the rest of the semantics: `Values.tla` extends it and
   `DocumentTables.tla` instantiates it, in place of `Apalache`. Its text for TLC and Apalache instantiates `Apalache`
   and is each fold Apalache's own, which Apalache unrolls as a built-in (it refuses a recursive operator of any other
   name) and TLC evaluates by its definition, so what the checkers read is the fold they read before. Its text for
   tlapm defines each fold as the value, at a count, of a function defined by recursion over the naturals: the start at
   0, and at each next count the operator applied to the value before and to the next element of the sequence, or to
   the count. Nothing of Apalache's is copied, so the text carries no notice of Apalache's licence and
   `LICENSE-THIRD-PARTY.md` names none. Each runner stages the text of its tool (`stage_modules` with its `Reader`),
   and the judge of theorems reads tlapm's (`Library::of`). The module is not named `Folds`: the TLA+ Community
   Modules, which tlapm installs into its library, hold a module of that name.
2. **The two texts are held to one fold, by TLC and by tlapm.** The judge stages the definitions of tlapm's text as a
   module of their own too, `IterationDefined` (one macro writes both texts of them, and a test holds both to carry
   them), and `docs/formal/IterationLaws.tla`, a model TLC checks with the other laws of the semantics, holds its folds
   and the checkers' equal on every sequence of at most three of three values, every count from -1 to 4 and every
   start, under operators that tell one order of their arguments from another and keep each step: 720 states, refused
   with either part taken out (the sequence given backwards, `InOrder`; the operator applied at each count less one,
   `FromOne`). Apalache reads no function defined by recursion, so the model is TLC's, which reads Apalache's folds by
   the definitions of `Apalache.tla` as every run of TLC does. tlapm's text proves, of its own definitions, the
   equations Apalache's definitions state: a sequence with no element folds to the start (`FoldSeqLeftOfEmpty`) and one
   with a last element to that element folded into the fold of the elements before it (`FoldSeqLeftOfLast`); no count
   leaves the start (`FoldUpToOfNone`), and a count applies the operator, at it, to the fold up to the count below
   (`FoldUpToOfLast`). Each rests on its function being the one its recursion defines (`SeqFoldsByRecursion`,
   `UpToFoldsByRecursion`, from `NatInductiveDef`). `FoldSeqLeftOfLast` takes the last element where Apalache's
   definition takes the first (`Head`, `Tail`): the last is the form a function over the count proves by induction on
   the count, and the two forms are one fold, which `IterationLaws` checks. The judge of theorems runs tlapm on each
   module of the semantics a theorem reads that states a theorem (`proves_semantics`), so every theorem that reads the
   folds proves their equations too, and its count of obligations counts them.
3. **A fold is reached through its equations.** tlapm expands the definitions of the text it reads, so a cell whose
   action reaches a fold may rest on the equations of item 2; whether that leaves anything to order step 6's flat form
   for the cells of `DoorFlatProof` is order step 6's to judge.
4. **`Variants` stays.** The value modules extend `Variants.tla`, whose definitions bind no tuple; a run of tlapm is
   given Apalache's standard modules where a module it reads extends or instantiates either one (`reads_apalache`).
5. **A theorem whose closure reads `Apalache`, or declares an operator `RECURSIVE`, is refused** before tlapm runs
   (`formal/declaration`), naming the module that reads it, or the module and the line of the declaration. This
   replaces the refusal of a hint that cites `Gen` or the entry's typing operator (item 2 of "Amended 2026-12-06: a
   theorem rests on Houdini's record"): with no `Apalache` in the closure there is no `Gen` to cite.
6. **`Gen` is in the module the judge writes for Houdini.** A Houdini entry gives a bound, `gen`, in place of an
   operator of the model that gives every variable a value by `Gen` (ADR 0156, "Amended: D9 as built", item 7's
   `AnyState`). The module the judge writes for each check extends the model and `Apalache`, and a step starts from
   `v = Gen(gen)` for each variable the model declares, then the entry's `types` where it names an operator, then the
   candidates assumed: the state Houdini starts from is the one `AnyState` gave, and the model reads no `Apalache` for
   it. The generator of a flat module writes no `AnyState`, and `sce-codegen model --houdini` prints the bound, the
   longest text the document holds and the states that invoke, at least 1, as `AnyState`'s was; `Door`'s entry gives 2
   and the Houdini fixture's counter 1. A bound of 0, which gives no sequence an element and so narrows the start, is
   refused.

**What must still hold.** The checkers read the same folds, so every run of TLC and of Apalache judges as before:
`Door`'s runs, its Houdini record (25 of the 28 candidates) and its run without `InactiveBeforeAndAfter`, the counter's
record, and the runs of level 3 of the other flat models; and the runs of `IterationLaws` judge as declared, 720 states
recorded. The first proof by tlapm is the next run of `formal theorems` on `DoorFlatProof`, whose count of obligations
now counts the equations of the folds and is recorded by `formal theorems --record`.

## Amended 2026-12-07: a stage of a chain is an operator of its own

**What stopped the third.** With the folds read through `Iteration`, `formal theorems --only DoorFlatProof` (main
session, 2026-12-07, one tlapm at a time, 48,000 MB of data and 32 threads each) proved no obligation: each module of
the skeleton but the base ended after about a minute and 45 seconds on `SIGABRT`, tlapm's last line `Fatal error:
allocation failure during minor GC`, at a resident size of about 49 GB. The judge now names the signal that ended a run
and keeps the last lines tlapm printed, and reads that abort of OCaml's collector as tlapm out of memory.

**What tlapm does with a chain of stages.** Read in the source of the pin (`8759f9cb`):

- Each obligation is prepared before a back end sees it (`Tlapm_lib.process_obs`, `Prep.make_task` and `ship`,
  `prepare_obligation_with_effects`, `normalize_expand`, `normalize_expr` at `src/backend/prep.ml` line 1194), by
  `Expr.Elab.normalize` (`src/expr/e_elab.ml`): `let_normalize` writes each name a `LET` defines as its
  definition where it is read, then `except_normalize` writes out each `@` and each nested path of an `EXCEPT`.
- Both passes are `Visit.map` visitors, whose `hyp` (`src/expr/e_visit.ml`, lines 439 to 458) maps the body of every
  definition of the obligation's context, one the proof keeps hidden as much as one it opens (`map_visible_hyp`, line
  1333, maps only those it opens, and these passes do not use it). So every obligation normalizes every definition of
  every module it reads, cited or not.
- A substitution rebuilds every node it passes (`app_expr`, `src/expr/e_subst.ml` line 30): a name read k times is
  written out k times. The `@` of an `EXCEPT` reads its base again, and `except_normalize` copies the base for each
  nested path (`!.conf.s_a`).
- A flat module's `Microstep` was one `LET` whose stages each read the stage before at least twice (`IF c THEN [prev
  EXCEPT !.conf.s = IF ExitOneByOne THEN FALSE ELSE @] ELSE prev`), so its text grew by a factor with every stage, and
  so did `StartFrom`'s, `StopResult`'s and `InvokeAnswers`'s. The encoders of the back ends skip a hidden definition
  (`src/encode/n_axiomatize.ml`, lines 111 and 175): the whole cost is the preparation's.
- Measured by the main session on a build machine, a chain of K such stages in one `LET`: 36 MB at K = 4 and 6,
  128 MB in 0.6 s at 8, 1.6 GB in 9.3 s at 10, about 3.5 times as much for each stage more.

**The decision: no `LET` a flat module writes holds a chain whose stage reads the stage before it more than once.**

1. **A stage is a top-level operator of what it reads.** Each stage of a chain the flat writer builds
   (`sce-build/src/formal/document_flat.rs`, `Lets::stage`): the machine after one state is exited (`xr`, `xo`),
   with the exit set taken out (`left`), after one row's content has run (`c`), after one state is entered (`nd`,
   `nr`, its own steps, the state joining the configuration, its `<onentry>`, the content of its initial transition
   and of a history's default, the events a final state raises, kept in the operator's own `LET`), and the answers of
   one more state's calls (`ia`), is the operator `<Owner>_<stage>` of the owner's parameters and the names of the
   `LET` it reads, in that order, with the Apalache type its parameters give it, printed before the owner. The
   `LET` defines the stage as that operator applied to those names: it reads the stage before once. A definition is
   shared by its name, as every reader of TLA+ keeps one: TLC evaluates the operator at each call, its arguments the
   values the `LET` holds, Apalache inlines the operator, its arguments the names the `LET` defined, which is the
   text it read before, and tlapm keeps the definition opaque until a proof opens it, so what it normalizes in every
   obligation is the size of one stage.
2. **What stays.** A condition stays in the `LET`: it is no chain, and it is read where its stages read it. The texts
   the flat module writes whatever the document (`RunBlock`, `TakeEvent`, `NextInMacrostep`, `MacrostepDone`,
   `Becomes`, `Init`) stay as they are: each reads a name of its own `LET` a fixed number of times, so its text does
   not grow with the document.
3. **A proof opens what it reaches, each stage by its lemma.** The skeleton's base states the definition of each stage
   as a lemma, `<stage>Def == \A params : <stage>(params) = (definition)`, proved `BY DEF <stage>` alone; a stage is
   a definition `<O>_<s>` of the model's module that its definition `<O>` reads (`Definitions`,
   `sce-build/src/formal/tlaps_skeleton.rs`). Every proof of the skeleton that opens a definition (each cell of a step
   or of `InitInv`, a refinement step, a proof a hint gives) opens besides every definition of the model's module and
   of the modules it extends that the definitions it opens reach (the action or `Init`, the part, the type invariant,
   the definitions a hint names), by the names each one's text reads, and cites the lemma of each stage among them in
   place of opening it: the cells of `Macrostep` and `External` open `Becomes`, `NextInMacrostep` and `Microstep`
   and reach `Microstep`'s stages each by its lemma. What a module reaches by `INSTANCE` is not opened (a
   `LOCAL INSTANCE` keeps its names from the model's), nor a function or an operator of operators, which the
   skeleton does not read as definitions (`Door` reads none).
4. **The definitions are equal, so every check judges as before.** The operators are the stages' definitions, and every
   checker reads them as it read the `LET`: `Door`'s runs and their counts of states, its Houdini record (25 of the
   28 candidates) and its run without `InactiveBeforeAndAfter`, the counter's record, the runs of level 3 of the other
   flat models and the symbolic runs. A count that moves when the flat modules are written again is a defect of this
   change, never a record. ADR 0156 D17 is not amended: a symbolic run reads what it read.
5. **The flat modules are written again.** They are generated output (`bx --action regen-formal-models`, which runs
   `scripts/regen_all_committed_trees.sh formal-models`), committed apart from the writer, and judged then: the
   models, the symbolic runs, and `DoorFlatProof`.

**What the first run of it showed.** With the flat modules written again, `formal theorems --only DoorFlatProof`
(main session, 2026-12-07, `--jobs 2 --memory 16000`) ran in 8 minutes 41 seconds at a resident size of 0.5 GB, and
no tlapm ended on a signal. The base's 28 lemmas were proved, and the 22 obligations of `Arrive`, which no step takes
at `Door`'s constants (`Outside = {}`). Of the other steps and of `InitInv`, 37 cells were not: `InitInv`'s six
"false", the steps' "timeout". The skeleton as first written opened the action, the part and the types and no other
definition, so `Init`'s `Unstarted`, `Inactive`, `NoTold` and `DocServicesStart`, and the actions' `Becomes`,
`StartResult`, `StartFrom` and `Machine`, stayed closed and the goal did not follow from what a cell was given: a
back end given no quantified fact finds that at once (`InitInv`), and one given the stages' lemmas searches until its
time ends. The cells that were proved (`OneChildOfCompound`, `EveryChildOfParallel`, `AncestorsClosed`,
`NoPseudoState`) are `TRUE` at `Door`, which has no compound or parallel state. Item 3 is amended to what is written
above: a proof opens what it reaches.

**Open question: tlapm itself (A, not taken).** tlapm could prepare an obligation in memory linear in its text: the two
passes could map only the definitions a proof opens (`map_visible_hyp`), or keep a name a `LET` defines shared in
place of writing it out. Changing tlapm is the owner's call, and the pin stays the unpatched commit. The finding is
offered upstream as a report: `let_normalize` and `except_normalize` (`src/expr/e_elab.ml`) inherit
`Visit.map`, whose `hyp` (`src/expr/e_visit.ml`) maps hidden definitions too, so a hidden definition whose `LET`
chains stages each read twice costs, in every obligation of every module that reads it, memory exponential in the
depth of the chain; the chain of K stages above reproduces it.

## Amended 2026-12-07: a proof opens small definitions and cites a table by its lemmas

**What the fourth run showed.** With every definition a proof reaches opened (item 3 of the amendment above),
`formal theorems --only DoorFlatProof` (main session, 2026-12-07, `--memory 16000`) judged nothing: the first tlapm
reached its bound of 16,000 MB after 28 minutes 49 seconds, at a resident size of 16.4 GB. Each cell of the skeleton
opened about 60 definitions, among them the document's tables and enumerated sets (`Machine`, `DocTransitions`,
`DocExecute`, `DocDataOK`, `DocServices`, `FlatConfigurations`, `FlatHistoryValues`, `Transition`, `Effect`).
tlapm writes out each definition a proof opens where it is read, each argument where its parameter stands and each
name a `LET` defines where it is read ("What tlapm does with a chain of stages"): `Becomes(r)` reads `r` eleven
times, so what it is applied to is written out eleven times, and a table opened is written out whole into every
obligation that reaches it. That is the growth the stages' operators took out, back by another door.

**The decision: the hierarchical proof (Lamport, "How to Write a 21st-Century Proof"; the TLAPS tutorial's lemmas of
a definition).** A proof opens only small definitions. A definition whose text grows with the document is never opened
by a step: lemmas state it, generated beside it in the base and proved there once, each by that definition alone, and a
proof cites them in place of opening it. One routine decides it for every proof (`Definitions::opened`,
`sce-build/src/formal/tlaps_skeleton.rs`), from the form of each definition, never from a list of names. It leaves
closed:

1. **A stage of an operator,** as before: cited by `<stage>Def`, its definition.
2. **A table,** a definition that reads no variable (through no definition it reads either), is not a stage, and is
   written out in the module as one of these forms (`Form`):
   - a set `{e1, .., en}`, each member on one line: `<D>Shape` states `<D> \subseteq {e1, .., en}`, and
     `<D>Row<k>` that `ek \in <D>`;
   - a tuple `<<r1, .., rn>>`: `<D>Shape` states `<D> = <<<D>[1], .., <D>[n]>>`, and `<D>Row<k>` that
     `<D>[k] = rk`;
   - a record `[f1 |-> e1, ..]`: `<D>Shape` states `<D> = [f1 |-> <D>.f1, ..]`, and `<D>Row<k>` that
     `<D>.fk = ek`;
   - a set of records `[f1 : S1, ..]`, each set on one line: `<D>Shape` states `\A r : r \in <D> <=> (r = [f1 |->
     r.f1, ..] /\ r.f1 \in S1 ..)`, the name `r` taken apart from every name the modules define;
   - a function `[x \in S |-> CASE x = k1 -> e1 [] ..]` whose rows do not read `x`, or an operator `Op(.., x, ..) ==
     CASE x = k1 -> e1 [] ..`, each key a string or a number: `<D>Shape` states the function's domain, `<D>Row<k>`
     the value at the key `kk`, and `<D>Other` the value at every other key where there is an `OTHER`.
3. **A definition too long written out:** one that, written out as tlapm writes it (each definition it reads that the
   proof opens written out where it is read, each argument where its parameter stands, each name its `LET`s define
   where it is read), has more than `WRITTEN_OUT` words, 1,000, which the generator states and the base's comment
   records. It is weighed after what it reads, and while it is over the bound the definition it reads whose closing
   shortens it most is closed; where closing none shortens it, it is closed itself. A closed definition counts as its
   name and its arguments. Each is cited by `<D>Def`, its definition, which tlapm then writes out once, in its lemma.

A lemma of a definition whose type its Apalache annotation gives as `Bool` states it by `<=>`. A lemma of a table is
cited by a proof that reaches the table where its key is read: the shape always; a row of a tuple where the proof reads
`<D>[k]`; a row of a record where it reads the field's name; a row of a set or of a table by `CASE` where it reads
the words of the member or the key (a name, a number, or a string as written). What a proof reads is the words of the
definitions it opens and of the rows it cites, so a row's words reach the rows they key, until no more lemma is cited.
The base states the lemmas some proof of the skeleton cites, and only those, so it is printed after the proofs. Every
proof that opens a definition (each cell of a step or of `InitInv`, a refinement step, a proof a hint gives) cites and
opens by this one routine; item 3 of the amendment above reads as this one.

**No case split by row.** Where an action ranges over the rows of a table, its step would be split by `CASE` per row,
each case citing its row's lemma. No action of a flat module does: the flat writer writes the selection of each
row as text of its own (`SelectTransitions`, `Fires`) and reads a table at a key it writes (`DocGuard("..", ..)`,
`DocExecute` through `RunBlock("..", ..)`), and only `AppendixD.tla`, which no theorem is of, quantifies over
rows. The split is not written until a theorem's action needs it.

**One step alone.** `formal theorems --manifest docs/formal/models.json --only DoorFlatProof --emit-skeleton <dir>`
writes the skeleton as the judge stages it, and `tlapm --toolbox 0 0 --nofp --threads <n> DoorFlatProofStepStart.tla`
in `<dir>`, under a bound of memory, judges the one step and the base it extends, in place of the whole theorem.

**What is tested** (`sce-build/src/formal/tlaps_skeleton.rs`): a model with one table of each form, whose step cells
open no table and cite each shape it reaches and only the rows it reads, and whose base states each lemma as written
above (`a_table_is_never_opened_and_a_proof_reads_the_rows_it_reads`); and a definition 1,279 words long written
out, 127 with `Leaf` closed and 31 with `Twice` closed, so a proof cites `Twice` by its lemma and opens `Leaf`
(`a_definition_written_out_past_the_bound_is_cited_by_its_lemma`).

## Amended 2026-12-07: what the fifth run showed, and a lemma never names its subject on its right

**What the run showed.** `formal theorems --only DoorFlatProof` (main session, 2026-12-07, `--jobs 2 --memory 16000`)
ran in 2,796 s at a resident size of at most 16.3 GB, and no tlapm ended on a signal. The base's 109 obligations were
proved, and those of `StepArrive`. 31 obligations were not, each read as "timeout". The cells that failed are the same
in every step: `<1>1` `InvTyped` (the 16 types), `<1>2` `DelayedBound`, `<1>3` `InactiveBeforeAndAfter`, `<1>4`
`OneChildOfScxml`, `<1>9` `ChildrenExitFirst` and `<1>10` `ParentsEnterFirst` (`Start`, `Macrostep`, `External`
all six; `Stop` the first four; `Call` all but `<1>2` and `<1>3`; `Due` `<1>1` and `<1>2`). The cells that passed in
every step, `<1>5` to `<1>8`, are the parts the flat writer writes `TRUE` at `Door`, which has no compound, parallel
or history state. So no conjunct fails as such: they are the parts with content, and which of them a step proves is
decided by what the cell needs.

**What it says of the back ends.** `InitInv` proved `InactiveBeforeAndAfter`, `OneChildOfScxml`, `ChildrenExitFirst`
and `ParentsEnterFirst`, equalities through `Init` and the rows of `Unstarted`, `Inactive` and `NoTold`, and did not
prove `InvTyped` and `DelayedBound`, which need arithmetic (`0 <= DelayedCapacity`, `0 \in Nat`). `Due` proved its
equalities and not `DelayedBound'`, one subtraction from its hypothesis. What was proved needs no arithmetic, which is
what Zenon, the second back end tlapm tries, proves alone: it reads as if SMT, tried first, proved no obligation of a
step module or of `InitInv`. The judge kept the verdict of the last back end alone, Isabelle's timeout, so the run
does not say why SMT failed: in its 5 s, or before it, since tlapm bounds its processing of an obligation for a back
end by that back end's time (`Util.run_with_timeout`, `src/backend/prep.ml`, reported "internal timeout").

**The decision.**

1. **The judge names every back end tlapm tried** for a failed obligation, in order, with why it gave up and the time it
   was given and used (`Obligation::tried`, `sce-build/src/formal/tlaps.rs`). The next run says which back end failed
   each cell and how.
2. **A lemma never states the name it is about on its right.** The shape of a record was `D = [f |-> D.f, ..]` and of
   a tuple `D = <<D[1], ..>>`: a back end that rewrites by its hypotheses (Isabelle's `auto`, the last tlapm tries)
   can rewrite `D` by them without end, and every failure was read as Isabelle's timeout. The shape is now
   `\E r1, .. : D = [f |-> r1, ..]` and `\E r1, .. : D = <<r1, ..>>`, the bound names apart from every name the
   modules give.
3. **A set of records is cited by its definition.** `[f1 : S1, ..]` has no rows: it is a type, read whole wherever it
   is read, and its shape quantified over every value (`\A r : r \in D <=> ..`) asked SMT to instantiate it at each
   record the obligation holds. Its lemma is now `<D>Def`, its definition, which SMT reads as a set of records.
4. **No time is raised.** No obligation has been measured to need more than tlapm's default; the next run's verdicts
   per back end decide it.

## Amended 2026-12-11: step 5 on the judges of ADRs 0217, 0220 and 0221

Step 5's work (the amendments of 2026-12-06 and 2026-12-07 above) was built on a judge that had not yet decided by a
count of work (ADR 0217), imported another manifest's modules (ADR 0220), declared a type invariant by its parts or a
budget (ADR 0221), or folded the semantics strictly (ADR 0115, "Every fold of the semantics gives its step the value of
the folds before it, read once"). It was carried onto that judge whole. Where the two disagreed, decided:

1. **The strict folds fold through `Iteration`.** Values.tla's `RepeatStrict` and `FoldSeqLeftStrict` keep their
   record of one field the step replaces by `EXCEPT`, and fold it by `Iteration`'s `FoldUpTo` and `FoldSeqLeft`;
   every module of the semantics and every module the judge writes keeps calling the strict folds, and `texts_held` and
   DocumentTables.tla call `FoldSeqLeft`. The text the checkers read of each is Apalache's own fold, so TLC and
   Apalache evaluate what they evaluated before, and tlapm reads the folds by recursion of item 1 of "the proof side
   reads core TLA+".
2. **`Values` reads no operator of `Apalache.tla`, and nothing written against it does.** Two modules the judge writes
   read an operator of `Apalache.tla` through `Values`, which extended it. A seam's byte strings were each
   `FunAsSeq(f, k, k)`: `Iteration` gains `SeqOf(f, n)`, the sequence of a function's values at `1..n`, which is
   `FunAsSeq(f, n, n)` in the checkers' text and `[i \in 1..n |-> f[i]]` in tlapm's, and `IterationLaws` holds the
   two to one sequence of every input (`SeqOfAgree`). A witness of a symbolic trace writes a function by `SetAsFun`,
   which no module of the semantics gives: its module extends `Apalache` itself, and only Apalache reads it. `Values`
   then extends `Iteration` and, of Apalache's modules, `Variants` alone.
3. **Clocks decide nothing (ADR 0217).** The amendment of 2026-12-07 read the fifth run's 31 obligations as failed by
   "timeout"; on this judge an obligation a clock ended is undecided (`formal/tool-undecided`), and only one no clock
   ended is a failure. Its first decision stands: a line of an obligation not proved, failed or undecided,
   names every back end tlapm tried, in order, with why each gave up and the time each was given and used, and whether
   a clock ended it is still the last back end's to say. How long a back end ran is the machine's, so the discharge
   record keeps none of it (`Obligation::tried` is the reading's alone), as it keeps no time at all. A run a signal
   ended is told by ADR 0217's names of signals (`signals::named`, one table for every judge), whether tlapm printed
   that it ran out of memory (OCaml's collector's abort among the words) and the last lines it printed outside the
   toolbox's messages. Its item 4 ("No time is raised") is ADR 0217 D2's: what a theorem raises is z3's bound, by the
   budget of ADR 0221 D3, and never a clock.
4. **The types of a record are the parts of the type invariant (ADR 0221 D2).** Item 1 of "a theorem rests on
   Houdini's record" named the candidates that type the variables `types`, and every leaf expanded each. On this
   judge a theorem on a record declares its type invariant by its parts, each a candidate the subset holds, each a cell
   of its own, and every module uses `DEF` of the type invariant and its parts; a type invariant declared by its name
   alone, or a part that is no candidate of the entry, is refused before tlapm runs. `DoorFlatProof` declares
   `InvTyped` by the sixteen parts of `VariablesTyped`.
5. **What a proof leaves closed is cited by the same cells.** A cell of a part over a set (ADR 0221 D1), at its new
   element and in its step from its group, opens what its action reaches and cites the lemmas of what it leaves closed,
   as a cell of a part of no argument does; the lemmas are stated by the base, which carries the budget's `USE` as
   every module of the skeleton does, so the proof of a lemma is bounded as every other is.
6. **A Houdini bound is a part of what is recorded.** `gen` is written into the obligations of a model's Houdini
   entry (`schemas/sce-obligations.v1.schema.json`, an integer of at least 1) and given to each discharge of one
   (`houdini::Start`), so a check of an obligation starts where a round of the judge starts it.
7. **Imported modules (ADR 0220).** The modules a theorem's model reads are its manifest's directory's and those the
   manifest imports (`theorems::Library::importing`), both for the variables of the model and for what a proof opens;
   `--emit-skeleton` stages them beside each skeleton, with the semantics as tlapm reads it, and names Apalache's
   standard modules as the one thing a run by hand gives tlapm with `-I`. `formal models --record` judges every
   problem of the declaration but the records it writes, the digests of the imported modules among them.

**What must still hold.** Every run of TLC and of Apalache judges as before; `IterationLaws` holds `SeqOfAgree`
beside its other invariants at the same 720 states. The flat modules and every module `sce-codegen model` writes are
written again (the semantics' digest moved, a stage of each chain is an operator, and no `AnyState` is written), and
`Door`'s Houdini record and its obligations are recorded again (`formal models --record`). `DoorFlatProof` records
no count: the next run of `formal theorems --only DoorFlatProof` on this judge is the sixth, and its lines name each
back end of each cell not proved.

## Amended 2026-12-14: a proof opens what its entry names

**What a repository that pins SCE showed.** Its theorems, each of a model a person writes with hints that name what
each step needs, were proved at SCE `dfb7d9fd1b` with the counts its manifest records. At `cee5b00236` two obligations
went past z3's bound (an `rlimit` of 30,000,000): the cell `<1>1` of one action's step, and one theorem's
`InvImplies<P>`. Five theorems proved more obligations than recorded, from about twice to three times as many (121 to
395 the smallest), and three proved the counts they record.

**What moved them.** The amendments of 2026-12-07 ("a stage of a chain is an operator of its own", item 3 as amended by
its first run, and "a proof opens small definitions and cites a table by its lemmas") were made for `DoorFlatProof`, a
flat module's theorem whose entry names no hint, and were written for every theorem. Since `f492f637135` every proof
of every skeleton opens, besides what it names, every definition of the model and the modules it extends that those
reach; since `46dbc32b35b` it cites, in place of each table, stage or long definition it reaches, that one's lemmas,
which the base states. A cell is given the action, the part, the type invariant and the part's hints, and the action's
hints are a `USE .. DEF` of the step module, so a table an entry's hints name for the action was reached again from
the type invariant in each cell, its shape and rows cited there beside its definition, and each definition the cell
reached and no hint named was opened. Each obligation carried definitions no step asked for, past z3's bound where it
was near it, and the base's lemmas were obligations of their own. The folds of the semantics took no part: the judge
reads what a proof opens from the model's module and the modules it extends that it holds, and a model that extends
none of the semantics' modules reaches no `Iteration`.

**The decision: TLAPS's rule.** A definition is hidden from a proof until the proof names it after `DEF`, and a
hierarchical proof gives each step the facts and the definitions it needs (Lamport, "How to Write a 21st-Century
Proof"; the TLAPS tutorial): what an obligation holds is the proof's author's to say, here the entry's.

1. **A proof opens what its step names, and no other definition.** Each cell opens the action or `Init`, its part,
   the type invariant and the definitions the entry's hints name for it; the proofs of the stuttering step, of each
   `InvImplies<P>` and of a refinement open what they open by default and what their hints name; the base states no
   lemma. That is the skeleton as it was printed before 2026-12-07, so a theorem proved then proves the same
   obligations, and the count it records holds.
2. **An entry may declare `"opens": "reached"`.** Its proofs then open what their named definitions reach, and leave
   closed and cite by their lemmas the definitions of the three kinds above, as the amendments of 2026-12-07 say: for a
   model a person does not write, a flat module, whose definitions the generator names and whose steps no hint names.
   `DoorFlatProof` declares it. `EventJournalProof`, whose hints a person wrote and which records no count, declares
   none, and its next run is judged on what its hints name.
3. **The models manifest gains `opens`**, `named` (the default) or `reached`, on a theorem: a key added to its
   `pre-release` surface without a `v` bump (`schemas/sce-formal-models.v1.schema.json`), and another word is refused
   as the manifest is read.
4. **What a repository records.** Nothing: an entry that declares no `opens` is printed the skeleton it was printed
   at `dfb7d9fd1b`, and proves the obligations it recorded there.

**What is tested.** `sce-build/src/formal/tlaps_skeleton.rs`: a model with a table whose entry names, for `Init`, the
stuttering step, its action and its property, the table among the definitions of each, is printed each proof with what
it names and nothing it reaches, and a base of no lemma
(`a_proof_opens_what_its_entry_names_and_nothing_it_reaches`), and the same entry declaring `reached` cites the
table's shape from the cell that reaches it and has the base state it
(`an_entry_that_opens_what_it_reaches_cites_the_tables_it_reaches`); the tests of 2026-12-07 declare `reached`.
`sce-build/src/formal/theorems.rs`: an entry that declares either word, or none, is read so, and another word is
refused (`a_theorem_opens_what_it_names_unless_its_entry_declares_reached`); and the schema takes both words and
refuses a third (`the_models_schema_rejects_what_the_judge_refuses`).

## Amended 2026-12-14: a theorem written and never proved is owed

**What the gate and two runs showed.** Since `944765d6ceb` enrolled the theorems of `docs/formal/models.json` in the
formal-theorems gate, the hosted gate is red on main, from `7ea8195236`: "FAIL EventJournalProof: records no count of
obligations", and the same of `DoorFlatProof`. No commit has recorded a count of either (`git log -G'"obligations":
[1-9]' -- docs/formal/models.json` finds none): each was declared with `0`, the place `--record` writes a count, and
the judge refuses a theorem that records none before any tool runs. To record them, the main session ran `formal
theorems --record` at `15343089da5` with the pinned tools on the build machine: every theorem, `--jobs 4` and the
default guard of 14,400 s, ran 3.6 hours, about 42 CPU hours, printed no line, and was cancelled; `--only DoorFlatProof
--jobs 2 --guard 1800` ran 40 minutes, about 13,000 CPU seconds, printed no line, and was cancelled. The judge held
each module's line until every run had ended, so a cancelled run left nothing to read. Of `DoorFlatProof` this record
already says no run proved it whole: the third run of 2026-12-07 ended each module on `SIGABRT` at about 49 GB, and
the fifth left 31 obligations undecided at z3's bound. `EventJournalProof` has never been run whole.

**The decision: a gate declares only what has been shown to hold.** A theorem written and not proved is an open
obligation, not a claim, as TLAPS reports a step whose proof is `OMITTED` and never counts it proved. ADRs 0146 and
0217 give a theorem no such status, so the models manifest gains one.

1. **A theorem may declare `"owed"`**, a text that names what proving it waits on. It records no count (`0`, or
   none): one that records a count is refused as the manifest is read ("is owed and records N obligation(s)"), by the
   judge and by the schema (`schemas/sce-formal-models.v1.schema.json`: where `owed` is, `obligations` is at most
   0), and one whose text is blank is refused. The key is added to a `pre-release` surface without a `v` bump.
2. **The judge reads an owed theorem and proves it by no run.** Its line is "owed <T>: <what it waits on>; not proved,
   its skeletons read by SANY", and every module of its skeleton, and of its run without its part, is read by SANY
   alone, staged as a run of tlapm is, with the standard modules of proofs those modules read beside them; a module SANY
   refuses fails the judgement. Named by `--only`, an owed theorem is proved as any other; a run that proves it whole
   says so, and with `--record` writes its count and takes its `"owed"` out, in one edit of the text read back.
3. **The last line says what was proved:** "every theorem is proved" where the manifest owes none, "every theorem not
   owed is proved: N proved, M owed and read by SANY", or "no theorem is proved: M owed, each read by SANY and proved
   by no run". The judge, as before, passes a manifest of no theorem, as a consumer that proves none needs; the gate
   refuses one and prints how many it owes. What the gate proves is never empty: the fixtures' theorems are proved by
   the pinned TLAPS in its tests, each run once by name.
4. **Declaring a theorem owed is a change of what a check says** (ADR 0115 D11): it says less, as taking the theorem
   out does, so the isolation judge holds it ("declared owed, so no judgement proves it") to a commit of documents
   that gives a reason. A theorem owed no more, its count recorded, is no change of a check, as a count moved alone is.
5. **Each run of tlapm is told as it starts and as it ends**, on the standard error at once: "start <module> (<k> of
   <n>): tlapm, the run that counts" (or "the run that proves"), and "ended <module>: tlapm, <the run>, after <s> s:
   <count> obligation(s): <p> proved, <f> failed, <c> ended by a clock; <how it ended>; peak resident <MB> MB". The
   peak is the high-water mark of the tlapm process itself, not of the back ends it starts, read from
   `/proc/<pid>/status` (`VmHWM`) once a second while it runs; where there is none the line says no peak was read.
   These lines report; the verdict is still by counts and codes (ADR 0217).
6. **`EventJournalProof` and `DoorFlatProof` are owed**, each naming what it waits on.

**Open debts: what proving each needs.**

- `DoorFlatProof`: tlapm prepares every obligation by `let_normalize` and `except_normalize`, `Visit.map` visitors
  whose `hyp` maps every definition of the obligation's context, those a proof keeps hidden as much as those it opens
  ("What tlapm does with a chain of stages"): about 49 GB a module before the stages were operators of their own. Since
  then the fifth run proved the base's 109 obligations and `StepArrive`'s, and left 31 undecided at z3's bound, the
  same cells in every step. Proving it needs those cells decided within the bound (lemmas the flat module's generator
  states of them, or a change to tlapm that normalizes only what a proof opens, `map_visible_hyp`, which is the
  owner's call), and then one run that proves it whole, `--only DoorFlatProof --record`, within the memory of the
  machine it runs on.
- `EventJournalProof`: its hints are a person's, and since "a proof opens what its entry names" each cell is given
  only what they name. Proving it needs one run of `--only EventJournalProof --record`, the hints amended where a cell
  is not proved, read by the lines above as each module ends.

**What is tested.** `sce-build/src/formal/theorems.rs`: an owed theorem is read, and one that names nothing it waits
on or records a count is refused (`an_owed_theorem_names_what_it_waits_on_and_records_no_count`).
`sce-build/src/formal/tlaps.rs`: the lines of a run as it starts and ends
(`a_line_tells_each_run_of_tlapm_as_it_starts_and_as_it_ends`), a recorded count takes an `"owed"` out and moves
nothing else (`a_count_recorded_of_an_owed_theorem_owes_it_no_more`), and SANY is given the modules of proofs a
skeleton reads and no other (`sany_is_given_the_modules_of_proofs_a_skeleton_reads_and_no_other`).
`sce-build/src/formal/ending.rs`: the peak is read while a process runs
(`the_most_memory_a_run_held_is_read_while_it_runs`). `sce-build/src/formal/isolation.rs`:
`a_theorem_declared_owed_says_less_and_one_owed_no_more_says_more`. `sce-build/tests/formal_judge.rs`: an owed
theorem passes its declaration and one that records a count is refused
(`an_owed_theorem_records_no_count_and_is_read_with_the_pinned_tools`,
`an_owed_theorem_that_records_a_count_is_refused_with_exit_1`), and, with the pinned tools in the formal-theorems
gate, the fixture's theorems owed are read by SANY and proved by no run
(`an_owed_theorem_is_read_by_sany_and_proved_by_no_run`) and one named by `--only` is proved, recorded and owed no
more (`an_owed_theorem_proved_whole_by_name_is_recorded_and_owed_no_more`). The schema takes `owed` with no count
and refuses it with one (`the_models_schema_rejects_what_the_judge_refuses`).

## Amended 2026-12-15: TLC folds by the judge's loops

Item 1 of "the proof side reads core TLA+" left the text TLC and Apalache read to fold by Apalache's own
`ApaFoldSeqLeft` and `Repeat`, which TLC evaluates by their definitions in `Apalache.tla`: recursions, a level of
TLC's Java stack for each element or count, `ApaFoldSeqLeft` copying the rest of its sequence (`Tail`) at each level.
A fold of a few thousand passes spent the stack TLC's threads are given (ADR 0156, "Amended: a walk over a byte string
is a fold over its value"), and a fold of a protocol's 262140 bytes would cost the square of that count in copies as
well.

1. **A run of TLC that reads Apalache's modules evaluates both folds by the judge's loops**: a class the judge carries
   (`sce-build/src/formal/tlc/Folds.java`), compiled in the run's directory by the pinned JDK against the pinned TLC as
   its writer of the labelled graph is, and named as the index of TLC's overrides (the system property
   `tlc2.overrides.TLCOverrides`), so TLC replaces each definition by a method that applies the step once for each
   element or count, in order. This is TLC's own mechanism for an operator a Java method evaluates, the one the
   community modules evaluate their folds by. Apalache reads the same text and unrolls its folds by their names as
   before; tlapm reads the other text of `Iteration`, which nothing here changes, and no module of the semantics
   changes.
2. **The two texts stay held to one fold.** `IterationLaws` runs under TLC with Apalache's modules, so it now holds the
   judge's loops to the folds tlapm reads on every input of its domain; `formal::tlc::tests::
   a_fold_of_a_protocols_length_is_judged_by_tlc`, which formal-models runs by name, folds 262140 elements in order by
   each strict fold of `Values`.

## Sources

Lamport, *The Temporal Logic of Actions*, TOPLAS 16(3), 1994; Lamport, *Specifying Systems*, 2002; Abadi and Lamport,
*The Existence of Refinement Mappings*, TCS 1991; Chaudhuri, Doligez, Lamport and Merz, *Verifying Safety Properties
with the TLA+ Proof System*, IJCAR 2010; Cousineau, Doligez, Lamport, Merz, Ricketts and Vanzetto, *TLA+ Proofs*, FM
2012. **Not checked against their texts for this record, and to be checked before a step relies on them:** the exact
statement of INV1 and of the rule `PTL` in the pinned tlapm's standard modules; the obligation-status output format
of tlapm at the pinned commit.
