# A generated machine enters the default child its document names in what its queues are sized by (ADR 0076)

What sizes a machine's queues and what counts the cost of its macrostep read a transition to a compound state as one
that can enter every state below it. They now read what the transition enters: the state its `<initial>` names, or its
first child, and so on down, and every region of a `<parallel>`. A `<history>` still stands for every state below its
parent, since its record can hold any of them. No size and no cost rises.

## Who it concerns

Whoever regenerates a machine whose document enters a compound state that has more than one child.

- In Rust, `INTERNAL_QUEUE_BOUND` and `SCHEDULER_BOUND`, the depths of the two queues and the comments above them can be
  smaller, and a bare-metal machine with them. A document refused because no depth or no capacity was proven may be
  generated.
- On every backend a macrostep can cost less, so a machine refused `obligation/cost-over-budget` may be generated, and
  what `sce-codegen formal costs` and the obligation manifest state of a machine can be less.

## What to do

Regenerate. A size a program states of a machine, in a test or in a linker script, can be lowered to what it now is. A
budget (`<sce:budget ticks="N"/>`) stays valid.
