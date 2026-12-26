# A machine of a server is placed on no microcontroller (ADR 0238 D1)

A machine named under a device's `servers:` whose `platform:` said `class: mcu` was generated for a target without a
general-purpose operating system, its collections kept in the machine itself, and then served by a program that needs
one. It is refused where the deployment is read (`mesh/deploy-invalid-server`).

## Who it concerns

A deployment that writes `platform: { class: mcu, ... }` on a machine a server serves. A machine no server serves is
placed as before, and one of a server that says no `platform:` is taken as before.

## What to do

Write `platform: { class: ap, os: linux }`, `os` the system the server runs on. The machine then keeps its collections on
the heap, so what one session holds no longer stands on the stack of the thread that runs it.
