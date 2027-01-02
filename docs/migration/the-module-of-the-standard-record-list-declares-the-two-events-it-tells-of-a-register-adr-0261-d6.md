# The module of the standard record list declares the two events it tells of a register (ADR 0261, D6)

`sce:std/shared/record_list.scxml` imports the schemas of `record_list.register` and `record_list.value`, which it
sends the statechart that invoked it, as it imports those of every other event it sends. The machine generated of
it declares a payload type for each. What it sends, when and with which fields is what it was.

## Who it concerns

A host that generates the standard list, or a machine that invokes it, and keeps the generated source beside names
of its own in the scope it is generated into.

## What to do

- Generate it again. Nothing a host calls or reads changes, and a saved state is restored as before.
- Where a name of the host's own is now one of the two payload types', put the generated source in a scope of its own.
