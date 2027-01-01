# A session store may keep blobs by their chunks, ADR 0153 D2

`sce_rust_session_store::BlobStore` is a contract of its own for bytes of at most a gibibyte, kept a chunk at a time and
collected once no grant names them. `MemoryStore`, `SqliteStore` and `Sealed` over either implement it, and
`sce_rust_crypto::blobs` streams bytes into one and out of it, checked. The SQLite store is of layout 30, which
a build before it refuses. No generated machine and no host of SCE keeps a blob yet.

## Who it concerns

A program that opens a `SqliteStore` file with builds of two versions.

## What to do

- Before the update, see that nothing needs the build before it: it refuses the file once this one opened it.
- Run `Sealed::reseal_blobs` with the other re-seal passes after a rotation of the sealing key, once a store keeps blobs.
- Nothing else. A store of your own need not implement `BlobStore`; one that does is held to `blob_conformance`.
