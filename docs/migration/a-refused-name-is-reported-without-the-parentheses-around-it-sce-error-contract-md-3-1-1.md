# A refused name is reported without the parentheses around it (SCE_ERROR_CONTRACT.md 3.1.1)

An `expression/*` record that refuses a name written in parentheses gave the parentheses with it: `(unheard)` where
an expression of a forge document writes `(unheard) > 1`. It gives `unheard` now, and its column is the one the name
begins at. A record that refuses a value still gives the operand as it is written, its parentheses with it.

## Who it concerns

It concerns a tool that reads `actual` and `location.col` of an `expression/*` record, where a document writes
parentheses around a name nothing declares, a member nothing carries, the name of a function, or a read of a value
nothing proves present.

## What to do

Nothing, for a tool that replaces `actual` by a candidate of `fix`: the parentheses stay where the author wrote them.
A tool that took the parentheses off the value itself leaves that out. The `id` of a record is what it was, since
`actual` as written is no part of it.
