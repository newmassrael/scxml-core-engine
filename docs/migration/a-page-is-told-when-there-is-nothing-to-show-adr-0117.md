# A page is told when there is nothing to show, ADR 0117

A listener of the page's surface that `sce-codegen surface` writes may be given `null`: `subscribe` and
`subscribeValue` declare `Snapshot | null` and the value or `null`, and the port of the machine (`MachinePort`) hands
`null` in place of a JSON text. It says that the machine is over with the person it acted for, so that what is on the
screen is to go. The snapshot it ended with is given before it. A machine that acts for nobody is given none.

## Who it concerns

A page written in TypeScript against a generated surface: a listener that reads its argument without asking whether
there is one does not compile any more. A page in JavaScript whose instance acts for a person, and a host that serves a
`MachinePort` of its own.

## What to do

- In each listener, clear what is shown where the argument is `null`.
- A port of your own that never ends its machine changes nothing.
