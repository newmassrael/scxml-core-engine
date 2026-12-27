# A view carries a JSON object of no schema whole (ADR 0163, amendment of 2026-12-27)

## Who it concerns

An author of a view or of a machine that keeps records in a map; a Rust host of either; and a tool that writes the tables
`sce-codegen view eval` reads. No document accepted before is refused or generated otherwise.

## What to do

- A record that holds a `json_object[B, depth D, members K]`, or an `optional` of one, may be the value of a map, of a
  variable of a `sce-static` machine and of a table of a view alike, and a row of a view's result or of a nest.
- A view carries such an object whole and tests an optional one for `null`. To filter, order, group or join by what an
  object says, keep that value as a field of its own beside the object: a view reads no member of one and compares none,
  and refuses each such use as `generate/unsupported-feature`.
- Give the field of the result bounds each at least those of the field it is read from. A smaller one is
  `view/expression-may-fail`.
- Expect a changed row whenever any member of the object changed, whichever member you read. The same value in another
  spelling is no change.
- In the tables of `view eval`, write the object as a JSON string of its JSON text: `"extra": "{\"state\":\"open\"}"`.
