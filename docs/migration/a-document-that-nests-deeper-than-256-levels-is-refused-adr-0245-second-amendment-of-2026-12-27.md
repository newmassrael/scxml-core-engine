# A document that nests deeper than 256 levels is refused (ADR 0245, second amendment of 2026-12-27)

An element, an expression, a script, a type or a formula of an attribute that holds more than 256 levels of itself is
refused where the level stands, as `xml/too-deep`, `expression/too-deep` or the code its attribute is refused with. It
ended the generator by a signal before, or was read, by how much stack the system gave.

A statechart whose states nest 22 levels deep or more was generated wrong, with no word: its machine could start in a
state that is no leaf, and an internal transition to a state that far below its source left and entered the source. It
is generated as written now.

## Who it concerns

- A consumer whose documents a program writes: a chain of more than 256 operators, one long `a || b || c`, is an
  expression that deep, since each operator holds what stands before it.
- A consumer whose statecharts nest 22 states or more: the generated machine changes.
- A consumer that calls `sce_lower_*` from C or C++: a text that deep answers NULL, as every text the frontend does not
  read does.
- A consumer that matches the diagnostic codes of `sce-diagnostic.v1` in full: two codes are new.

The deepest document that was measured has 19 levels of elements, so no other consumer has anything to do.

## What to do

- **Write a long chain as groups in parentheses**, `(a || b || c) || (d || e || f)`: the groups stand side by side.
- **Give a thread that calls `sce_lower_*` or `sce_scope_declare_chunk` the stack `SceLowering.h` states**
  (`SCE_LOWERING_STACK_KIB`, 6,144 KiB), where the thread is started with less than its system's default.
