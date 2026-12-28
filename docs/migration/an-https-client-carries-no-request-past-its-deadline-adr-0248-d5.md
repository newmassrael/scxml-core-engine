# An HTTPS client carries no request past its deadline, ADR 0248 D5

A request whose server kept its exchange waiting was carried again after its deadline too, although its machine had been
told `deadlineExceeded` and nobody waited for the answer. The client of the `https` binding, in Rust, in C++ and in a
page, reads its clock before an exchange that would carry a request with a deadline and carries none that is past it.
Each is told by a new event, `LinkEvent::Expired(peer, envelope)`, and by `{ tell: "expired", peer, envelope }` in a
page, whose store lets the request go. The machine is answered as before, with `deadlineExceeded` and once.

A shell of the module `sce_rust_mesh::https::browser` is asked to `draw` before an exchange of the lane `send` that is
neither signed nor verified as well, where a request with a deadline waits.

## Who it concerns

A program that matches `LinkEvent` with every variant named, or that applies the events of a link without
`sce_rust_mesh::link::deliver`. A page that shows what became of the requests it accepted. A client whose clock is wrong
by more than the deadline of its requests: it now sends them not at all where its clock is ahead of the moment they were
given.

## What to do

- **A match over `LinkEvent`**: add an arm for `Expired`. A host with an `Endpoint` calls `Endpoint::peer_expired`,
  as `deliver` does; one with a `Router` applies what `Router::expired` answers. One that keeps the requests itself
  lets go of this one.
- **A page** that keeps a request until it is carried or refused lets go of it at `expired` too.
