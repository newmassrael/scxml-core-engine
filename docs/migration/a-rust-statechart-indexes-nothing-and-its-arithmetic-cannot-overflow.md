# A Rust statechart indexes nothing and its arithmetic cannot overflow

The Rust printed for a statechart compiles under `clippy::indexing_slicing` and `clippy::arithmetic_side_effects`
denied. A compiled machine of a document with a `<parallel>` or a `<history>` read the state table by index and
built a mask with `1 << n` and `- 1`; a machine that invokes counted its starts with `+= 1` and a place in its queue
with `- 1`. No behaviour changes.

## Who it concerns

A consumer that denies either lint on the crate that holds its generated Rust statecharts. Others see only that the
generated text changed.

## What to do

Regenerate. An `allow` of either lint placed over a generated statechart to get it through can be removed.
