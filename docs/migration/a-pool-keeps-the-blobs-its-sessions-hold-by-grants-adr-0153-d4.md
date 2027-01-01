# A pool keeps the blobs its sessions hold by grants, ADR 0153 D4

A session of `sce_rust_mesh::pool::Pool` may hold references to blobs. The store holds a grant for each one its state
reaches, given and ended by the write that keeps the state, and a machine whose sessions may hold one is pooled only over
a store that keeps blobs: `StorePart` gains `Blobs`, and `KeptIn` gains `blobs(handles)`.

## Who it concerns

- A server written by hand whose machine holds a `BlobRef`, or that matches `StorePart` or `PoolError`. A generated server
  is generated anew; one whose machine holds a `BlobRef` needs a key-encryption key, in whose key ring it keeps the key
  the handles of its blobs are made under.
- A deployment that binds a machine which holds a `BlobRef` to a client over `https`, and a peer table written by hand that
  holds a `PeerLink::HttpsAccept`.
- A program that builds a `JournalEntry` of `sce_rust_runtime` itself, or calls `saved_state::blobs_reached`.
- A program that asks `sce_rust_crypto::blobs::HandleKey` for a handle.

## What to do

- Name the part where the pool is made: `.blobs(Arc::new(handle_key))` on `PoolStores::of(store)`, the key read by
  `HandleKey::from_keyring`. A store that keeps no blob implements `BlobStore` or serves no such machine.
- Call `Pool::sweep_blobs` on the schedule `Pool::let_rows_go` is called on, again while it answers that there is more.
- `StorePart::needed_by` takes the places the machine holds references at beside its table: `P::BLOBS` of the generated
  policy, or `&BlobPlaces::NONE`.
- A `SessionFactory` written by hand for a machine that holds references answers `blobs()` with the same places.
- Write `blobs: { grant_ms: <ms>, blob_timeout_ms: <ms>, blob_streams: <n> }` on the accepting side of each `https`
  binding of such a machine: how long a client's grant of a blob stands unless the client names it again, how long one
  upload or download may take, and how many are carried at once. Where the machine takes an event that holds a `BlobRef`,
  write `uploads: { client_blobs: <n>, client_blob_bytes: <bytes>, new_blobs: { interval_ms: <ms>, burst: <n> } }` in it
  too. None has a default, and each is refused where it would say nothing.
- A server written by hand gives its `HttpsServer` the store and the key: `server.keep_blobs(store, &handle_key, &machine)`,
  once, before it serves. Without it the blob routes of SCE_MESH.md section 22.10 are not there.
- Give `blobs: None` in a `PeerLink::HttpsAccept` written by hand, or `Some(ClientBlobs { .. })` with the same fields.
- Match `PoolError::BlobCollected` as `Fenced` is matched: the session's write was not made and it is restored.
- A server written by hand that reads `PublishedValues::store` itself asks `PublishedValues::blobs_of` of a value, and
  where it answers hands a subscriber what `RowBlobs::told` makes of each row: a row is kept with its references in
  transit, which name no blob to anybody. `None` is a row that was replaced since it was read: read the value again.
- Give `blobs: Vec::new()` in a `JournalEntry` written out in full. `blobs_reached` hands each reference as a `BlobName`: by
  its handle, or in transit.
- Import `sce_rust_session_store::blob::BlobHandles`, which `HandleKey::handle` is now a method of.
