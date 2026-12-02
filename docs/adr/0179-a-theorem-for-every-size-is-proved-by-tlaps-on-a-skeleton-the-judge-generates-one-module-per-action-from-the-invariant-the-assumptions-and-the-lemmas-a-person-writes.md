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

## Sources

Lamport, *The Temporal Logic of Actions*, TOPLAS 16(3), 1994; Lamport, *Specifying Systems*, 2002; Abadi and Lamport,
*The Existence of Refinement Mappings*, TCS 1991; Chaudhuri, Doligez, Lamport and Merz, *Verifying Safety Properties
with the TLA+ Proof System*, IJCAR 2010; Cousineau, Doligez, Lamport, Merz, Ricketts and Vanzetto, *TLA+ Proofs*, FM
2012. **Not checked against their texts for this record, and to be checked before a step relies on them:** the exact
statement of INV1 and of the rule `PTL` in the pinned tlapm's standard modules; the obligation-status output format
of tlapm 1.5.0.
