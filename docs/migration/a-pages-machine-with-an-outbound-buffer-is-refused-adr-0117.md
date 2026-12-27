# A page's machine with an outbound buffer is refused, ADR 0117

A page's node takes no machine whose deployment has an `outbound_buffer:`. The page's start fails with `NodeRefused` of
the code `machine`, whose words name the machine and the section (`PageError::Buffered` of `sce_rust_mesh::page`). What
such a machine sent while the server was not reached waited in its router. The node's store accepts a send without a
network and keeps it until the server holds it, and that store is what `node.uncarried()` counts and `node.signOut()`
asks, so a send in the router was lost with the page and told by nobody.

## Who it concerns

A deployment whose open machine runs in a page and has an `outbound_buffer:`. A machine of a native host keeps the
section: its client has no store that would hold a send, and counts none.

## What to do

- Remove `outbound_buffer:` from the machine in deploy.yaml and generate its peer table again. A send while the server
  is not reached is then in the node's store, and is carried once it is reached.
- A host that matches on `PageError` has one more variant.
