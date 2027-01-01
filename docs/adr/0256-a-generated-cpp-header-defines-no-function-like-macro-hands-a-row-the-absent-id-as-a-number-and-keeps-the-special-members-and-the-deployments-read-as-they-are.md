# ADR 0256 — A generated C++ header defines no function-like macro, hands a row the absent id as a number, and keeps the special members and the deployment's read as they are

- Status: Accepted (2027-01-01), decided under the owner's standing rule (the textbook structure, decided and not
  asked).
- Requested by: a downstream consumer, which measured 30 findings left in the production headers of two generated
  machines.
- Extends: ADR 0236 (D1 and D5).
- Amended: 2027-01-01 (decisions 7 and 8, from the same consumer's next measurement).

## Decision

1. **The debug log is a switch, not a macro.** The header defined `AOT_DEBUG(...)`, a function-like macro D1 forbids.
   It defines `SCE_GENERATED_DEBUG_LOG` (object-like, `0` under `NDEBUG`) and each site is an `SCE_LOG_DEBUG` statement
   under it. A function could not stand for the macro: its arguments would be evaluated in a release build, some of
   them allocating. A `constexpr bool` tested by `if constexpr` would differ between translation units of one program
   built with and without `NDEBUG`, which the language forbids of a definition they share.
2. **A row is handed the absent id as a number.** `SCE_STATE_ROW` widens each id to combine it with the row's flag bits;
   handed `SCE_ENGINE_ABSENT` it widened a value already narrowed, which the consumer's analyser reports as a change of
   signedness. `SCE_ENGINE_ABSENT_VALUE` is the number; the generator writes it in a row, and the policy's `getParent`
   compares a widened parent with it. The tables of ids themselves keep `SCE_ENGINE_ABSENT`.
3. **`engineRun()` is qualified `&` and `const &`**, as D1 says of a member returning a reference to the object's state.
4. **The event a policy holds is default constructed by its own constructor.** `EventMetadata`, a member of every
   policy that reads an event, had parameters that defaulted to `""`, so the policy's defaulted constructor made
   strings from a literal, which the consumer's analyser reports as an allocation.
5. **A record's implicit copy assignment stays**, reported back with D1's paragraph on the rule of zero: declaring the
   five members so one can be `&`-qualified would make a record no aggregate.
6. **The deployment's read keeps its `std::make_unique`.** It reads into values as large as their bounds outside its
   own frame (ADR 0086 section 16.12) and leaves `out` as it was when it refuses, which its header documents. It runs
   before the machine is built, which D1 leaves free to allocate. Removing it would give up one of the two.

## Amendment, 2027-01-01

7. **A policy holds no `std::string` of its own.** The policy's defaulted constructor default constructed its strings
   (the fields of the event being dealt with, the ids a parent gave it), which the consumer's analyser counts as an
   allocation of that constructor, though the standard libraries in use allocate nothing there. Each is a
   `SCE::Core::HeldText` (`sce/include/core/HeldText.h`), which holds a string only once one is written to it or read
   from it. Clearing it keeps the string and its capacity, so a step allocates what it did before. A
   `std::optional<std::string>` used bare would have been cleared by destroying the string, which allocates again on
   the next long payload.
8. **`engineRun() const &&` is deleted.** A `const &` member binds a temporary too, so the qualifier of decision 3
   alone let a temporary policy hand out a reference to a store that ends with it.

## Consequences

The runtime headers' findings are not this record's: they are the steps of ADR 0236's order of work, among them
`core/LogMacros.h`, whose `SCE_LOG_*` are function-like macros still.
