# A generated server keeps the blobs its host makes, ADR 0150 D2

The reference host of a generated server serves the operations on blobs and streams exchanges from one and into one, over
the store the server keeps its sessions in. `servers.<name>.blob_bytes` of deploy.yaml says how many bytes the blobs of one
session may have together (docs/SCE_SERVER_DEPLOY.md, section 2.6).

## Who it concerns

- A deployment whose server runs a machine that starts `sce-host-blob-put`, or a `sce-host-http-exchange` whose
  `response_to_blob` is not the word `false`.
- A program that writes a `Declaration` of `sce_rust_server` by hand.

## What to do

- Write `blob_bytes` in the server's entry. It has no default: a server without it is refused
  (`mesh/deploy-invalid-server`), and so is one that writes it and whose machines make no blob.
- Write `<param name="response_to_blob" expr="false"/>` in an exchange that keeps its response as a text: a place of the
  machine in its stead may be true.
- Add `blob_bytes: None` to such a `Declaration`, or the number.
