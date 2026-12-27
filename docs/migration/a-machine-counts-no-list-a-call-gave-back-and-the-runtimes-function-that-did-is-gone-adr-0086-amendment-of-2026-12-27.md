# A machine counts no list a call gave back, and the runtime's function that did is gone (ADR 0086, amendment of 2026-12-27)

A `datamodel="sce-static"` machine that assigned a variable the list an imported algorithm returned counted the list
against the variable's bound. The algorithm's own append refuses to pass the bound of its return on every backend, and
a return whose bound is above the variable's is refused where the document is built, so the count never refused one.
Generated machines no longer make it, and the functions they made it with leave the forge runtimes: Go
`algorithm.Within`, Kotlin `SceChecked.within`, Swift `Checked.within` and C `sce_forge_algorithm_held_within`.

## Who it concerns

It concerns whoever holds Go, Kotlin, Swift or C11 code generated before this from a statechart that assigns an
algorithm's list to a variable, and whoever calls one of the four functions by hand. What a machine does is the same.

## What to do

Regenerate the machines with the runtime they are built against. Code generated before names a function the runtime no
longer has, and does not compile. A call of your own compares the length of the list with the bound itself.
