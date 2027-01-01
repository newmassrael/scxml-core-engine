# A map's type may name the sorted lookup, a binary search of its keys (ADR 0263)

`map<K, V, lookup:sorted>[B]` and `set<K, lookup:sorted>[B]` are found by a binary search of the keys, and their cost
is charged by the halvings of the entries and not by each entry.

## Who it concerns

A consumer whose `has` and `m[k]` over a large map are past the cost budget and declares a `sce:budget` for it. A
document that names no lookup generates, costs and behaves as it did.
## What to do

Nothing unless you want it. To use it, write `lookup:sorted` in the type, after `order:<alias>` where there is one,
regenerate, and remove the budget that stood for the scan. It is lowered for Rust and the Interpreter; every other
lane refuses such a document by name.
