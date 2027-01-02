# An exploration names what a peer may send a child (ADR 0261, D4)

An `exploration` of one machine may hold, beside its `<sce:outside>`, one `<sce:outside invoke="list" most="1">` for each
child session of the machine that sends to a peer. `invoke` is the id of the `<invoke>` that starts the child, or the ids
from the machine to it joined by `/`. Its events come to the child from outside, as a peer's would.

## Who it concerns

An author of the properties of a machine that invokes the standard record list, or another child that talks to peers.
No generated machine changes, and an exploration with no such element is read as it was.

## What to do

- Name the events a peer may send the child, with their values, as for the machine. Each leaves the bound "the events
  the child `list` takes that nothing gives it".
- Write `most`, the most that come in one session of the child, unless the properties assume
  `<sce:arrival when="settled"/>`.
- A name that no child of the machine has, a child that sends to no peer, and an event the child does not take are
  `formal/declaration`.
- A scenario of a run such an event came in says it as an input with `invoke`, the child it came to. Hand it to the
  router the child was given; a reader that knows no such member refuses the scenario.
