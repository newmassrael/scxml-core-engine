# A reference to a blob is a standard record whose bound has a name (ADR 0153)

A statechart or an event schema may import `sce:std/host/blob_ref.scxml`, the reference to a file whose bytes never enter
the machine. Each field and each variable whose type names it states the most bytes the blob may hold,
`sce:max-size="name=N"` (`docs/SCE_HOST_FEATURES.md` section 18).

## Who it concerns

- A document that imports the record: none did before, since the library did not hold it.
- A Rust program that reads `GenerateError::CodegenStandardHostTypeNotServed` by its fields.

No other document is refused that was accepted, and no generated file changes.

A generated Rust machine whose types reach the record says where (`StatePolicy::BLOBS`, empty by default, which a policy
written by hand may leave out), and `sce_rust_runtime::saved_state::blobs_reached` lists by it what a saved state holds.

A host that gives each session its own handles opens a door to the machine before it runs,
`Engine::open_blob_door` with a `BlobDoor`: a reference leaves a session as the blob it names, in transit, and is the
receiving session's own handle when that one takes the event. Under no door, as before, a reference crosses as it is
written.

## What to do

- Write a bound and its name beside every field and variable of the type, and generate the document for Rust: any other
  lane refuses it with `codegen/standard-host-type-not-served`.
- Send a reference to a client over `https` or to a machine of the same store. A `<send>` of one over another transport,
  or from a machine with `sessions:` to a server it dials, is refused as `validation/blob-reference`.
- Read the field `what` of `CodegenStandardHostTypeNotServed`, a `NotServed`: `Operation { invoke_id, invoke_type }`,
  which the variant held itself before, or `Record { alias, document }`.
