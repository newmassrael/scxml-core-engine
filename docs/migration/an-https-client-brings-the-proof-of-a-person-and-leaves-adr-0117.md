# An HTTPS client brings the proof of a person and leaves, ADR 0117

An instance of an open machine that signs its requests may act for people from its client's side too.
`ClientSettings::person` says whether its machine lets an instance act for nobody (`PersonProof`). Where it does not,
the client makes no exchange until its host asks for one. `HttpsClient::sign_in` asks the server for an offer,
`prove` gives the bytes made for it, which are sent until the server says what became of them, and `leave` gives the
incarnation up, also when the client is stopped at once after it.

What becomes of a person is told by a new event, `LinkEvent::Person(peer, PersonEvent)`: that one is needed, the
offer and its challenge, that they stand, that the proof was refused or was of too old an authentication, that the
server could not have it judged, that the offer is over, and that their time ended and who said so. Whoever stands goes
on until the next proof is confirmed; what they had waiting is carried first, for five seconds at most.

A shell of the module `sce_rust_mesh::https::browser` is asked for the method of an exchange (`method` of a `carry`),
and may be asked to shorten one under way (`within`). A `wake` asked of a lane that still waits takes the place of
that wait.

## Who it concerns

A program that matches `LinkEvent` or `ClientError` with every variant named, one that builds `ClientSettings` without
`ClientSettings::new`, and one that carries the effects of `BrowserClient` itself. No other client changes what it
sends.

## What to do

- A match over `LinkEvent`: add an arm for `Person`. A host whose instances act for nobody is told none, and may ignore
  it.
- A match over `ClientError`: add an arm for `NoOneToActFor`, the refusal of `person` for a client that is no instance
  or signs nothing.
- A `ClientSettings` written in full: give `person: None`.
- A shell of `BrowserClient`: send `method` in place of `POST`, carry out `within` or leave the exchange its own bound,
  and clear the wait of a lane that is asked for another.
