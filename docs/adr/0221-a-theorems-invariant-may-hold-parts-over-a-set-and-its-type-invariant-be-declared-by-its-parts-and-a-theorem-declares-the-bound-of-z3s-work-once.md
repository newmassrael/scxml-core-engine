# ADR 0221 — A theorem's invariant may hold parts over a set and its type invariant be declared by its parts, each a cell of its own, and a theorem declares the bound of z3's work once, printed into every module tlapm reads

- Status: Accepted (2026-12-10, at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked).
- Date: 2026-12-10
- Requested by: a downstream consumer, 2026-12-10, proving a transport whose invariant is a conjunction of facts about
  each link: four forms of the manifest entry of a theorem, (1) a part over a set, proved at one element of it as a
  cell of its own; (2) the type invariant by its conjuncts, a cell for each; (3) a bound of z3's work declared by the
  theorem; (4) optionally, the cases of a refinement step.
- Scope: the declaration of a theorem and its checks (`sce-build/src/formal/theorems.rs`), the words of a definition
  (`sce-build/src/formal/tla_lex.rs`), the skeleton (`sce-build/src/formal/tlaps_skeleton.rs`), what a commit changes
  (`sce-build/src/formal/isolation.rs`), the wire schema `schemas/sce-formal-models.v1.schema.json` (pre-release) and
  the fixture `sce-build/tests/fixtures/formal_theorems`.
- Amends, each gaining an "Amended by: ADR 0221" line in this landing: ADR 0179 D2 (the cells of a step), D3 (the
  manifest entry) and D4 (what is refused before tlapm runs); ADR 0217 D2 (where a bound of z3's work is declared) and
  its rejected alternative of a bound in the manifest.
- Related: ADR 0169 D6 (the key of a discharged module), ADR 0146 (the formal judges and their codes).
- Amended by: ADR 0179 (2026-12-11, "Amended 2026-12-11: step 5 on the judges of ADRs 0217, 0220 and 0221"): D2,
  a theorem on a Houdini record declares its type invariant by its parts, each a candidate of the entry, and one that
  declares it by its name alone is refused; D1 and D3, a cell of a part over a set cites the lemmas of what its proof
  leaves closed, which the base, under the budget's `USE`, states.

## Context

A theorem's invariant is `Inv == TypeOK /\ C1 /\ .. /\ Cn` (ADR 0179 D2), and each part `Ci` is a cell, one step of
each action's module with its own leaf. The consumer's invariant states facts of every link, `\A j \in Links : P1(j)
/\ .. /\ Pm(j)`. Declared as one part, that quantifier is one cell whose leaf must prove every `Pi` at once, and
the consumer measured such a leaf exhausting z3's budget where each `Pi` alone, at one link, discharged at once. The
same holds of its type invariant, a conjunction of a dozen facts of types, one cell. Its proofs also need a bound of
z3's work above the judge's default (ADR 0217 D2), which it could only write as `SMTT("rN")` in a module of its own:
the generated modules are never edited (ADR 0179 D2), and a `USE` is not carried by `EXTENDS` (ADR 0217 D2), so
the bound reached no generated leaf.

## Decision

### D1. A part over a set is proved at a new element of it

A part may be declared as `{"name": "P", "over": {"name": "j", "set": "S"}}`: `P` is defined with one argument,
`S` is an expression of the model, and `j` names the element the cells of `P` are proved at. The invariant is then
`TypeOK /\ C1 /\ .. /\ Cn /\ \A x \in S : P1(x) /\ .. /\ Pm(x)`, with a quantifier for each set: the parts of no
argument first, then the parts over each set, the parts over one set together and naming their element once.

In the module of an action `A`, the parts over `S` are proved as follows:

- one step states their conjunction over `S`, `\A j \in S : P1(j) /\ .. /\ Pm(j)`, of the state before the step,
  by `OBVIOUS` from `Inv`, whose definition the module uses;
- for each `Pi`, a cell `ASSUME NEW j \in S PROVE Pi(j)'`, whose first step is the group at `j` before the step (by
  the conjunction over `S` and the cell's own label, which TLAPS hides in a named step's own proof), and whose `QED`
  is `BY` those, `DEF A, Pi, TypeOK` and the cell's hint;
- the quantifier, `(\A j \in S : P1(j) /\ .. /\ Pm(j))'`, assembled `BY` the cells; the `QED` of the step cites
  it with the other cells, `DEF Inv`.

`InitInv` proves each `Pi` at a new element the same way, `BY` its label, `DEF Init, Pi, TypeOK`, and assembles the
quantifier. A hint addresses the cell by the part's name, as any part's (`hints.actions.<A>.parts.<Pi>`,
`hints.init.parts.<Pi>`), and `without` may name a part over a set: the invariant without it keeps the rest of its
group (D4 of ADR 0179).

The invariant's definition must be the conjunction its declaration reads. The judge compares words, and parses no
formula: the words of the definition (`tla_lex` reads each definition's words up to the next unit of its module) are
read with every `/\` and `\land` and every parenthesis left out and `\forall` read as `\A`, so a conjunction on one
line, as a list of bullets or in parentheses reads the same; they must be the type invariant, each part of no argument
in order, and for each set `\A`, an element, `\in`, the words of the set, `:`, and each part applied to that element,
in order. The element may be any name, the same throughout its quantifier. An invariant defined otherwise, a conjunct
added, left out or moved, is refused by name before any tool runs. This holds of every theorem: ADR 0179 D2 already
named the invariant `TypeOK /\ C1 /\ .. /\ Cn`, and a definition of another shape failed only at the `QED` of every
step, after the whole run.

Also refused: a part of no argument after a part over a set; the parts over one set apart, or naming its element
otherwise than the first of them; an element an action names as a parameter (a cell's `NEW` would declare it again
beside the action's), or that a module the theorem reads defines or declares; a part over a set defined with other
than one argument, and a part of no argument defined with any.

### D2. The type invariant may be declared by its parts

`"type_invariant": {"name": "TypeOK", "parts": ["TV1", .., "TVn"]}`, of at least one part, each defined with no
argument; `TypeOK` is then defined as `TV1 /\ .. /\ TVn`, held by the comparison of D1. Each part is a cell of its
own, `TVi'` `BY DEF A, TVi, TypeOK` and its hint, in place of the one cell `TypeOK'`, and every leaf keeps the type
information: each module uses `DEF TypeOK, TV1, .., TVn, Inv`. A hint addresses the cell by `TVi`; a hint to
`TypeOK` itself, which has no cell, is refused as any hint to no cell is. A part of the type invariant is no part of
the invariant, `TypeOK` is none of its own parts, and `without` names a part of the invariant only: the run without a
part keeps every leaf's types, so what it fails for is the part.

### D3. A theorem's budget is printed into every module, in tlapm's spelling

`"budget": {"smt": "rN"}`, `N` a count from 1 to 1431 written with no leading zero (1431 units of 3,000,000 are the
most z3's 32-bit `rlimit` counts to; the pinned tlapm reads more spellings, `R` and a fraction among them, and the
manifest admits one). Every module the skeleton writes, of the theorem and of the run without its part, then holds
`USE SMTT("rN"), Zenon` after its `EXTENDS`.

This is ADR 0217's one mechanism, not a second: the bound is declared in the proof, in tlapm's syntax, and reaches z3
as before (tlapm writes `(set-option :rlimit N)` into the obligation's file, and the judge's solver command gives z3
that bound in place of its default and reports the work against it). What ADR 0217 rejected was a bound the judge
reads from the manifest and gives z3 beside the proof, which could disagree with a bound the proof declares. Here the
manifest is where the generated proof is written from (ADR 0179 D2), so it is the one place a person can write that
`USE`; the judge's solver command never reads the manifest. A theorem that declares none prints nothing, and its
obligations are given the judge's `DEFAULT_RLIMIT`, as ADR 0217 D2 says.

`Zenon` follows the budget because the methods a `USE` names replace tlapm's `--method` for every obligation after it
(`Prep.find_meth` of the pinned tlapm), and `SMTT("rN")` alone would leave z3 the only method. With `Zenon` the
methods stay the judge's `DEFAULT_METHODS`, `smt,zenon`, in that order: the budget moves z3's bound and nothing else.
A step whose proof names its own method (`PTL` among them) is given that one, as before.

The budget is part of each module's text, so it is part of each module's discharge key (ADR 0169 D6) with no field
added: a module proved under one bound is never read from the cache under another.

### D4. The cases of a refinement step are not declared

A refinement step module per action (ADR 0179 D2) proves one goal, `[P!Next]_P!vars`, and takes the facts and
definitions of a hint (`hints.refinement.actions.<A>`). A case split of that goal is a lemma the person writes in a
lemma module and the hint cites, a proof a person reads and tlapm checks like any other. A declared list of cases would
be a second statement of the promise's `Next`, which the promise's own module defines, and the judge would have to
hold the two together; no measurement so far shows a refinement step that a lemma per case does not discharge. This is
revisited when one does.

### D5. Every refusal is a declaration

Each refusal of D1 to D3 is a manifest not as the tree is, the kind `formal/declaration` names (ADR 0146), refused
before any tool is admitted, each by the theorem's module and the names it concerns; no diagnostic code is added. The
wire schema (pre-release) holds the shapes, a part as a name or an object of `name` and `over`, a type invariant as a
name or an object of `name` and at least one part, and a budget of `r` and a count from 1; the judge holds the rest:
the order of the parts, the words of the definitions, the elements, and a count past 1431.

## Consequences

- An invariant over a set of any size is proved one element at a time, each fact a cell whose failure names it, and
  the leaf of a cell is no larger than one fact at one element.
- A type invariant of many facts is proved fact by fact, and each leaf still has every fact of types.
- A theorem whose invariant is not `TypeOK /\ C1 /\ ..` as declared, which tlapm refused at the end of every action's
  module, is refused by name before tlapm runs. No theorem declared before this record changes: the fixture's was
  defined so.
- A declared budget moves the key of every module of its theorem; with none, every key is as it was.
- The fixture holds a second model, `Links`, whose theorem has parts over a set, a type invariant by its parts and a
  budget, proved by the pinned TLAPS in the formal-theorems gate
  (`the_theorem_by_parts_over_a_set_is_proved_within_its_budget`), its run without its part over a set leaving the
  property it implies unproved.

## Alternatives rejected

- Parsing the invariant's definition to compare it with the declaration as formulas: a parser of TLA+ expressions is
  a second front end beside SANY's. The comparison of words admits the layouts one conjunction is written in and
  refuses every other, and tlapm still checks the `QED` that unfolds the definition.
- Leaving the invariant's definition unchecked: a mismatch then shows as an unproved `QED` in every action's module
  after the whole run, named as a step and not as the declaration.
- Declaring the parts of the type invariant as parts of the invariant: `without` could then take one out, and the run
  without it would fail for the types its leaves lost, not for the part.
- A budget per action or per cell in the manifest: a cell that needs another bound is given a lemma with
  `BY SMTT("rN")`, which a hint cites; one bound per theorem keeps its modules' keys moving together.
- `USE SMTT("rN")` alone: Zenon would no longer be tried on any obligation of the module.
- Giving the budget on the solver's command line per theorem: the bound would be read beside the proof, the second
  spelling ADR 0217 rejected.

## Verification

- `sce-build/src/formal/theorems.rs`: a theorem by parts over a set, of its type invariant by parts and with a budget
  is declared; every layout of the conjunction is read as the same and every other shape refused; each refusal of the
  order of the parts and of the elements; the count of a budget.
- `sce-build/src/formal/tlaps_skeleton.rs`: the golden text of a step module and of the top module of such a theorem,
  of the run without a part over a set, of a hint reaching the cell of a part over a set and of a part of the type
  invariant, and of the budget printed in every module and in no module of a theorem without one.
- `sce-build/src/formal/tlaps.rs`: a budget moves the key of every module of the skeleton.
- `sce-build/src/formal/isolation.rs`: parts declared as objects are proof.
- `sce-build/tests/formal_judge.rs`: the fixture's two theorems declared whole; an invariant defined otherwise, a
  type invariant defined otherwise and a part out of its place refused by the command; and, with the pinned tools,
  the theorem of `Links` proved within its budget and every printed skeleton read by SANY.
- `sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs`: the schema reads the new forms and refuses
  their malformed shapes.
