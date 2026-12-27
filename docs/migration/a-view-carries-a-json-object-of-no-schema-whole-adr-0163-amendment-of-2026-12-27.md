# A view carries a JSON object of no schema whole (ADR 0163, amendment of 2026-12-27)

## Who it concerns

An author of a view or of a machine that keeps records in a map; a Rust host of either; and a tool that writes the tables
`sce-codegen view eval` reads. No document accepted before is refused or generated otherwise.

## What to do

- A record that holds a `json_object[B, depth D, members K]`, or an `optional` of one, may be the value of a map, of a
  variable of a `sce-static` machine and of a table of a view alike, and a row of a view's result or of a nest.
- Put such a record into the map of a Rust machine from the event that brings it: `expr="_event.data"` where the event's
  schema is the record's own, whatever its fields hold. A payload that held a list or a JSON object was refused there.
- Hold a view of such a map in the machine that keeps it, as a view of any other: a Rust machine gives the view's circuit
  each entry in the type the row's unit declares, and its host builds with the generated units of those rows beside it.
- A view carries such an object whole and tests an optional one for `null`. To filter, order, group or join by what an
  object says, keep that value as a field of its own beside the object: a view reads no member of one and compares none,
  and refuses each such use as `generate/unsupported-feature`.
- Give the field of the result bounds each at least those of the field it is read from. A smaller one is
  `view/expression-may-fail`.
- Expect a changed row whenever any member of the object changed, whichever member you read. The same value in another
  spelling is no change.
- In the tables of `view eval`, write the object as a JSON string of its JSON text: `"extra": "{\"state\":\"open\"}"`.
