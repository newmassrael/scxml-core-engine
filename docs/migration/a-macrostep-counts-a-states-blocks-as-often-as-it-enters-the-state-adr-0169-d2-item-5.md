# A macrostep counts a state's blocks as often as it enters the state (ADR 0169, D2 item 5)

What a macrostep costs at most counted every entry and exit block of the machine in each of its microsteps. A state one
macrostep cannot come back to is now counted once, and a microstep is counted with the blocks of the states it can enter
or exit. The cost of a macrostep is lower or the same, never higher, so no machine is refused for it that was not.

The cost listing (`sce-codegen --error-format=json formal costs`) has a member more in each macrostep, `later_once`:
what the microsteps after the first run at most once between them. A macrostep costs at most
`first_microstep + later_once + (L - 1) x later_microstep`.

## Who it concerns

- The author of a machine that passes through several states in one macrostep and declares a large budget for it.
- A reader of the listing that refuses a member it does not know, or that adds the parts up itself.

## What to do

- Read the listing again, and lower a budget that is now far above the cost.
- Add `later_once` where you add `first_microstep` and the later microsteps up.
