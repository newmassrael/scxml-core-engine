# A budget of limits is taken where only the build's limits leave a macrostep with no length (ADR 0169, D2 item 5)

A budget declared over a macrostep with no length was refused at every build (`obligation/budget-over-unbounded-cost`).
It is now taken where it is a term of limits and the build's limits alone let the internal queue hold more than a queue
counts (65535 events). Nothing is judged at that build. A build of lower limits, whose queue counts, is held to it.

The cost listing (`sce-codegen --error-format=json formal costs`) has a member more in each macrostep, `unjudged`: null
where the macrostep has a cost, and else the budgets that are not judged, why, and whether a build of lower limits is
held to the declared one.

## Who it concerns

- The author of a statechart whose internal events are as many as a limit says, and who left its budget out for the
  limits it is not judged at.
- A reader of the listing that refuses a member it does not know.

## What to do

- Declare the budget as a term of the limits the cost reads, `<sce:budget ticks="rows=70000 * 100 + 1000"/>`, and
  read the listing at the limits you build with: a line that says `not judged at this build` is no verdict.
- Read `unjudged` before `cost`: a macrostep with no cost was not found cheap.
