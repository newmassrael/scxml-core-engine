# A page reads what it signs a person in with from the server, ADR 0116

`GET <base_path>/sce-mesh/login/<machine>` of a server that keeps the people behind the instances of the open machine
`<machine>` answers a JSON object of `authorization_endpoint` and `parameters`, with no credential and no secret
(SCE_MESH.md section 22.4). The port of proofs gives it: `IdentityProof::sign_in`, which answers none unless a port
implements it, and then the path is `404` as before.

## Who it concerns

A page that signs a person in; a program with a port of proofs of its own.

## What to do

- A page: add the text of the offer's challenge as `nonce`, with `state` and `code_challenge`, to `parameters`, and send
  the person to `authorization_endpoint`.
- A port of your own: implement `sign_in` if its pages are to read it there. Nothing is asked of one that does not.
