# An instance's address says for whom it is (ADR 0116)

**Everybody signs in once more at the upgrade.** A server whose deployment writes `members.person` ends every member of
its store at its first start of this build: each device joins anew, a person by signing in, and what an outbox still
owed an instance is let go and told to the session that sent it (`outboundStaleDrop`). What an earlier build wrote there
may already have been meant for somebody else, and nothing in it says so. Later starts end nobody.

A session that kept the address of an instance, `_event.origin`, and sent to it after the person there had signed out
reached whoever had signed in since. In such a deployment an address now says for whom it was given,
`mesh://phone/a1;for=<tag>` for a person and `mesh://phone/a1;for=nobody` for nobody, and what is sent to it reaches
them alone. The tag is the same whenever the same person signs in at the same instance, and tells nobody who they are.
What is refused is told to the session, as `outboundStaleDrop` under `receipt: durable` and as a send that failed under
`receipt: transport`.

A deployment without `members.person` is as it was: its addresses, its bounds, its checkpoints and its members.

## Who it concerns

- Whoever runs a server whose deployment writes `members.person`, once, at the upgrade.
- A document of such a deployment that keeps `_event.origin`, compares it with a text of its own, or writes the address
  of an instance itself.
- A program that builds its server by hand from `sce-rust-mesh`, or keeps a `MembershipStore`, a `SessionStore` or a
  `Transport` of its own.

## What to do

**In a deployment.** Nothing. The secret the tags are made under is kept by the store, sealed where the store seals. Two
servers of one store read one. A copy of a clear store lets whoever holds it tell of an address they meet whose it is,
as the ADR says; keep a sealed store where that matters.

**In a document:**

- A place that keeps an origin holds 99 bytes and the name of the open machine: `string[104]` for `phone`. A
  `sce-static` document whose place is shorter is refused as `mesh/topology-origin-past-bound`, whose fix is the bound.
- An address a document wrote or made of an instance's id, `mesh://phone/a1`, reaches nobody. A literal one is refused
  as `mesh/topology-open-machine-named-literally`. Keep `_event.origin` whole and send to that; whoever stands there for
  nobody is `mesh://phone/a1;for=nobody`.
- An address a session kept before the upgrade does not say for whom it is and reaches nobody. The session is told, and
  takes the new one from the next event of the instance.
- Two origins of one instance are two texts where two persons sent them. Compare an instance by the `instance` a
  document reads of `_x.principal`.

**In a program that builds its server:**

- **`Members` has the field `person`**, `members.person.proof` of the deployment as `Some(PersonProof::Required)` or
  `Some(PersonProof::Accepted)`, and `None` for a machine whose instances act for nobody. A generated peer table writes
  it. A router built by hand calls `Router::open_to_persons` for each such machine.
- **`HttpsServer::keep_principals` takes an `AddressKey`**, which `AddressKey::keep` makes of the store's secret before
  the server is made. It answers whom keeping the secret ended, whom the pools read of at their next
  `Pool::end_members`.
- **`Standing` and `Delegation` say who stands behind an incarnation** as a `Behind` and a `PersonTag` beside what they
  held. `Pool::stand` and `Pool::receive_member_for` hand it on as they are given it.
- **`Sending`, `Append` and `Effect::Transmit` have `addressed`**, an `Addressee`. A transport hands it on whole. One
  that keeps envelopes for an instance until its next exchange takes one only where `Addressee::reaches` says so of
  whoever stands there; one that carries an envelope at once does the same of whom it was last told of.
- **A `MembershipStore` of one's own** keeps the tag beside the person of a delegation, implements
  `keep_address_secret`, whose first keep ends every member in the same write, and appends nothing for an `addressed`
  that does not reach the member it holds: `None`, and a note for the session, as for an incarnation that ended. The
  conformance cases of the crate hold each.
- **A checkpoint says for whom each envelope to an instance is** (`for`). A build of before reads one of this build and
  leaves the member out; this build refuses what an earlier one held for such an instance as it is sent.
