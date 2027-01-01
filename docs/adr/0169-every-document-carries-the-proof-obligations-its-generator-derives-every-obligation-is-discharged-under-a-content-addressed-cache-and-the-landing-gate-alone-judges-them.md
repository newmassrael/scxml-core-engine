# ADR 0169 — Every document carries the proof obligations its generator derives, every obligation is discharged under a content-addressed cache, and the landing gate alone judges them

- Status: Accepted (2026-11-29), with the settlements and amendments R1 to R4 of "Review and acceptance". Proposed the same day, written under the owner's standing rule: the most long-term correct structure,
  textbook in its foundations, cost ignored. The main session reviews it and accepts it, or returns it with its
  amendments. Amended before review (2026-11-29) by six additions the owner approved, relayed by the main session: D10
  to D15.
- Amended by: ADR 0263 (2027-01-01): a map's or a set's type may name `lookup:sorted`, a binary search of its keys
  in order, with its own cost contract (`KeyedSearch`); the hash index is what a type that names no lookup keeps.
- Amended by: ADR 0179 (2026-12-02, the owner): D6's cache holds a TLAPS module's per-obligation statuses, keyed by
  the digest of the module, of every module it reads, and of the pinned tlapm and its back ends.
- Amended 2026-12-07: the commands of D5 and D14 built for a downstream repository, order steps 4 and 13 in part,
  and what the two decisions left open settled (section "Amended 2026-12-07").
- Amended 2026-12-09: D3's table as data of the generator, order step 9, the rows whose construct names its
  property derived and a promise the generator does not hold refused (section "Amended 2026-12-09").
- Amended by: ADR 0115 D16 (2026-12-09, the main session under the owner's standing rule): the manifest lists each
  invariant of a machine's own state a properties document states, a kind of its own (`invariant`), under each
  exploration of its machine the set of documents holds, discharged by TLC and keyed by what the properties judge
  reads; D5's "a document of another kind derives none yet" no longer holds of a properties document that states one.
- Amended 2026-12-11: the term of a bound and a cost gains three kernels, the least, a CBOR head's argument and a
  quotient rounded up, each monotone in its part, and a codec's frame is computed as a term (section "Amended
  2026-12-11: the frame of a codec in the one algebra, and three kernels").
- Amended 2026-12-17: D9's command is built, `sce-codegen param-bounds`, the least bound every call of a set of
  documents hands a parameter that states none, by a census of the calls with `algorithm/param-unbounded`
  deferred; a bound parameter stays instantiated per import, never per call site (section "Amended 2026-12-17").
- Date: 2026-11-29
- Requested by: the owner, after the incident the Context states, who asked for the long-term, textbook structure,
  whatever it costs.
- Amended by: ADR 0214 (2026-12-08, the main session under the owner's standing rule): D3's row for a binding that
  declares `ordering:`, `delivery:` or `receipt:` is read where the channel is modelled, the wire of a deployment's
  product, which is given the weakest channel the binding allows; a machine judged alone is given none.
- Amends, each in the landing that moves it (each amended document gains an "Amended by: ADR 0169" line there):
  - ADR 0115: "The levels" gain a level 0, the generic obligations every document holds whatever it declares (D2); D5
    (a formal manifest is complete in both directions against the derived obligations, not only against the files of
    the tree, D5 here); D15 ("a document that declares nothing is judged as it was" becomes: a document that declares
    nothing holds D2's obligations, and one that uses a construct of D3's table declares the property the table
    names).
  - ADR 0156: D4 (obligations are derived for every document of every kind, with or without a model, and written into
    one manifest, D5 here); D7 (thinness is the property of D11, decided by a proof under havoc seams; the rule D7
    states stays as the condition under which a seam's bounded harness proof is complete); D11 and D14 (the trusted
    base and the limits gain the obligation deriver, the cost analysis and the discharge cache, D8 and D15 here); D17
    (a `<sce:while>` with no measure states `max-iter`, which is the bound `loop-passes` names; the obligation that a
    statement classed total never fails is an entry of the manifest).
  - ADR 0118 (Proposed): its D2 term (constants and named limits under `+`, `*` and `max`) is the one algebra of every
    bound and every cost; its D3 part with no bound is refused where it was reported (D2 here). Open question 2
    settles the order if ADR 0118 is not accepted first.
  - ADR 0120 as amended 2026-11-25, and ADR 0160 D1: the discharge of an obligation is never `ci_only` (D7).
  - ADR 0146: the commands `sce-codegen formal obligations` (D5) and `sce-codegen formal allowlist` (D14);
    `docs/formal/models.json`, `proofs.json` and `traces.json` gain the field `discharges`, added without a version
    bump under the registry's policy (D5); D5's list of manifests gains the obligation manifest, the discharge record
    and the grandfather list.
  - ADR 0133: its classification is the discharge of the totality obligation; its rule is unchanged.
  - ADR 0164 D8 and ADR 0166 D4 and D7: structural recursion discharges termination; a generic's cost is a term in its
    bound parameters, compared once on the generic where the comparison is symbolic and on each instance otherwise.
  - `SCE_FORGE.md` §4.12 and `docs/SCE_ACCEPTED_SUBSET.md` §2.15 ("An algorithm's map slot", whose parameter "states
    no bound"): every parameter of a list, map, set, text or byte string states its bound (D2).
  - `SCE_ERROR_CONTRACT.md` and the appendix of `docs/SCE_ACCEPTED_SUBSET.md`: the codes of D16.
  - `SCE_WIRE_CONTRACTS.md`: the rows of D5, D6, D9 and D14.
  - bx RFC 0024 (the integrator judges the obligations of the candidate, D7) and RFC 0084 (a discharge is a verdict
    reused by its key, D6).
- Scope: this record decides the structure, the refusals and the order. It changes no code, no document and no
  generated output. Each step lands with a test that fails without it.
- Related: ADR 0002 (no liveness diagnostic), ADR 0050 (a bound is read by name), ADR 0077 and ADR 0086 (a bound is
  part of a type), ADR 0085 (the causal route), ADR 0094 (a source hash covers what a document reads), ADR 0097 (a
  content-addressed action cache), ADR 0108 (maps), ADR 0111 (links), ADR 0119 (quantities), ADR 0132 (a delayed-send
  queue sized by its document), ADR 0145 (a gate runs in a pulled image), ADR 0150, 0151, 0152, 0153 and 0157 (the
  constructs of D3's table).

## Context

### The incident

- `stdlib/mesh/causal_cut.scxml` landed on 2026-11-08 (`9d636241689`, "Write the causal delivery rule as standard Mesh
  algorithms"). It takes `members: uint32` and `known: list<record:Known>`, with no bound, and returns
  `list<record:Entry>[64]`. For each entry of `known` its body walks the members it has collected (`holders`, at most
  64) and, for each, walks `known` again: `K * H * K` innermost tests for `K` entries and `H <= 64` members. A
  member's vector names up to 64 authors, so in a view of 64 members `K` reaches `64 * 64 = 4096` and one call makes
  about `4096 * 64 * 4096`, 1.07e9, innermost tests. The Rust Mesh core calls it from `stable_cut`
  (`backends/rust/mesh/src/causal.rs`), building `known` from every row it holds, on every receive.
- A world test hung on main from 2026-11-08 to 2026-11-29, and nobody read it: the workspace CI lane was already red
  for other reasons, and the landing gate judges only a fast set (ADR 0120 as amended 2026-11-25, `ci_only` in
  `tools/git-hooks/gate_registry.py`), which hosted CI audits after landing.
- The answer the algorithm computed was right. What failed was a property no obligation covered, its cost, on an input
  that had no bound. A rewrite that walks `known` once per author, `O(K * V)` for a view of `V`, was written on
  2026-11-29 and is not on main as this record is written.

Three defects made the incident, and each is structural: a type with no bound was admitted where every other type
states one; no obligation stated a cost, so no tool computed one; and a red verdict could stand on main for three
weeks because the place that judged a landing did not judge it and the place that ran it judged nothing.

### What the tree holds, read at `a5dffc29b7d`

- **Bounds.** Every variable, local, return value and event field states a bound (ADR 0077, ADR 0086, ADR 0108). A
  parameter of an algorithm is "a view of its argument and states no bound" (`docs/SCE_ACCEPTED_SUBSET.md` §2.15). 106
  parameters of a list, map, set, text or byte string state none: 68 in 49 documents of `stdlib/`, 37 in 34 test
  fixtures and one in `sce-build/kind-examples/algorithm.scxml`.
- **Termination.** `<sce:foreach>` walks a copy of a bounded collection (ADR 0156 D17). `<sce:while>` takes an
  optional `max-iter` (`schemas/sce-forge-ext.xsd`), and `<sce:decreases>` is parsed and refused by name (ADR 0164 D8,
  ADR 0115 D10). A while loop with neither is accepted.
- **Totality.** ADR 0133: the interval analysis of `sce-build/src/forge/int_ranges.rs` proves an operation safe or the
  algorithm declares `may-fail` or is refused (`algorithm/undeclared-integer-failure`); a codec refuses by name what
  it cannot decode (`sce-build/src/forge/codec_totality.rs`).
- **Cost.** Nothing computes one. ADR 0118, proposed, computes a codec's size as a term of named limits and a
  machine's state bound as one, or names the part with none. `sce-build/src/microstep_bounds.rs`,
  `internal_queue_bound.rs`, `scheduler_bound.rs` and `send_id_bound.rs` size the runtime's buffers from a document's
  tree.
- **Obligations.** ADR 0156 D4 decides that the obligations of a document with a model are generated; none is. The
  formal manifests (`docs/formal/models.json`, `proofs.json`, `traces.json`, `quantities.json`) are written by hand
  and judged complete against the files of the tree (ADR 0146 D5), never against a list of what must be proved:
  `proofs.json` declares nine proved files, each naming the record it serves.
- **Domain properties.** A document that declares none "is judged as it was" (ADR 0115 D15). `<sce:noninterference>`
  (ADR 0151 D7), the subscription model (ADR 0152 D10) and a protocol's refinement (ADR 0156 D6) are each required by
  their record's prose and by no check on a document that uses the construct.
- **Seams.** ADR 0156 D7 decides that a seam declares a contract, that the generator writes its harness, and that
  "thin is a rule a program checks" over the seam's body. None of it is built.
- **Judging.** A landing judges what fits its budget (ADR 0160 D1 and D2); a gate that does not fit is `ci_only` and
  is audited after landing.
- **A list kept by hand drifts.** `SCE_ERROR_CONTRACT.md` §5 records that the code table, kept by hand until
  2026-08-12, named 96 of 346 codes while it said it was complete; it is generated now.

## The textbook structure

- **A check that can be bypassed is advice.** A reference monitor mediates every access, cannot be tampered with by
  what it judges, and is small enough to be verified (Anderson 1972); complete mediation, economy of mechanism and
  separation of privilege (Saltzer and Schroeder 1975). For a repository the access is a write to main.
- **The obligations of a program are a function of its text.** Floyd 1967 and Hoare 1969 attach a verification
  condition to each construct; a verification-condition generator derives them from the program's semantics (Dijkstra
  1975; Barnett et al. 2005, Boogie; Filliatre and Paskevich 2013, Why3; Leino 2010, Dafny). A list of obligations
  kept beside the program is a second specification of it.
- **What is undecidable in general is made decidable by restricting the language, and the restriction is part of the
  claim.** No procedure decides termination or any nontrivial semantic property of a general program (Turing 1936;
  Rice 1953). A program of bounded loops always ends and its running time is bounded by a function computed from its
  text (Meyer and Ritchie 1967, LOOP programs); sizes written into types give reactive programs termination and bounds
  (Hughes, Pareto and Sabry 1996, sized types). Model checking a finite-state system is decidable (Clarke, Emerson and
  Sistla 1986; Vardi and Wolper 1986); with unbounded FIFO channels it is not (Brand and Zafiropulo 1983), nor for a
  family of every size (Apt and Kozen 1986). A claim checked within bounds is a theorem about those bounds (Biere,
  Cimatti, Clarke and Zhu 1999).
- **A resource bound is computed from the program.** Wegbreit 1975; cost relations (Albert, Arenas, Genaim, Puebla and
  Zanardini 2012); SPEED (Gulwani, Mehra and Chilimbi 2009); multivariate amortized resource analysis (Hoffmann,
  Aehlig and Hofmann 2012); worst-case execution time with loop bounds as flow facts (Wilhelm et al. 2008). The bound
  is a function of the input sizes; on inputs that are bounded, its value at the bounds is a number a budget holds. A
  reaction of a synchronous program is bounded by hypothesis, and the hypothesis is checked against the environment's
  deadline (Berry and Gonthier 1992).
- **An inductive invariant is checked one step at a time** (Floyd 1967; k-induction, Sheeran, Singh and Stalmarck
  2000), so a type or a bound invariant costs one step per transition, never a search of the reachable states.
- **A component is proved against an environment that is any environment its assumption allows** (Jones 1983,
  rely-guarantee; Abadi and Lamport 1995, assume-guarantee; Kupferman and Vardi 1996, module checking). An
  implementation of the environment is not modelled: its choice is a nondeterministic value (havoc, as Boogie writes
  it).
- **A contract is checked where it is crossed, and a violation blames the side that broke it** (Meyer 1992; Findler
  and Felleisen 2002). A monitor of a run answers only what a finite prefix can show (Bauer, Leucker and Schallhart
  2011).
- **Confinement**: a program that may leak does so through any channel it can write, storage channels included
  (Lampson 1973); a frame says what a call may change (McCarthy and Hayes 1969; Reynolds 2002).
- **A waiver is a record**: a deviation names the rule, the place and the reason, and is approved and counted (MISRA
  Compliance:2020; Rust's lint reasons, RFC 2383). A suppression with no reason is the shape no count sees.
- **A baseline only shrinks.** An analysis is adopted on a large code base by reporting only what a change adds
  against a baseline (Sadowski et al. 2018; Distefano et al. 2019); a baseline that may grow constrains nothing.
- **A result is reused by the hash of what it read** (Merkle 1987; Dolstra 2006, Nix; Mokhov, Mitchell and Peyton
  Jones 2018, constructive and verifying traces). A certificate is checked by a small checker rather than trusted
  (Necula 1997, proof-carrying code; Barendregt and Wiedijk 2005, the de Bruijn criterion); who produced a result is
  attested (Torres-Arias et al. 2019, in-toto).
- **The merge result is what is tested before it lands** (the "not rocket science" rule, ADR 0160 D1).
- **A generator is trusted by checking each output** (Pnueli, Siegel and Singerman 1998; Necula 2000), as ADR 0156 D11
  has it.

## Decision

### D1. Five layers, and one point that judges

| Layer | Does | Decides |
|---|---|---|
| The document | declares: its types with their bounds, its budgets, its domain properties, its seams' contracts, its exemptions | nothing about itself |
| The generator | derives the obligations of a document, and of a set of documents, from the one typed tree the emitters lower (`StaticScope`, the algorithm scope), as a pure function of the documents, the build's limits and its own version | which obligations exist |
| The build | discharges each obligation: by a check inside the generator (well-formedness, the interval analysis, the cost term), by TLC, Apalache, TLAPS, Verus, Kani or CBMC, each pinned (ADR 0146 D3), and writes a discharge record | nothing: it only runs |
| The judge | the landing integrator (bx RFC 0024) with the server's rule that only the integrator moves main (ADR 0160 D6): a candidate lands only if every obligation of its exact tree has a passing discharge (D7) | whether main moves |
| The editor | an editor, a language server or the authoring MCP calls the same `sce-codegen` at the pinned revision and shows the obligations and the cached discharges early | nothing |

- **The generator is the only source of the list.** It is the one program that reads a document's semantics; a list
  kept elsewhere is a second statement of them, and drifts (the code table of the Context). A person writes what a
  document declares and, where no procedure finds one, a proof; the person never writes which obligations exist.
- **The build only runs.** A discharge record is a fact about one obligation and its inputs (D6), not a verdict about
  a change.
- **The judge is a reference monitor** (Anderson 1972). Complete mediation: the server's rule makes the integrator the
  only write path to main. Tamper-resistance: the judge derives the candidate's obligations with the candidate's
  generator and with the base's (D7, the derivation is monotone), so a change cannot drop an obligation and the code
  it guarded in one step. Small enough to verify: what the judge itself computes is a set inclusion over content
  hashes and a check of attestations; every proof is the provers'.
- **The editor shows and never judges.** It has no logic of its own: its answer is the command's, byte for byte. A
  difference between the editor and the judge is a defect of the editor's pin.
- **Why not the editor.** It is not on the write path: a change made without it, or with it switched off, reaches the
  queue all the same. It runs on a developer's machine, outside the trusted base, under settings the judge does not
  see. A check only an editor runs is a lint.
- **Why not the compiler alone.** A compiler sees one compile unit at one moment. Several obligations are facts about
  a change and a whole tree: that every obligation of the merge result is discharged, not of the branch; that the
  derivation did not narrow between the base and the candidate; that the exemption ledger and the grandfather list
  moved only as D4 and D9 allow; that `docs/formal/proofs.json` and the manifest agree in both directions. A compiler
  that ran every prover would also make every build depend on the provers' cost and their pins, and would be bypassed
  by the flag that turns it off. The generator derives and checks what one document decides (D2's checks inside it
  refuse a document at once, in the editor as at the gate); what needs the change and the tree is the judge's.

### D2. The generic obligations of every document

Every document of every kind carries these, derived with no input from its author. They are what every document holds
whatever it declares: level 0 of ADR 0115's levels.

1. **Well-formed.** The grammar (`schemas/sce-forge.xsd`, `sce-forge-ext.xsd`), the types and every validation rule.
   Discharged by the generator; listed so it is counted and its discharge cached.
2. **Total.** No operation fails at run time unless the document declares the failure: an integer leaving its width, a
   division by zero, an index out of range, a store past a bound, a decode of bytes that are not a value (ADR 0133,
   ADR 0077). Discharged by the interval analysis, and, for a document with a model, held again by TLC on every state
   it explores (ADR 0156 D17, "the obligation that it never fails").
3. **Ends.** Every loop and every recursion ends, and every macrostep ends:
   - an algorithm's language is a language of bounded loops (Meyer and Ritchie 1967): `<sce:foreach>` walks a copy of
     a collection of bounded length; a `<sce:while>` states `max-iter` or a measure (`<sce:decreases>`, ADR 0115 D10),
     and one with neither is refused (`algorithm/while-unbounded`); a pass past `max-iter` is a declared failure; a
     recursion takes disjoint parts of one argument (ADR 0164 D8);
   - a statechart's macrostep ends when its eventless transitions and its raised events are bounded: the internal
     queue bound of ADR 0133 D5 and ADR 0156 D17's `MacrostepsEnd`.
4. **Bounded.** Every collection a document holds or receives has a bound stated in its type: every variable, local,
   return and field already does; **every parameter of a list, a map, a set, a text or a byte string now does too**,
   as a number, a named limit (ADR 0050) or a bound parameter (ADR 0166, `[$N]`). A parameter stays a view of its
   argument (no copy is made), and its bound is a precondition of the call: held statically at a call from a document
   (the argument's bound is at most the parameter's, as ADR 0086 holds a bound), and at a call from a host by the type
   each lane gives the host, a view that carries the bound and is built only by a conversion that refuses a longer
   value. A parameter with no bound is refused (`algorithm/param-unbounded`). A part of a machine's state with no
   bound (ADR 0118 D3: an internal queue a loop of raises grows, delayed sends a loop schedules) is refused
   (`obligation/state-unbounded`), where ADR 0118 reported it.
5. **Within its budget.** The generator computes a static bound on the cost of each algorithm call and of each
   macrostep, as a term of ADR 0118 D2's algebra over the declared bounds:
   - **The unit** is a tick: one per statement executed and one per operator or read of an expression. A built-in
     operation (a text comparison, `has`, a `put`, a codec's read) costs a term of its operands' bounds that its entry
     in `sce-build/src/forge/intrinsic_registry.rs` declares as part of its contract, the worst case over the lanes,
     which every lane must meet (D8).
   - **The rules** are syntax-directed: a sequence costs the sum of its parts; an `<sce:if>` its conditions and the
     largest of its branches; a `<sce:foreach>` over `x` costs `|x| * (1 + body)` with `|x|` at most the bound of `x`;
     a `<sce:while>` its `max-iter`, or the bound the interval analysis gives its measure's first value, times its
     condition and body; a call the callee's term with the callee's bounds replaced by the arguments' (a summary per
     algorithm, composed, as cost relations compose); a recursion of ADR 0164 D8 at most its node bound of activations
     of its body; a macrostep the largest chain of microsteps the internal queue bound admits, each its exits, its
     transitions' content and its entries, the blocks of a state one macrostep does not come back to counted once (the
     second amendment of 2026-12-31).
   - **The result is a polynomial** in the bounds with natural coefficients and `max`, monotone in every bound, so its
     value at a build's limits bounds every smaller input. It is an upper bound, not an estimate: worst case, never
     expected cost (an expected cost is a quantity of ADR 0119).
   - **The budget** is what the document declares (`<sce:budget ticks="..."/>` on an algorithm's signature or a
     statechart's root, a number or a term of named limits, held at 2^64 - 1 where the build's limits take it past that:
     the third amendment of 2026-12-31), or else its kind's default: Open question 1 proposes 2^24
     ticks for an algorithm call and 2^26 for a macrostep. A deployment may declare a budget per reaction, the
     deadline of the synchronous hypothesis (Berry and Gonthier 1992), which every machine's macrostep in it must
     hold.
   - **The obligation** is that the term's value at the build's limits is at most the budget. The bounds are part of
     the claim: a build at other limits (`--limit`) is another obligation, with another key (D6). A refusal prints the
     term and its value: "the cost of a call is at most `2*64*c*|known|^2 + ...` ticks, `|known|` = 4096 at this
     build's limits, 2.1e9, past the default budget of an algorithm call, 2^24" (`obligation/cost-over-budget`). A
     generic of ADR 0166 is compared once where its term is dominated by its budget coefficient by coefficient, and on
     each instance otherwise. A macrostep that only the build's limits leave with no length is judged at the builds
     that give it one (the amendment of 2026-12-31).
   - **Why a value and not a class.** An asymptotic class judges nothing a bound has made finite: a cubic loop over a
     list of 4 is cheap and a linear one over 2^32 is not. The degree of the term is printed for the reader; the value
     at the declared bounds is what is judged.
   - **What a tick is not.** A tick is no time. What a lane spends per tick is measured (as ADR 0118 D3 leaves a
     language's bytes to measurement), and a deadline in seconds is a deployment's, held by a measurement against the
     term.

**Statecharts: the decidable fragment.** Once every value is bounded (item 4, and ADR 0156 D17's values), a machine is
finite-state at a build's limits, and every property of ADR 0115 D15's forms is decidable on it by model checking. Two
kinds of check follow:

- **The generic obligations are inductive**: `TypeOK`, the bound invariants and the configuration invariants (ADR 0156
  D4) are each checked one step per row of the transition table (k-induction with k = 1, Apalache), whose cost grows
  with the size of a row and not with the reachable states. Where the one-step check fails on an unreachable state,
  the obligation is discharged by TLC's exploration within the bounds, and the record says which.
- **A domain property** (D3) is checked by exploration within the bounds the exploration names, and its verdict is
  *holds within* those bounds (ADR 0115 D15). Undecidable without them: a machine with an unbounded queue (Brand and
  Zafiropulo 1983), a deployment of any number of machines (Apt and Kozen 1986), a property of all inputs of a type
  that is not finite (Rice 1953). The bound turns each into a decidable claim about the bounded system, and *for every
  size* is said only by a theorem whose conditions the generator decides (ADR 0156 D5) or by a proof (TLAPS, Verus).
  The verdict never says more than was judged.

### D3. A construct requires the property that makes it correct

A document that uses a construct of this table declares the property the table names, in its properties document (ADR
0115 D15) or where the record of the construct places it. The generator refuses a document that uses the construct
without the declaration, naming the construct and the property (`obligation/property-undeclared`). The table is data
of the generator (one row per construct, read by the deriver and printed into the appendix of
`docs/SCE_ACCEPTED_SUBSET.md`), so a construct a later record adds gains its row in that record.

| Construct | Property the document must declare | Record | Discharged by |
|---|---|---|---|
| a view whose rows have an audience (who may read, ADR 0151 D5) | `<sce:noninterference view="..."/>`: what a viewer sees depends only on rows the viewer may read | ADR 0151 D7 | TLC on the self-composed model |
| a machine that publishes a value computed from a filtered table | `<sce:noninterference/>` of the machine | ADR 0151 D10 | TLC on the self-composed model |
| a published value a client may subscribe to | the refinement of `ValueService.tla` by the server's subscription protocol: no change after a cursor is skipped, one slow client delays none | ADR 0152 D10 | TLC (`Subscriptions.tla`), traces |
| a protocol: a document that implements a connector or a service another machine relies on | a promise module and the refinement mapping to it | ADR 0115 D1 and D2, ADR 0156 D6 | TLC, Apalache, TLAPS |
| replicated state (a shared list, a `broadcast-log`, a merge of `stdlib/merge/`) | convergence: two replicas that delivered the same changes hold the same value (strong eventual consistency, Shapiro et al. 2011; Gomes et al. 2017) | ADR 0046, ADR 0062 | TLC (`SharedListConvergence.tla` the pattern) |
| a causal route | causal delivery (a change is delivered after every change it depends on, Lamport 1978; Birman, Schiper and Stephenson 1991) and the stability of the cut (it is at most every member's delivered vector) | ADR 0085 | TLC |
| a `queue` shared by more than one party | its rows linearizable to the bounded FIFO with its declared full policy (Herlihy and Wing 1990) | ADR 0157 D1 and D5 | GenMC, TLC |
| a blob held by grants | a blob a fact or a state reaches is never collected | ADR 0153 D4 | TLC |
| an outbound exchange retried by its invocation's key | at most one effect per key (`AtMostOnceService.tla`) | ADR 0150 | TLC |
| a lease or a fence | at most one holder acts under a fence at a time | ADR 0115 (`CheckpointWrite.tla`) | TLC |
| a binding that declares `ordering:`, `delivery:` or `receipt:` | the connector's promise it names (`OrderingBuffer.tla`, `DurableReceipt.tla`) | ADR 0156 D8 | TLC, composition |
| a seam (a host operation, a host invocation, a link's driver) | its contract: type, range, failures and eventual return (D10) | ADR 0156 D7, D10 here | Kani, CBMC, Verus; the boundary validator (D12) |

The table holds what the tree has records for; a construct with no row declares nothing beyond D2. ADR 0002 stands: a
valid document is never refused because a liveness property might fail; it is refused because it did not say which one
it promises.

### D4. An exemption is explicit, local, gives its reason, and is counted

- **The form.** `<sce:exempt obligation="..." reason="..."/>` stands on the element whose obligation it waives (the
  loop, the parameter, the algorithm, the machine, the construct), names the obligation by its kind (`cost`, a
  property of D3's table) and states a reason that is not empty; it may name a record or an open debt that answers it.
  Nothing is exempt by a setting, a flag, a file elsewhere or a comment.
- **What can be exempted.** A cost budget and a domain property of D3. Never well-formedness, totality, termination or
  a bound (D2 items 1 to 4): each is cheap to state, and the generated code relies on each for its memory and its
  progress. Exempting one of them is refused (`obligation/exemption-not-exemptible`).
- **The ledger.** The generator writes every exemption of a document set into the obligation manifest (D5): the
  obligation it waives, the place, the reason. An exemption that waives no obligation the generator derives is refused
  (`obligation/exemption-matches-nothing`), so a stale one cannot outlive its cause; one with no reason is refused
  (`obligation/exemption-without-reason`).
- **Judged at one build's limits.** Whether an exemption of `cost` waives anything is asked where the document is built,
  so one of a cost that reads a named limit is needed in one build and refused as stale in another; a standard document,
  which is built at every deployment's limits and edited by none, therefore declares its budget, a term of the limits
  its cost reads, and exempts no cost (2026-12-28; `no_standard_document_exempts_its_cost`,
  `every_standard_algorithm_is_within_its_budget_at_every_limit`).
- **Counted and isolated.** An exemption weakens what is checked, so a commit that adds one changes nothing but
  documents beside it and names its reason in a bullet (`- Spec: <why>`), as ADR 0115 D11 rules for every change of
  what a check says (`tools/git-hooks/spec_isolation.py`). The judge reports the ledger's count and its change with
  every landing.

### D5. The obligation manifest is generated and content-addressed

- **The manifest.** `sce-codegen formal obligations` writes, for a document set at a build's limits, one record per
  obligation: its **name** (its kind, the document, the node's path, the property's `sce:req` token where it has one),
  stable while the document keeps the node; its **statement** in a canonical form (the term and the budget; the
  invariant; the property and the bounds); its **discharger** (the generator's own check, or a tool and the
  configuration it runs); the **inputs** it reads, by their hashes (the document's input closure by its source hash,
  ADR 0094; the generated model; a proved file); and its **key** (D6). The exemption ledger (D4) is a part of it. Two
  identities, as a build system has a target's label and an action's digest: the name for people and for
  cross-references, the key for the cache.
- **Not committed.** The manifest is a build output (ADR 0097): the judge and the editor compute it; the judge reports
  its difference between the base and the candidate, which is what a reviewer reads.
- **A wire surface.** `schemas/sce-obligations.v1.schema.json`, `pre-release`, with its status constant beside its
  producer and a row in `SCE_WIRE_CONTRACTS.md`, `"v": 1`, unknown keys refused (ADR 0146 D5's policy).
- **The hand-written manifests are checked against it in both directions.** `docs/formal/proofs.json`, `models.json`
  and `traces.json` hold what a person writes (a proof, the parts of a protocol and the runs that take each out, the
  mutants a proof must refuse), which no generator can write, so they are not generated: each entry gains
  `discharges`, the names of the obligations it discharges. The judge refuses an obligation whose discharger is a
  hand-written proof or model and that no entry discharges, and an entry that discharges no derived obligation
  (`formal/discharge-mismatch`, naming each). For the first the command prints the skeleton of the entry to write.

### D6. The discharge cache

- **The key** is the hash of: the obligation's statement in its canonical form; the specification it is checked
  against (the promise and the model modules, their configuration, the semantics modules of ADR 0156 D2); the inputs
  (D5); the tools by the digests `toolchain.json` pins, with their options and the memory they are given; the build's
  limits; and the digest of the judge's own sources. Every input is declared by the derivation, not discovered by
  tracing a run: a discharger runs in a pulled image (ADR 0145) with only its declared inputs mounted, so it cannot
  read what its key does not cover (a constructive trace; Mokhov, Mitchell and Peyton Jones 2018).
- **The record** holds the verdict, the counts the tool reported (a count of distinct states, which ADR 0115 D11
  pins), the bounds reached, the digest of the tool's output, where it ran, and an attestation.
- **Who may write.** Only the integrator's executors write the namespace the judge reads, each record signed with the
  executor's key (an in-toto statement). A developer's machine and an editor write a namespace of their own that the
  judge never reads as evidence; they may read the judge's.
- **Certificates first.** Where a discharger emits a certificate a small checker checks (a TLAPS proof checked by its
  back end's kernel, a proof of unsatisfiability a checker of its format reads), the cache keeps the certificate and
  the judge checks it: the checker, not the run, is then trusted (the de Bruijn criterion). Otherwise the record is
  trusted by its attestation, and the judge recomputes a sample of the records it reads, and any record on request; a
  recomputation that disagrees voids the record, every record of that executor since its last agreeing sample, and the
  key of that executor until the owner restores it.
- **Invalidation is by key.** Nothing expires by time: a changed input is another key. A tool found unsound is revoked
  by its digest, and every record it produced is void. A result that is not a verdict (a tool out of memory, a
  timeout, "could not run") is never cached as one.

### D7. What the judge decides

A candidate lands only if, for its exact merge result:

1. every obligation the candidate's generator derives has a passing discharge record under its key, cached and
   attested, or computed by the integrator's executors for this judgment;
2. the derivation is monotone: every obligation the base's generator derives on the candidate's documents is derived
   by the candidate's generator too, unless the commit that narrows the derivation changes the deriver and nothing
   else and names its reason (`- Spec: <why>`), as ADR 0115 D11 rules; otherwise it is refused
   (`formal/derivation-narrowed`);
3. every exemption gives its reason (D4), and the hand-written manifests agree with the manifest both ways (D5);
4. the grandfather list only shrank (D9).

- **"Fast set, CI later" stops applying to obligations.** A discharge is never `ci_only`: `gate_registry.py`'s
  self-test refuses an obligation gate marked so. Tests stay under ADR 0160; obligations are what main must never be
  red in.
- **A red is never hidden by another red.** The judge's answer is per obligation, not per lane: it names each
  obligation that has no passing discharge. Since main lands only with every obligation discharged, a red obligation
  on main is impossible, and a new one is the only one a refusal names. The incident's mechanism (a lane red for other
  reasons hiding a new failure behind it) has no counterpart.
- **The time a judgment takes.** Honestly: a fresh exploration can take minutes and a whole tree's obligations hours.
  What makes it bearable is that a change moves few keys. A judgment discharges only the obligations whose keys the
  candidate moved; the rest are cache hits. The discharge starts when an item is submitted (bx RFC 0024), not when it
  reaches the head of the queue, so it runs while the item waits; it is split per obligation (a row's step check, a
  property's run), so ADR 0160 D2's makespan over the executors applies to it. An item whose obligations are not
  discharged in time waits; it never lands unjudged. A domain property's exploration costs what its bounds make it
  cost, and the manifest prints the cost it last took beside it, so the bound is the author's lever, visible where it
  is set.

### D8. The trusted base, and the assumptions named

Each verdict of the judge rests on, and names:

- **the generator**, as the deriver of the obligations: that it derives all of them. Held by the monotone derivation
  (D7.2), by a corpus of documents each with a defect a derived obligation must refuse (one per kind of D2 and per row
  of D3), and by ADR 0156 D12's second implementation in time;
- **the cost analysis**: that a term bounds what every lane does. Held by a lane built with a tick counter, run over
  the conformance corpus (`tests/forge/conformance`), whose counted ticks must not exceed the term at the case's
  sizes, as ADR 0118 D1 holds its fold to the bytes, and by a mutation that drops one rule of the term which must turn
  that test red;
- **the provers**: TLC, Apalache, TLAPS's back ends, Verus and Z3, Kani and CBMC, pinned (ADR 0156 D13 and D14);
- **the cache**: the executors' keys, the sampling of D6, and the hash function;
- **the judge and the server's rule** that only the integrator moves main;
- **the host effects** of ADR 0156 D17 (a `<sce:action>` is performed) and the seams' contracts (D10), each listed
  with every verdict;
- **what lies below**: compilers, operating system, hardware (ADR 0156 D14).

**Translation validation** would replace the trust in "the code is the model" by a check per output (Pnueli, Siegel
and Singerman 1998). ADR 0156 D11 does it for the control of every machine (each output's tables held to the model's).
For the operators of a document, and for the loop structure the cost term is computed over, this record does not build
it: the runs of ADR 0115 D8 and the tick counts above detect a divergence, and do not exclude one. It is the stated
path to shrink the base (D15), a record of its own.

### D9. Migration

- **The incident's document.** `known` is a flat list that spells a matrix clock entry by entry: one row per member of
  the view, one entry per author (Wuu and Bernstein 1984; Raynal, Schiper and Toueg 1991). The textbook representation
  is the matrix, keyed by member and by author, and the stable cut its column minimum, maintained as each row changes
  in `O(V)` per changed entry. An algorithm's nested map is not lowered on every backend the rule is generated for
  (`SCE_FORGE.md` §4.12), so the matrix waits for that lowering and a record of its own. Until then `known` states the
  bound the matrix has: `list<record:Known>[4096]`, the view's 64 members times a vector's 64 authors, written as the
  product of the two named limits once ADR 0118 D2's terms are bounds a type may state, and as 4096 before. The Rust
  Mesh core's `stable_cut` builds `known` from its own row and the rows it holds: that table is bounded by the view,
  and the conversion of D2 item 4 refuses a longer list at the seam, so a host that keeps a departed member's row is
  found there. With the bound, the body of 2026-11-08 costs about `c * 64 * 4096^2` ticks and is refused by D2 item 5;
  the rewrite that walks `known` once per author holds the default budget or declares its own (step 1).
- **The other 105 parameters** state bounds in the step that refuses their absence (step 1): the command prints, for
  each, the largest bound any document of the tree passes to it, and a person chooses for a parameter a host calls. A
  bound is cheap to state; grandfathering it would be a debt with nothing bought.
- **The grandfather list.** For every other kind of obligation, the step that introduces its derivation computes, on
  the tree at that step, the obligations of that kind that fail, and writes them to `docs/formal/grandfathered.json`,
  by name, with the verdict each had. The list is generated, committed and checked:
  - an entry names an obligation the generator derives and that fails; an entry whose obligation now passes is refused
    as stale (`formal/grandfather-stale`), so a fix removes it in the same change;
  - the list of a candidate is a subset of the base's (`formal/grandfather-grew`), but in the commit that introduces a
    kind's derivation, which may add entries of that kind alone;
  - a grandfathered obligation is discharged and reported with every judgment, and does not block; every other
    obligation does, a new document's from its first commit.
  It is a baseline that shrinks (Sadowski et al. 2018), its count printed with every landing.

### D10. A seam is the environment

- **The model never holds a seam's implementation.** Each call of a seam (a host operation that answers, a host
  invocation, a link's driver) is, in the generated model, an action of the environment whose result is a
  nondeterministic choice among every value the seam's declared contract admits: its type, its range (a predicate in
  ADR 0115 D10's expression language) and its declared failures, and, as a separate fairness assumption, that it
  returns. The model is the machine composed with the most general environment the contract allows (Jones 1983; Abadi
  and Lamport 1995; Kupferman and Vardi 1996).
- **A property is proved for every seam that keeps its contract**, not for the seam a deployment ships. The
  exploration names the values a seam's result ranges over only to make the search finite; a range narrower than the
  contract's is a bound reached, and the verdict is *holds within* it, named (ADR 0115 D15). A type in which the
  machine is data independent may stand for its whole range by ADR 0156 D5's theorem.
- **A seam with no contract has no model.** A document whose seam declares no type, range and return is refused by
  name (`obligation/seam-contract-missing`); D3's last row makes the contract a required declaration.
- This is ADR 0156 D17's "host-run `<invoke>` whose completion data the exploration names" and its `<sce:action>` that
  answers nothing, given one rule: what answers is a havoc within its contract.

### D11. Thinness is what the proof under havoc seams says

- **The definition.** A deployment is thin when every property it claims holds with every seam replaced by the havoc
  of D10. A seam that decides nothing the properties depend on is then thin by definition, whatever its code looks
  like.
- **Why not by reading the seam's code.** "This code makes no decision that matters" is a nontrivial property of what
  the code computes, and Rice's theorem makes every such property undecidable. A syntactic rule (ADR 0156 D7's: no
  state across calls but declared handles, loops of constant bound, branches only to turn an outcome of the world into
  a declared value) is a sufficient condition, and stays as what makes a seam's bounded harness proof complete; it is
  not the definition, and a seam that keeps it may still carry a decision in the value it chooses.
- **A decision found in a seam is reported as one.** When a property fails under havoc seams, the generator asks, for
  each seam result on the counterexample's path, whether the property holds once that choice is left free over its
  contract again from the same prefix. A violation that needs a seam to choose a particular value or a particular
  subset is reported as a decision in that seam (`formal/seam-decision`), naming the seam, the call, the values the
  property needs and the property: the decision must move into the document, where it is proved, and the seam keeps
  the contract. Any other violation is a violation of the document.

### D12. The contract is checked where it is crossed

- **Range and shape.** The generator emits, on every lane, a validator for each seam's result, run where the result
  enters the machine, before any of the datamodel reads it. A result outside the contract's type or range never
  reaches the datamodel: it becomes the seam's declared error event (`error.seam` with the seam's name and the
  predicate that failed, the spelling fixed by the step that builds it), raised as `error.execution` is, so the
  document handles it as it handles any declared failure, and the model holds that event among the seam's outcomes.
  The assumption D10 makes is then checked at run time, and a violation blames the seam (Findler and Felleisen 2002).
- **Return.** Liveness under a seam rests on the declared fairness assumption that each call returns. The seam's
  contract states the time within which it returns (`<sce:returns within="..."/>`); the lane arms a timer at the call,
  and the timeout raises the seam's declared timeout event. The model holds that event as a possible outcome of every
  call, so every property must hold when it fires, and a liveness property is judged under the fairness assumption
  only where the document names it. At run time a liveness property is not monitorable on a finite prefix; the timeout
  turns the seam's return into a bounded one, which is (Bauer, Leucker and Schallhart 2011).

### D13. No hidden channel

- **A seam is stateless, or its state is a declared external resource.** A seam that keeps state across calls declares
  it as a resource of the environment (a store, a clock, a socket): a variable of the model that only the seam's
  declared operations change, with the frame of each operation (what it may read and write, McCarthy and Hayes 1969;
  Reynolds 2002). Two seams that share a resource declare the same one, and the model holds it once.
- **Anything else is an assumption, named.** State shared between seams outside the datamodel and the declared
  resources (a global, a static, a file both open) would let one seam's call change another's answer without the model
  seeing it: a storage channel (Lampson 1973). Where a deployment has one that no checker can see, it is a named
  assumption listed with every verdict. Where the allowlist checker (D14) can see it in the code of a seam (a `static`
  or global with interior mutability, a value two seam implementations both reach, a resource opened outside the
  declared ones), it refuses it (`formal/allowlist`).

### D14. A downstream repository is judged by the same checker, at its own gate

- **SCE owns the definition and one checker**: `sce-codegen formal allowlist`, which reads a downstream repository at
  the SCE revision it pins (ADR 0146 D7's shape) and accepts only:
  - generated files whose bytes are what the pinned generator writes for the repository's documents (by their hashes,
    ADR 0094 and ADR 0097);
  - implementations of declared seams, each implementing only the signatures the generator declared for it and calling
    only generated interfaces and the platform operations its declared resources name (D13);
  - exemptions with a reason, under D4's rules: generated into a ledger, recorded, and in a list that only shrinks, as
    D9's grandfather list.
- **The downstream repository's own landing gate is its point of enforcement**, as the integrator is this repository's
  (D1). SCE cannot see code outside its build and does not claim to.
- **No second copy of the judging logic downstream**: the downstream gate runs the checker at the pinned revision; a
  rule changes in SCE and reaches the downstream repository when it moves its pin.
- **The languages the checker reads** are the lanes the downstream repository builds, Rust first by the owner's scope
  rule of 2026-11-22; a lane the checker cannot read is refused whole, never accepted unread.

### D15. The limits, stated

- **Bounds.** A TLC verdict is a claim within the bounds the exploration declares, and says so (*holds within*). A
  claim for every size is TLAPS's, or an inductive invariant checked by Apalache for every length or proved by Verus,
  or a theorem of ADR 0156 D5 whose conditions the generator decides.
- **The model and the code.** That the code is the model rests on the generator in the trusted base, checked by runs
  (ADR 0115 D8) and, for the control, by ADR 0156 D11's tables; translation validation is the stated path to shrink
  that part of the base (D8).
- **Time and performance** are outside TLA+: a model's step has no duration. They belong to the cost obligation (D2
  item 5), whose ticks are a bound on work, and to measurement, which turns ticks into time on one lane on one
  machine.
- **The rest of ADR 0156 D14 stands**: no procedure finds an inductive invariant in general; progress holds only under
  a named fairness; the checkers, the compilers and what lies below are trusted.

### D16. Refusals

Each is a `DiagnosticCode` variant with a golden record, a row in the appendix of `docs/SCE_ACCEPTED_SUBSET.md`
(`acceptance_doc_covers_every_code`) and its line in `SCE_ERROR_CONTRACT.md`'s generated catalog, added in the step
that first emits it.

| Code | Stage | Refuses |
|---|---|---|
| `algorithm/param-unbounded` | `validation` | a parameter of a list, map, set, text or byte string that states no bound (D2.4) |
| `algorithm/while-unbounded` | `validation` | a `<sce:while>` with neither `max-iter` nor a measure (D2.3) |
| `obligation/cost-over-budget` | `validation` | a call or a macrostep whose cost term, at the build's limits, passes its budget; the message prints the term, its value and the budget (D2.5) |
| `obligation/budget-over-unbounded-cost` | `validation` | a budget a document declares over a cost with no value at the build's limits, a macrostep of no length or a term that reads a length no bound states, which the budget would not bind; the message says why the cost has none (D2.5). A budget that is a term of limits is taken over a macrostep that only the build's limits leave with no length (the amendment of 2026-12-31) |
| `obligation/state-unbounded` | `validation` | a part of a machine's state with no bound (D2.4) |
| `obligation/property-undeclared` | `validation` | a construct of D3's table used with no declaration of its property, naming both (D3) |
| `obligation/seam-contract-missing` | `validation` | a seam with no type, range or return declared (D10) |
| `obligation/exemption-without-reason` | `validation` | an exemption whose reason is empty (D4) |
| `obligation/exemption-matches-nothing` | `validation` | an exemption that waives no derived obligation (D4) |
| `obligation/exemption-not-exemptible` | `validation` | an exemption of well-formedness, totality, termination or a bound (D4) |
| `formal/obligation-undischarged` | `formal` | an obligation with no passing discharge record (D7) |
| `formal/discharge-mismatch` | `formal` | a hand-written manifest and the obligation manifest that disagree, in either direction (D5) |
| `formal/discharge-unattested` | `formal` | a record with no valid attestation, of a revoked tool, or voided by a recomputation (D6) |
| `formal/derivation-narrowed` | `formal` | a candidate whose generator derives fewer obligations than the base's, outside a commit of its own (D7) |
| `formal/grandfather-grew` | `formal` | a grandfather list with an entry the base lacks, outside the commit that introduces its kind (D9) |
| `formal/grandfather-stale` | `formal` | a grandfathered obligation that now passes (D9) |
| `formal/seam-decision` | `formal` | a property that holds only if a seam chooses particular values (D11) |
| `formal/allowlist` | `formal` | a downstream file that is not generated, a seam implementation that does more than its signatures, a hidden channel the checker sees, or an exemption without its reason (D13, D14) |

The stage of `obligation/cost-over-budget` depends on the build's limits, which `check` and `generate` both take: Open
question 3.

## Relations

- **ADR 0170.** The concrete form of a seam's contract, which D10, D12 and D13 here read: a seam document's D1 states each result's type and range, its declared failures (`<sce:fails>`), its eventual return (`<sce:returns within>`, the contract's, which a deployment may only tighten) and its abstract state as D13's external resource. One contract text produces both the model's havoc (D10) and the body's harness (ADR 0170 D4). ADR 0170 D5's code rule is the harness-completeness condition (`formal/seam-harness-incomplete`), not thinness, which is D11's. The boundary events of D12 are ADR 0170's `error.seam.contract` and `error.seam.timeout`. D14's allowlist checker reads the declared seams from `sce-codegen formal seams --list` (ADR 0170 D6).
- **ADR 0115.** Its levels gain level 0: D2's generic obligations, which every document holds whatever it declares,
  are the default level; ADR 0115 D15's "a document that declares nothing is judged as it was" holds only for D3's
  domain properties, and only where the document uses no construct of D3's table. D5's completeness of a manifest
  gains its second direction (D5 here); D11's isolation rule covers an exemption (D4) and a narrowed derivation (D7).
- **ADR 0156.** D4's obligations are derived for every document, not only one with a model, and written into the
  manifest; D7's thinness rule becomes the completeness condition of a seam's harness proof, and thinness is D11's;
  D11 and D14 gain the deriver, the cost analysis and the cache (D8, D15). **D17**: a `<sce:while>` with no measure
  now states `max-iter`, so its *holds within* `loop-passes` names a declared bound, never one the build guessed; a
  `<sce:while>` with neither is refused before a model is written; the obligation that a statement the build classes
  total never fails is an entry of the manifest discharged by TLC on every explored state; the host answers D17 models
  are D10's havoc within a contract.
- **The landing records.** ADR 0120 as amended 2026-11-25 and ADR 0160 D1: an obligation's discharge is never
  `ci_only`. bx RFC 0024: the integrator judges D7 for every item, and starts its discharges at submission. bx RFC
  0084: a discharge is a verdict reused by its key; its key is declared by the derivation rather than traced from a
  run.
- **`SCE_WIRE_CONTRACTS.md`.** Rows for the obligation manifest (D5), the discharge record (D6), the grandfather list
  (D9) and the allowlist checker's report (D14), each `pre-release` with its status constant beside its producer; and
  the field `discharges` of the formal models, proofs and traces manifests, added without a version bump under the
  registry's policy.
- **`SCE_ERROR_CONTRACT.md` and `docs/SCE_ACCEPTED_SUBSET.md`.** D16's codes; §2.15's algorithm parameter states its
  bound.

## Consequences

- An algorithm parameter that holds a collection states its bound, and every lane's host entry gives the host a
  bounded view; 106 parameters move in step 1, and every committed generated tree whose documents change moves its
  `source-hash`.
- Every document has a manifest of obligations, computed by the judge and the editor alike; a reviewer reads its
  difference between the base and the candidate.
- No obligation is audited after landing. A landing whose obligations are not discharged waits; the discharge starts
  at submission, so the wait is the part of the work the change made new.
- `docs/formal/*.json` gain `discharges`; a person still writes the proofs, the protocols and the mutants, and the
  command names what is missing.
- A seam's contract is checked on every lane at run time, by a validator and a timer the generator writes; a seam that
  answers out of its contract raises a declared event instead of corrupting the datamodel.
- A downstream repository gains one command to run at its own gate, and no rule to copy.
- The cost of judging is paid once per key, by the integrator's executors, and is the price of main never being red in
  an obligation.

## Alternatives rejected

- **A list of obligations kept by hand** (extend `proofs.json` with what must be proved). It is the second statement
  of the documents that drifted in the Context's code table.
- **The editor or the language server as the place that judges.** Not on the write path, outside the trusted base,
  switchable (D1).
- **The compiler alone.** It sees a unit, not a change against a tree; the merge result, the narrowed derivation and
  the ratchets are invisible to it (D1).
- **Hosted CI as the place that judges obligations.** It runs after the landing, and a red it reports is read when
  someone reads it: the incident.
- **An asymptotic class as the budget.** It judges nothing a bound made finite (D2.5).
- **A timeout on tests as the cost check.** It finds a slow input a test happens to give, after the code is written,
  and nothing about the inputs no test gives; the incident's test hung rather than failing. A test's own time limit is
  ADR 0160's business and is welcome there; it is no obligation.
- **Bound polymorphism by default** (an unbounded parameter read as an implicit size variable). At a host's call no
  document supplies the size, so the cost has no value there, which is the incident; explicit bounds, and ADR 0166's
  bound parameters where a document is generic, say the same thing with the bound written.
- **A grandfather list that may grow, or one kept by hand.** A baseline that grows constrains nothing, and a hand list
  drifts (D9).
- **Thinness by inspecting seam code alone.** Undecidable as a definition (Rice 1953), and incomplete as a check: a
  seam can decide through the value it returns (D11).
- **Modelling a seam's implementation.** It proves the deployment for one seam and none other, and makes the model as
  large as the host (D10).
- **A copy of the checker downstream.** Two judges drift; the pin moves one (D14).

## Not in scope

- The matrix-clock representation of the causal cut, which waits for an algorithm's nested map on every backend (D9).
- Translation validation of a document's operators and loop structure (D8, D15).
- Expected or probabilistic cost (ADR 0119).
- A deadline in seconds as an obligation: a measurement on a machine, not a proof.
- The second, independent implementation of the deriver: ADR 0156 D12's corpus and record.

## Order of work

Each step lands after this record is accepted, with the test that is red without it. Steps 1 to 3 need nothing but the
tree; step 9 onwards waits where it says.

1. **The incident becomes unrepresentable.** The generator refuses a collection parameter with no bound
   (`algorithm/param-unbounded`) and a `<sce:while>` with no bound (`algorithm/while-unbounded`); computes the cost
   term of every algorithm call (a module beside `int_ranges.rs`, `sce-build/src/forge/cost_term.rs`, over ADR 0118
   D2's term, built here if ADR 0118 has not built it, Open question 2); reads `<sce:budget>` and the default; and
   refuses a call whose term passes its budget (`obligation/cost-over-budget`), the term in the message. The same step
   states the bound of every one of the 106 parameters (`causal_cut`'s `known` at 4096, D9), with each code's golden
   record and appendix row. Tests: `sce-build/tests/an_algorithm_parameter_states_its_bound.rs`, whose fixture of the
   body of 2026-11-08 with `known` unbounded must be refused as `algorithm/param-unbounded`;
   `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`, whose fixture of that body with `known` bounded at
   4096 must be refused as `obligation/cost-over-budget` with a message that contains `|known|^2` and the value at
   4096, with one case per rule (a sequence, a branch, a loop, nested loops, a `max-iter`, a call substituted, a
   declared budget that admits the body). Red without it: the fixture of 2026-11-08 generates. The committed generated
   trees of the standard library's documents need regenerating in the landing.
1a. **The host's view carries the bound.** Every lane's algorithm entry takes a bounded view, built by a conversion
    that refuses a longer value: `backends/rust/forge-conformance/tests/a_host_view_refuses_past_its_bound.rs` (4097
    entries handed to `causal_cut` refused at the conversion), and its counterpart on each lane that generates
    algorithms. Red without it: the Rust entry takes a slice of any length.
2. **The cost term is held to counted ticks** (D8): a Rust build of the conformance cases with a tick counter,
   `backends/rust/forge-conformance/tests/a_call_costs_no_more_than_its_term.rs`, and the mutation casefile
   `sce-build/tests/mutations/a_cost_term_bounds_its_ticks.cases`, whose case that drops the multiplication of a
   `<sce:foreach>` must turn the test red.
3. **Exemptions and budgets** (D4): the grammar, the ledger and the three exemption codes;
   `sce-build/tests/an_exemption_gives_its_reason_and_is_counted.rs`, with one case per refusal. Red without it:
   `<sce:exempt>` is an unknown element.
4. **The obligation manifest** (D5): `sce-codegen formal obligations`, `schemas/sce-obligations.v1.schema.json` and
   its row; `sce-build/tests/every_document_derives_its_generic_obligations.rs` (each generic kind derived for a
   fixture of every `sce:kind`; names stable across runs; the key moves when a bound, a limit or a tool pin moves and
   only then), and `the_obligations_schema_rejects_what_the_generator_does_not_write`. Red without it: the command
   does not exist.
5. **Both directions against the hand-written manifests** (D5): `discharges` in `docs/formal/proofs.json`,
   `models.json` and `traces.json` and their schemas;
   `the_formal_manifests_discharge_exactly_the_derived_obligations`, with a case that removes an entry and one that
   adds an entry that discharges nothing. Red without it: an obligation with no entry passes.
   Built in this repository: the amendment of 2026-12-09 on steps 5 to 8, which names what stays owed.
6. **The grandfather list** (D9): `docs/formal/grandfathered.json`, its schema and row, `formal/grandfather-grew` and
   `formal/grandfather-stale`; `sce-build/tests/the_grandfather_list_only_shrinks.rs`. Red without it: a list with an
   entry added is accepted.
   Built in this repository: the amendment of 2026-12-09 on steps 5 to 8, which names what stays owed.
7. **The discharge cache** (D6), in this repository's judge and in bx: the key, the record, the attestation, the
   revocation, the sampling; `sce-build/tests/a_discharge_is_found_by_the_hash_of_what_it_read.rs` (each input class
   moves the key; a record of a revoked tool digest is void; a record of an unknown signer is refused as
   `formal/discharge-unattested`; a timeout is never a record), and `a_bounded_discharge_names_its_bounds` (D15). Red
   without it: a record whose tool pin moved is read as current.
   Built in this repository: the amendment of 2026-12-09 on steps 5 to 8, which names what stays owed.
8. **The judge** (D7): the integrator judges the obligation manifest of the merge result; the monotone derivation;
   `gate_registry.py --self-test` refuses an obligation gate marked `ci_only`; a bx integrator test in which a
   candidate with one undischarged obligation is refused naming it, and one whose generator drops an obligation is
   refused as `formal/derivation-narrowed`. Red without it: the candidate lands.
   Built in this repository: the amendment of 2026-12-09 on steps 5 to 8, which names what stays owed.
9. **D3's table**: the rows as data, `obligation/property-undeclared`,
   `sce-build/tests/a_construct_requires_its_property.rs` with a case per row. Red without it: a view with an audience
   and no `<sce:noninterference>` generates. A row whose property has no checker yet is a grandfather entry of its
   kind (step 6). *(Built: `9f2dc081a27` and `925cce6c495`, the amendment of 2026-12-09: the table, the rows whose
   construct names its property, and the refusal of a promise the generator does not hold; the row of a lease or a
   fence, item 9, `51562584fdb`.)* Each row that waits derives once what it waits for is built, first:
   - a view with an audience, and a value of a filtered table: `<sce:noninterference>` read in a properties
     document and its self-composed model (ADR 0151 order step 4); with it `obligation/property-undeclared` and the
     test of a view with an audience (item 5 of that amendment).
   - a published value: `subscribable:` read in a deployment, with its audiences, bounds and refusals (ADR 0152
     order step 4; a key read alone, with nothing built from it, would be a construct no lane serves).
     `Subscriptions.tla` refining `ValueService.tla` is in the tree, with four configurations that hold
     (`Subscriptions`, `_faults`, `_two_values`, `_live`), so the row then derives as a keyed pool's does.
   - a protocol: a form in which a deployment says that a machine serves another under a promise (ADR 0156 D6).
   - replicated state: a generator of the model of a document's replicated state; `SharedListConvergence.tla` is a
     pattern, not a connector's refinement.
   - a shared queue: ADR 0157 D5's level 2, a TLA+ refinement of D1's table by a ring; `StoreQueue.tla` is ADR
     0182's store binding, not that.
   - a blob held by grants: the blob and its grants read (ADR 0153's order of work).
   - an outbound exchange: the exchange read (ADR 0150) and a module of its retry refining `AtMostOnceService.tla`.
   - a seam: order step 10.
10. **A seam is the environment** (D10), after ADR 0156 D17's step 2b and with ADR 0156 D7's contract form: a seam's
    result a choice over its contract, `obligation/seam-contract-missing`; `sce-build/src/formal/document_model.rs`'s
    test in which a property that holds only for results in `0..10` of a seam whose contract admits `0..100` must be
    violated. Red without it: the exploration's narrower values make it hold.
11. **Thinness by proof** (D11): `formal/seam-decision`; a fixture deployment whose property holds only when a seam
    answers one value is reported as a decision in that seam, naming it and the value; another whose violation needs
    no seam choice is reported as a violation of the document. Red without it: both are plain violations.
12. **The boundary** (D12), Rust first:
    `backends/rust/scenarios/tests/a_seam_result_outside_its_contract_raises_its_error_event.rs` and
    `a_seam_that_does_not_return_raises_its_timeout_event`, each with the model holding the event as an outcome. Red
    without it: an out-of-range result reaches the datamodel.
13. **No hidden channel, and the downstream checker** (D13, D14): `sce-codegen formal allowlist` over a fixture
    repository, `tests/formal/allowlist/`, in which each of these must be refused as `formal/allowlist`: a generated
    file edited by hand, a seam implementation with a function its signature does not declare, a call to an interface
    the generator did not write, a `static` two seam implementations share, an exemption with no reason, a file in a
    language the checker does not read; and an untouched repository accepted. Red without it: the command does not
    exist.
14. **Statecharts' generic obligations** (D2), after ADR 0156 D17's steps 2a to 2c and D4: `TypeOK` and the bound
    invariants as one-step checks per row, the macrostep's end, `obligation/state-unbounded`; a fixture whose internal
    queue a loop of raises grows must be refused. Red without it: it generates.
15. **The cost of a macrostep and a deployment's reaction budget** (D2.5): a fixture whose transition calls an
    algorithm whose cost passes the machine's budget is refused. Red without it: it generates.
16. **The editor** (D1): the authoring MCP's answer for a document's obligations equals the command's bytes; red
    without it: the MCP has no such answer.

## Open questions

The reviewer settles each before acceptance.

1. **The default budgets**: 2^24 ticks for an algorithm call and 2^26 for a macrostep, proposed so that the body of
   2026-11-08 at 4096 entries (about 1e9 innermost tests, each several ticks) is refused by two orders of magnitude
   and a linear body at the same bound is not. The tick table of step 1 fixes the coefficients; the numbers are the
   owner's.
2. **ADR 0118 is Proposed.** This record needs only its D2 term. Either ADR 0118 is accepted first, or this record's
   step 1 builds the term and ADR 0118 reads it.
3. **The stage of `obligation/cost-over-budget`**: `validation` (the document and the limits `check` is given decide
   it) or `generate`, as `codegen/standard-host-bound-relation` is for a relation of limits.
4. **Attestation**: a key per executor of the integrator, and the rate at which the judge recomputes sampled records;
   and whether a developer's attested record may be admitted at all (proposed: never).
5. **`causal_cut`'s bound**: 4096 now and the matrix clock in a record of its own (D9), or the matrix first, which
   waits for an algorithm's nested map on every backend.
6. **ADR 0156 D7's syntactic rule** for a seam: kept as the condition under which a seam's bounded harness proof is
   complete (D11), or withdrawn.
7. **The time a judgment may take**: whether an item whose fresh discharges exceed ADR 0160's budget waits in the
   queue (proposed) or is judged in a lane of its own that still blocks its landing.
8. **The spelling of a seam's error and timeout events** (D12), and whether `<sce:returns within>` is the contract's
   or the deployment's.

## Review and acceptance (2026-11-29)

The main session reviewed the record against its sources under the owner's standing rule: the most long-term correct
structure, textbook in its foundations, cost ignored, forks decided without asking. The structure stands: the
generator is the only deriver, the integrator is the only judge, the editor and the compiler alone are rejected as
enforcement points for the reasons D1 gives, and every verdict says no more than was judged. Accepted with the
settlements and the four amendments below, which bind the order of work.

### The open questions, settled

1. **Default budgets: 2^24 ticks for an algorithm call and 2^26 for a macrostep**, as proposed. They refuse the body of
   2026-11-08 at 4096 entries by about two orders of magnitude and admit the linear body that replaced it
   (`O(|known| * V)`, about 2.6e5 innermost tests at 4096 entries and a view of 64). A default is a class's budget
   and not a promise about time: a document or a deployment that needs a tighter budget declares it (D2, item 5), and
   one that needs a looser one declares that, which is visible in review and in the manifest.
2. **ADR 0118's term is built by this record's step 1.** The algebra of a bound and of a cost is one module, written
   once and read by both records. ADR 0118 stays Proposed and is amended to read the module, so its acceptance no
   longer blocks this record and cannot fork the algebra.
3. **`obligation/cost-over-budget` is a `validation` diagnostic** when the document and the limits `check` is
   given decide it, which is every algorithm and every statechart judged alone. A budget a deployment declares per
   reaction is judged at `generate`, where the deployment is read, as
   `codegen/standard-host-bound-relation` is. One code, two stages, each the earliest at which its inputs exist.
4. **Attestation.** One signing key per executor of the integrator, held on the integrator's hosts only. A record
   signed by any other key, a developer's machine included, is never admitted: it is advice, as the editor's view is
   (D1). The judge recomputes every record of a tool whose digest it has not judged before, and otherwise a uniform
   sample of one record in 32 per judgment, the rate a setting of the integrator. A recomputation that disagrees
   revokes the tool's digest (D6) and re-keys every record it signed.
5. **`causal_cut` is bounded at 4096 now** (64 holders of a vector of at most 64 entries), the bound the matrix of a
   view of 64 has, and the matrix clock moves to a record of its own once an algorithm's nested map lowers on every
   backend. The incident becomes unrepresentable in step 1 without waiting for a new data structure.
6. **ADR 0156 D7's syntactic rule is kept** as the condition under which a seam's bounded harness proof is complete,
   and is no longer the definition of thinness (D11). A sufficient syntactic condition and a semantic definition do
   not compete: the first makes a proof complete, the second says what the proof means.
7. **An item whose fresh discharges exceed ADR 0160's budget waits in the queue**, as proposed. It is never judged in
   a lane that lands it before its obligations are discharged, and it never lands unjudged.
8. **The events of D12 are `error.seam.contract` and `error.seam.timeout`**, in the `error.*` namespace of
   §scxml-5.10's platform errors (`error.execution`, `error.communication`), each carrying the seam, the call and
   what was violated. `<sce:returns within>` is the contract's: the seam promises it. A deployment may tighten it
   and may never loosen it, since a looser deadline would let a deployment break a guarantee the proof assumed
   (refinement may strengthen a guarantee, never weaken it).

### Amendments made in review

- **R1. A change of a prover or of the generator is a candidate like any other.** A tool digest is part of every key
  it discharges (D6), so a toolchain upgrade re-keys the records it touches, and the candidate that moves it lands
  only when every re-keyed obligation is discharged under the new digest. Without this, "a red obligation on main is
  impossible" (D7) would hold only between upgrades.
- **R2. `formal/seam-decision` is a diagnosis, never the verdict.** The verdict of D11 is the first bullet: the
  property holds under havoc seams or it does not. The classification of a counterexample by re-checking with a
  choice left free from the same prefix names where the decision most likely lives. It never turns a refusal into an
  acceptance, and a counterexample it cannot classify is reported as a violation of the document.
- **R3. Under-derivation is the deriver's failure, and the deriver is in the trusted base.** D7's monotonicity
  catches a derivation that narrows between two generators. It cannot catch an obligation no generator ever derived.
  Each row of D2 and of D3's table therefore lands with a test that builds a document violating it and asserts the
  refusal, so that every obligation the record names is shown to be derived. A row without such a test does not land.
- **R4. The cost unit is held to measurement once per lane.** The tick table's worst case over the lanes (D8) is
  checked by a test per lane that runs each intrinsic at its bounds and asserts the measured operation count is at
  most the declared term. Without it, the claim that every lane meets the table would be stated and not checked.

### Status

Accepted (2026-11-29), with R1 to R4. Step 1 of the order of work starts with this acceptance.

## Amended 2026-12-07: the obligation manifest and the allowlist, built for a downstream repository

A downstream repository asked for both commands before the rest of the order of work, so order steps 4 and 13 land in
part, with the decisions D5 and D14 left open settled below in the textbook form. What each step still owes stays
owed, and the step's test is named where it is not the one the step names.

The obligation manifest (D5, order step 4 in part):

1. **What is derived.** The one kind derived is a statechart's inductive obligations (D2, "the generic obligations
   are inductive"; ADR 0156 D4 and D9): for each candidate invariant of the document's flat module, the candidates
   `sce-codegen model --houdini` lists, one obligation that every initial state satisfies it (the case `initial`) and
   one per action of `Next` that a step of it, from a state of its type that satisfies every candidate, ends in one
   that satisfies it (`AnyState /\ Inv /\ A => C'`), the action's parameters quantified over their ranges. Its
   dischargers are `apalache`, the one-step check, and `tlc`, the exploration within the bounds that takes an
   obligation the one-step check refutes on a state no run reaches. The kinds of D2.1 to D2.5, D3 and D10 are listed
   apart (`underived`), each with the step that derives it, so that a manifest never reads as complete when it is
   not. A tensor graph derives D2.1 and D2.2 of each of its operators (ADR 0177, order step 6, built 2026-12-09):
   `well-formed`, discharged by `operator-check`, and `total`, by `interval-analysis`, each named
   `<kind>:<document>:<node>` by its `<sce:op>` and keyed by its statement, its node, the document's source hash,
   the features and the generator's digest; `underived` keeps both kinds for a statechart. A document of another
   kind is listed with its source hash and derives none yet. (ADR 0214, D15, adds the
   kind `composition`: the properties of a deployment with an exploration that composes it. The amendment of
   2026-12-09 adds the kind `property` of D3, in part: of a deployment, the promise of each connector a binding
   names.)
2. **The name** is `<kind>:<document>:<node>:<candidate>:<case>`, the node `/scxml` for an obligation of the whole
   machine: stable while the document keeps the node and the candidate. No `sce:req` token is part of it yet, since no
   property is derived.
3. **The key** is D6's digest under a domain of its own (`KeyInputs::obligation`), apart from every discharge's: the
   statement, the invariant, the type invariant, the flat module, the assumptions, the capacity constants, the digest
   of the semantics modules, the limits, and the digests of the pinned Apalache, TLC and Java archives. The document's
   source hash is recorded among the inputs and is no part of the key: the flat module is what the generator made of
   the document, so an edit that leaves it alone leaves the key alone, as an action is keyed by its own inputs and not
   by the sources upstream of them (ADR 0097).
4. **Output.** A person reads one line per obligation, the kinds not derived and a count. Under
   `--error-format=json` the manifest is one line of JSON on stdout (`schemas/sce-obligations.v1.schema.json`). No
   file is written: the manifest is a build output (D5, "not committed"), and a caller keeps it where it wants. The
   command runs no tool. It exits 0; a statechart with no model is `formal/no-translation` (exit 7), and a document
   its parser refuses leaves with its parser's diagnostic.
5. **Not yet in it**: the exemption ledger (D4, order step 3) and the `sce:req` token. Each is a key the schema gains
   when it lands, under ADR 0146 D5's policy for a `pre-release` surface.
6. **Tests**: `sce-build/tests/a_statechart_lists_its_obligations.rs` (every candidate in each case, the names stable,
   the key moved by a limit, each refusal) and the unit test
   `the_obligations_schema_rejects_what_the_generator_does_not_write`. The step's
   `every_document_derives_its_generic_obligations.rs` waits for the kinds of every `sce:kind`.

The allowlist (D13 and D14, order step 13 in part):

1. **The manifest** is `schemas/sce-formal-allowlist.v1.schema.json`, written by hand beside the repository's
   documents: its version, the seams manifest whose implementations it holds, and its exemptions, each a pattern of
   files and a reason. It carries no `generator` stamp, since no generator writes it.
2. **The files judged** are those Git tracks in the work tree that holds the manifest. A file is code by its
   extension, by the name of a build description, or by a first line that starts with `#!`; a file of data is not
   judged.
3. **Generated** is what ADR 0097's materialize and compare decide: every committed tree the repository declares in
   `tools/codegen/trees` is materialized by the running generator, the one the repository pins (D14), and compared
   with the checkout, and each difference is refused by its file. A repository whose generated code a script of its
   own writes declares no tree, so none of its files is generated: it declares its trees, or exempts the files with a
   reason.
4. **A seam's body** is a file the seams manifest's Rust implementations name, read with `syn`. It may `use` the
   generated units and `core::mem`, declare constants and the structs and enums its implementing types are, and
   implement the seam's operations trait and its abstraction trait with no function the trait does not declare. Every
   path of more than one segment starts at a name the file binds, `Self`, a primitive, the generated module or
   `core::mem`, so a call names only what the generator wrote. It holds no `static` (D13), no `unsafe` and no macro but
   a panic, an assertion and `matches!`. D14's "platform operations its declared resources name" admits none today,
   since no seam declares a resource; a resource lands with the list of the operations it names. A body in a lane the
   checker does not read, C11 today, is refused whole.
5. **Exemptions** apply only to the files neither class judged. One with no reason, and one that waives no file, are
   refused (D4). With `--base <rev>`, an exemption whose pattern the manifest at that revision does not have is
   refused (D9's list that only shrinks); where that revision holds no manifest, this commit introduces the list.
6. **Output.** A judgement that refuses nothing prints its counts and `every file is allowed` and exits 0. A refusal is
   `formal/allowlist`, exit 1, naming each file refused and why; a manifest that is not one, or a base that is no
   commit, is `formal/declaration`; a generator or an action cache that cannot be used is `formal/tool-unavailable`
   (exit 15).
7. **The fixture.** Step 13 names a fixture repository, `tests/formal/allowlist/`. A repository with commits cannot be a
   tracked directory of this one, so the test builds it:
   `sce-build/tests/a_downstream_checkout_is_held_to_its_allowlist.rs` writes a checkout from its constants,
   materializes its tree with the suite's generator and commits it, then holds one case to each refusal the step
   lists, the untouched checkout to its acceptance, and an exemption added since the base to D9's rule.

## Amended 2026-12-09: D3's table as data, and the rows whose construct names its property

Order step 9 lands (`9f2dc081a27`, `925cce6c495`): the table is data of the generator, the two rows whose construct
names its property derive their obligations, and a promise the generator does not hold is refused (item 8). What the
rows that wait owe, `obligation/property-undeclared` among it (item 5), lands where each row says.

1. **The table is data.** `sce-build/src/formal/requires.rs` holds D3's twelve rows in this record's order, each with
   the construct, the property, the record and what discharges it, and whether the generator derives it.
   `docs/SCE_ACCEPTED_SUBSET.md` prints it in its appendix "the property a construct requires", held to the data row
   for row.
2. **A construct that names its property.** The row of a causal route and the row of a binding need no declaration
   beyond the construct: a binding that declares `delivery: causal` names the causal layer, and one that declares
   `ordering: required` or `receipt: durable` names the ordering buffer or the durable receipt. Each is a connector
   of the runtime whose mechanism refines a promise module (`CausalLayer.tla` refining `CausalGroup.tla`,
   `OrderingBuffer.tla` refining `OrderService.tla`, `DurableReceipt.tla` refining `ReceiptService.tla`), and the
   product and the composition of ADR 0214 assume that promise of the binding. The obligation each row derives is the
   connector's, as ADR 0156 D8 places it: that its module refines its promise, as TLC checks it at each configuration
   the table names. An order whose binding declares a durable receipt as well is checked at the configurations of a
   durable stream, whose gaps never time out.
3. **The kind `property`.** `sce-codegen formal obligations` takes a deployment (a `.yaml` file) beside documents.
   Of each binding, in the order of its device, its machine and its target, it derives one obligation per
   configuration: named `property:<deployment>:/topology/<device>/machines/<machine>/bindings/<target>:<module>:<configuration>`,
   stated as the configuration's specification implying each invariant it checks always and each property it checks,
   discharged by TLC, and keyed by the statement, the module, the promise module, the configuration and the pinned
   TLC and Java archives, and the pinned Apalache archive too where a run reads a standard module of Apalache's
   (item 9). The modules and the configurations are compiled into the generator, so a downstream
   repository's manifest keys them as this one does. Two bindings that name one connector share its keys under two
   names: the name says which construct relies on the promise, the key what its discharge reads.
4. **The rows that wait.** Every other row derives nothing and refuses nothing until what its row names exists:
   `<sce:noninterference>` read in a properties document, with the self-composed model that discharges it, for the
   rows of a view and of a filtered table (ADR 0151 order step 4); `subscribable:` in a deployment (ADR 0152 D1); a
   form in which a deployment says that a machine serves another under a promise, for a protocol; a model of a
   document's replicated state; a model of a queue's rows under its full policy (ADR 0157 D5); the blob and its
   grants (ADR 0153); the outbound exchange (ADR 0150); and order step 10, for a seam. The manifest lists the kind `property` among the kinds not derived, as
   derived in part.
5. **`obligation/property-undeclared` is not added yet.** No row derived here can be used without its declaration,
   since its construct is the declaration, and D16 adds a code in the step that first emits it: the first row whose
   property a document declares in a form of its own, the rows of a view and of a filtered table with ADR 0151 order
   step 4. Step 9's test of red without it, a view with an audience and no `<sce:noninterference>`, lands there.
6. **Nothing is grandfathered.** A row that waits derives no obligation, so none of its kind fails; D9's list (order
   step 6) takes a row's failing obligations where its construct is read before its checker exists.
7. **Tests.** R3's case of a derived row is the deployment that derives it: `sce-build/tests/a_construct_requires_its_property.rs`
   holds a causal route and a binding of each promise to the obligations they derive through the command, a binding
   of no promise to none, and every other row to what it waits for. In `sce-build/src/formal/obligations.rs`: a
   durable receipt, an order under each receipt, two bindings of one connector sharing its keys, a deployment its
   parser refuses, and the schema refusing a property it does not write. In `sce-build/src/formal/requires.rs`: the
   statement of a configuration, every run of a connector checking the refinement of its promise, and the appendix.
8. **A promise the generator does not hold is refused.** An obligation stated over a promise no discharge checks
   would read as dischargeable, so the deriver refuses the deployment, naming the binding (`formal/declaration`),
   where a binding declares a `key: value` no row of the table holds (`requires::named`), and where the connector a
   row names is not held as it says (`requires::kept`): its module is not of its name, its promise module is not
   held under the name it gives, its module does not instantiate that promise, a binding of either receipt has no
   configuration, or a configuration is of another module or does not check the refinement. Each value of each key a
   binding reads is decided in the deriver by an exhaustive match, so a value a deployment gains names a connector
   or none by a decision, not by being passed over. Tests: in `sce-build/src/formal/requires.rs`, a connector broken
   each way refused with its reason and a declaration no row holds refused; in `sce-build/src/formal/obligations.rs`,
   a deployment refused over a table without the row of a binding and over a row whose promise module is not held.
9. **The row of a lease or a fence.** What the row waited for, a reading of which machine of a deployment writes
   under a lease, is the deployment's own: a machine that declares `sessions:` is a keyed pool, whose every session
   runs in a transaction of the process that holds its key's lease and is written under the lease's fence (ADR 0107;
   the refusal of `sessions:` beside `instances: open` names that lease and fence). Its connector is the pool's
   write, `CheckpointWrite.tla` refining `CheckpointService.tla` (ADR 0115 D12), checked by TLC at the three
   configurations `docs/formal/models.json` holds to hold: one request with a takeover, two requests with a stop, and
   the live run. Of each such machine the deployment derives one obligation per configuration, of the node
   `/topology/<device>/machines/<machine>/sessions`, before those of its bindings. A machine that declares
   `persistence: checkpoint` and no `sessions:` is not read as one: the tree names no lease of it. The write's runs
   read four modules beside its own two (`OpenInstances`, `EventJournal`, `AtMostOnceService`,
   `JournalService`), so a connector holds every module its runs read, the key and the inputs name each, and
   `requires::kept` refuses a connector whose modules instantiate or extend a module it does not hold, beside the
   standard modules TLC holds itself and Apalache's (`Apalache`, `Variants`), of which TLC holds no copy and which
   every judge gives it from the pinned Apalache. `EventJournal` extends `Apalache`, so the key of each obligation
   of the write takes the pinned Apalache archive too, and that of a connector whose runs read no module of
   Apalache's does not (`requires::Connector::reads_apalache`). A keyed pool over a table with no row of a lease is
   refused as a binding's declaration is (`requires::pooled`). Tests: in
   `sce-build/tests/a_construct_requires_its_property.rs`, the shelf's two pools to their six obligations through the
   command; in `sce-build/src/formal/obligations.rs`, the same with their keys shared and the modules read in the
   inputs, their keys moving with the Apalache pin where a durable receipt's do not, a pool over a table with no row
   of a lease, and a write whose read module is not held; in `sce-build/src/formal/requires.rs`, a write with no
   modules read and one holding a module under another name.

## Amended 2026-12-09: a loop's bound in a generic, and the loops of the standard library

A census of the formal judge over a downstream repository found an instance of `sce:std/text/hex`, a generic over the
bound `N` of the byte string it takes, refused by the model because its `<sce:while>` stated no `max-iter` (D2.3).
The bound of that loop is `N` and could not be written: `max-iter` took a number alone. The decisions below settle
how a generic states it and what the standard library states, ahead of the refusal of order step 1.

1. **The grammar.** `max-iter` is a non-negative number that fits 32 bits, or, in a generic, an expression of the
   document's bound parameters as a type's bracket writes one (ADR 0192 D1): `$N`, `($N + 4) / 5`. Its parameters
   are held as every other use of one is (ADR 0166 D1): a name the document does not declare is
   `type-param/unknown-parameter`, an expression in a document that declares no bound parameter
   `bound-expr/no-parameter`, one of no parameter `bound-expr/constant`. A lower count or a named limit
   (`2..$N`, `frame_max=64`) is no count of passes and is `validation/attribute-rule-violated`. Each instance writes
   the expression as its number (ADR 0192 D4), refusing a value of 0 or past 32 bits as a type's bound is refused, so
   what the model, `loop-passes` and the cost term of D2.5 read is a number. A generic itself is never modelled: the
   model refuses a loop whose bound is still an expression by name, as one only an instance gives a number. The
   grammar (`schemas/sce-forge-ext.xsd`) takes the attribute as a string, the forge AST carries `max_iter` as a
   bound does, a number or the expression's normal form, and the rendering writes the expression in its bracket
   (`while max [($N + 4) / 5] i < n:`), which the reader takes back. Both wire surfaces are `pre-release`.
2. **The standard library.** Of its 52 `<sce:while>`, 44 stated no bound. Each was read for the count its loop is
   held to, and none is a bound the build guessed:
   - 31 state it now: the byte and text codecs by their generic's parameter (`hex` `$N` and 2; `base32`
     `($N + 4) / 5` and 8; `base64url` `($N + 2) / 3` and 4; `base64url_bytes` `($M + 3) / 4`, 4 and 3); the rest
     by the count the loop is held to: the rounds of `sha256` (64, 4) and the digits of `hlc_text` (7, 4, 4, 16); the
     depths of the Merkle documents (`merkle_insert` 31 and 31, `merkle_prune` 30, `merkle_diff`'s descent 30); an
     output a pass appends to (`acl_membership`, `changes_apply` and `sheet_show` 257, one past the 256 a pass that
     finds something adds, and `sheet_settle` 257 by its trail of 256 cells, with 256 for each walk of the trail and
     2 for a cell's operands); a walk of a local list of 256 (`acl_membership`, `undo_set_readds`); the
     continuation bytes of a UTF-8 sequence (`utf8_length`, 3); the years without a 29 February that follow one year
     (`resolve_date`, 7: 2097 to 2103).
   - 6 were walks of a list parameter by its index, and are `<sce:foreach>` now (`mailbox_resume` two,
     `stable_point`, `utc_offset_at`, `utc_from_local` two), a counter beside the item where a second list is read
     at the same place. A walk of a list is as long as the list, and the model holds it as a fold over the list itself
     (`foreach_list` in `sce-build/src/formal/algorithm_terms.rs`), so it needs no `max-iter` of its own.
   - 7 state none yet, and each waits for what can state it: the walks of a byte string parameter of no bound
     (`murmur3_32`, `sha256`'s blocks, `utf8_length`'s characters) and of list parameters of no bound
     (`acl_granted`'s climb, `merkle_diff`'s scan of the children of the root, `sheet_show`'s walk of the trail in
     threes) wait for the bounds of their parameters (D2.4, chosen by a person in step 1, D9); `register_values`
     is held to one pass past the named limit `merge_values`, a term no bound states before ADR 0118 D2's terms are
     bounds. `murmur3_32` stays a walk by index, a byte string's walk being no fold until its parameter states a
     bound, and `sheet_show`'s trail is read in threes, which a walk item by item reads with a failure of its own
     where the trail is no list of threes.
   Outside the standard library, 16 loops of test fixtures and the algorithm kind's example state no bound.
3. **The refusal at generation.** The generator does not refuse a `<sce:while>` with no bound yet: the model refuses
   it where a call reaches it (`algorithm_terms.rs`), and the generator ignores `max-iter`. `algorithm/while-unbounded`
   lands in step 1 with `algorithm/param-unbounded`, as the order of work couples them, since 7 of the library's
   loops can state a bound only once their parameters do; landing it first would refuse `sha256` and every document
   that calls it.
4. **Tests.** `a_loops_bound_of_the_bound_parameters_is_written_by_each_instance_as_its_number` and
   `a_loops_bound_names_only_the_documents_bound_parameters` in
   `sce-build/tests/a_bound_is_an_expression_of_a_generics_bound_parameters.rs`.

## Amended 2026-12-09: every parameter and every loop of an algorithm states its bound

Order step 1 lands in part: the two refusals of D2.3 and D2.4, the bounds of the standard library they need, and the
reading of a generic's parameter of a type parameter they imply. The tick table, the cost term of D2.5 and
`obligation/state-unbounded` stay owed by the step.

1. **The refusals.** A `<sce:while>` that states no `max-iter` is `algorithm/while-unbounded`, placed on its
   `cond`, the row the loop is read from, with the fix `add_attribute` of `max-iter`: the number is the author's, the
   attribute is not. A parameter of a text, a byte string, a list, a map or a set, an optional one among them, whose
   type states no outermost bound is `algorithm/param-unbounded`, placed on its `type`, with no fix: the bound is the
   most any caller hands the parameter, which the author chooses (D9). Both are `validation` diagnostics raised by the
   document's reader, so `check`, every backend and the formal model refuse alike, and so does the reader of the
   rendered page, which takes a `while` only with its `max` and a parameter only with its bracket. The model's
   `max_iter` is a bound, no longer optional, and the forge AST carries it on every `while` (a `pre-release`
   surface). The XSD keeps `max-iter` optional so that the refusal is this record's, with its fix, and not the
   grammar's.
2. **The standard library.** Every parameter of the library states the most it takes, and the seven loops the
   amendment above left open state the bound those parameters give them: no loop of the library is open. Two loops
   were rewritten rather than bounded: `merkle_diff` walks a node's children by digit, and `register_values` counts
   its values before it walks them. Every test fixture, resource and inline test document states its bounds too.
3. **A parameter of a type parameter.** ADR 0166 D3 wrote an instance's parameter of `$T` as the argument without its
   outermost bound, a view of any bound, and its item 27 extended that through `optional<$T>`. With every parameter
   bounded, that instance would be refused by the reader that reads it. The instance writes the argument whole on the
   parameter instead, `string[32]` for `$T` at `string[32]`: the reader reads it as the view it always was, beside the
   bound it states, which is the most a call of the instance hands it. The check once reads a declared signature at
   the arguments the same way (`check_once::signature_at`), so an algorithm argument whose parameter states a bound
   fits a declared parameter of `$T` exactly where `$T`'s argument fits that bound. In the generic, a value of a
   parameter declared `$T` is still a view of `$T`, and ADR 0166 D3's rule that it stands in a place of `$T` only
   where `$T` holds `fixed` is unchanged.
4. **Owed by step 1.** The host side of D2.4: a call from a host is held to a parameter's bound by the type each lane
   gives the host, a view that carries the bound and is built only by a conversion that refuses a longer value. Until
   it lands, a host's call is held to the bound by nothing but the host.
5. **Tests.** `a_parameter_that_states_no_bound_is_refused_at_its_type` and
   `a_parameter_of_a_type_parameter_states_its_arguments_bound` in
   `sce-build/tests/a_parameter_states_the_bound_of_the_value_it_takes.rs`; the cases `probe_while_unbounded` and
   `probe_param_unbounded` of `each_rule_names_the_row_and_column_of_its_attribute` in
   `sce-build/tests/an_algorithm_rule_is_refused_at_the_attribute_that_breaks_it.rs`;
   `a_page_that_leaves_a_loops_or_a_parameters_bound_out_is_refused` in `sce-build/tests/forge_pseudo_render.rs`; and
   C5 of `sce-build/tests/every_instance_of_an_accepted_generic_is_accepted.rs`, whose oracle writes an algorithm's
   parameter of `$T` as its argument whole.

## Amended 2026-12-09: the cost of a call and of a macrostep, held to their budgets

The cost half of order step 1, step 2, step 15 and step 16 land, with the listing of D2.5's terms a deployment sizes a
reaction by. What each built, and what stays owed:

1. **The term and the tick table** (step 1). The algebra is `sce-build/src/forge/term.rs`, the largest of at most 32
   polynomials with natural coefficients over the named limits and the lengths a document states, read by ADR 0118 as
   by this record (Open question 2). Each built-in operation's contract, its base ticks and its ticks per unit of the
   length it walks, is its entry in `OPERATION_COSTS` (`sce-build/src/forge/intrinsic_registry.rs`). The rules of
   D2.5 are `sce-build/src/forge/cost_term.rs`; a call reads the callee's term at the lengths of its arguments, the
   callee read through the documents it imports. A length no bound states is an atom with no value at the build, so
   its term is not judged: that the length is bounded is D2.4's obligation, refused on its own. The budget is
   `<sce:budget ticks="N"/>` in a signature, a positive number that fits 64 bits, or a term of named limits (whose
   value is held at 2^64 - 1 since the third amendment of 2026-12-31): each
   limit written as a type's bracket writes a named bound, `name=N`, joined by `+` and `*` with parentheses, one
   number for a name wherever the term names it, and read at the build's limits as the bounds that name it are
   (`sce-build/src/forge/budget.rs`). The model keeps the value and the term as written, and the page writes the
   term. A call past its budget is `obligation/cost-over-budget` at `validation` on every route that writes or runs
   an algorithm, the interpreter among them, the term, its value and the budget in the message.
   Ten algorithms of the standard library declare the budget their work needs, each with the bound expression of
   its term beside it, from 2^25 to `merkle_prune`'s 2^33. `causal_cut`, indexed once per author since its
   bound of 4096 (Open question 5), costs about 1.46e7 ticks and holds the default of a call, so it declares none.
   `sheet_settle`, which finds the order its cells are worked out in before it works any out, costs about 1.95e7
   ticks, quadratic in its cells, and declares 2^25 where its earlier body declared 2^42.
2. **Counted ticks** (step 2). A Rust build asked to count (`count_ticks`) adds each statement's own ticks to the
   runtime's count (`backends/rust/forge-runtime/src/ticks.rs`); another backend asked to count is refused. The test
   is `sce-build/tests/a_call_costs_no_more_than_its_term.rs`, which builds its fixtures with the Rust runtime the
   tests of `sce-build` already link, in place of the conformance crate the step names, and holds each run to its
   term at its arguments' lengths; the casefile `a_cost_term_bounds_its_ticks.cases` takes one rule of the term away
   in each mutant. The measurement of R4 on the other lanes is owed.
3. **The cost of a macrostep** (step 15). A macrostep costs its most microsteps times the most one costs. The
   microsteps are `(1 + D) x (1 + E)`, `D` the longest chain of eventless transitions and `E` the most internal
   events one macrostep takes, read from the proven bound of the internal queue
   (`sce-build/src/internal_queue_bound.rs`); a microstep is every block of the exit and entry sets, the largest
   transition content times the most transitions enabled at once, and two selections each testing every
   transition of the configuration (`sce-build/src/macrostep_cost.rs`). The walk of a delayed send's queue is a
   length of the pending sends, and the start of an `<invoke>` has no bound, so a machine that invokes has no
   value and is not judged. A machine whose queue has no proven bound has no length and no term: step 14's
   `obligation/state-unbounded` is what refuses it, and is owed with the step. A root that declares a budget over a
   cost with no value is refused now, `obligation/budget-over-unbounded-cost` at `validation`: the budget would read
   as a bound and bind nothing. A root declares `<sce:budget ticks="N"/>`, read as a signature's is; else the default
   of a macrostep holds. A deployment declares `reaction_budget_ticks`, which every machine it places holds beside
   its own. Both are judged where every lane writes a machine, the document's at
   `validation` and the deployment's at `generate` (the review's settlement of Open question 3).
4. **The listing.** `sce-codegen formal costs <document>...` lists what a call of each algorithm and a macrostep of
   each statechart costs at most: the term, its value at the build's limits, each bound it reads, and each budget
   it is held to with whether it is within it; for a statechart, the length of a macrostep or why it has none, the
   cost of one microstep, and what each transition costs when it is tested and taken, by its state and its event.
   It takes `--features` and the reading of every command that models a statechart, `--deploy` among them, which
   adds the deployment's budget. It refuses nothing. Its wire form is `schemas/sce-costs.v1.schema.json`
   (`pre-release`), a build output never committed. The obligation manifest of D5 keeps `within-budget` among the
   kinds it does not list: the generator judges a cost itself, with no discharger, and the kind enters the manifest
   when step 4 counts it.
5. **The editor** (step 16). The authoring server's `scxml_obligations` runs `sce-codegen formal obligations` on a
   document and answers with its manifest under `manifest`, in the shape every pack-free tool answers with
   (`verdict`, the command's output, `diagnostics`); its test holds the answer to the manifest the command writes,
   compared as values, so the editor and the judge read one derivation. Step 16's "the command's bytes" is read
   so: the contract of the manifest is its schema, never the bytes one serializer writes it in.
6. **Owed.** Step 1a, the host's bounded view; the measurement of the tick table on every lane but Rust (R4). The
   comparison of a generic once is built (the amendment below).
7. **Tests.** `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs` (one case per rule, the fixture of
   2026-11-08 refused with its term, a declared budget that admits it, the interpreter, `causal_cut` within the
   default, a callee that calls an expensive import refusing its caller, a budget written as a term of a named
   limit moving with the limit); the tests of `sce-build/src/forge/budget.rs`; the budget's term read back from the
   page in `sce-build/tests/a_rendering_reads_back_as_the_same_document.rs`;
   `sce-build/tests/a_call_costs_no_more_than_its_term.rs`;
   `sce-build/tests/a_macrostep_is_held_to_its_budget.rs` (a transition whose call passes the default of a
   macrostep refused on every backend, a declared budget, a deployment's budget of a reaction, a declared budget
   over a macrostep of no length refused);
   `sce-build/tests/a_peer_macrostep_is_held_to_a_budget_of_its_limits.rs` (the peers of the shared fixtures, whose
   handler of `error.execution` counts by a sum that cannot fail, held to budgets of their limits at a team's 65536);
   `sce-build/tests/a_document_lists_what_it_costs.rs` and the tests of `sce-build/src/formal/costs.rs`;
   `test_real_product_obligations_are_the_commands_manifest` in `tools/authoring/tests/test_pack_free_scxml_mcp.py`.

## Amended 2026-12-09: a generic's budget of its parameters, and exemptions with their reasons

The comparison of a generic once, owed by the amendment above, and order step 3 land. What each built, and what stays
owed:

1. **A generic compared once.** A generic's `<sce:budget ticks>` may name its bound parameters as a bound of it does
   (`8 * $N + 16`), and an instance writes it as its number at its arguments. A generic that imports nothing and
   takes only bound parameters is compared with its budget where it is read: within it coefficient by coefficient,
   every instance is, and none is judged again; with neither its cost nor its budget reading a parameter, a cost past
   the budget is refused at the generic, with no instance. Every other generic is judged on each instance, as the
   document it is generated as (`sce-build/src/forge/cost_term.rs`, `check_generic`).
2. **The grammar.** `<sce:exempt obligation reason answers>` is read in an algorithm's `<sce:signature>`, where it
   waives the budget of a call, and as a child of `<scxml>`, where it waives the budget of a macrostep of the
   machine, the one its root declares or the default. One element waives one obligation once (`validation/duplicate-id`);
   an exemption elsewhere is read by no reader and refused as misplaced. The model keeps each, the forge-AST carries it
   on a signature and on a machine, and a page writes it as `exempt <obligation>` with `reason` and `answers` nested
   under it (`sce-build/src/forge/exemption.rs`).
3. **What is refused.** One with no reason, or one of spaces alone, is `obligation/exemption-without-reason`. One of
   `well-formed`, `total`, `ends` or `bounded` (D2 items 1 to 4), of `inductive` (D2, the generic obligations are
   inductive) or of `seam-contract` (D10) is `obligation/exemption-not-exemptible`: D4 names the first four, and a
   machine's inductive invariant and a seam's contract are what every other proof stands on, so neither is waived
   either. One of a kind no obligation is derived of, every property of D3 among them until step 8 derives them, and
   a cost exemption of a call or a macrostep within its budget, or whose cost has no value at the build, or of a
   generic within its budget at every instance, is `obligation/exemption-matches-nothing`. All three are at
   `validation`; each is refused where the document is read, but for a cost exemption of a call or a macrostep,
   refused where the cost is judged.
4. **What it waives.** The document's own budget, never a deployment's `reaction_budget_ticks`: that budget is the
   deployment's, and a document cannot waive what it does not declare. `sce-codegen formal costs` lists a waived
   budget with its reason (`exempt`) and does not count it past a budget.
5. **The ledger** settles the 2026-12-07 amendment's item 5 in part: the obligation manifest gains `exemptions`,
   each with the document, the element it stands on (`/scxml` or `/scxml/sce:signature`), the obligation, the
   reason and what answers it, and the listing counts them. The `sce:req` token stays owed.
6. **Owed.** "Counted and isolated" (D4): that a commit adding an exemption changes nothing but documents and names
   its reason in a bullet, and that the judge reports the ledger's count and its change, wait for the judge (step 7).
   An exemption on a loop, a parameter or a construct waits for the obligation of that place: no such obligation is
   exemptible today.
7. **Tests.** `sce-build/tests/an_exemption_gives_its_reason_and_is_counted.rs` (one case per refusal, a call and a
   macrostep waived on every backend, a deployment's budget held still, the manifest's ledger);
   `an_exemption_reads_back_with_its_reason` in `sce-build/tests/a_rendering_reads_back_as_the_same_document.rs`;
   `a_waived_budget_is_listed_with_its_reason_and_not_counted` in `sce-build/tests/a_document_lists_what_it_costs.rs`;
   the generic's cases in `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`.

## Amended 2026-12-09: the manifests both ways, the grandfather list, the attested cache and the judge

Order steps 5 to 8 land in this repository's judge. What each built, and what stays owed:

1. **Both directions** (step 5, D5). An entry of `docs/formal/models.json` (a run), `proofs.json` (a proof) and
   `traces.json` (a run, an observed run, a door, a link, an event run) names in `discharges` the obligations it
   discharges, a list of names, each once; the three schemas say so. `sce-codegen formal discharges` holds them to the
   obligations derived of the documents: an obligation of a kind a person's proof or model discharges (`property`,
   D3's) that no entry names is refused with the line to write, and an entry that names what the generator does not
   derive, what the generator's own dischargers take, or that is a run to be refused, is refused too, each as
   `formal/discharge-mismatch` (`sce-build/src/formal/discharges.rs`).
2. **The grandfather list** (step 6, D9): `docs/formal/grandfathered.json`, committed empty, a wire surface
   (`schemas/sce-formal-grandfathered.v1.schema.json`) written in the order of its names. `sce-codegen formal
   grandfather` refuses an entry its base's list does not have as `formal/grandfather-grew`, but of a kind the base
   derives no obligation of, which is how the commit that introduces a kind is told; and an entry derived no more or of
   another kind as `formal/grandfather-stale`, which the judge extends to an entry whose obligation passes now
   (`sce-build/src/formal/grandfather.rs`).
3. **The attested cache** (step 7, D6, the settlement of open question 4). The integrator's namespace, `judged`, keeps
   the judgment of one obligation under the obligation's key: an in-toto statement whose subject is the obligation
   and whose predicate is the judgment (`schemas/sce-discharge-judgment.v1.schema.json`), in a DSSE envelope signed once
   with Ed25519, the workspace's one implementation (`sce-rust-crypto`). `docs/formal/executors.json`
   (`schemas/sce-formal-executors.v1.schema.json`, committed with no key) names the executors' public keys and what is
   revoked. A record signed by another key is `formal/discharge-unattested`; one of a revoked tool digest, or of an
   executor from the record its key is revoked from, is void; a run that reached no verdict is never a record; the
   verdict of TLC, Kani and CBMC names its bounds and holds within them (D15). The sample of one record in 32, and
   every record of a tool digest not judged before, is drawn by the judgment's seed and the record's key
   (`sce-build/src/formal/attestation.rs`, the `cli` feature's, since the crypto crate draws the system's randomness).
4. **The judge** (step 8, D7): `sce-codegen formal judge` over the candidate's documents refuses an obligation with no
   passing attested record that the grandfather list does not hold as `formal/obligation-undischarged`, naming each
   with what its key holds; given the manifest the base's generator wrote of the same documents, an obligation the
   base derives and the candidate does not as `formal/derivation-narrowed`, unless every commit of the range that
   changes the deriver changes nothing else and gives its reason in a bullet `- Spec: <why>`; and holds the manifests
   and the list as items 1 and 2 do. Every refusal is a diagnostic of its own, so no red hides another
   (`sce-build/src/formal/judge.rs`). `gate_registry.py`'s self-test refuses a gate marked
   `discharges_obligations` and `ci_only` both.
5. **Owed.** The integrator's half is bx's: the executors that run each discharger in its pulled image and sign what
   it concludes, their keys, the recomputation of the sample and the revocation a disagreement writes, the discharge
   started at submission, and the bx integrator test of step 8. No command here runs an obligation's discharger and
   writes a judgment yet: the generator's inductive and property obligations have dischargers named and none that
   keeps a record of them. The grandfather list is written by `grandfather::List::of` and no command computes the
   failing obligations of an introduced kind into it; the first kind introduced after this lands writes it. The
   judge does not yet report the exemption ledger's count and its change (D4, the amendment above, item 6). Step 1a
   waits for the C ABI change of the consumer's row stack, and R4 for a lane's measurement.
6. **Tests.** `sce-build/tests/a_hand_written_manifest_discharges_what_is_derived.rs` and
   `the_formal_manifests_discharge_exactly_the_derived_obligations` (step 5);
   `sce-build/tests/the_grandfather_list_only_shrinks.rs` (step 6);
   `sce-build/tests/a_discharge_is_found_by_the_hash_of_what_it_read.rs`, with `a_bounded_discharge_names_its_bounds`
   (step 7); `sce-build/tests/the_judge_names_every_undischarged_obligation.rs` (step 8).

## Amended 2026-12-09: the generator writes the judgment and the grandfather list

A judgment or a list written by hand is an input with no provenance, so item 5 of the amendment above no longer owes
either:

1. **The judgment.** `sce-codegen formal discharge <document>...` runs the pinned Apalache on each inductive obligation
   of the documents (`--obligation` chooses some, by name) and writes the judgment of each run that reaches a verdict,
   in the order of the obligation manifest: a line of JSON each under `--error-format=json`, the judgment schema's.
   With `--store` and `--signing-key` (an Ed25519 seed in hex) each is signed for `--executor` and kept under the
   obligation's key, numbered from `--sequence`: what an executor of the integrator runs. An obligation is asked as
   Houdini asks a candidate, its base from `Init` and its step of one action from a state of the type that satisfies
   every candidate (`houdini::ApalacheChecker::ask`, which Houdini's check now reads too). A run with no verdict keeps
   no record and leaves `formal/tool-unavailable` once every other is written (`sce-build/src/formal/discharger.rs`).
2. **The constants of the run are the key's.** Item 3 of the obligations amendment keyed the capacity constants alone,
   and a discharge needs every constant the flat module, its assumptions and the value modules declare. The key now
   reads the whole CONSTANTS section of the run (`document_flat::obligation_constants`): every part of the semantics
   and of the value modules in, `ArriveSettled` false, which admits every arrival the settled one does and more, and
   `MaxOutside` 1, since the model reads the count of arrivals only to admit a step of `Arrive` and to count it, so
   every arrival is checked as a step from a state that has had none; `Outside` is the limits' events
   (`outside::stage`). A document whose seam explores integers or byte strings has values no limit gives: its key reads
   why, and its discharge reaches no verdict until the limits give them.
3. **The grandfather list.** `formal grandfather --write --store <cache>` writes the list from the attested discharges:
   each entry still derived, of its kind and not passing, as it was grandfathered, and, of each kind
   `--base-obligations` shows introduced, each obligation that fails, with what refutes it. An obligation of a kind
   introduced that no discharge judged is `formal/obligation-undischarged` and nothing is written, so a kind is never
   introduced over what was not run. With `--store` the check reads a passing discharge as a stale entry, as the judge
   does (`attestation::held`, the one reading of a record both make).
4. **Tests.** `sce-build/tests/a_judgment_and_a_grandfather_list_are_written_by_the_generator.rs` (the list written,
   refused and shrunk; a discharge refused by name, by its key and by its tool; and, with the pinned tools, the lamp
   discharged and judged by its own records), the unit tests
   `a_judgment_is_written_once_for_one_run_and_read_back_as_written`,
   `apalaches_answer_is_the_outcome_of_the_run`, `the_list_written_holds_what_fails_of_the_kinds_introduced` and
   `an_inductive_obligation_is_discharged_at_every_constant_its_modules_declare`.
5. **The recomputation.** `sce-codegen formal recompute <document>... --seed <s>` reads the attested records of the
   documents' inductive obligations, in the order of the obligation manifest, and discharges again every one made by
   a tool whose digest no `--judged-tool` names and one in `--rate` (32, settlement 4) of the others, each drawn by
   the seed and the record's key (`attestation::to_recompute`). Its verdict is held to the record's: one that
   disagrees voids the record, `formal/discharge-unattested` naming each; a record the pinned Apalache did not make,
   or a run with no verdict, is `formal/tool-unavailable`. The draw and the comparison are a function of the records,
   the seed and what each run concludes (`sce-build/src/formal/recompute.rs`), tested by its unit tests and by
   `a_recomputation_that_draws_no_record_runs_nothing`,
   `every_record_of_a_tool_not_judged_is_recomputed_in_the_manifest_order` and, with the pinned tools,
   `a_recomputation_voids_the_record_whose_verdict_it_does_not_reach`. The revocation a disagreement writes beyond
   the record (the executor's records since its last agreeing sample, and its key) stays the integrator's, which
   holds the keys and the executors file.

## Amended 2026-12-09: R4, what holds it, and what a reading of the tree finds

R4 reads: the tick table's worst case over the lanes is checked by a test per lane that runs each intrinsic at its
bounds and asserts the measured operation count is at most the declared term. Stated whole:

1. **What is held.** The table is `OPERATION_COSTS` (`sce-build/src/forge/intrinsic_registry.rs`): each built-in
   operation's `base` ticks and its `per_unit` ticks for each unit of what it grows with. A lane is each backend that
   lowers an algorithm or a machine: Rust, C11, C++, Kotlin, Go, Python, Swift and the Interpreter's lowering.
2. **What is measured.** On a lane an operation is performed by code the lane owns, its runtime or what its generator
   writes, or by a primitive of its platform: a comparison or a copy of bytes by the C library, a string of the JVM, of
   Go, of Python, of Swift or of the JavaScript engine. Code the lane owns is measured: a build that measures counts a
   step for each unit the contract names where the code takes it (a byte compared or copied, a cell of an index probed,
   a key compared, a pending send passed over, a byte of a frame read or written), and the lane's test runs the
   operation at its bound on the input that makes it take the most steps (two texts equal up to their last byte, a key
   absent from a full map whose index holds the most tombstones it can, a send due after every pending one), and holds
   the count to `base + per_unit * bound`. A primitive is not measured, since its steps are not the lane's to count:
   the lane's test names it with the bound its platform states, an assumption of the trusted base (D8, "what lies
   below"), as a worst-case analysis takes the bound of code it does not analyse from an annotation (Wilhelm et al.
   2008). An operation a lane neither measures nor names fails the lane's test by its name, so none is left unchecked
   by silence.
3. **The test of order step 2 holds the rules, not the table.** `sce-build/tests/a_call_costs_no_more_than_its_term.rs`
   adds before each statement the ticks the statement spends of its own, each operation's contract among them as the
   table declares it, so it shows that the rules of D2.5 count every statement a run takes, and it cannot show an
   operation that spends more than its contract. R4 is owed on Rust too, where the amendments of the cost above read it
   as owed on every lane but Rust.
4. **What a reading of the tree finds** (read, not run). `KeyedAccess` declares `1 + n` ticks for a map of bound
   `n`, "the worst case of a lane that keeps them in a list". A map with no index meets it: a lookup compares the key
   with each key the map holds, `n` at most. The open-addressing index of ADR 0108 D8 does not: it has `2n` cells,
   with tombstones that a rebuild clears once they outnumber the live entries
   (`backends/rust/portable-bytes/src/map.rs`, `backends/c/forge-runtime/include/sce/forge/map.h`). With `n` live
   entries and `n - 1` tombstones a lookup of an absent key probes up to `2n` cells; and the remove whose tombstone
   outnumbers the live entries rebuilds the index, each entry probing on from the cell its hash starts at, so that keys
   whose hashes start at one cell cost about `n^2 / 2` probes in that remove. The keyed hash makes such keys
   improbable, and D2.5 bounds the worst case, never the expected one. What hashing and comparing a key costs, which
   grows with a text key's length, is in no contract either.
5. **Decided 2026-12-09: (c).** Raising the contract, or keeping no index, would state the defect of an
   implementation as the cost of the operation. An index that deletes by Knuth's Algorithm R (Knuth 1998, section
   6.4) holds `1 + n` for a lookup, a put and a remove: ADR 0108 D8, as amended 2026-12-09, gives the proof. The
   options set aside were (a), the contract raised to `1 + 2n` and the rebuild of a remove a term of its own, and
   (b), a map judged against a budget kept with no index.
6. **Measured on Rust.** The portable crate's `count-steps` feature (`sce_portable_bytes::steps`, turned on by the
   forge runtime's `count-steps`) counts a step for each cell of an index a map reads, each key a map with no index
   compares, each comparison a put makes to place a key in a named order and each position of that order it scans or
   moves, and each slot a clear lets go. `sce-build/tests/a_keyed_access_costs_no_more_than_its_contract.rs`
   runs a lookup, a put and a remove of a map of the put order in every storage, at its bound, over keys whose
   probes start at one cell and with removes between, and holds each count to the term of `KeyedAccess` the table
   declares (item 7 adds a clear and a named order); `a_map_operation_reads_at_most_one_cell_past_its_entries` in
   the portable crate holds the same runs to ADR 0108 D8's bound. C11's map is changed alike, with its own test of
   the bound (`backends/c/tests/unit/forge_map_test.c`). No other lane keeps the index: Kotlin, Go, Python, Swift
   and C++ lower no map in an algorithm (`ALGORITHM_MAP_BACKENDS`).
7. **Found past their contracts, and decided 2026-12-09.** A clear read every cell of the index, `2n`, and each slot
   taken, against `KeyedClear`'s `1 + n`; an index that grew on the heap (Rust `Heap`) was built again whole on the
   put that doubled it; and a map whose type names its order (ADR 0207) scans and moves up to `n` positions on a put
   and a remove beside its lookup. The decision is one rule: an operation costs what its bound and the entries it
   holds make it, in its worst case and on every call, with no growth or rebuild left to spread over the calls after
   it. So:
   - **A clear costs the slots the map took**, `n` at most. Each slot of a map that keeps an index keeps the cell
     that names it, written wherever a cell is (the index's taking of an entry, a remove's move of a key back, a
     rebuild), and a clear empties that cell as it lets go of the slot, reading no other (ADR 0108 D8 as amended
     2026-12-09). A Rust slot of `Inline`, `Heap` and `LentIndexed` storage keeps it beside its key's hash
     (`KeyStamp`, one word more a slot); a C11 slot keeps it in the padding after its `used` flag, so no C11 slot
     grows.
   - **An index on the heap is allotted whole at its map's first put**, twice the bound, by one zeroed allocation, a
     primitive of the platform the build that measures counts as one step, and never grows or is built again. The
     slots of a `Heap` map still grow as it fills (ADR 0108 D4, "Storage"): the growth of a `Vec` is a primitive
     of the platform, named in Rust's list (item 8).
   - **A map whose type names its order keeps its sorted array under a contract of its own.** The array of ADR 0207
     D5 is its design: a put of an absent key moves the positions after its place and a remove scans for its own and
     moves those after it, so neither meets `1 + n` beside its search, and a tree that would is set aside there
     (Alternatives rejected, 5). `KeyedOrder`, `1 + n` for each position moved or scanned, is that cost, read beside
     `KeyedAccess` for a put into and a remove from such a map; a put besides calls the comparison once for each
     halving of the entries (`placing_comparisons`, the count of the binary digits of `n`, or `n` where the
     length has no value at the build), each call its tick and the comparison's own term. The cost analysis reads
     both where a body or a macrostep puts into or removes from such a map (`cost_term`), and no lookup, replace,
     clear or walk reads either.
   The test of item 6 runs every storage, `Heap` among them, in the put order and in a named order, and holds each
   put, remove and lookup to these terms and each clear to `KeyedClear`; the portable crate's test holds a clear to
   one step a slot. C11 is changed alike, as a patch to its runtime header and its test.
8. **Owed.** C11's count held to the table (its test holds ADR 0108 D8's bound and a clear's cells, not a count),
   each lane's list of the primitives it names (Rust's: a `Heap` index's zeroed allocation and its slots' growth,
   and a key's hash and comparison, which grow with a text key's length and are in the contract since the fifth
   amendment of 2026-12-31), the operations other than the keyed ones,
   and the build that measures on every other lane. C++, Kotlin, Go, Python and Swift hold no map yet (ADR 0108, D10
   and Order of work step 8): each keeps D8's index, its deletion by Algorithm R, its clear and these contracts when
   it lands, and its test of them lands with it.

## Amended 2026-12-09: a machine's state with no bound is refused

The `obligation/state-unbounded` part of order step 14 lands. What it built, and what stays owed:

1. **The judgement.** The bound of the internal queue (`sce-build/src/internal_queue_bound.rs`) types why no depth is
   proven: a loop (`Unproven::Loop`) or a construct it does not count (`Unproven::Uncounted`, each by its cause). It
   reads the model the Rust lowering leaves (`as_lowered`), where it is known which statement and which guard can
   fail, and the macrostep's cost of D2.5 reads the same. A loop is refused where every lane writes a machine, after
   the budget of D2.5 so a budget over such a machine is refused by its own name: `obligation/state-unbounded` at
   `validation`, the loop as the bound names it in the message. A loop is a chain of internal events that leads back
   to itself through transitions that need no condition, each of which can be taken whatever the data, or an
   eventless guard that can fail, whose `error.execution` the selection after every internal event raises again.
   The walk goes on past an `<invoke>` it does not count, so a loop beside one is refused all the same.
2. **The defect it found.** A handler of `error.execution` that counts its refusals by `+ 1` fails at the count's
   largest value and raises the event it takes, again each time it is taken: 89 documents of the tree held one, and
   each now counts by `saturatingAdd`, which raises nothing. That the statement fails alike each time does not bound
   the loop, it is what makes it endless: the handler runs on the data it failed on and fails again, and the error is
   taken from the internal queue before the macrostep can end. Two more were found when the branches that held them
   were put together (`static_deployed_ledger.scxml` and C11's `static_seeded_list_call.scxml`), and count alike.
   A site is read as raising only its own error: one that fails to compute raises `error.execution`, a `<send>`
   either error of a send, so a handler of `error.communication` that counts by `+ 1` raises `error.execution` and
   no loop. The same putting together found a loop of the other kind in
   `tests/integration/static_class/raise_unproven.scxml`, written to stay outside ADR 0168's compiled class by a raise
   whose depth is not proven: `announced` re-entered itself on the `announce` its entry raises, with no condition,
   so the macrostep after `go` never ended. Its point is a depth not proven, not a machine that never ends, so its
   re-entry now passes a condition on a count of rounds, which ends the chain and which the bound does not read
   (`guarded-internal-cycle`); the same chain with no condition is refused.
3. **Not judged, and named.** A construct the bound does not count leaves the state not judged: the machine is not
   refused for it, and `sce-codegen formal obligations` writes each statechart's `state_bound` (`proven` with its
   depth, `unbounded`, or `not-judged` with its cause), its listing a line `not judged: bounded (ADR 0169 D2.4)`
   with the cause, so no manifest reads the state as bounded when it is not. The `bounded` kind stays among those
   not listed as records until step 4 counts it.
4. **Owed: the causes not counted.** Each is work the bound still owes before a machine that holds it is judged:
   a `<finalize>` the model holds only as script text, one not built from the text of a document (`finalize`); a
   delayed `<send>` whose delivery can reach the internal queue, `#_internal` among them
   (`delayed-send`); a `<send>` to `#_internal` that computes its event's name (`computed-event`); a script
   engine (`script-engine`); an
   eventless condition that reads `_event` (`eventless-reads-event`); what follows an internal event raising more
   than its own microstep (`raises-after-internal-event`); a chain of internal events that leads back to itself only
   through a transition with a condition, which can end it and which the bound does not read
   (`guarded-internal-cycle`); a depth past what a queue counts (`past-queue-count`); and a statement the bound
   does not know (`uncounted-statement`). An `<invoke>` of any kind is counted by what its start raises, the rest
   of what it answers reaching the external queue, and a `<finalize>` body as any other block (ADR 0076, amended
   2026-12-09), so neither is owed. A `<foreach>` that enqueues over a list of no declared bound
   (`unbounded-foreach`) is not owed by the bound: its passes have no count to read until the list declares one
   (`list<T>[N]`, or the bound of the payload's type), so it stays not judged by right, and what judges it is that
   declaration in the document.
5. **Owed: the macrostep's end.** Eventless transitions that can follow one another in a cycle, and one with no
   target, are D2.3's obligation, not the state's: the queue does not grow, W3C SCXML lets such a macrostep run on,
   every engine bounds it as it runs, and the cycle the bound reads may be one no configuration holds (two regions
   of a `<parallel>`). They are not judged here (`eventless-cycle`, `eventless-without-target`), and are owed
   with step 14's macrostep's end. The delayed sends a loop schedules, ADR 0118 D3's other part of the state, are
   owed with the bound of the scheduler.
6. **Tests.** `sce-build/tests/a_machine_whose_state_has_no_bound_is_refused.rs` (a handler that counts by `+ 1`
   refused on every lane, the same by `saturatingAdd` generated); the tests of `internal_queue_bound.rs` (each loop
   refused, a chain through a condition, an eventless cycle and an `<invoke>` not judged, a loop beside an
   `<invoke>` refused, a sce-static handler read as every lane reads it, a site raising its own error alone), and
   no statechart the repository tracks holding a loop, each corpus a build script or a regeneration generates a
   lane's tree from among them, and the announcing machine refused on every lane without its condition and not
   judged with it; the state bound of the tests of
   `sce-build/src/formal/obligations.rs`, the schema's causes held to the bound's; and
   `a_budget_over_a_macrostep_of_no_length_is_refused`, whose machine with no budget is now refused by its loop.

## Amended 2026-12-09: the row of a view whose rows have an audience is derived

With ADR 0151 order step 4, the row of a view whose rows have an audience no longer waits (item 4 of the amendment
above), and item 5's code is emitted.

1. **The refusal.** `sce-codegen formal obligations` refuses a statechart of the set that holds a view with a viewer
   where no properties document of it in the set states `<sce:noninterference view>` of that view, as
   `obligation/property-undeclared` at the `<data>` that holds the view (`2ca874dd1b4`). Step 9's test of red without
   it is `a_view_with_an_audience_is_refused_without_its_declaration`.
2. **The obligation.** Each such statement is an obligation of the kind `property` of the machine, of the `<data>`
   that holds the view: named `property:<machine>:/scxml/datamodel/<id>:<Module>SelfComposed:<req>`, stated
   `ViewSpec_<id> => []ViewNoninterference_<id> /\ []SelfComposedNoOverflow` on the machine's self-composed model
   (ADR 0151, decided while building step 4, item 29), and discharged by TLC. It reads the source hashes of the
   machine and of the properties document, the self-composed model, `docs/formal/View.tla` and the semantics, and is
   keyed by those with the limits, the queues' capacities and the pinned TLC and Java archives. The properties
   document is read by its digest because it gives the run its viewers. A machine whose self-composition is refused
   (a delayed send, a call of a seam, a chosen value) is refused with the self-composition's reasons, since its
   statement can be stated of no model.
3. **The row of a filtered table waits** for a reading of which value a machine publishes is computed from a
   filtered table, the certification of ADR 0151 D10 (its order step 7). The statement of the machine,
   `<sce:noninterference/>`, is read and judged by the properties judge, and derives no obligation until then.
4. **Tests.** `sce-build/tests/a_construct_requires_its_property.rs`:
   `a_view_with_an_audience_derives_the_statement_its_properties_make`, and the row listed among the derived ones. In
   `sce-build/src/formal/obligations.rs`: the obligation of the desk's view, its node, statement, inputs and listing,
   and the schema refusing the inputs of a view's statement the generator does not write.

## Amended 2026-12-09: the row of a filtered table is derived

ADR 0151 order step 7 lands its certification (`sce-build/src/forge/view/flows.rs`), the reading item 3 of the
amendment above waits for, and the row of a machine that publishes a value computed from a filtered table no longer
waits.

1. **The construct is a machine that binds a filtered table.** A filtered table is a variable bound to a table a view
   reads through `<sce:visible>` (ADR 0151 D10; `BoundTable::shown`, as the certification reads it). Its rows leave
   the machine as that view's value for a viewer (ADR 0151 D9), so every such machine publishes a value computed
   from one, and the certification refuses at generation every other way they might leave
   (`view/filtered-table-flows-out`). The certification proves the statement for every size; the model checks it
   per document, as ADR 0151 open question 6 asks of D7 and D10 alike, so a certified machine owes the statement as
   well.
2. **The refusal.** `sce-codegen formal obligations` refuses a statechart of the set that binds a filtered table where
   no properties document of it in the set states `<sce:noninterference/>`, as `obligation/property-undeclared` at the
   first `<data>` that binds one, naming the variable and its table. A machine that lacks the statement of a view
   with a viewer is refused for that first, under the row of item 1 of the amendment above.
3. **The obligation.** Each such statement is an obligation of the kind `property` of the machine's root: named
   `property:<machine>:/scxml:<Module>SelfComposed:<req>`, stated
   `MachineSpec => []MachineNoninterference /\ []SelfComposedNoOverflow` on the machine's self-composed model, whose
   change is the removal of any row of a filtered table, discharged by TLC, and read and keyed as a view's statement
   is. A machine generation refuses as a leak still has a model, so its statement is still an obligation and TLC
   finds it broken: `view_leak.scxml`'s LEAK-2, whose run `ViewLeakSelfComposed_publishes.cfg` in
   `docs/formal/models.json` expects a violation.
4. **Tests.** `sce-build/tests/a_construct_requires_its_property.rs`:
   `a_filtered_table_is_refused_without_the_statement_of_the_machine` (the step 9 test of red without it, over
   `projects_desk_properties.scxml`, which states the view's statement alone),
   `a_machine_that_binds_a_filtered_table_derives_the_statement_of_the_machine`,
   `the_statement_of_a_machine_that_leaks_is_an_obligation_of_it`, and the row listed among the derived ones. In
   `sce-build/src/formal/obligations.rs`, the desk's two statements, each of its node and specification on one
   self-composed model.

## Amended 2026-12-11: the microsteps of a macrostep, each at its own cost, and the passes of a counted loop

Two refinements of D2.5's terms, each a tighter upper bound read by the same rules, never an estimate. The rule of
2026-12-09 charged every microstep of a macrostep at the dearest microstep the machine has, and every `<sce:while>` at
its `max-iter`. A machine whose external event's transition is dear and raises many internal events whose
transitions are cheap was refused for a cost no run can reach: the machine of activation measured downstream has
`L = 1220` microsteps and a dearest one of 82849 ticks, `1220 x 82849 = 101075780`, past 2^26, where a run costs the
dear microstep once and 1219 cheap ones. What each built, and what stays as it was:

1. **A macrostep is its first microstep and `L - 1` later ones** (`sce-build/src/macrostep_cost.rs`). `L = (1 + D) x
   (1 + E)` is unchanged (`MacrostepLength`). The term is `first + (L - 1) x later`, with `k` the most states a
   configuration holds and `n` the most transitions one selection enables (`MicrostepBounds`), `B` every block of
   content but a transition's (each entry and exit block, the transition of an `<initial>` and of a `<history>`'s
   default, a `<donedata>`, the start of an `<invoke>`, and a state's data under late binding), and for a set of
   transitions `X` the selection `Sel(X) = k x` the sum of their tests and `K(X)` the most one of their contents
   costs:
   - an eventless microstep costs `Sel(eventless) + B + n x K(eventless)`;
   - the microstep of an internal event `e` costs `Sel(eventless) + Sel(T_e) + B + n x K(T_e)`, `T_e` the transitions
     whose descriptor matches `e` (a wildcard among them);
   - `later` is the largest of the eventless microstep and the microstep of each event the internal queue can hold
     (`InternalEvents::held`, read by the one walk the queue's bound is read by: each `<raise>`, each `<send>` to
     `#_internal`, each `done.state` a compound or a parallel state ends with, each error a site can raise that the
     document names); where those events are not known, the microstep of any event;
   - `first` is the largest of three ways a macrostep starts, each with the selection of the eventless transitions
     that ends the macrostep: an external event, `F + Sel(evented) + B + n x K(evented)`, `F` the dearest
     `<finalize>` and the forward of the event to each invocation that asks for it; the start of the machine, its
     data stored once and `B`; and an event a delayed `<send>` to `#_internal` puts on the queue between macrosteps,
     the microstep of that event (of any event where the send computes its name).
   The refusal says the parts: `... 7401 in all (the microstep that starts it at most 1851, and each of the 3 after it
   at most 1850), past ...`, and its remedy names both: make the microstep that starts a macrostep, or each one
   after it, cost less, or declare the budget. `sce-codegen formal costs` lists `first_microstep` and
   `later_microstep` where it listed `microstep` (`schemas/sce-costs.v1.schema.json`, `pre-release`).
2. **Why it is sound** (§scxml-D-mainEventLoop). A macrostep is the run of the main event loop from the event that
   starts it to the selection of eventless transitions that finds none with the internal queue empty. Its first
   microstep is the one an external event starts: `<finalize>` of the invocation it came from, its forward to each
   that asks, the selection of the transitions that take an event (§scxml-D-selectTransitions reads no eventless
   one), and the microstep; at the start of the machine it is the entry of the first configuration after its data
   (§scxml-D-interpret); a delayed event to `#_internal` is alone on the queue when it comes due and starts a
   macrostep of its own. Every later microstep is reached by a pass of the inner loop that first selects the
   eventless transitions: either it finds some, an eventless microstep, or it finds none and dequeues an internal
   event, the microstep of that event, whose selection reads only the transitions that match it. The queue's bound
   counts every event that can be dequeued and `L` every microstep, so the macrostep has at most `L - 1` later
   microsteps, each at most `later`; the last pass, which finds no eventless transition and an empty queue, is the
   selection `first` ends with. Each microstep's exit and entry sets are sets, so each block runs at most once in it,
   which `B` holds; at most `n` transitions are taken, each at most `K`. Every term is a sum over a superset of what
   runs, so the term is at least what any run costs, under the same tick table and the same proven bounds the rule
   of 2026-12-09 read.
3. **The passes of a counted loop** (`sce-build/src/forge/cost_term.rs`). An `<sce:while>` makes at most `max-iter`
   passes, and fewer where it counts them: a conjunct of its condition is `v < E` or `v <= E` (or `E > v`, `E >= v`);
   its body raises `v` once at its top level by `v = v + k`, `k` an integer of at least 1, and writes it nowhere else;
   `v` was last written before the loop to an integer or to `u + c`, `u` the counter of the counted loop it stands
   in; and `E` is an integer, `len(x)` of a text or a list the body does not write, or a sum of them. Each test of
   the condition then reads `v` at least one more than the last, and `E` alike, so the loop makes at most
   `E + [<=] - start` passes, `start` the least value `v` begins at; the term is the smaller of that and `max-iter`
   by their values at the build. A counter cannot wrap: an integer overflow fails (E12). A loop whose counter starts
   at `u + c` inside the loop that counts `u` makes `E' - u - c` passes on each of the outer loop's, at most
   `C(E' + 1 - c - start_u, 2)` in all, `E' = E + [<=]`: the triangular loop `j` from `i + 1` while `j < n` costs
   `n(n-1)/2` passes, not `n^2`. That sum is taken where its value is the smaller. Every other shape, a bound the
   body writes, a counter raised in a branch or by a variable, a start not known, costs `max-iter` passes as before.
   Each pass also counts its condition's test where the generated code counts ticks, so a run is held to the term
   test by test (`sce-build/tests/a_call_costs_no_more_than_its_term.rs`, `triangle`).
4. **The count of pairs** (`sce-build/src/forge/term.rs`). A factor of a monomial is an atom or `C(x, 2)`, the
   count of pairs of an atom, the binomial basis of multivariate amortized analysis: `C(x, 2)` is a natural for
   every natural `x`, so a term stays a max of polynomials with natural coefficients, its value exact at the build,
   its substitution exact through Vandermonde's identity, `C(a + b, 2) = C(a, 2) + C(b, 2) + ab`. It prints as
   `C(|n|,2)` and writes its tree as `{"pairs": ...}`. A bound expression, which has no subtraction, reads it as
   `x * x`, at least it, so a generic's term compared with its budget coefficient by coefficient stays sound. No
   statement's own ticks count pairs, so the generated count of ticks never writes one.
5. **What is proven, and what is not.** Proven, under D2's assumptions: each term bounds every run of what it is the
   term of. Not proven, and not claimed: that a term is the least bound. The selection still charges every test of
   the transitions it reads once per state of the configuration; a later microstep is charged at the dearest of
   them all, not the dearest the events of one macrostep can follow each other in; a count of passes is read only
   in the shapes above and from the counter's least start; a counted loop's pairs are summed only one level deep.
   Each may be refined under this record's rules, never past what a run can reach.
6. **Rejected.** `L x` the dearest microstep, the rule this replaces: sound and far from the run where one
   transition is dear. Rational coefficients, or `min` inside the algebra, to write `n(n-1)/2` and the smaller of two
   counts: a term would no longer be a max of polynomials with natural coefficients, and comparing a term with a
   budget coefficient by coefficient, which a generic's judgment rests on, would no longer be sound; the count of
   pairs and the choice by value at the build keep it. Every factor in the binomial basis: every printed term would
   change for no bound it tightens. Charging the test of every transition in every microstep, as before: it is
   what each microstep's selection reads, no more. A trip count from a solver of the loop's recurrences: a
   dependency this build does not hold for a shape the syntactic rule reads.
7. **Tests.** `sce-build/tests/a_macrostep_is_held_to_its_budget.rs`: an external microstep that is dear and three
   cheap internal ones, 1857 ticks, within the 4096 the machine declares where the rule replaced reads 7424; the same
   machine with the dear transition on the internal event, 7401, refused with its parts; the start of a machine
   storing its data; the machine of activation in miniature, 1220 microsteps, 59419 ticks where the rule replaced
   reads 71006440, within the default. `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`: a loop whose
   condition counts its passes, a triangular loop at `C(|data|,2)` and the same loop from 0 at `|data|^2`, and a loop
   whose bound moves in its body or whose counter is raised in a branch held to its `max-iter`. The tests of
   `term.rs` hold the count of pairs, its substitution and its tree. `triangle` runs at five lengths in
   `a_call_costs_no_more_than_its_term.rs`.

## Amended 2026-12-11: the frame of a codec in the one algebra, and three kernels

The main session ordered it under the owner's standing rule while ADR 0118 order step 1 was built. The module of the
term is this record's (order step 1, settled question 2): `sce-build/src/forge/term.rs`, which the cost rules of D2
(`cost_term.rs`) and ADR 0118 D2 (`codec_size`) both read, and no record writes a second one. An earlier draft of
this step wrote a second algebra beside it, under a name the cost rules now hold; it is superseded, and this
amendment replaces the one it wrote.

1. **What the algebra lacked.** A codec's largest frame, which ADR 0118 D2 states as a term, is made of three
   operations that `+`, `*` and `max` do not write:
   - the least of a declared bound and what the field that carries the length can say: `min(255, payload_max)` for
     a payload whose length a `uint8` carries;
   - the length of a CBOR head, 1, 2, 3, 5 or 9 bytes by its argument (RFC 8949, section 3), which a text, a byte
     string and a list of a bound that names a limit each begin with;
   - the cuts of a folded content line, `floor(L / 70) + 1`, which is `ceil((L + 1) / 70)`: a quotient rounded up.

   A term that held each at its number at the build's limits would be right there and wrong at every other setting,
   which is the one thing a term exists to say. Subtraction is not added: the commas of a JSON list,
   `2 + b * x + (b - 1)` for `b >= 1` and 2 for `b = 0`, are `1 + b * x + max(b, 1)`, and a content line's
   colon, values and separators, `1 + w * v + (v - 1)`, are `v * (w + 1)`. A difference is not monotone in its
   second argument.
2. **Kernels.** A factor of a monomial is an atom, the count of pairs of one (item 4 of the amendment of 2026-12-11
   on the microsteps of a macrostep), or a kernel: a monotone function from the naturals to the naturals, applied to a
   polynomial in normal form, that the normal form does not expand, as a rational normal form keeps a function it
   cannot expand as a kernel of its variables (Moses 1971). There are three:
   - `cbor_argument(p)`, the bytes a CBOR head takes after its initial byte, 0, 1, 2, 4 or 8 by the value of `p`;
     the head is `1 + cbor_argument(p)` (`Term::cbor_head`);
   - `ceil(p / c)`, `c` a constant of at least 2 (`Term::ceil_div`; by 1 the term is `p`): each coefficient's
     whole multiples of `c` are taken out first, `ceil((c * q + r) / c) = q + ceil(r / c)`, so the argument of the
     kernel has every coefficient below `c`, and the quotient of a number is a number;
   - `min(p1, ..., pk)`, `k >= 2` (`Term::min`): a part at least another, coefficient by coefficient, is dropped,
     a least inside a least is taken into it, and a least of two terms that are each a largest of polynomials is
     distributed, `min(max(a, b), c) = max(min(a, c), min(b, c))`, so a term stays a largest of polynomials.

   A monotone function commutes with the largest, `f(max(a, b)) = max(f(a), f(b))`, so the argument of a kernel is
   one polynomial, and a kernel of a number folds to the number. A substitution applies the kernel again to its
   argument so read (`Term::substitute`). The kernels print as `cbor_arg(p)`, `ceil((p) / c)` and
   `min(a, b)`, and ADR 0118 D5 writes them as `{"cbor_argument": ..}`, `{"ceil_div": {"term": .., "by": c}}`
   and `{"min": [..]}`.
3. **Monotone, and natural.** Every value is a natural number, and each operation is monotone non-decreasing in each
   part, the others held:
   - `a + b`, `max(a, b)` and `min(a, b)`: at once;
   - `a * b`: for `a' >= a`, `a' * b - a * b = (a' - a) * b >= 0`, since `b >= 0`;
   - `cbor_argument(n)`: a step function whose steps, at 24, 2^8, 2^16 and 2^32, only raise it;
   - `ceil(n / c)` with `c >= 1`: the least `q` with `q * c >= n`. A `q` with `q * c >= n' >= n` has
     `q * c >= n`, so `ceil(n / c) <= ceil(n' / c)`.

   A composition of monotone non-decreasing functions is one (by induction on the term), so every term is monotone in
   each limit it names: a larger limit never gives a smaller bound. Each factor is a natural, so a polynomial at
   least another coefficient by coefficient, over the same factors, is at least it at every value: the arms the
   normal form drops, and the arms it merges past `MAX_ARMS` into one at least each, stay sound.
4. **Item 6 of the amendment of 2026-12-11 on the microsteps of a macrostep, revised.** It rejected `min` inside the
   algebra because a term would no longer be a largest of polynomials with natural coefficients, and the comparison of
   a generic's term with its budget, coefficient by coefficient, would no longer be sound. A kernel keeps both: the
   term is a largest of polynomials with natural coefficients over natural factors, and `Term::arms_over` reads each
   kernel as a bound expression at least it, a least as its first part, a quotient rounded up as what it divides, a
   CBOR head's argument as 8, as it reads the count of pairs as `x * x`. The cost rules are unchanged: a counted loop
   still takes the smaller of two counts by their values at the build (item 3 there), and no cost term writes a
   kernel.
5. **The frame of a codec** (`sce-build/src/forge/codec_size.rs`). Every size is computed as a term: a bound that
   names a limit is that limit (`Bound::term`, `CodecField::bound_term`, `ContentLineEntry::bound_term`), a
   length whose field carries less is the least of the two, a CBOR head is the kernel of its argument, and the cuts of
   a content line are a quotient rounded up. `largest_encoded_bytes` is the term's value at the build's limits and
   keeps its refusals; a size past 2^64 - 1 is refused where it is formed, or held at the largest `u64`, where each
   was before. A limit the build that compiles the tree fixes (ADR 0222) is an atom with no number at generation
   (`Atom::BuildLimit`): the frame that build states is this term (`largest_frame_term_at_build`), which the Rust
   tree writes where it is a number plus each such limit a number of times (`Term::linear`), the sum ADR 0222 D4
   computed apart before.
6. **What the term does not follow, and where it is an upper bound.** The largest encoding of a member of an
   inductive document is a dynamic program over its node count (ADR 0164, D4), which no operation writes: it is a
   length of the term, named by the type as written and valued at the build by that program, so the term names it and
   does not follow a limit its node count names. No codec of the fixtures has such a member; a codec that had one whose
   node count names a limit would fail the fixtures' test at a moved setting, and needs a kernel of its own, monotone
   in its node count and depth as the program is. Past `MAX_ARMS` (32) arms none of which is at least another, the
   arms merge into one at least each: the term, and so the number, is then an upper bound of the frame and not the
   frame. Only a union of more than 32 cases whose sizes are terms of different limits reaches it, and none of the
   tree does.
7. **Tests.** The tests of `term.rs` hold each operation to rising over a grid of arguments, every one from 0 to 40
   and those about each step of a CBOR head and past 2^64 - 1 (`every_operation_of_two_parts_rises_with_each_part`,
   `a_cbor_head_rises_with_its_argument_and_is_its_rfc_length`,
   `a_quotient_rounded_up_rises_and_takes_out_its_whole_multiples`), the least's normal form
   (`the_least_drops_a_part_at_least_another_and_takes_in_a_least`), the substitution of a kernel
   (`a_kernel_is_read_at_its_callers_argument`), its node and its bound expression
   (`a_kernel_is_written_as_its_node_and_bounded_by_an_expression`), and the build limit
   (`a_build_limit_has_no_number_and_a_sum_of_them_is_linear`). `codec_size`'s tests hold the term of a payload, a
   list's count, a held codec, a CBOR map and a content line to the frame the build computes at a moved setting, and
   `every_fixture_codec_is_sized_by_a_term_of_its_limits` (`sce-build/src/lib.rs`) every codec of the fixtures.
   Red without them: an operation that falls where its part rises, or a bound counted at its number and not at its
   limit, which no test of a size at one setting finds.

## Amended 2026-12-17: the bound a parameter's callers hand it, proposed by a census of the calls

A downstream consumer read its tree with `sce-codegen model`: every document was refused while read (exit 3) at the
first parameter that states no bound (D2.4), `<sce:param name="lanes" type="list<uint32>"/>` among them, 528 such
parameters in 233 of its 612 documents. It asked two questions, answered here from this record and the tree, with
what was built to close the gap they found.

1. **Does a command propose a parameter's bound from its callers?** Not before this amendment. D9 promised it ("the
   command prints, for each, the largest bound any document of the tree passes to it, and a person chooses for a
   parameter a host calls"), and the amendment of 2026-12-09 that landed the refusal built no command: its record
   has no `fix` ("the bound is the most any caller hands the parameter, which the author chooses"), and the
   parameters of the standard library were bounded by reading their callers by hand. The census below is that
   command.
2. **Is a bound parameter taken from the caller (`list<T>[$N]`, `N` given per call site) the form for an algorithm
   called from several places with different capacities?** No, and this record and ADR 0166 already say why:
   - **A parameter is a view, and a smaller bound fits a larger one.** A call hands any argument whose bound is at
     most the parameter's (ADR 0192 D3; ADR 0086 §5.1's `fits`), and no copy is made (SCE_FORGE.md §4.12). The cost
     of a call is the callee's term read at the lengths of that call's own arguments (D2.5), so a caller of small
     capacity is charged for its own length, never for the parameter's bound. The relation is subtyping of bounds,
     and the bound the parameter states is the least upper bound of what its callers hand it.
   - **Bound polymorphism is in the language where a bound flows into another type.** A size variable instantiated
     per use (Xi and Pfenning 1999's index terms; C++'s non-type template parameters; Rust's const generics) is
     ADR 0166's bound parameter with ADR 0192's expressions, and is the form where the argument's bound decides
     another type of the signature or the body: a return (`hex`'s `string[2 * $N]`), a local, a loop's `max-iter`.
     It is instantiated per import, never per call site: an argument inferred at a call would make each call site's
     instance depend on its operands (ADR 0166, Open question 8), and two capacities that need two returns are two
     imports. A parameter that is only read needs no instance per capacity, and "Bound polymorphism by default"
     (Alternatives rejected) stands: at a host's call no document supplies the size.
3. **The decision: a bound is derived by inference over the calls, and written by its author.** The proposal is the
   least upper bound of the lengths the calls of a set of documents hand the parameter, computed as the least fixed
   point over the calls (Kildall 1973; Cousot and Cousot 1977): an argument that is itself a parameter of its caller
   stating no bound hands what that parameter is proposed. A parameter no call bounds stays refused, and is listed
   with the calls that reach it. The proposal is printed, never written into the document, for the reasons D9
   gives: a host's call supplies no size (order step 1a holds it by a view that carries the bound), and a bound
   inferred at every build would make a callee's contract move with its callers, the dependency ADR 0166 Open
   question 8 rejects for instances.
4. **What was built.**
   - `sce-codegen param-bounds <documents or directories> [-I DIR] [--json]`
     (`sce-build/src/forge/param_bounds.rs`, `census`). It reads the documents named, each `.scxml` under a
     directory named, and every algorithm their calls reach through their imports, with `algorithm/param-unbounded`
     deferred: such a parameter is read as the view of any bound it was before the rule. The deferral is an input of
     the generation (docs/adr/0189, D1, `Read::ParamBoundsDeferred`), so no parse made under a census is given
     again to a read that refuses.
   - What a call hands is read where the cost of the call is read (`cost_term::called`), the one reading of an
     argument's length the cost obligation uses: in an algorithm's body (`algorithm_cost`) and in every block of a
     statechart's content (`MacrostepCost::of`). A call made by the body of an imported document is that document's
     own, observed when it is read, never its importer's (`param_bounds::apart`).
   - Each parameter is listed with each call (its caller, its argument as written, the term of its length and what
     the term is at most) and one of four outcomes: the type with the least bound every call fits, spelled by a
     named limit where every call that hands the most names the same limit, so a build that moves the limit moves
     the bound (ADR 0050); no bound, where a call hands a length no bound states or one past `u32::MAX`, naming it;
     none yet, where each call hands a parameter of its caller that no call bounds; none, where no call of the set
     reaches it, so a host calls it. Each document that cannot be read is listed with its refusal.
   - The refusal `algorithm/param-unbounded` names the command. Its `id` excludes the message and does not move.
5. **Not read yet, and listed as no call where it is the only caller.** The calls of an algorithm declared inline in
   a statechart, of a kind other than an algorithm or a statechart, of a script, of an `<invoke>`'s parameters,
   and of an instance of a generic, whose parameters state the bounds its arguments give it.
6. **Order of work.**
   1. The census and the command, and the refusal that names it (this amendment).
   2. The calls of every other kind that calls an algorithm, read where its cost is read, or, where no cost of it is
      read, by a walk of its expressions over the scope its reader types them in.
   3. The refusal in a document set (`check` and `generate` given every caller) carries the proposal as its fix, a
      replace of the `type` attribute, where every call of the parameter is in the set and each hands a bound; a
      lone document's refusal keeps no fix, since no caller is read. A change of a diagnostic's `fix` shape is read
      against `SCE_ERROR_CONTRACT.md` first.
7. **Tests.** `sce-build/tests/a_parameters_bound_is_proposed_from_its_callers.rs`:
   `the_least_bound_every_call_fits_is_the_most_a_call_hands` (red where the join takes the least, or where a call is
   not handed to the census), `a_parameter_handed_on_takes_the_bound_its_first_caller_hands` (red where the
   proposals stop after one round), `a_parameter_no_call_bounds_has_no_proposal`,
   `a_statechart_hands_its_variable_at_its_bound`, `a_list_parameter_is_proposed_the_bound_of_the_list_handed_to_it`
   and `the_census_defers_the_refusal_only_while_it_reads` (red where the reader does not record the deferral as a
   read); the unit tests of `param_bounds`, each outcome of no bound and the naming of the most by its limit; and
   `sce-build/tests/param_bounds_prints_what_each_call_hands.rs`, the command's text, its JSON and its refusal of a
   path JSON cannot hold.

Sources of this amendment: Kildall 1973 ("A unified approach to global program optimization", POPL, the least fixed
point of a monotone system over the flow graph by iteration from the least element); Cousot and Cousot 1977
("Abstract interpretation: a unified lattice model for static analysis of programs by construction or approximation
of fixpoints", POPL); Xi and Pfenning 1999 ("Dependent types in practical programming", POPL, index terms kept apart
from the terms of the program).

## Amended 2026-12-22: a loop's bound is a term of named limits

A downstream consumer asked that a loop's `max-iter` say one pass past a named limit outside a generic: a loop that
walks what a limit bounds and makes one pass more to find the end. The amendment of 2026-12-09 on the standard library
met the same loop (`register_values`, "held to one pass past the named limit `merge_values`, a term no bound states
before ADR 0118 D2's terms are bounds") and rewrote it. Item 1 of the amendment of 2026-12-09 on a loop's bound in a
generic refused a named limit (`frame_max=64`) as no count of passes; `4b5afc4e21` then admitted a single named limit
in the reader (`read_iteration_bound`) and in SCE_FORGE.md without amending that item. This amendment records that
change and decides the general case.

1. **The grammar.** `max-iter` is a non-negative number that fits 32 bits; a term of named limits and numbers (ADR
   0118 D2), written as every term of named limits is (`sce-build/src/forge/limit_term.rs`, the spelling D2.5's
   `<sce:budget ticks>` reads): `+`, `*`, `max(...)` and parentheses over naturals and limits written `name=N`
   (`merge_values=512 + 1`, `frame_max=64 * 2 + 1`, `max(merge_values=512, merge_entries=4096) + 1`); or, in a
   generic, an expression of its bound parameters, as item 1 of the amendment of 2026-12-09 says. The single named
   limit `4b5afc4e21` admitted is the term of one variable. That item's refusal of a named limit is withdrawn; its
   refusal of a lower count stays, and a bound of a generic does not mix its parameters with limits: an instance
   writes an expression of parameters as its number, and a term of limits is read at the instance's build as written.
2. **Its meaning.** The term's limits are its variables. Its value at the build's limits is the loop's number of
   passes, which the model, `loop-passes` and the constant folder read; the cost of D2.5 reads the term itself, so the
   loop's cost is a term of the limit, and a build that moves the limit (`--limit merge_values=1024`) moves the loop
   with every bound that names it. A term whose value at a build's limits passes 32 bits is refused at that build,
   naming the value. The forge AST carries the number, as it carries a named bound's; the rendering writes the term in
   its bracket, each limit at its number at the build (`while max [1 + merge_values=512] ...`), and the reader of the
   page takes it back.
3. **What the algebra does not hold, refused by name.** Each refusal is `validation/attribute-rule-violated` on
   `max-iter`, its rule naming the reason: a subtraction and a division rounded down, since a term is non-decreasing
   in each limit, as the passes it bounds are (`merge_values=512 - 1`); the kernels of ADR 0118 D2 (`min`, the
   argument of a CBOR head, a quotient rounded up, the count of pairs), which the build derives from a codec's frame
   and from a loop it counts and no document writes, and any other operation (`min(...)`); a limit written without
   its number or with two; a name `--limit` cannot give (ADR 0050: a lower-case letter, then lower-case letters,
   digits and `_`); and a term of numbers alone, which is written as its number, as a budget's is (`4 * 8` is read
   first as a bound written alone, and refused as item 1 of the amendment of 2026-12-09 refuses one of no parameter,
   `bound-expr/no-parameter` or `bound-expr/constant`, naming 32). A name the type
   bracket's grammar takes and `--limit` cannot give (an upper-case letter, a `-` or a `.`) was read by
   `4b5afc4e21`'s reader as a named limit no build could move; no document of the tree writes one, and it is refused
   now.
4. **One reader.** A budget's term and a loop's are read by one reader, `limit_term::read`, into the term as written.
   A budget folds it into a polynomial of its generic's bound parameters and refuses `max`, since it is compared with
   the cost coefficient by coefficient; a loop folds it into ADR 0118 D2's term. A loop's bound is an
   `IterationBound` (`sce-build/src/forge/iteration_bound.rs`): a term of limits with its value at the build, or an
   expression of bound parameters.
5. **Tests.** `a_loops_bound_of_a_term_of_limits_moves_with_the_limit` and
   `a_loops_bound_that_is_no_term_of_limits_is_refused_naming_why` in
   `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`; the case `probe_max_iter_subtracted` of
   `each_rule_names_the_row_and_column_of_its_attribute`;
   `the_bounds_of_the_repository_that_share_a_name_write_one_number` in
   `sce-build/tests/a_limit_moves_every_bound_that_names_it.rs`, which reads the limits each `max-iter` names; and the
   unit tests of `limit_term` and `iteration_bound`.

## Amended 2026-12-31: a budget of limits waits for a build whose queue counts

The amendment of 2026-12-09 refused every budget a document declares over a cost with no value
(`obligation/budget-over-unbounded-cost`), since the budget would read as a bound and bind nothing. That reason fails
in one case. A queue counts at most 65535 events, so a document whose events are as many as a limit says has a
macrostep of a length at a low limit and none at a high one. A budget written as a term of limits binds the first
build, and the refusal of it at the second left the author two bad answers: no budget, and the default judging the
lower build, or a document that cannot be built at the higher limits.

1. **The rule.** The budget is taken, and nothing is judged at that build, where all of these hold: the budget is a
   term of limits; the count of the internal queue is past what a queue counts, the last thing its bound asks, and is
   not once each list a limit bounds is walked once (`MacrostepLength::past_by_limits`,
   `sce-build/src/internal_queue_bound.rs`); and each microstep has a cost at the build
   (`MacrostepCost::judged_at_lower_limits`). The count grows with each bound, so a build of limits low enough has a
   length and is held to the budget there.
2. **What stays refused.** A number, which says nothing of another build; a loop of internal events, a list whose
   bound the model does not state or no limit names, and a part no rule counts, none of which a limit moves; a
   microstep with no value; and a budget over the call of an algorithm, which has no queue.
3. **The listing says so.** `sce-codegen formal costs` lists a macrostep of no length with `unjudged`: each budget it
   would be held to with no verdict, why, and whether a build of lower limits is held to the declared one. A listing
   of such a build never reads as one that was judged.
4. **What is owed: a macrostep of `sce:std/shared/record_list.scxml` with a length at the limits it is written with.**
   One macrostep of it tells the parent of each register a change moved, and at the build's own limits its queue is
   past what one counts. Lowering one limit does not reach a length: at `merge_values=1` alone the queue is still
   counted at 2024 x 1186564 events, 2.4e9. The tellings would have to be said a page a macrostep, each page the
   answer to the event that ends the one before, which moves what a peer sees between two of them: a change of the
   component's protocol and not of its bounds, so it is a step of its own and is not built here.
5. **Tests.** `a_budget_of_limits_waits_for_a_build_whose_queue_counts` in
   `sce-build/tests/a_macrostep_is_held_to_its_budget.rs` and
   `a_budget_no_build_of_these_limits_judges_is_listed_as_unjudged` in
   `sce-build/tests/a_document_lists_what_it_costs.rs`.
6. **The shared list declares such a budget.** The number of microsteps of one macrostep of it, where the queue counts,
   is at most 1024 times the square of the lists its events are raised from, times what one microstep does. No standard
   statechart is refused for its cost at any number a build gives its limits, but for a cost past 2^64 - 1, which is past
   every budget:
   `every_standard_statechart_is_within_its_budget_at_every_limit` in
   `sce-build/tests/a_standard_document_is_imported_by_name.rs`.

## Amended 2026-12-31: a state's blocks are counted as often as one macrostep enters it

Item 1 of the amendment of 2026-12-11 on the microsteps of a macrostep charges every microstep with `B`, every block of
content of the machine but a transition's. A machine that answers a request by passing through a chain of states, each
with its work in its `<onentry>`, is charged the work of all of them once for each microstep its longest macrostep could
have, though a run enters each state once. `sce:std/scim/provider.scxml` has `L = 9 x 307 = 2763`, and its value was
its whole work 2763 times over. Item 5 of that amendment names the slack: a later microstep is charged at the dearest,
not the dearest the events of one macrostep can follow each other in.

1. **The rule** (`sce-build/src/macrostep_cost.rs`). A macrostep costs at most `first + once + (L - 1) x later`.
   - A microstep that takes a transition of a set `X` is charged `B(X)` in place of `B`: the entry blocks of each
     state a transition of `X` can enter (`Tree::entered`) and the exit blocks of each state below its domain that can
     be active with its source. The start of the machine is charged the entry blocks of its initial configuration. The
     default transition of a `<history>` stays charged to every microstep.
   - A state **comes back** where a chain of later microsteps can enter it once it is active
     (`sce-build/src/macrostep_entries.rs`): from every state that can be active beside it, each eventless transition
     and each transition that takes an event the internal queue can hold adds, where its source can be active, the
     states it can enter, until none adds one; the state comes back where one of them can enter it.
   - `later` charges the blocks of the states that come back, and `once` those of every other state a later microstep
     can enter or exit, one time each.
2. **Why it is sound.** The walk keeps every state a configuration can hold and takes none away, so what it does not
   reach no run reaches. Let `s` not come back. Two later microsteps that enter `s` have `s` active after the first of
   them, so the second is on a chain the walk follows from `s`: `s` would come back. Two that exit `s` have an entry of
   `s` between them, after `s` was active: it would come back again. So the later microsteps run each entry block and
   each exit block of `s` at most once between them. The first microstep is charged its own blocks apart, which holds an
   entry it makes besides. A `<final>` child of the `<scxml>` element is exited as the machine ends, which is charged to
   the microstep that enters it.
3. **It is never above the rule it replaces**: `B(X)` is a part of `B`, and the blocks `once` and `later` charge are
   disjoint parts of the `B` one later microstep was charged. So no document is refused that was not.
4. **What stays coarse.** The content of a transition is charged to each later microstep that could take it, also where
   it exits a state that does not come back: the contents of the branches of one choice summed can pass what the rule of
   2026-12-11 charges, and the largest of them over the chains of one macrostep is a longest path this record does not
   compute. `once` sums the states of every branch of a choice, of which a run enters one.
5. **What it is in the literature.** The number of times a block runs is the count of the entries of its node in a graph
   of control, bounded by one where the node lies on no cycle: the structural constraint of the implicit path
   enumeration of a worst-case execution time (Li and Malik 1995).
6. **The listing** has `later_once` beside `first_microstep` and `later_microstep`
   (`schemas/sce-costs.v1.schema.json`, `pre-release`), and a refusal says it among the parts: "what runs once after it
   at most ...".
7. **Tests**, in `sce-build/tests/a_macrostep_is_held_to_its_budget.rs`:
   `a_state_that_does_not_come_back_is_counted_once_in_a_macrostep`;
   `a_state_that_comes_back_is_counted_in_each_microstep`; and
   `a_state_another_region_enters_again_is_counted_in_each_microstep`, a state of one region of a `<parallel>` that
   a transition of another enters anew.

Source of this amendment: Li and Malik 1995 ("Performance analysis of embedded software using implicit path
enumeration", Proceedings of the 32nd Design Automation Conference).

## Amended 2026-12-31, third: a budget of limits past 64 bits is held at the largest number

The amendment of 2026-12-09 holds the value of a budget to 64 bits, and refuses a term whose value is more as no budget.
A term is a product of limits as often as the work it is for is, so at limits a build may give, a budget a document is
right to declare has a value past 2^64 - 1, and the document is refused where it is read: also where its cost at those
limits is far below what the term allows, and where the macrostep has no length there and nothing would be judged.

1. **The rule** (`sce-build/src/forge/budget.rs`). The value of a term of limits that passes 2^64 - 1 at the build's
   limits is 2^64 - 1.
2. **It is never looser.** The number held is less than the number written, so a cost within it is within the budget
   the document declares, and a cost past it is refused, which the budget as written may have allowed. A refusal names
   the term.
3. **What stays refused.** A number past 2^64 - 1, a term or no; a term whose value passes it with each limit at 1,
   which is so by the numbers in it at every build; and a term that names a bound parameter of a generic, whose
   coefficients the cost is compared with one by one.
4. **Tests**, in `sce-build/src/forge/budget.rs`:
   `a_term_a_builds_limits_take_past_64_bits_is_held_at_the_largest_number`,
   `a_generic_budget_a_limit_takes_past_64_bits_is_refused` and `a_term_that_is_no_budget_is_refused`.

## Amended 2026-12-31, fourth: a function of the vocabulary costs the text it reads

A call of a function the expression language provides (`matches`, `nfkc`, `member` and the rest,
docs/SCE_ACCEPTED_SUBSET.md, section 3.4.1) cost one tick, whatever it was handed, while `===` of two texts cost a tick
for each byte. So the term of a call or of a macrostep that tests, normalises or searches a text was no bound of its
work: the test of a text of 65536 bytes by a regular expression a run supplies counted a tick for work of up to
67 million steps.

1. **The rule** (`sce-build/src/forge/cost_term.rs`, `built_in_work`). Each function of the vocabulary is a case of one
   enum (`BuiltIn`, `sce-build/src/forge/expr.rs`), and its cost is one exhaustive match over it, so a new function has
   a cost before it compiles. With `n` the bound of the text it reads and `d(x)` the binary digits of `x`:

   | Function | Contract | Ticks beside its base |
   |---|---|---|
   | `eq(a, b)` | `TextComparison` | the bytes of the shorter operand, as `===` of two texts |
   | `matches(t, 'r')`, `search(t, 'r')`, printed as a table | `TextTest` | `n` |
   | the same, past `regexp_states` and simulated, of `m` states | `TextTest` | `m * (n + 1)` |
   | the same, of a value `r` of at most `k` bytes | `RegexpBuild`, `TextTest` | `k * (M + d(k))`, `M * (n + 1)` |
   | `regexp(t)` | `RegexpRead` | `n` |
   | `nfc(t)`, `is_nfc(t)` | `Normalise` | `3n * (1 + d(3n))` |
   | `nfkc(t)`, `is_nfkc(t)` | `Normalise` | `11n * (1 + d(11n))` |
   | `is_stabilized(t)` | `Normalise` | `n` |
   | `member(o, 'name')` | `MemberRead` | `n`, the bound of the object |
   | `len(x)`, `round(x)`, `floor(x)` | the call's tick | none |

   `M` is the limit `regexp_nfa_states`, which the term names.

2. **Why each is a bound.** A table is read once for each byte and a simulation enters each state at most once for each
   code point and once more where it starts, which `no_input_makes_matching_super_linear` counts step by step (ADR 0149,
   D7). The automaton of a value is built before it is walked: each byte of the value ends at most one quantifier, which
   writes at most the states the build admits, and one whose count is 0 lets go of what it wrote, so `(a{1000}){0}`
   written again and again writes them again, where the comment of `compile` said the time is linear in the bound. A
   normal form reads the decomposition of its text, at most 3 or 11 bytes for each byte (ADR 0188, D1, held over every
   code point by the tests of `sce-rust-regexp`), and sorts the marks after each starter: that sort is the standard
   library's stable one, a primitive of the platform (item 2 of the amendment on R4), named here with the bound its
   documentation states, `O(n log n)` in the worst case. A member is found by one walk of the object's canonical text.
3. **The constant of a step is not counted.** A step of a simulation tests a code point against a state by a binary
   search of the ranges its class writes and one read of the Unicode data, a tick as every operator is, whatever the
   platform spends on it.
4. **What costs more.** No body, guard or block of a document of the standard library calls one of these functions
   (`sce:std/auth/password.scxml` names a `matches` of its own in a postcondition, which nothing runs), so no
   standard document moves and none is refused. No default budget moves. Of a consumer's document, a call that tests a
   text by a supplied regular expression passes the default of a call, 2^24, at the library's `regexp_nfa_states` of
   1024, where the text and the expression are more than about 16000 bytes together; `nfkc` where its text is more than
   about 72000 bytes; and a macrostep passes its default, 2^26, where its microsteps together do. Each is refused with
   its term, and is met by a lower bound of the text, a lower `regexp_nfa_states` or a budget the document declares.
5. **Found, and not changed.** The contract of `len` is a tick, since a text is held with its length, and three lanes do
   not meet it: Kotlin, Python and the Interpreter measure a text by encoding or walking it at each `len`
   (`kotlin_length`, `python_utf8` and `utf8Length`, `sce-build/src/forge/expr.rs`). By the decision of 2026-12-09
   ((c), above) that is a defect of the lanes and not the cost of the operation; it is owed with R4 on them.
6. **Tests**: `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`
   (`a_function_of_the_vocabulary_costs_the_text_it_reads`, `a_length_of_a_text_costs_one_tick`,
   `a_test_by_a_simulated_literal_costs_its_states_a_byte`,
   `a_test_by_a_regexp_a_run_supplies_costs_the_states_it_may_have`) and
   `sce-build/tests/a_macrostep_is_held_to_its_budget.rs` (`a_member_of_a_json_object_costs_the_walk_of_the_object`).

## Amended 2026-12-31, fifth: a search costs the bytes of the keys it compares, and the loops that copy are owed

Item 4 of the amendment on R4 found that what hashing and comparing a key costs, which grows with a text key's length,
is in no contract, and its item 8 owed it. `KeyedAccess` was a tick an entry: a lookup in a map of 8192 texts of 256
bytes cost 8193 ticks for the comparison of up to 2 million bytes.

1. **The rule** (`cost_term::searched`). A lookup, a put and a remove of a map or a set of at most `n` entries, whose
   key is at most `k` cells, cost `1 + n * (1 + k) + k`: the key read once, where a lane hashes it, and compared whole
   with each entry's. A key that is a number is read and compared in the entry's tick, `1 + n` as before.
2. **Why this and not less.** It holds on every lane as it is, also one that keeps the entries in a list, and it assumes
   nothing of the hashes. A search that compares a hash each entry keeps before it compares a key costs
   `1 + n + 2 * k` where no two hashes are equal: a tighter contract, and the step after this one, once every lane keeps
   the hash beside the key and compares it first. It would say then what it assumes, that the keyed hash of ADR 0108,
   D8, gives two keys one value with a chance the record states.
3. **A loop's item is read where it stands, and three lanes copy it.** The contract of a loop is the tick of its round,
   and by the decision of 2026-12-09 ((c), above) a lane that copies what its body only reads has a defect, which is no
   cost of the operation. Until each of these is mended, **the bound of a call or a macrostep does not hold on that
   lane** for a loop over records or texts: what it leaves out is the cells of the item, once for each round.
   - **C++, an algorithm's loop**: the item is a value and no reference
     (`sce-build/crates/emit/src/forge/generator.rs:53212`).
   - **C11, an algorithm's loop**: the item is copied out of a list the body builds and of one it is lent (`:53216` and
     `:53221` there), out of a map (`:50397`) and out of a bounded collection (`:52992`). **C11, a statechart's
     `<foreach>` over a list**: the list is copied, whether its body writes it or not, and each item again
     (`sce-build/src/forge/static_lowering.rs:29619` and `:29625`).
   - **Rust, a statechart's `<foreach>`**: each item of a list is cloned (`static_lowering.rs:10611`); a list that is a
     field of a payload or of a record is cloned whole though the body does not write it (`:10560` and `:10566`); and
     an entry of a map is cloned where the body may take the machine whole (`:10308`).

   Go copies an item's struct in both loops, a word or two for each field whatever its texts hold, and Kotlin, Python,
   Swift and the Interpreter bind a reference. No test measures a loop yet: the build that measures (R4) owes one with
   each of the three.
4. **A value whose kind is not read has no bound where it is stored** (docs/adr/0223, D5, the amendment of 2026-12-31).
5. **What costs more**, of these rules and of item 1 of the amendment of ADR 0223 together. Of the 1243 documents of
   this repository 164 cost more, and none that was within its budget is past it once the eight standard documents
   below declare what they need. The provisioning endpoint is counted at 624902653770 ticks a macrostep, from
   442631952927, most of the difference the search of each attribute of an answer among those the request asked for.

   | Document | Cost, from | to | Budget, from | to |
   |---|---|---|---|---|
   | `sce:std/scim/provider.scxml` | 442631952927 | 624902653770 | 541537255680 | 684832284928 |
   | `sce:std/scim/scim_attributes.scxml` | 6331 | 75602 | 12288 | 81408 |
   | `sce:std/scim/scim_provider_config.scxml` | 77096 | 319210 | 142336 | 432640 |
   | `sce:std/scim/scim_resource_types.scxml` | 61301 | 294449 | 142336 | 432640 |
   | `sce:std/merge/mv_value_drop.scxml` | 17413 | 121349 | 65600 | 131136 |
   | `sce:std/merge/mv_value_keep.scxml` | 18445 | 122482 | 65600 | 131232 |
   | `sce:std/shared/register_values.scxml` | 28071955 | 54600723 | 33587232 | 58802208 |
   | `sce:std/acl/acl_membership.scxml` | 288436767 | 288437023 | 288436767 | 288437023 |

   Each budget is a term of the limits the document reads, but the last, whose bounds are numbers. No default budget
   moves. The entry of docs/migration says what a consumer does.
6. **Tests**: `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`
   (`a_text_key_costs_its_bytes_in_a_search_and_a_put_writes_its_entry`).

## Sources

Anderson 1972 (*Computer Security Technology Planning Study*, ESD-TR-73-51); Saltzer and Schroeder 1975 ("The
protection of information in computer systems", Proceedings of the IEEE 63(9)); Floyd 1967 ("Assigning meanings to
programs", Mathematical Aspects of Computer Science); Hoare 1969 ("An axiomatic basis for computer programming", CACM
12(10)); Dijkstra 1975 ("Guarded commands, nondeterminacy and formal derivation of programs", CACM 18(8)); Barnett,
Chang, DeLine, Jacobs and Leino 2005 ("Boogie: a modular reusable verifier for object-oriented programs", FMCO 2005,
LNCS 4111); Filliatre and Paskevich 2013 ("Why3: where programs meet provers", ESOP); Leino 2010 ("Dafny: an automatic
program verifier for functional correctness", LPAR-16); Turing 1936 ("On computable numbers", Proceedings of the
London Mathematical Society 2(42)); Rice 1953 ("Classes of recursively enumerable sets and their decision problems",
Transactions of the AMS 74(2)); Meyer and Ritchie 1967 ("The complexity of loop programs", ACM National Conference);
Hughes, Pareto and Sabry 1996 ("Proving the correctness of reactive systems using sized types", POPL); Clarke, Emerson
and Sistla 1986 ("Automatic verification of finite-state concurrent systems using temporal logic specifications",
TOPLAS 8(2)); Vardi and Wolper 1986 ("An automata-theoretic approach to automatic program verification", LICS); Brand
and Zafiropulo 1983 ("On communicating finite-state machines", JACM 30(2)); Apt and Kozen 1986 ("Limits for automatic
verification of finite-state concurrent systems", Information Processing Letters 22(6)); Biere, Cimatti, Clarke and
Zhu 1999 ("Symbolic model checking without BDDs", TACAS); Wegbreit 1975 ("Mechanical program analysis", CACM 18(9));
Albert, Arenas, Genaim, Puebla and Zanardini 2012 ("Cost analysis of object-oriented bytecode programs", Theoretical
Computer Science 413(1)); Gulwani, Mehra and Chilimbi 2009 ("SPEED: precise and efficient static estimation of program
computational complexity", POPL); Hoffmann, Aehlig and Hofmann 2012 ("Multivariate amortized resource analysis",
TOPLAS 34(3)); Wilhelm et al. 2008 ("The worst-case execution-time problem: overview of methods and survey of tools",
ACM TECS 7(3)); Berry and Gonthier 1992 ("The Esterel synchronous programming language: design, semantics,
implementation", Science of Computer Programming 19(2)); Sheeran, Singh and Stalmarck 2000 ("Checking safety
properties using induction and a SAT-solver", FMCAD); Jones 1983 ("Tentative steps toward a development method for
interfering programs", TOPLAS 5(4)); Abadi and Lamport 1995 ("Conjoining specifications", TOPLAS 17(3)); Kupferman and
Vardi 1996 ("Module checking", CAV); Meyer 1992 ("Applying design by contract", IEEE Computer 25(10)); Findler and
Felleisen 2002 ("Contracts for higher-order functions", ICFP); Bauer, Leucker and Schallhart 2011 ("Runtime
verification for LTL and TLTL", TOSEM 20(4)); Lampson 1973 ("A note on the confinement problem", CACM 16(10));
McCarthy and Hayes 1969 ("Some philosophical problems from the standpoint of artificial intelligence", Machine
Intelligence 4); Reynolds 2002 ("Separation logic: a logic for shared mutable data structures", LICS); MISRA 2020
(*MISRA Compliance:2020*); Rust RFC 2383 (lint reasons); Sadowski, Aftandilian, Eagle, Miller-Cushon and Jaspan 2018
("Lessons from building static analysis tools at Google", CACM 61(4)); Distefano, Fahndrich, Logozzo and O'Hearn 2019
("Scaling static analyses at Facebook", CACM 62(8)); Merkle 1987 ("A digital signature based on a conventional
encryption function", CRYPTO); Dolstra 2006 (*The Purely Functional Software Deployment Model*, PhD thesis, Utrecht
University); Mokhov, Mitchell and Peyton Jones 2018 ("Build systems a la carte", ICFP); Necula 1997 ("Proof-carrying
code", POPL); Barendregt and Wiedijk 2005 ("The challenge of computer mathematics", Philosophical Transactions of the
Royal Society A 363); Torres-Arias, Afzali, Kuppusamy, Curtmola and Cappos 2019 ("in-toto: providing farm-to-table
guarantees for bits and bytes", USENIX Security); Pnueli, Siegel and Singerman 1998 ("Translation validation", TACAS);
Necula 2000 ("Translation validation for an optimizing compiler", PLDI); Lamport 1978 ("Time, clocks, and the ordering
of events in a distributed system", CACM 21(7)); Birman, Schiper and Stephenson 1991 ("Lightweight causal and atomic
group multicast", TOCS 9(3)); Wuu and Bernstein 1984 ("Efficient solutions to the replicated log and dictionary
problems", PODC); Raynal, Schiper and Toueg 1991 ("The causal ordering abstraction and a simple way to implement it",
Information Processing Letters 39(6)); Shapiro, Preguica, Baquero and Zawirski 2011 ("Conflict-free replicated data
types", SSS); Gomes, Kleppmann, Mulligan and Beresford 2017 ("Verifying strong eventual consistency in distributed
systems", OOPSLA); Herlihy and Wing 1990 ("Linearizability: a correctness condition for concurrent objects", TOPLAS
12(3)); Graham, Knuth and Patashnik 1994 (*Concrete Mathematics*, 2nd ed., the binomial coefficients and
Vandermonde's convolution); Knuth 1998 (*The Art of Computer Programming*, vol. 3, *Sorting and Searching*, 2nd ed.);
Moses 1971 ("Algebraic simplification: a guide for the perplexed", CACM 14(8), a function a normal form does not
expand kept as a kernel of it); Bormann and Hoffman 2020 (RFC 8949, *Concise Binary Object Representation*, section
3, the length of a head by its argument).

What was checked, and what was not:

- **Checked, in this repository, for this record:** the incident's document, its caller and the date it landed; the
  count of parameters with no bound (a search of every tracked `<sce:param>` of a list, map, set, text or byte string
  type with no bracket); `<sce:while>`'s optional `max-iter` in `schemas/sce-forge-ext.xsd`; the records this one
  amends, at the sections named; the formal manifests' fields; the error contract's stage table and its account of the
  hand-kept code table.
- **Not checked:** the coefficients of any cost term, which step 1's tick table fixes; the cost of the rewrite of
  2026-11-29 under that table; the sources above against their texts beyond the result each is cited for, which is the
  result the literature attributes to it.

