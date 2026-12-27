# A view read by pages is generated on Rust (ADR 0194, step 5)

A view that declares a `<sce:page>` was planned and read by `sce-codegen view eval`, and refused on Rust. Its unit is now
written: a circuit that keeps every row of the view in its order and reads one page of it by a seek.

The feature is not complete with this entry alone: a state machine refuses a view with parameters, so one is of use
only to a host that keeps the generated circuit itself and gives it every change of its tables. The entry of ADR 0194,
D6, lifts that.

## Who it concerns

A Rust host that keeps the circuit of a view itself. A view with no `<sce:page>` is generated as before. Every other
backend refuses a view as it did.

## What to do

- Read a page by `page` of the view's circuit: `circuit.page(&params, after.as_ref(), limit, &mut work)`, with the
  viewer's atom first where the view has a viewer. It changes nothing, and adds the rows it read to `work`, a
  `ViewWork`. `params` is the generated `<View>Params`, a field for each `<sce:param>`, and is not a parameter of the
  method where the view declares none. The answer is the record the document's `<sce:page>` names: `rows`, `total` and
  `next`. Give its `next` as `after` to read the page after it.
- Never expect more rows than the bound of the view's result, whatever `limit` is. A `limit` of 0 reads the count alone.
- A view with parameters has no `value` and no `<View>Value`: it has a page for each value of its parameters. The methods
  of its tables return the change of its rows of every value. A view read by pages without parameters keeps both, and its
  value is its first page.
- A state machine may hold a view read by pages that declares no parameter. One that declares a parameter is refused as
  `generate/unsupported-feature`, by its name.
