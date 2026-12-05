# ADR 0191 — A state is entered only where it is not active, so the ancestors a transition enters end at its domain as exitStates left it, and a history's states enter nothing above it

- Status: Accepted (2026-12-05), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked.
- Date: 2026-12-05
- Amends: the algorithm of the SCXML recommendation's Appendix D as every engine of this repository runs it
  (procedures computeEntrySet and addAncestorStatesToEnter), and `docs/formal/AppendixD.tla`, which formalises it
  (docs/adr/0115, D7; docs/adr/0156, D17).
- Scope:
  - `docs/formal/AppendixD.tla`: two parts, `EntryUpToActive` and `HistoryEntryInactive`, and the property
    `EnterOnlyInactive` (D4); the generator of a document's flat module, which evaluates the same algorithm over
    the document's tables (`sce-build/src/formal/document_flat.rs`), and its list of parts
    (`sce-build/src/formal/document_model.rs`);
  - `docs/formal`: three documents, their models and their runs (D5);
  - `integration_resources`: the same three charts, run by every lane (D6);
  - the entry procedures of every engine (D7): the C++ engines' `sce/include/core/EntrySetHelper.h`, the Rust
    runtime's `backends/rust/runtime/src/helpers/microstep.rs`, the C11 template
    `tools/codegen/templates/c/microstep.jinja2`, and the Go, Kotlin, Python and Swift runtimes' microstep.
- Related: Vertep (Lean 4, https://github.com/Volland/vertep), whose configuration proof found the three charts of
  D5 and whose design record ("Appendix D readings in the Rust core") states the two rules it changed; the notes of
  2026-12-03 that replayed them against `AppendixD.tla` and the Python engine.

## Context

Appendix D enters a microstep's states in computeEntrySet. Its prose says what the procedure is for: "Then add any
ancestors that will be entered within the domain of the transition. (Ancestors outside of the domain of the
transition will not have been exited.)" An ancestor outside the domain is active and stays active; entering it
again is no part of the step. Two lines of the pseudo-code do not keep to that.

1. computeEntrySet computes the domain again, `ancestor = getTransitionDomain(t)`, after exitStates has recorded
   the histories of the states it exited. getTransitionDomain reads the transition's effective targets, and a history
   target's are what it holds, so the domain entry reads is not the domain exitStates exited below when that
   history was just recorded.
2. addDescendantStatesToEnter enters what a history stands for with its ancestors up to the history's parent,
   `addAncestorStatesToEnter(s, state.parent, ...)`. Where the transition's domain lies below that parent, every
   state between the domain and the parent is active and was not exited, and it is entered again; an active
   parallel state among them has its other regions filled again by default beside the regions still active.

Three charts show it (Vertep, `lean/vertep-lean/VertepTests/Step.lean`):

- `singleRegionDeepHistory`: a parallel state `p` with one region `a` (children `a1`, `a2`) and a deep
  history `h` of `p` whose default is `a`; `a1` takes `e` to `h`. Before the step `h` holds nothing, its
  effective target is `a`, and the domain is the `<scxml>` element, so `a1`, `a` and `p` are exited and `h`
  records `a1`. Computed again, the domain is `a`, and the entry is `a` and `a1`: `p` stays inactive below its
  active children. An illegal configuration.
- `historyBelowDomain`: `P` with a deep history `h` (default `A1`) and a parallel child `Q` of regions `R1`
  (`A` of `A1`, `A2`) and `R2` (`B1`, `B2`); `A1` takes `g` to `A2`, `A2` takes `e` to `h`, `B1` takes
  `f` to `B2`. On `e` the domain is `A` and only `A2` is exited; `h`'s default `A1` is entered with `A`, `R1`
  and `Q`, and `Q`'s region `R2` is filled with `B1`. After `g`, `e`, `Q`, `R1`, `A`, `R2` and `B1` are
  entered while active; after `f`, `g`, `e`, `B1` is active beside `B2`. An illegal configuration.
- `historyChainBelowDomain`: a parallel `Z` of `P` (a deep history `h` whose default is a deep history `h2`,
  whose default is `A1`; `A` of `A1`, `A2`) and `R` (`B1`, `B2`). On `e` (`A2` to `h`) the domain is `A`, and
  `A1` is entered with `A`, which is active and was not exited. The configuration stays legal as a set, and `A`'s
  `<onentry>` runs a second time while `A` stays active.

`docs/formal/AppendixD.tla` reproduces all three (`LegalConfiguration` is violated for the first two, and a property
of the steps, that a state entered was inactive or exited in the same step, for the second and the third). The
Python engine reproduces them step for step, and its configuration, a list, holds `Q`, `R1`, `A` and `R2` twice.
Every lane passes the W3C suite with the defect: no document of the suite has either shape.

## Decision

### D1. What the amendment is held to

An amendment of Appendix D is chosen by three criteria, in this order.

- (a) Conservative. On every document where the recommendation's algorithm keeps a legal configuration and enters
  only states that are inactive (or exited in the same microstep), the amended algorithm exits and enters the same
  states, in the same order, and runs the same content.
- (b) Sound. On every document the amended algorithm keeps `LegalConfiguration` and `EnterOnlyInactive` (D4).
- (c) Small. Of the amendments that meet (a) and (b), the one that changes the fewest lines of Appendix D's text,
  and adds no state carried from one procedure to another.

### D2. The amendment: an active state is not entered, and computeEntrySet's ancestors end where the configuration begins

```text
procedure computeEntrySet(transitions, statesToEnter, statesForDefaultEntry, defaultHistoryContent)
    for t in transitions:
        for s in t.target:
            addDescendantStatesToEnter(s,statesToEnter,statesForDefaultEntry, defaultHistoryContent)
        for s in getEffectiveTargetStates(t):
            addAncestorStatesToEnter(s, the <scxml> element, statesToEnter, statesForDefaultEntry, defaultHistoryContent)

procedure addAncestorStatesToEnter(state, ancestor, statesToEnter, statesForDefaultEntry, defaultHistoryContent)
    for anc in getProperAncestors(state,ancestor):
        if isMember(configuration, anc): continue
        statesToEnter.add(anc)
        if isParallelState(anc):
            for child in getChildStates(anc):
                if not statesToEnter.some(lambda s: isDescendant(s,child)):
                    addDescendantStatesToEnter(child,statesToEnter,statesForDefaultEntry, defaultHistoryContent)
```

The line `ancestor = getTransitionDomain(t)` of computeEntrySet goes, and its call names the `<scxml>` element
(which getProperAncestors leaves out) in its place; addAncestorStatesToEnter gains one line. Nothing else of the
appendix changes. computeEntrySet is reached only from enterStates, after exitStates, so `configuration` there is
the configuration with the microstep's exit set removed; at `interpret` it is empty.

Why it is right, by the prose the appendix gives the procedure:

- An ancestor outside the transition's domain "will not have been exited": it is active. The guard says exactly
  that an active state is no state to enter. It also keeps an active parallel state's regions from being filled
  again, since the filling sits under the same `continue`.
- The domain the guard stops at is the domain exitStates exited below. The domain D a transition had when
  exitStates ran is active (every ancestor of the transition's source is), and so is every ancestor of D; no other
  transition of the microstep exits D, since it would exit the first transition's source too and the two would
  conflict (removeConflictingTransitions keeps no such pair). Every active proper descendant of D was exited. So
  the ancestors of an effective target that are not active are exactly those below D, whatever history exitStates
  recorded on the way: the guard reads the domain off the configuration instead of computing it again.
- For a history's states, the guard ends the walk at the lower of the history's parent and the domain, which is
  Vertep's rule "up to the domain", without naming the domain: a walk from a history reached through another
  history (`historyChainBelowDomain`) meets only active states above the domain and enters none of them. Bounding
  the walk by the domain instead, Vertep's first fix walked from `h2` with a bound that is no ancestor of it, so
  getProperAncestors gave every ancestor up to the root and the parallel `Z`'s active region was filled again; its
  record calls that a regression its proof found the second time.

### D3. The three criteria, shown

- (a) The amended algorithm differs from the recommendation's in two places only. The guard skips a state the
  recommendation would add while it is active and was not exited, which is a step the recommendation's own
  `EnterOnlyInactive` refuses. The bound differs only when the domain computed again after exitStates differs from
  the one exitStates used. That happens only where a history target's value changed in this microstep: its parent
  P was exited, so the first domain lies above P and P is parallel (a compound P would be a common compound ancestor
  of the source and the targets below the domain); the second lies below P, inside the one region that holds the
  source and every state recorded. The recommendation then enters states below P and not P, an illegal
  configuration. On every document where neither happens, the two algorithms add the same states, and entry,
  exit and content are unchanged.
- (b) Every state the amended algorithm enters lies below the domain exitStates used, where nothing is active once
  the exit set is gone, so `EnterOnlyInactive` holds by construction; and the ancestors it enters are exactly those
  between each effective target and that domain, as the recommendation enters them on the documents it handles
  well, so the configuration is the one Vertep's configuration proof shows legal for its two rules.
  `docs/formal/AppendixD.tla` checks both on the three charts (D5), and on every document modelled before.
- (c) Two lines of text, and no value carried from exitStates to enterStates.

### D4. The model takes each line out as a part, and states the property the third chart needs

`docs/formal/AppendixD.tla` holds the amendment as two parts, each TRUE in the recommendation as this ADR amends it
and each taken out by a run that must find what it breaks:

- `EntryUpToActive`: computeEntrySet enters the ancestors of the effective targets that are not active, up to the
  `<scxml>` element; taken out, those up to the domain computed again after exitStates, as the recommendation
  writes it.
- `HistoryEntryInactive`: what a history stands for is entered with its ancestors up to the history's parent that
  are not active; taken out, every one of them, as the recommendation writes it.

The model applies the guard of D2 where it can change a step: to computeEntrySet's own walk, and to the walk from
what a history stands for. Its walk from a compound state's initial targets reaches only states below a state being
entered, which are inactive, so the guard is a no-op there in every reachable state and the model leaves that walk
as it was. Both parts out are the recommendation. A document's flat module evaluates the same algorithm over its
tables, so the generator of flat modules writes both parts too, and every configuration of a model of Appendix D
gives them.

`EnterOnlyInactive`, a property of the steps: every state a step enters was inactive before it, or the step exited
it. `LegalConfiguration` reads a configuration, a set, and does not see a state entered while it was active:
`historyChainBelowDomain` keeps a legal configuration under the recommendation and still enters `A` twice.

### D5. Three documents and their models

`docs/formal/documents` holds the three charts as SCXML (each history given the default transition SCXML requires
and Vertep's chart leaves to its parent's default, `singleRegionDeepHistory`'s `h` to `a`), written by
`sce-codegen model` as `SingleRegionDeepHistory`, `HistoryBelowDomain` and `HistoryChainBelowDomain`, each with
the events `e`, `f`, `g` given from outside, each only when the machine is settled (`ArriveSettled`). Each holds
`LegalConfiguration` and `EnterOnlyInactive` with every part in. Taken out, `EntryUpToActive` breaks
`LegalConfiguration` in `SingleRegionDeepHistory`, and `HistoryEntryInactive` breaks `EnterOnlyInactive` in
`HistoryBelowDomain` and `HistoryChainBelowDomain`.

### D6. Every lane runs the three charts

`integration_resources` holds the same three charts as integration fixtures
(`docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md`): `single_region_deep_history`, `history_below_domain` and
`history_chain_below_domain`. Each state's `<onentry>` counts its entries, and the driver of every lane holds the
configuration after the events to the one the amended algorithm gives, and every count to the entries the run
makes, so no state's `<onentry>` runs twice where it was entered once:

- `singleRegionDeepHistory`: after `e`, `p`, `a`, `a1`;
- `historyBelowDomain`: after `f`, `g`, `e`, `P`, `Q`, `R1`, `A`, `A1`, `R2`, `B2`;
- `historyChainBelowDomain`: after `f`, `g`, `e`, `Z`, `P`, `A`, `A1`, `R`, `B2`.

### D7. Every engine, and a configuration is an ordered set

Each engine's addAncestorStatesToEnter skips a state its configuration holds, with the regions a parallel one would
fill, and its computeEntrySet walks the effective targets' ancestors to the `<scxml>` element. Each engine writes
the procedure once (`ARCHITECTURE.md`, Zero Duplication): the C++ Interpreter and the C++ AOT engine share
`EntrySetHelper.h`; Rust, Go, Kotlin, Python and Swift each have one runtime microstep; C11 has one template.

The appendix's configuration is an OrderedSet. Where an engine keeps it as a list, adding a state it holds already
adds nothing, so no defect of the entry set can make a configuration hold a state twice and a later exit leave one
copy behind.

## Order of work

1. This record.
2. `AppendixD.tla`: the two parts and `EnterOnlyInactive`, by a commit of its own (docs/adr/0115, D11); the
   models written by hand and every configuration give the parts.
3. The generator of flat modules writes both parts and the property; the three documents, their configurations and
   their runs in `docs/formal/models.json`.
4. The three integration fixtures and the driver of every lane.
5. Each engine, a commit each.

## Alternatives rejected

- Vertep's two rules as written: compute each transition's domain once, before exitStates, and hand it to
  computeEntrySet; and bound the walk from what a history stands for by that domain. Equal to D2 in what they enter
  on every document (D2's guard stops at that same domain), but they carry a value per transition from exitStates
  to enterStates, which changes the signatures of microstep, enterStates, computeEntrySet and
  addDescendantStatesToEnter, and the bound by a domain must be guarded against a domain that is no ancestor of the
  history reached, the regression Vertep met. Rejected by (c).
- The guard alone, without the bound. `singleRegionDeepHistory` still enters `a` and `a1` without `p`: the bound
  computed again after exitStates is below `p`, and `p` is no ancestor the guard can add. Rejected by (b).
- Skipping an active state where enterStates enters the set, rather than where the walk adds it. The parallel
  state's regions are filled while the set is computed, so `historyBelowDomain` still enters `B1` beside `B2`.
  Rejected by (b).
- Restricting the entry set to the descendants of the domain once it is computed. The fill of a parallel state
  above the domain has already decided its regions against what the set held, and a microstep of several
  transitions shares the set, so the filter is not the recursion's answer. Rejected by (b) and (c).
- Reading a history target as its parent's position when the domain is computed. It moves the domain above the
  history's parent, so a transition into a deep history of its own compound ancestor exits that ancestor, which the
  recommendation does not. Rejected by (a).
