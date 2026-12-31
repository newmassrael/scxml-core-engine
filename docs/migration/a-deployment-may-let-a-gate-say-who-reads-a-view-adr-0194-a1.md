# A deployment may let a gate say who reads a view (ADR 0194, A1)

A view with a viewer may be listed `readable:` for those a machine in front of the server asks for: it judged their
credentials itself, and its word is taken of a user, a license, a role, or of nobody it knows.

## Who it concerns

An author of a deployment whose readers are no instances the server meets, and a Rust host that reads a machine's peer
table.

## What to do

- Write `viewer: quoted` in place of `viewer: principal`, and `by: [<machine>, ...]`, the open machines whose word is
  taken. Each binding needs `authenticator: key` with `sign:`, and `verify:` on the machine's own; it needs no
  `receipt: durable` and no identity provider for this.
- Write `kinds:` with the issuer of each kind the view names, or `single` for a kind of one principal, whom the relation
  tuples name `0`. For a view `of="person"` write `kinds: { person: <issuer> }`.
- The gate's host says for whom each request is asked: "A gate may ask a read for whom it quotes".
- `sce_rust_mesh::peers::ReadAs` has one variant more, `Quoted`.
- A refusal of a person's proof reads otherwise where the binding is under another authenticator than `key` or names no
  `sign:`; its code is as it was.
