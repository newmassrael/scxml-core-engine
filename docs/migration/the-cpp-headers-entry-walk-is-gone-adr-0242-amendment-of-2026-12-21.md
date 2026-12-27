# The C++ header's entry walk is gone (ADR 0242, amendment of 2026-12-21)

Both C++ engines run the one engine's procedures, `sce/engine/procedures.h`, whose general walk computes what a
microstep enters. The walk `core/EntrySetHelper.h` held beside it was called by no engine and no generated machine, and
is removed with the types only it used.

## Who it concerns

C++ code of your own that calls `SCE::Core::EntrySetAlgorithms` directly. A generated machine and a program that drives
one through the engine do not name what is removed, and nothing they do changes.

## What to do

- Removed from `EntrySetAlgorithms`: `computeEntrySet`, `getTransitionDomain`, `addDescendantStatesToEnter`,
  `addAncestorStatesToEnter` and `getProperAncestors`, with the types `EntryTransition` and `EntrySet` and the member
  `EnabledTransition::toEntryTransition`. What a microstep enters is asked of the engine: `SCE::Engine::sce_engine_microstep`
  in `sce/engine/procedures.h`, over a document's tables.
- Kept: `EntryTarget`, `EnabledTransition` and `EntrySetAlgorithms::getEffectiveTargetStates`, which now asks its `Doc`
  for `State`, `History`, `historyValue` and `historyDefaultTargets` alone.
- `core/EntrySetHelper.h` no longer includes `core/HierarchicalStateHelper.h` and `core/ParallelTransitionHelper.h`: a
  source that uses either names it.
