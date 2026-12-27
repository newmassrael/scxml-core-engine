# A cursor reads a ZInt held in place where its caller names it (ADR 0140, amendment of 2026-12-28)

`SceCursor` of the Rust runtime gains `read_vle_u64_inline`. Nothing that was there changes, and no generated body calls
it.

## Who it concerns

A consumer of the Rust backend whose own code reads a ZInt by `SceCursor::read_vle_u64` on a path it runs for every
frame, without a frame reader.

## What to do

Nothing is asked. To spare the call for a ZInt of one or two bytes, name `read_vle_u64_inline` there: the value, the
refusal and where the cursor stands after it are those of `read_vle_u64`. Each place that names it holds the short
answer once more, so a place off the hot path is better left with the call.
