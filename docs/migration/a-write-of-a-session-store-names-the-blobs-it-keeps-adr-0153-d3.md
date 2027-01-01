# A write of a session store names the blobs it keeps, ADR 0153 D3

`Fact`, `Append` and `Enqueue` gain `blobs`, the addresses of the blobs their bytes name, and `Write` gains `blobs`, the
grants the write gives and ends. What a store keeps of a write holds each blob it names until it deletes it. A write
that names a blob the store keeps none of is refused whole, as `Conflict::Collected`. `ValueStore::held` is gone, since
a changelog's row holds its blobs by grants like any other, and `BlobStore` gains `blob_grants_of`. `GrantChange` gains
`Lease`, which moves the end of a client's grant and leaves who it was given for.

## Who it concerns

A program that calls a session store itself or has one of its own. A server generated from a deployment meets none of it.

## What to do

- Give `blobs: &[]` in every `Fact`, `Append` and `Enqueue` written out in full, and in a `Write` that is not made from
  `Write::put` or `Write::delete`.
- Answer `Conflict::Collected` where a `Conflict` is matched: nothing of the write was kept, and another try of the same
  write is refused alike.
- A store of your own that keeps no blob fails a write that names one with `NoBlobs`; one that keeps them is held to the
  histories `blob_conformance` gained. Its rows answer their blobs in the order of the addresses, each once, and
  `MembershipStore::end_expired` ends the grants a client of each removed member's name has.
