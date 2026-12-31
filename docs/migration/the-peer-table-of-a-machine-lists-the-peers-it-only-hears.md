# The peer table of a machine lists the peers it only hears

A binding over `https`, `wss` or `zenoh_inbox` puts its peer in the machine's generated peer table whether or not the
document sends that peer anything, as one over `store` or `http_api` did. A machine that only took a client's events in,
or whose host answers its requests for pages (`readable:`), had no entry for it: its server opened no address for the
binding, and its router took nothing in from it.

## Who it concerns

An author of a deployment with a binding of one of those transports that the machine's document sends nothing over.

## What to do

- Regenerate. The table has one entry more for each such binding, and a machine that had no peer table for want of a
  peer now has one.
- The binding's fields are now read, so one that is wrong is refused where it was passed over.
- A machine generated for a language whose Mesh core does not carry the transport is refused, as one that sends over it
  is. Take the binding out of the deployment, or generate the machine for a core that carries it.
