# A view parameter may state who may name a value of it (ADR 0194, A4)

A parameter of a view may hold `<sce:visible relations="…" relation="…"/>`: a viewer that does not stand in the relation
to the value a read supplies is shown no row, a `total` of 0 and no `next`, as of a value nothing is of.

## Who it concerns

An author of a view read by pages in which the reader chooses what it reads in (an environment, a tenant, a project),
where not every viewer may choose each. A parameter without it means what it meant.

## What to do

- Write the element within the `<sce:param>`, and import the document of relations it names. The object of the relation is
  the value itself, so the parameter is of the type of a tuple's object, and the element takes neither `object` nor `at`.
- Feed the tuples of that document to the circuit as those of any other it reads: it has the same method,
  `<alias>_tuples`, whether or not a table is filtered by it.
- Leave the check of the value out of the host: a client may state any, and the read answers it.
- Rust is the lane, and `sce-codegen view eval` answers it as well.
- A host that builds `sce_view_reference::plan::Parameter` by hand gives it `visible`, `None` for what it meant before.
