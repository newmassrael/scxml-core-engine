# A C++ machine or algorithm that holds more on one stack at once than its budget is refused (ADR 0086, section 16.12)

Since a generated C++ machine holds its values in place, what it makes, copies and is handed stands on the stack of the
thread that runs it. The generator now sums what can stand there at once and refuses a machine whose sum passes its
stack budget, as `codegen/inline-value-over-stack-budget`, with every part of the sum and its bytes. The budget is the
deployment's `platform.stack_budget`, and 512 KiB where no deployment states one. An algorithm is held to 512 KiB by its
own variables and result and those of the algorithms it calls. A machine and an algorithm within their budget are
generated as before, but for a comment above the machine's class that says how many bytes an object of it holds.

## Who it concerns

It concerns a C++ host whose document bounds a text, a byte string or a list at some hundred thousand bytes, or whose
threads have less stack than 512 KiB, such as those musl gives a program. No machine and no algorithm the standard
library holds is refused at its written bounds; `sce:std/shared/record_list.scxml` sums to 516,458 bytes, so a build
that raises its `merge_values` limit meets the refusal.

## What to do

- **State the stack** where the threads that run the machine have another one, and generate with `--deploy`:
  `platform.stack_budget: <bytes>` beside the platform's `class` and `os`. A platform that gives a thread less than
  512 KiB states it as well, since no default could know.
- **Let the value the refusal names grow**: it says the key, `variables.<id>.storage: grown` or
  `events.<event>.storage: grown`, and the machine it is written under. That is a child's own entry where the child is
  what holds the value. What grows is allocated as it is filled, up to the same bound.
- **Lower a bound** no value of yours comes near. For an algorithm that is the only repair, since no deployment names
  one.
- **Place the object** by the figure in its header: one past the stack belongs in static storage, in an object on the
  heap or in another object, and not in a function's own variables.
