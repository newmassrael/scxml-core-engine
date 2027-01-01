# An HTTP exchange streams its body from a blob and its response into one, ADR 0150 D3

A machine puts, reads and releases a blob by three new operations, `sce-host-blob-put`, `sce-host-blob-read` and
`sce-host-blob-release`, and `sce-host-http-exchange` sends the blob `body_blob` names as its body and, where
`response_to_blob` is true, answers with a blob made of the response's. Both are served on Rust
(docs/SCE_HOST_FEATURES.md, sections 5 and 18).

## Who it concerns

- A document that runs `sce-host-http-exchange`. Its request record has two fields more, of which `response_to_blob` has
  no value by itself, and both of its records hold a reference to a blob, which a statechart under another data model than
  `sce-static` cannot import (`validation/blob-reference`).
- A program that implements `Transport` of the Rust reference host, or writes a `NamedBounds` with every field.
- A program that reads the requests an exchange keeps: a request holds one member more.

## What to do

- Add `<param name="response_to_blob" expr="false"/>` to each `sce-host-http-exchange`, and regenerate. A `body_blob` that
  is not written names nothing.
- Implement `Transport::exchange_streaming` in a transport whose host is given blobs. One that does not is asked as before,
  and an exchange that names a blob completes `unavailable`.
- Write `http_stream_body`, `blob_put` and `blob_read` in a `NamedBounds`, or `..NamedBounds::LIBRARY`.
- Call `ReferenceHost::set_blobs` with the blobs of the store the host's sessions are kept in and the most bytes one
  session may have. A host that is not serves no operation on blobs.
