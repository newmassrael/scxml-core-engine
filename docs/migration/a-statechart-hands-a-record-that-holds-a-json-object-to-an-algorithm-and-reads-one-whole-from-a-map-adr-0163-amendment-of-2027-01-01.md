# A statechart hands a record that holds a JSON object to an algorithm, and reads one whole from a map (ADR 0163 amendment of 2027-01-01)

On Rust, a record whose schema has a field of `json_object`, present or `optional`, is now read whole out of a
`map<K, record:R>[B]` by `<assign location="entry" expr="entries[key]"/>`, and is a parameter of an algorithm, of the
record or of a list of it. The algorithm carries the object and reads none of it.

## Who it concerns

A document that was refused for such a record and is now accepted. No document that was accepted changes what it
generates. The other backends still refuse the document by name.

## What to do

Nothing is required. A document that split such a record into one of entries and an object beside it, to get past the
refusals, may hold the record whole.
