# The cost of a macrostep or a call reads a union, a present record and a limit (ADR 0169, D2 item 5)

What a macrostep of a statechart and a call of an algorithm cost at most had no value where they walked a text of a
union, of the present value of an optional record (`pick.value.name`) or of the person an event was said for
(`_x.principal.value.subject`), or added to a limit of the build (`_x.limits.<name>`). Each is read now, at the type its
document states: a field two cases of a union have is the longer of the two. A union stored whole costs its tag and the
fields of the case that holds the most, where it cost one tick.

## Who it concerns

A consumer with a document that reads one of these. Its cost may have a value for the first time, or a higher one, and
is then held to its budget: the default of a call (2^24 ticks) or of a macrostep (2^26), where the document declares
none. What a document does and what is generated of it do not change.

## What to do

Where a document is refused with `obligation/cost-over-budget`, the message has the term and its value at the build.
Lower the bound the term names, take work out of the loop that multiplies it, or declare what the work needs:
`<sce:budget ticks="..."/>`, as a term of the limits the cost reads.
