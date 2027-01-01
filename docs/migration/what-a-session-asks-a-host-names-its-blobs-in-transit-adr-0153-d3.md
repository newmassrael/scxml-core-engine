# What a session asks a host names its blobs in transit, ADR 0153 D3

A reference to a blob in a `<param>` of an `<invoke>` a host runs passes the door a `<send>`'s does: a blob the session
holds reaches the host in transit, its handle empty and its size and digest the store's, and a session that names one it
does not hold is told `error.execution`, with nothing started. What the host completes the invocation with may name a
blob in transit too, which the session takes in as it takes one of an event. `HostInvokeRequest::blobs` says what the
host may ask of the session's blobs.

## Who it concerns

- A host that implements `BlobDoor` itself.
- A host that builds a `HostInvokeRequest` or a `BlobPlaces` itself with every field written.

A host whose sessions a `Pool` keeps has the new door with the pool.

## What to do

- Implement `BlobDoor::brought`, `BlobDoor::usage` and `BlobDoor::release`. `brought` is to let the next `take` of the
  session answer a handle; a door of no host that makes blobs answers `false` from `release`.
- Write `blobs: None` in a `HostInvokeRequest`, or `..HostInvokeRequest::default()`, and `requests: &[]` in a
  `BlobPlaces`. Regenerate the Rust machines that run a host `<invoke>`.
