# A generated C++ machine is replayed by a library of SCE's headers (ADR 0254)

`sce/include/scenario/Format.h` reads a replay scenario as the product does: the same members, rules and codes.

## Who it concerns

A consumer that runs replay scenarios against generated C++ machines, or reads them in C++. Nothing it compiles today
changes.

## What to do

Nothing. Include `scenario/Format.h` from an install tree or the Bazel repository to read and check a scenario.
