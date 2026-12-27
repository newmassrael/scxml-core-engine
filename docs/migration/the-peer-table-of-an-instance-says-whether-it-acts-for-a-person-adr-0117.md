# The peer table of an instance says whether it acts for a person, ADR 0117

`PeerLink::HttpsDial` of a Rust peer table has a field `person: Option<PersonProof>`, which is
`members.person.proof` of the machine, and `None` for one whose instances act for nobody. `ClientSettings::from_peer`
gives it to the client, which then joins as the deployment asks: where a proof is required, only once its host calls
`sign_in` and `prove`. A page's machine is refused under settings of its node that ask for people otherwise than its
deployment, except that a page may ask for a person where one may act for nobody.

`PersonProof` is now of `sce_rust_mesh::peers`; `sce_rust_mesh::https::principal` goes on naming it. The report of a
server that requires a proof says which clients bring one.

## Who it concerns

A program with a peer table written by hand, and a Rust client or a page of a machine whose deployment writes
`members.person`.

## What to do

- Generate the peer tables anew. In one written by hand, state `person: None`, or the deployment's word.
- Where a proof is required: have the host of a Rust client sign a person in, and write `person: "required"` into the
  settings of a page's node.
