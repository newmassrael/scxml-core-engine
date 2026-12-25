# A change a session pulls may hold a JSON object of no schema (ADR 0163, amendment of 2026-12-25)

## Who it concerns

Rust alone: an author whose seam pulls changes that hold a JSON object of
no schema, the host that writes the body of such a pull, and a host of a seam that names a record whose one text or byte
string may be absent.

## What to do

- The record of a change of the page of a seam's operation that pulls (docs/SCE_SEAMS.md section 3.8) may hold a field of
  `json_object[B, depth D, members K]` or an `optional` of one. The body makes the value by
  `sce_rust_runtime::json_object::read` of the source's text and has no other way to make one. A text it refuses is no
  change: the body answers `malformed` with an empty page, as for any change that is no value of its schema.
- The seam's Rust unit names the payload of such a record in `sce_forge_runtime::portable::Heap` and not `Inline`, so the
  crate that holds the unit takes `sce-forge-runtime` with its feature `alloc`. Every other record keeps `Inline`.
- A change that states no version is told apart by its value: an item pulled again with `1.0` where `1` stood, or its
  members in another order, is the entry the stream holds, and one value changed inside the object is a new entry.
- The Rust unit of a seam that names a record whose one text or byte string may be absent names the payload's storage,
  as it does for a record of a text. The unit did not compile before.
