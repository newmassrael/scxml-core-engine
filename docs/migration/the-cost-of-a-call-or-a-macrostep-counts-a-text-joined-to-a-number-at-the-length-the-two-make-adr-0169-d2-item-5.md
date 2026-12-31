# The cost of a call or a macrostep counts a text joined to a number at the length the two make (ADR 0169, D2 item 5)

What a call of an algorithm and a macrostep of a statechart cost at most counted `text + number` as the sum of two
numbers: one tick, and no length for what it makes. It is a text, written a byte a tick, so the cost was below the work.
It is now counted as the join of the text and of the number's decimal text, 20 bytes at most, and what it makes is as
long as the two where it is joined on, compared, appended or logged. The length was also lost of the text a `??` gives,
read as its default's alone, and of the one `nfc`, `nfkc`, `regexp` and `member` answer. Each is counted now.

What a host helper or a document of another kind answers is not read, and neither is what an event is known by
(`_event.origin`) or a variable whose declaration writes no `sce:type`. A sum with one may be a text of any length, and
has no cost with a value, where a sum of it and a number was one tick.

## Who it concerns

A consumer with a document that does one of these. Its cost is higher than it was, or has a value where the text of a
`<log>` had none, and a document whose cost now passes its budget is refused (`obligation/cost-over-budget`), as is a
`<sce:budget>` over a cost that has no value (`obligation/budget-over-unbounded-cost`). What a document does and what is
generated of it do not change.

## What to do

- Refused with `obligation/cost-over-budget`: the message has the term and its value at the build. Take the join out of
  the loop that makes the cost, bound the text it joins, or declare what the work needs: `<sce:budget ticks="..."/>`, as
  a term of the limits the cost reads.
- Refused with `obligation/budget-over-unbounded-cost`: the message names the length that has no bound. Store the value
  in a variable of a bounded type and join that.
