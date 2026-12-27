# A machine is told that what it subscribed to for a person ended with them (ADR 0152 D6)

An instance on a native host that acts for people lost its subscriptions to a server's values when the time of the
person ended or another was confirmed, and its machine was not told: it went on showing the last value. It is told now
of each, as of any subscription that ended: `error.communication` with the reason `sendFailed`, whose
`transport_error` names the value.

## Who it concerns

A native host of `sce-rust-mesh` that runs an instance of an open machine for people and subscribes to values
(`event.subscribe.X`). An instance that acts for nobody, a page, and a server are as they were.

## What to do

- **Ask again for the next person** where the machine is to go on being told: send `event.subscribe.X` in the transition
  that takes this error, or when the machine learns that somebody signed in. One asked while nobody is signed in waits,
  and is served under the first person who signs in.
- **Hand on `LinkEvent::Unsubscribed`** as every other event of the client (`sce_rust_mesh::https::deliver`). A `match`
  that shows a person's end needs no new arm.
