# An HTTP exchange sends a record as a multipart form, ADR 0150 D4

An `sce-host-http-exchange` that names an imported event schema, `sce:form="Upload"`, sends a record of it as a
`multipart/form-data` body: each field is one part, and a field that is a reference to a blob, or a list of them, is a
file streamed from the store (docs/SCE_HOST_FEATURES.md, section 5; docs/SCE_ACCEPTED_SUBSET.md, section 2.15). It is
served on Rust, as the exchange is.

## Who it concerns

- A document that wants a form sent. One that sends none changes nothing: the build writes both new fields of the
  request, `form` and `form_parts`, empty.
- A program that writes the library's record `http_exchange_request` itself, as the data of an event or the request of
  `ReferenceHost::exchange_for`. The record has two fields more, which an event gives as empty texts; a request handed to
  the host may leave them out.
- A program that writes a `NamedBounds` of the Rust reference host with every field.

## What to do

- Write `sce:form` on the invoke and `<param name="form" expr="…"/>` beside its other fields, with `body` empty, no
  `body_blob` and no `Content-Type` among its headers.
- Declare a file of the form `optional<record:BlobRef>` or a list, and a decimal `optional`, so that the machine can
  hold the record from its start. A field that is absent is no part.
- Write `http_form` in a `NamedBounds`, or `..NamedBounds::LIBRARY`.
