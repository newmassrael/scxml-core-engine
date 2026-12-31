# A Rust machine's internal queue holds what one microstep can enqueue (ADR 0076)

The proven depth of a machine's internal queue counted every `<raise>` and every other source of an internal event of
the document as if one microstep ran them all, and one `done.state` event for each `<parallel>`, whether or not it can
complete. It now counts the most that one microstep can: the transitions one event selects in the regions of a
`<parallel>` are summed, two states of one region are not, and a `<parallel>` raises its `done.state` event only where
each of its regions can reach a `<final>`. No depth rises.

## Who it concerns

Whoever regenerates a Rust machine whose document raises events in more than one place: `INTERNAL_QUEUE_BOUND`, the
depth of `InternalQueue` and the comment above it can be smaller, and a bare-metal machine with them. The most a
macrostep costs falls too, on every backend, so a machine that was refused `obligation/cost-over-budget` may be
generated, and what `sce-codegen formal costs` and the obligation manifest state of a machine can be less.

A host that calls `Engine::raise` itself puts events on the internal queue that no document accounts for. It was
outside the bound before, and has fewer spare slots now.

## What to do

Regenerate. A size a program states of a machine, in a test or in a linker script, can be lowered to what it now is. A
budget (`<sce:budget ticks="N"/>`) stays valid.
