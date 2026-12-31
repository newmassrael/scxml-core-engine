# The cost of a macrostep counts the work of a lift (ADR 0169, D2 item 5)

What a macrostep costs at most had no value in a machine that lifts a text (`<sce:lift>`), by the JSON of a schema or by
a text codec. A lift now costs a tick for each byte its text can have, and the stores of what it writes and of the
refusal it keeps.

## Who it concerns

A consumer with a machine that lifts a text and whose every other part has a cost. Its macrostep may have a value for
the first time, and is then held to its budget: the default, 2^26 ticks, where its document declares none. What the
machine does and what is generated of it do not change.

A deployment that serves `sce:std/scim/provider.scxml`: a request of it is judged for the first time. The document
declares its budget as a term of its limits, 684832284928 ticks at the numbers it is written with, which holds at every
number a build gives them, up to a cost past 2^64 - 1, which no budget allows. Where the deployment declares a budget of
a reaction for that machine, it is judged too.

## What to do

Where a machine is refused with `obligation/cost-over-budget`, the message has the term and its value at the build.
Lower the bound the term names, or declare what the work needs on the root: `<sce:budget ticks="..."/>`, as a term of
the limits the cost reads. A budget of a reaction the endpoint for provisioning is past is met by lower limits:
`http_body_nodes`, `json_text` and `scim_values` are the three the largest term multiplies.
