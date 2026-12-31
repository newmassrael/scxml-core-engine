# The shared list declares what a macrostep of it may cost (ADR 0169, D2 item 5)

`sce:std/shared/record_list.scxml` declared no budget. At the limits it is written with, its internal queue holds more
than a queue counts, so its macrostep has no cost and nothing was judged. At limits low enough it has one, and was held
to the default of 2^26 ticks, which it passes from `merge_values`, `shared_moved` and the others at 3 each: a build at
such limits was refused, and nobody but the library could declare the budget. It now declares one as a term of its
limits, which holds at every number a build gives them, up to a cost past 2^64 - 1, which no budget allows.

## Who it concerns

A deployment that builds the shared list at limits far below the ones it is written with. A build that was taken is
taken as it was, and what is generated does not change.

## What to do

Nothing. A build refused with `obligation/cost-over-budget` for the machine `record_list` is now taken.
