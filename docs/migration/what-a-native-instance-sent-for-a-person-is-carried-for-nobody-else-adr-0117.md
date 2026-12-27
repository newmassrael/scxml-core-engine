# What a native instance sent for a person is carried for nobody else, ADR 0117

An instance on a native host that acts for people sent what waited on its side under the incarnation of whoever came
next: an event sent while the link was away, in an `outbound_buffer:` or at the client, was carried as the next person's,
and one sent before the first sign-in as the first person's. Now what waits belongs to whoever it was sent for. As
a person's time ends or another is confirmed, the machine's endpoint and the client let go of it, and the machine is
told: a request as `invokeChildLost`, any other envelope as `sendFailed` or, under a retry policy, `deliveryExhausted`,
and what an exchange may have carried as `outcomeUnknown`, as before. An interrupted link ends nothing.

The client tells the end of a person whom its host had leave, or whose client it stopped, as
`PersonEvent::Ended { by: EndedBy::Leave }`; until now it told nothing then.

## Who it concerns

A native host of `sce-rust-mesh` that runs an instance of an open machine for people (`HttpsClient::sign_in`, `prove` and
`leave`). An instance that acts for nobody, a page, and a machine that is no instance are as they were.

## What to do

- Hand every `LinkEvent` of the client to `sce_rust_mesh::https::deliver`, `LinkEvent::Person` among them, in the order
  they were told. An endpoint that is not told who acts sends for nobody, and the client refuses that for a person.
- A machine that has something to say before a person signs in says it once they have (`PersonEvent::SignedIn`), since
  what it sends for nobody is not theirs.
- A `match` on `EndedBy` has one more variant, and `Transport::transmit_attempt` of a transport of your own is given in
  `Sending::under` the incarnation of the person a dialing instance acts for.
