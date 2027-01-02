# The formal model holds a list of a lower count (ADR 0086 section 15)

A `sce-static` machine whose event, record or union holds a `list<T>[M..B]` has its model: the list is the sequence
of its elements, at least `M` and at most `B`. Until now one such field left the whole data of its event out of the
model, and a `<data>` that held one refused the machine.

## Who it concerns

An author of the properties of a machine that reads, holds or sends a list of a lower count, and a tool that reads a
run trace of one.

## What to do

- `sce-codegen model`, `formal document` and `formal properties` take such a machine, where they refused it as
  `formal/no-translation`. Name each value of the event in the exploration with at least `M` elements: one with fewer
  is `formal/declaration`, since no lane delivers it.
- A machine that fills a list by appends and sends it into a field of a lower count is judged with the send that is
  refused: a list that is too short is not sent, and the machine is told `error.execution`. A property that did not
  think of it may be found broken.
- A list is taken whole into a list of a larger bound, or of larger elements, by the model as by every lane. It was
  refused by name.
- A run trace of a machine says the data of an event that holds such a list, where it said none.
