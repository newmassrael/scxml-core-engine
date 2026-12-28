# The SCIM endpoint keeps the saved shape it had (ADR 0238, step 8)

"The algorithm that holds a SCIM value once answers places" gave `sce:std/scim/provider.scxml` a variable more. Every
variable is part of the shape a saved state is held to, so a build with it refuses the accounts and groups a build
before it saved. The endpoint does without the variable now and its shape is what it was. To that end
`sce:std/scim/scim_distinct.scxml` answers whether the element that begins at a place stays, and
`sce:std/scim/scim_kept.scxml` is gone. What either algorithm of the endpoint may cost is a term of `scim_values` and
`json_text` now, so a deployment moves both as it needs.

## Who it concerns

A deployment that serves `sce:std/scim/provider.scxml`, and a document of your own that imports
`sce:std/scim/scim_distinct.scxml` or `sce:std/scim/scim_kept.scxml`.

## What to do

- **An endpoint whose store was begun before the variable came**: nothing. It is restored with all it holds.
- **An endpoint whose store was begun by a build that has the variable** is not restored by this one: its requests are
  answered as an internal error, and what it saved is left as it is (docs/SCE_SERVER_DEPLOY.md, section 4.2). Begin on
  an empty store and a new stream, and have the client write everything anew (section 2.8). The library declares no
  `<sce:migration>` for it: the steps of one end at one shape, bounds and all, and the bounds of this endpoint are each
  deployment's own, so a build with a limits file would be refused. Only Rust and C++ apply a migration at all.
- **A document of your own** calls `Distinct(values, at)` where an element begins, a `bool`, and numbers the elements
  that stay itself, as the state `settling` of the endpoint does.
