# A host reads a view by pages from a Rust machine (ADR 0194, D6)

A `sce-static` machine may hold a view that declares parameters, and its observer answers a page of any view read by
pages. Before, a machine refused a view with a parameter by name, and its observer gave the first page of a view with a
viewer and no other.

## Who it concerns

A Rust host of a machine that holds a view with a `<sce:page>`. Every other machine is generated as before.

## What to do

- Read a page by `engine.view_<name>(&params, after.as_ref(), limit)` of `<Machine>Observe`, and by
  `engine.view_<name>(&hold, &params, after.as_ref(), limit)` where the view has a viewer, held by `hold_<name>` as
  before. `params` is the `<View>Params` of the view's unit and is left out where the view declares none.
- **A view read by pages with a viewer and no parameter changes its signature**: `view_<name>(&hold)` becomes
  `view_<name>(&hold, None, limit)`, and answers the record its `<sce:page>` names in place of `<View>Value`.
- Read no variable that holds a view with parameters: it has a value for each of theirs, so it is in neither the
  snapshot nor a saved state, and an expression that reads it is refused as `generate/unsupported-feature`.
- A document reads no page yet, and a deployment does not answer a request with one: the host does, by the methods
  above. The formal model holds such a view as its pages, so a statement of what a
  viewer reads (`<sce:noninterference view>`) compares every page of it.
