# A C++ machine answers its states in a list held in place, and reads the ones it is handed through a view (ADR 0086, section 16.12)

`getActiveStates()` of a generated C++ machine and of its policy, and the policy's `historyValue(history)`, built a
`std::vector<State>` at each call. They now answer a list that holds its states in itself, with room for every state of
the document, and allocate nothing. The policy's `getParallelRegions(state)` answers a view of a constant table.
`enterAt` reads the configuration it is handed through a view, so what `getActiveStates()` answered is handed to it as
it is. The states, and their order, which is document order, are the ones they were.

## Who it concerns

- Anyone who compiles a C++ machine that an earlier release generated: its policy names the `std::vector` that the
  run store of this release's headers no longer answers.
- A host that names `std::vector<State>` for one of these answers, compares one with a `std::vector`, or changes one:
  sorts it, appends to it, takes a state out.
- Code that calls `SCE::Core::validateConfiguration` or `SCE::Core::validateHistory` with a list written out in the
  call.

A host that hands `enterAt` a `std::vector`, an array or a list written out in the call goes on as it is. So does a
policy written by hand whose `getParallelRegions` answers a `std::vector`: `ParallelStatePolicyTrait` accepts both.

## What to do

- **A generated machine**: generate it again with this release's `sce-codegen`, and compile it with this release's
  headers.
- **An answer that is only read**: hold it as `const auto`. It is read by `size()`, `empty()`, index and iteration, and
  two of them compare with `==`. Where a type has to be written, it is
  `Machine::PolicyType::EngineRun::States<Machine::State>`, and `SCE::Forge::Span<const State>` for a parameter that
  reads any of them.
- **An answer that is changed, or compared with a `std::vector`**: make the vector where it is wanted,
  `std::vector<State>(states.begin(), states.end())`.
- **`validateConfiguration` and `validateHistory`**: give the list a name, a `std::array` or a `std::vector`, and pass
  that.
