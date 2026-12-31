# An open machine is bound by one machine of a store (ADR 0113, D4, amended 2026-12-31)

A deployment that has two machines kept in one store bind one open machine (`instances: open`) over `https` is refused
when it is read, with `mesh/deploy-invalid-server` on the second of the two. It was generated before, and did not work:
a store keeps an instance as one member, so its join at the address of one machine ended the incarnation it held at the
other's, and each fenced it (`412`) from the other in turn.

Two served machines are kept in one store when one server serves both, when one follows the other's journal
(`follows:`), and when they are bound to each other over the store (`transport: store`).

## Who it concerns

A deployment with `servers:` in which two machines bind the same open machine. One whose open machine is bound by one
machine, or by machines of servers nothing joins, is read as before.

## What to do

Bind the open machine to one of the two, take the other's binding of it and the instance's binding to the other out,
and let the one the instances join send to the other over the store. Where the two need nothing of each other, serve
them by two servers and give each a store of its own.

Two servers whose configurations name one file, though the deployment gives them no reason to meet, are not refused and
fail as before: give each a file of its own. So does a host written by hand that keeps the members of two pools in one
store.
