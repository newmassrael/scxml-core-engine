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
- Amended by: ADR 0221 (2026-12-10): a part of the invariant may range over a set, proved at a new element of it
  (D2's cells), the type invariant may be declared by its parts, a cell for each (D2, D3), the invariant's definition
  is held to the conjunction the entry reads before tlapm runs (D4), and a theorem may declare a bound of z3's work,
  printed into every module of its skeleton (D3).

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

## Sources

Lamport, *The Temporal Logic of Actions*, TOPLAS 16(3), 1994; Lamport, *Specifying Systems*, 2002; Abadi and Lamport,
*The Existence of Refinement Mappings*, TCS 1991; Chaudhuri, Doligez, Lamport and Merz, *Verifying Safety Properties
with the TLA+ Proof System*, IJCAR 2010; Cousineau, Doligez, Lamport, Merz, Ricketts and Vanzetto, *TLA+ Proofs*, FM
2012. **Not checked against their texts for this record, and to be checked before a step relies on them:** the exact
statement of INV1 and of the rule `PTL` in the pinned tlapm's standard modules; the obligation-status output format
of tlapm at the pinned commit.
