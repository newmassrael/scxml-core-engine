# A C++ machine's policy answers no list of its document that nothing reads (ADR 0086, section 16.12)

The engine once asked a policy for its document's lists: a state's children, an initial transition's targets, a
history's default. It walks the document's rows now, so the lists were written and never read, and each was a
`std::vector` built at the call. A generated policy no longer answers them, the traits no longer ask for them, and a
machine's header no longer includes the helpers that worked over them.

## Who it concerns

- Code that asks a generated machine's policy for `getChildStates`, `getInitialTargets`,
  `getDocumentInitialTargets`, `getHistoryDefaultTargets` or `isDescendantOf`, or names its `EntryTargetT`.
- Code that uses a header it did not include, because a machine's header or `static/StaticExecutionEngine.h` did:
  `core/TransitionHelper.h`, `core/HistoryHelper.h`, `core/ConflictResolutionHelper.h`,
  `core/ParallelTransitionHelper.h`, `core/HierarchicalStateHelper.h`, `core/EntrySetHelper.h` and `types.h`.
- Code that names `SCE::Core::IsParallelStatePolicy` or `IsParallelStatePolicyTrait`.

A policy written by hand is not refused for answering the lists still, and compiles as it did.

## What to do

- **A state's children, or whether one state is below another**: `getParent(state)` answers a state's parent, and
  following it answers both. A `<parallel>`'s regions are `getParallelRegions(state)`, as before.
- **The targets of a document's transitions**: `ENGINE_TABLES` of the policy holds them as rows, which
  `sce/engine/tables.h` describes.
- **One of the headers**: include it where it is used. `SCE::Core::EntryTarget` has a header of its own,
  `core/EntryTarget.h`, which `static/StaticExecutionEngine.h` includes for the policies that name it.
- **`IsParallelStatePolicy`**: ask `SCE::Core::ParallelStatePolicyTrait` of `core/StatePolicyConcepts.h`, which checks
  what each answer is and not only that it is there.
- **A policy written by hand**: the lists may be deleted from it.
