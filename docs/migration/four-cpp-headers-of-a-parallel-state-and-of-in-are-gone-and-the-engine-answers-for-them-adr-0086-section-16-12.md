# Four C++ headers of a parallel state and of In() are gone, and the engine answers for them (ADR 0086, section 16.12)

A generated C++ machine asked for the list of its active states to answer `In()` and to find a `<parallel>` complete.
It now reads the state's bit in the run store the engine writes, and asks the engine's own `isInFinalState`, which the
Interpreter and a C11 machine already ran. The answers are the ones they were. The four headers that did it have no
reader left and are removed.

## Who it concerns

- Anyone who compiles a C++ machine that an earlier release generated: it includes three of these headers.
- Anyone whose own code includes one: `core/ParallelCompletionHelper.h`, `core/ParallelStateHelper.h`,
  `core/ParallelConfigurationHelper.h` or `common/InPredicateHelper.h`.

## What to do

- **A generated machine**: generate it again with this release's `sce-codegen`, and compile it with this release's
  headers.
- **`common/InPredicateHelper.h`**: call `machine.getPolicy().isStateActive("the.id")`, which takes the id as the
  document writes it, in place of `SCE::InPredicateHelper::isStateActive(states, nameOf, id)`.
- **`core/ParallelCompletionHelper.h`**: a machine raises `done.state.<id>` itself. Code that asks whether a state of its
  own configuration is in a final state includes `static/EngineRunStore.h` and calls
  `EngineRunStore::isInFinalState(tables, state)`, or `SCE::Engine::sce_engine_is_in_final_state` of
  `sce/engine/procedures.h` over a configuration it holds as words. `CompletionAlgorithms::isInFinalState`, which took
  the document as functions, went with the header; the engine's procedure takes the document's rows.
- **`core/ParallelStateHelper.h`**: its questions of one state are the policy's: `isParallelState`,
  `getParallelRegions`, `getDocumentOrder`, `isCompoundState` and `getInitialChild`. `areAllRegionsFinal` is
  `isInFinalState`, above.
- **`core/ParallelConfigurationHelper.h`**: nothing of the engine kept a configuration in it. `getActiveStates()` of a
  machine's policy lists the active states, and `isStateActive` answers for one.
