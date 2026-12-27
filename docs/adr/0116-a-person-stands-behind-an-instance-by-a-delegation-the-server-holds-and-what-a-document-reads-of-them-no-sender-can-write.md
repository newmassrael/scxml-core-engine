# ADR 0116 — A person stands behind an instance by a delegation the server holds, and what a document reads of them no sender can write

- Status: Accepted (2026-11-22, by the owner), as amended before it was accepted: a person is bound where an instance
  joins (D2), a revocation is held by the write (D6), and an event of an ended delegation is refused (D6). Its model
  (D9) was written and checked before any code. Amended 2026-11-28: a port that could not judge a proof says so, and
  is answered as unavailable, not as a refusal (D8).
- Date: 2026-11-22
- Amended (2026-11-28): decision 3 of "Decided while making a person cost nothing where none is read", as first
  written, contradicted D7 and is replaced; decisions 1, 2, 4 and 5 stand.
- Amended (2026-12-25): D5's wait for a position is made on the store binding of ADR 0182 as on every other, a position
  that will not come is told to the session that sent it, and a document reads the position its session has taken in
  (section "Amendment of 2026-12-25"); items 8, 10 and 11 of "Decided while landing step 5" are extended there.
- Amended (2026-12-26): a document may say a revocation, which its session's write ends (D6; ADR 0238, order step 8,
  item 14).
- Amended (2026-12-27): the write that confirms an incarnation is what ends the outbox of the one before it, and an
  envelope for an instance names the incarnation it is written for (D1).
- Amended (2026-12-27): a generated server judges the proof of a person itself, by OpenID Connect (D2, D8 and D10;
  section "Amendment of 2026-12-27").
- Amended (2026-12-27) by ADR 0117's amendment of that day, whose order of work lands it: the client that brings the
  proof, what a page is told of a sign-in's times, a join that asks for a new authentication, held with its offer, and
  a refusal `not_fresh` of its own (D2 and D8).
- Amended (2026-12-28): the address of an instance says for whom it was given, so that one a session kept is good for
  nobody who came after (D1; section "Amendment of 2026-12-28"). Its model was written and checked before any code.
- Written under the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost
  ignored) and the owner's scope rule of 2026-11-22: built on the backend a consumer needs, Rust first; the contract is
  general; what is special to one application stays in the application.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0116" line in the landing that moves it):
  `SCE_MESH.md` §10.9 (a twelfth invariant), §14.4, §16.7, §22.5 and §22.9; ADR 0113 (D1 left "who it acts for" to a
  record of its own: this one); ADR 0114 (D1: what an entry records; D6: facts of authority); ADR 0109 (D14: what an
  audit row records); `docs/SCE_ACCEPTED_SUBSET.md` §2.15 and the appendix; `docs/SCE_SERVER_DEPLOY.md`.
- Scope: the Rust host core, `https` under the `key` authenticator, `sce-static` documents. A machine that declares no
  principal is as it is.
- Related: ADR 0113, ADR 0114, ADR 0115, ADR 0117.

## Context

A server machine knows which *instance* speaks (ADR 0113): what the link's authenticator proved. It does not know for
whom. The four authenticators prove a client's name and a person is no notion of any of them (SCE_MESH.md §22.5), so an
application that needs the person puts them in the payload, which the sender writes, or in a token each exchange
carries, which an intermediary that reads the exchange may keep. A document then decides on a value it cannot trust, or
a host reads the token beside the machine and the decision is no longer the document's.

## The textbook structure

- **A statement is made on a channel, and a channel speaks for a principal** (Lampson, Abadi, Burrows and Wobber 1992).
  A key speaks for an instance; an instance acts for a person. The second is a *delegation*, a compound principal
  (`instance for person`), and not the same as being the person.
- **Delegation is not impersonation** (RFC 8693 section 1.1): the one who acts stays visible.
- **Quoting is not saying** (Lampson et al.: `A | B` says what A reports, "A could be mistaken or lying").
- **Every access is checked, and the default is lack of access** (Saltzer and Schroeder 1975: complete mediation,
  fail-safe defaults); a principal has no more than it needs (least privilege).
- **Authentication and authorization are two things.** Who it is comes from a proof; what they may do comes from facts
  that change, and the facts are ordered (Pang et al., Zanzibar, 2019: an old list must not be applied to new content).
- **What is cached expires, and a source that is secure and one that is available must both agree** (Lampson et al.): if
  the available one is compromised, the worst is a late revocation.
- **A proof is bound to a key**, so that one that leaks is of no use elsewhere (RFC 9449; RFC 9700 section 2.2).

## Decision

### D1. Three principals, and their relation is told

The key of a link speaks for the instance it is pinned to (§22.9). An incarnation of the instance (ADR 0113 D4) acts for
at most one person, from its confirmation to its end: that is the **delegation**, a part of the membership the server
holds and not a record with a life of its own. Every reader is given the compound: the instance and the person. An
incarnation with none acts for nobody, which is a value (`null`) and never a default person.

Logging in, logging out and a change of person are each a new incarnation. What was sent to the last one, its answers
and its outbox, ends with it and is never given to the next: two people at one device would otherwise read each other's
mail. (OWASP's guidance, that a session's id is renewed when its privilege changes, is the same rule.)

(Amended 2026-12-27.) The outbox ends in the write that confirms the next incarnation, as the member before it does. It
was left to the sweep of the members whose lease ended (ADR 0113 D4), which never sees one that was replaced, so the
person who came next was handed what the one before was owed. The sweep itself ends the outbox of a member in the write
that removes it, for the same reason the other way: an end that came after that write would take what the next
incarnation, confirmed since, was sent. A process that holds what it read of an outbox reads it
again for a later incarnation, and a mailbox kept in memory under a `transport` receipt starts empty for one. The other
way is closed as well: an exchange that carries anything is judged once more after it was read, so one held under an
incarnation that ended meanwhile is fenced and not given what the next one is sent.

(Amended 2026-12-27.) **What is sent says whom it is for.** An end that lets go of what was written cannot reach what
is written after it. A session that has not been told yet that its instance confirmed a later incarnation answers a
request of the last one, or sends it a reminder that comes due, and that write lands after the confirmation's. A check
before the write would be another step a confirmation can come after. So an envelope for an instance names the
incarnation it is written for, the one its session knew as it wrote it, and the place that keeps it judges the name,
as a store judges the fence of a lease (Kleppmann's fencing token):

- **The session's router keeps the latest incarnation each of its instances was told to stand under**: by an envelope
  of it, by the word of its confirmation, or by the store's answer as the session is loaded. A checkpoint keeps it
  with the instance's binding and with each envelope it holds (`under`).
- **The outbox judges it in the transaction that would append it** (`Append::under`): the store holds the member
  there. A mailbox in the server's memory judges it as it is put in (`Sending::under`), and one written for a later
  incarnation than any that filled the mailbox begins it anew. An envelope of the router's that waits for a checkpoint
  is judged as it is released.
- **One for an incarnation that ended is kept for nobody, and its session is told**: by the note the write keeps, as
  of an entry an outbox let go (§16.7 row 15), and under a `transport` receipt as a send that failed (row 2, row 3
  once it was tried under a retry policy). A refusal the pool answers in a session's place is told to the host.
- **A session told of a later incarnation ends what it holds for the one before**, whatever the receipt: its
  completion records or its window, each request that waits on it (row 5), what waits for its link. A request of the
  last incarnation is open to no answer. An envelope an edge took in under it is fenced as the session runs it.
- **The end of a membership names the incarnation that ended** and ends nothing of a later one, which the instance may
  have confirmed before the pool reads what its sweep removed.

An envelope for an instance the session was told no incarnation of, one its document reached by its address alone, is
kept for whoever stands there. A document that keeps an instance's address and goes on sending to it is not told by
this that the person there changed: it reads the person of each event it is sent (D3). (Amended 2026-12-28.) That is so
only where no instance acts for a person. Where a deployment has persons an address says for whom it was given, and one
that does not reaches nobody (section "Amendment of 2026-12-28").

**Invariant 12 of §10.9**: what a machine reads of a person comes from the delegation its own server holds for the link
the event came on, and from no field of an envelope.

### D2. A person is bound where the instance joins, by a proof bound to its key

- A join says that a proof will follow. The server offers an incarnation as for any join (ADR 0113 D4), and the offer
  waits `login_ms` for it, no default. The incarnation the instance has meanwhile goes on.
- **The challenge is not drawn; it is computed**: a hash, under a name of its own, of the server machine, the instance,
  the thumbprint of its key and the offered incarnation. The server keeps nothing for it, and what a challenge must be
  (chosen by the server, for one instance and one key, of use once) is what an offered incarnation already is: an offer
  is confirmed once. OpenID Connect Core 15.5.2 names the form, a `nonce` that is a hash of a value of the session.
- A proof carries the challenge: an OpenID Connect ID Token as its `nonce`, a WebAuthn assertion as its `challenge`. It
  travels in the body of the exchange that confirms the offer, which the instance's key signs with `if-match` (§22.9).
  So a proof stolen without the key, replayed, or made for another instance or another incarnation is refused, and the
  offer stands until `login_ms` for a good one.
- The host's port judges it: `IdentityProof::verify(proof, challenge) -> Person`, the issuer and the subject, when and
  how they were proved, and what the document declares (D3). With OpenID Connect the server's program is the
  confidential client and exchanges the code: a browser holds no token of the identity provider, the pattern the OAuth
  working group's draft for browser applications ranks first.
- The confirmation is one write, ADR 0113's: the member, its person (issuer, subject, the moment and method of the
  proof), the moment it ends, and the end of the incarnation before it. No later exchange carries a proof or a token:
  the key's signature is enough.
- A client that changes its person first waits, for `drain_ms` and no longer, for the answers it has not, and gives up
  as *outcome unknown* what is left (ADR 0113 D4).

### D3. A document declares what it reads, in a place no sender writes

A statechart declares `sce:principal="Person"`, an imported record schema, and reads `_x.principal`, an
`optional<record:Person>` of the event being processed: the platform's variable, as W3C SCXML 5.10 has it, beside
`_x.limits`. It is present on an event that came on a link whose instance acts for a person, and `null` on any other: an
internal event, a timer, an entry of a journal, a completion.

The record is a schema of the document's own, whose fields are taken by name from a list this record fixes: `issuer`,
`subject` (a subject is unique only within its issuer, and the two are one key), `proved_ms`, `method`, and the
instance. A field not declared is not given. No display name, address or group is among them: they are data of the
application, and facts (D5).

A machine that must have a person says it in its guard, as any condition; `sce:principal` with `required="true"` on a
transition is the same guard, and an event without one is not selected.

### D4. Nothing passes on by itself

An event a machine sends carries the machine, not the person it was acting for. A machine that asks another on a
person's behalf says so: `<send … sce:on-behalf="_x.principal">`, and the receiver is told a **quoted** person,
`_x.quoted`, with the machine that quotes: never `_x.principal`. A deployment lists which machines a machine takes a
quote from; from any other it is refused at the edge. This is the confused deputy's remedy: the authority used is named
by the one who has it.

### D5. What a person may do is facts in order, not claims in a proof

Groups, roles and relations change while a delegation stands, and a claim in a proof is what they were when it was made.
They are facts of an **observed stream** (ADR 0114 D6), which an adapter of the application writes from the directory
that decides them, each with a position. A machine that decides keeps the facts it needs by following the stream, and a
decision records the position it read. A request may carry the position an earlier answer told, and the machine waits
until it has followed that far: so a content made after a removal is not judged by the list before it (Zanzibar's "new
enemy"). SCE gives the stream, its order and its horizon; what a group means is the document's.

(Amended 2026-12-25.) The machine waits so whichever binding the position came on, the store binding between two
machines of one server among them, and the document reads the position its session has taken in, which is what an
answer tells: section "Amendment of 2026-12-25: a position asked over the store, and the position a session tells".

### D6. A revocation is a write, and its bound is promised

- An incarnation with a person ends at `until`, `person_ttl_ms` after its proof or its last renewal; `person_ttl_ms` has
  no default. A renewal is a proof of the same person, or the host's answer that the identity provider's session stands;
  it moves `until` alone. `proved_ms` and `method` stay those of the last proof, so a document that asks for a person
  proved lately is not answered by a renewal. A proof of another person renews nothing and is refused: it is a join.
- A revocation names a person, an instance or one incarnation, and **ends the incarnations it names**, in one write of
  the store. So does `until`, and so does the instance that gives it up. There is one way to end, and it is ADR 0113's:
  the fence, with its reason. (Amended 2026-12-26.) A machine that keeps what a directory says of a person says itself
  that the person stands no more, and the write that keeps its state ends their incarnations with it (ADR 0238, order
  step 8, item 14). (Amended 2026-12-27.) A revocation a host makes of its store (`MembershipStore::end_revoked`)
  ends an incarnation the same way, whoever it acts for or nobody: its member stands at no moment from that write on and
  is removed by the next sweep, which tells the sessions that bind the instance and ends its outbox. It removed the
  member itself before, and no sweep found one to tell, so a session of any pool kept the instance bound, with the
  records it held of it, until it was next loaded.
- **What is not yet done is not done.** An event that came under an incarnation that ended while it waited is fenced and
  not run. It is never run as nobody's: an event that was said for a person and is run for none is another event.
- **What is in hand is not kept.** The write that keeps a run names the incarnations it was made under and is refused
  when the store no longer holds one, its `until` read against the write's own moment (ADR 0113 D5, `Write::under`).
- **The promise**: a run whose write comes after the write that ended its incarnation keeps nothing and sends nothing
  (what an earlier write kept stands, and what it sent to the instance ends with the instance's outbox); what an
  identity provider ended and did not tell ends within `person_ttl_ms`. A call a host had already begun for the run is
  not taken back, as no answer of the network is: it is what a host-run invocation's operation identity is for (ADR 0107
  D4). A provider that tells (back-channel logout) is an adapter that writes the revocation.

### D7. Who did it is recorded by the platform

A journal entry (ADR 0114) and an audit row (ADR 0109 D14) made in a run under a delegation record the instance, the
person and, for a quote, the machine that quoted. The pool writes them; a document neither writes nor leaves them out.
They are sealed at rest as the rest of a row is (ADR 0109 D8), a person by a keyed digest where a store finds a row by
one. Erasing a person is a record of its own (ADR 0114 D8).

### D8. What is the application's

The identity providers and their adapters (amended 2026-12-27: but for the one of OpenID Connect), the pages a person sees, linking accounts, what a group means, who may do
what. SCE has the port, the record, the delegation and its store, the conformance kit a proof adapter runs (a proof of
another challenge, key, audience, issuer, or time, each refused), and a proof for tests that no deployment may name.

**Amended 2026-11-28: a refusal is a judgement of the proof; a provider that did not answer is none.** A port that
exchanges an OpenID Connect authorization code asks its identity provider, and one that does not answer has judged
nothing. So the port's error says which (`ProofError`): `Refused`, the proof judged and refused, answered `401` with
`invalid_proof`; or `Unavailable`, the proof not judged, answered as load the server cannot take now, `503` with
`Retry-After` (SCE_MESH.md section 22.4), a shed of `identity_provider`. Neither writes anything, and the offer stands
until `login_ms`, so what the model (D9) holds of a refused proof holds of it. A code is exchanged once (RFC 6749,
section 4.1.2): the kit judges each proof it is handed once, and a code the provider took before it went silent is
refused when sent again, after which the person proves anew while the offer stands.

### D9. The protocol is a model before it is code

`PrincipalService.tla`, the promise: a run is kept for a person only if a proof of that person was judged good for that
incarnation, and not after the incarnation ended; an incarnation acts for one person; what was made for one person is
read by no other; a quoted person is never told as the one acting. `Principals.tla` refines it, over a network that
repeats and delays and a server that crashes, with a thief who sees every message and every proof and holds no key but
their own. Checked by TLC on 2026-11-23, before any code: two devices (one the thief's) and two people, 8,721,642
distinct states; that whoever stays at a device is let in (`Enters`), one device, 18,622; no violation.

| Taken out | What TLC finds |
|---|---|
| the challenge's binding to the instance and its key | a person told who never proved it there: a proof made for one device, given by another |
| its binding to the incarnation | the same: a proof of who was there before |
| one person per incarnation | one person reading what was made for another |
| the condition of the write | a run kept after its incarnation ended |
| the durability of an end | the same, which a crash took back |
| the difference of a quote | a person told who was only quoted |
| the fence told to a device that waits for its confirmation | a person who is never let in |

**What was seen while writing the model**: the last row. TLC's first run of `Enters` failed, since an incarnation that
ended before its device learned that it was confirmed was told to nobody; ADR 0113's fence answers that exchange too.
The model takes the handshake as OpenInstances has it, is bounded to two requests, and says nothing of groups (D5) or of
time but that an end can come at any moment.

### D10. Backends

Rust, as a server and as the dialing side that asks for a challenge. An `authenticator` other than `key` proves no key
and is refused with `sce:principal` where the deployment is built, and so is a machine that is not `instances: open` or
whose transport does not name its sender, or whose binding names no `sign:` and `verify:` (ADR 0113 D4). Every other
backend refuses the document by name.

## Not in scope

Sessions of an identity provider, single sign-on across applications, anonymous credentials, a person's consent, a
policy language, erasure, and several people behind one instance at a time.

## Consequences

- A document decides on a person it can trust, and the decision stays the document's.
- A leaked token is of no use: there is none after the proof.
- A login costs an incarnation: what was waiting is drained or of unknown outcome, and an outbox is not carried over.
- A machine between two others loses the power to act as whoever asked it last.
- Groups cost a stream to follow. In return a removal has an order, and a decision can say what it knew.

## Alternatives rejected

- **The person in the payload.** The sender writes it.
- **A bearer token on each exchange.** It is the proof itself, carried past everyone who reads the exchange, and a host
  decides beside the machine.
- **Group claims in the proof.** They are what was, and have no order.
- **The person in place of the instance** (`source` names a person). Two devices of a person are one sender, and their
  windows and outboxes are one (ADR 0113, "Context").
- **A delegated person passed on with every send.** The confused deputy.
- **A policy language of SCE's.** The document is one.
- **A delegation as a record of its own, with a challenge of its own** (the first draft). Two lives to keep in step, two
  ways to end, and a person could change under an incarnation whose mail was another's.
- **Judging as the run begins** (the first draft). A revocation between the beginning and the write is then not kept.

## Order of work

Each step lands with a test that fails without it.

1. (2026-11-23) This record, accepted, and its model (D9), checked, with its failing configurations.
2. (2026-11-28) The person in the membership's store, its conformance kit, sealing and re-sealing.
3. (2026-11-28) The offer that waits, the port and the edge; the condition of the write (ADR 0113 step 4 builds it).
4. (2026-11-28) `sce:principal`, `_x.principal`, `_x.quoted` and `sce:on-behalf`, with each refusal's
   appendix row (`validation/principal-record`, `validation/quote-refused`,
   `mesh/codegen-principal-unproved`; every backend but Rust by `generate/unsupported-feature`).
5. (2026-11-28) What the journal and the audit log record (D7), and D5 over ADR 0114's followers.

Step 3 needs ADR 0113 step 4; step 5 needs ADR 0114 step 4.

## Decided while landing step 4

Each decided by the record's own text and the source it cites, and written here so the next step reads it.

1. **The spelling of the required guard.** `sce:principal="required"` on a `<transition>`: the attribute D3 names,
   whose one value says what D3's `required="true"` says, so no second attribute is read. It is the guard
   `_x.principal !== null` joined before the transition's own condition, the same guard as D3 says, so the condition
   reads the person where it is proven present (docs/adr/0055, step 9).
2. **A text of a person is held to the bound its record states.** Every text a document declares states its bound,
   and `issuer`, `subject`, `method` and `instance` are the identity provider's and the server's texts, of no length
   the document fixes. A person whose text is longer than its field holds refuses the delivery whole, by the verdict a
   payload that does not fit its type takes (ADR 0124, D2: `error.execution` in its place): a text cut short could
   name another person (OpenID Connect Core 1.0, section 2: `sub` is unique within its issuer as written), and an
   event said for a person is never run as nobody's (D6). A subject, at most 255 ASCII characters (the same section),
   fits a record that states that bound.
3. **A quote is refused where it is written.** Open question 2 decided that `_x.quoted` lands as a refusal of every
   quote until a deployment lists one. No deployment can list one yet, so the build refuses `sce:on-behalf` where it
   is written (`validation/quote-refused`) rather than send a quote to be dropped at the receiver's edge (Saltzer and
   Schroeder 1975, fail-safe defaults), and `_x.quoted` is absent on every event. The syntax is fixed: the landing
   that lists quotes changes the refusal and the read, and no document.
4. **A machine that reads a person receives durably.** An event is told the person of the incarnation it was taken in
   under (`Endpoint::receive_member_for`), and only an instance's completion records judge an envelope by its
   incarnation (ADR 0113, D5); a binding that does not receive durably knows no incarnation of what it takes in, and
   could tell an event the person of a later one. So D10's bindings are held to `receipt: durable` beside `key`,
   `sign:` and `verify:`.
5. **A saved state and a checkpoint hold no person.** A saved state is one text on every backend, and a person is the
   Rust host core's alone; an event of a person in a queue or released and not applied is never run as nobody's
   (D6), so the save and the seal that would hold one refuse, and a host saves after the run that takes the event, as
   the write that keeps a run is made after the run (ADR 0113, D5).

## Decided while landing step 5

D7 landed on 2026-11-28, and D5 over ADR 0114's followers the same day, which dates the step. Each decision is the
record's own text and the source it cites.

1. **Whose run a fact is.** A macrostep is made for the person the external event that began it was said for
   (`EngineState::acting`), so a fact said on an internal event the macrostep raised, which carries no `_x.principal`
   (D3), is still recorded as that person's, and one begun by an event said for nobody (a timer, a completion, an entry
   of a journal) records nobody. A statement is made on the channel its event came on (Lampson et al. 1992).
2. **What is recorded.** The instance and the whole person as the delegation names them: issuer, subject,
   `proved_ms` and `method` (`Fact::actor`, `JournalEntry::actor`; `SqliteStore` layout 13; inside the record
   under `Sealed`, docs/SCE_SEALED_RECORD.md section 3). An observed fact is another system's and names no one; a store
   refuses one that does (`ObservedActor`).
3. **A quote is not recorded yet.** Decision 3 of step 4 refuses every `sce:on-behalf`, so no run is made under a
   quote and the record keeps no quoting machine; the landing that lists quotes adds it beside `_x.quoted`.
4. **A page names no person.** A page of `sce-host-journal-read` carries no actor: a machine reads a person only from
   the delegation its server holds for the link its event came on (invariant 12), and the person of a past entry is
   a row of a store, not that. Who did what is the host's and an auditor's to read (`JournalStore`).
5. **The audit row.** The host writes the member `sce:principal` into the entry before its canonical form is taken,
   so the chain covers it and the bytes of a row, its chain and its checkpoints (docs/SCE_AUDIT_LOG.md) are those of
   ADR 0109; the subject is written as a personal value is, since it is who the person is, and an entry that names
   the member itself is refused (`invalid_argument`).
6. **A running invocation started for a person holds the save.** A restart from a saved state, which holds no
   person (decision 5 of step 4), would run it for nobody (D6) and record its work as nobody's (D7), so the save
   refuses while one runs, as it does for a queued event of a person.

D5 over the followers, decided by the record's text and Zanzibar's consistency protocol (Pang et al. 2019, the zookie:
a check is evaluated at a snapshot at least as fresh as the one the content's zookie names):

7. **What a decision records of what it read.** A fact a follower's session says records, beside its actor, the
   position of each journal it follows that its checkpoint holds (`Fact::read`, `JournalEntry::read`; `SqliteStore`
   layout 14, a row of `journal_reads` for each journal; inside the record under `Sealed`, docs/SCE_SEALED_RECORD.md
   section 3): the decision's read set, as it stood when the run said the fact and not when its write was made, since
   a session may take in an entry between the two. An observed fact read no journal of this server, and a store
   refuses one that names a read (`ObservedRead`).
8. **Where a request carries its position.** deploy.yaml's `sessions.position_from: data.<field>`, as
   `sessions.key_from` names the key: only on a machine that follows journals, never the key's field, declared by at
   least one request the machine serves, and a `uint64`, the type of every position, or an `optional<uint64>` in each
   that declares it. Each refusal is `mesh/deploy-invalid-sessions`, the code of every refusal of `sessions:`, so the
   step adds no code and no appendix row.
9. **What the request waits for.** The mark the store keeps of the pool's reader (`JournalStore::keep_read`), as the
   record says: every entry at or below it was taken in by a durable checkpoint of its session, so the request's
   session holds every entry of its key at or below the position. Positions are one sequence of the journal (ADR 0114,
   D3), so one position names a point of every journal the pool follows.
10. **How it waits without holding what it waits for.** In its session's inbox, counted by `max_inbox` as any
    envelope, with the session's later envelopes behind it, so a client's envelopes keep their order. The session's
    other inputs, the entries the reader hands it among them, are taken past it, and an entry is handed to it past
    `max_inbox` while one of its envelopes waits (the reader's window, `FOLLOW_WINDOW`, bounds those), since the mark
    may wait for that very entry: a full inbox would otherwise wait for the mark, and the mark for the inbox.
    `Pool::follow` answers the sessions whose requests the mark passed.
11. **What is refused.** A position above the journal's horizon, which the pool reads from its store as the request
    arrives: nothing at or below the horizon can still become visible, so no answer told a position above it, and the
    reader would never pass it. It is answered `InvalidArgument`, as a request whose key cannot be read is, and so is
    a field that holds no unsigned integer; a machine asked at a position is pooled only with its journal (ADR 0107, D3, amended);
    anything that is no request is told to the host (`PoolError::Unpositioned`).
12. **A stop.** A stopping pool reads no further, so what still waits is answered `Unavailable` and carried again
    (ADR 0109, D10), and the stop does not wait for it until its deadline.

## Amendment of 2026-12-25: a position asked over the store, and the position a session tells

Asked for by a downstream consumer, whose browsers ask one keyed pool of a server and whose pools ask each other over
the store (ADR 0182). It amends D5 and extends items 8, 10 and 11 above, and ADR 0182 D6 by the places of item 5.

What was missing, read from the tree:

- An envelope read from a queue was handed to its session without the position it carries being read
  (`pool/queue.rs`, `Entry::input`), so a machine that waits for a browser's position decided a question of another
  machine of the same server on whatever it had taken in: the "new enemy" D5 closes was open on the one binding between
  the machines of a server.
- No document could say a position. An answer has to carry one for the next question to ask from it, and only the
  adapter that appended a fact, or a host outside the machine, knew any.

### What is decided

1. **An envelope of the store waits as any other does.** Where `sessions.position_from` is declared, the envelope a
   session of a peer bound by `transport: store` sent is read for it as it is handed to its session. It waits in the
   session's inbox until the pool's reader has passed the position (items 9 and 10). The later envelopes of the same
   queue wait behind it: the session keeps one position for each queue, so one taken past it would make it a repeat,
   and it would be dropped unread. Everything else, the entries the reader hands the session among them, is taken past
   it. It is judged each time it is handed, so one handed again after a stop is judged by the horizon of that moment.
2. **A position that will not come is refused by the session it was sent to.** The refusals are item 11's: a position
   above the journal's horizon, and data the pool reads no position from, are `InvalidArgument`; a pool given no
   journal answers `InternalError`. The session takes the envelope in and does nothing of it: its document is told
   nothing, its position in the queue passes the envelope, and it sends the sending session a notice that names the
   envelope and the reason. Position and notice are one write, the one that keeps the session's checkpoint (ADR 0182, D2
   and D3). So a refusal is made once whatever stops, the fence of the session's lease decides between two processes
   that judged one envelope at two horizons, the envelope leaves the queue as every envelope does, and the protocol of
   `docs/formal/StoreQueue.tla` is as it was: a refusal is a session that takes a row in and sends one.
3. **The sender is told by an event, and by its own send's id.** The notice is an envelope of a pattern of its own,
   `sendRefused` (24, SCE_MESH.md section 13): `correlation_id` is the refused envelope's id, `subject` its send id,
   `rpc_status` the class of the refusal and `rpc_error_message` the reason. A pattern of its own, because section 13
   forbids a pattern that means two things, and a reply answers a request a machine still waits on. It never reaches a
   document as the event it refuses: the session raises `error.communication` with the reason `sendRefused` (row 21 of
   section 16.7), whose `_event.sendid` is the `id` of the `<send>` (the W3C recommendation, section 5.10.1: the error
   of a failed send carries its send id) and whose data are `sendid`, `envelope_id`, `status`, `detail`, `target` and
   `transport`. A row of its own, because `sendFailed` says a transport did not carry the send, which sending again can
   mend, and this one was carried, read and refused, which sending again does not.
4. **A notice is never refused.** It carries no position and none is read from it, so no notice answers a notice (the
   rule of the empty return path of a delivery notice: RFC 5321 section 4.5.5, RFC 3464 section 2).
5. **A notice has a place where a send has none.** ADR 0182's window admits a send while its queue holds fewer than
   `window` envelopes; a notice is admitted while it holds fewer than twice as many. When the second bound is met too
   the envelope is not refused yet: it stays in the queue and is read again, so what is owed to a sender that takes
   nothing in stops at a bound, and the sender's own window then refuses what it sends (`backpressureDrop`). The second
   half is what keeps two machines that refuse each other from waiting for each other's places: every envelope past the
   first `window` of a queue is a notice, taking a notice in needs no place, and places for notices are given in the
   order of the queue, so of the two queues at most one can begin with a refusal that finds no place (the argument of
   the classes of buffers: Merlin and Schweitzer, "Deadlock avoidance in store-and-forward networks", IEEE Transactions
   on Communications 28(3), 1980). Like the window it is counted per process.
6. **What cannot be judged is not refused.** When the store does not answer its horizon the envelope is not handed: it
   and the later ones of its key stay in the queue and are judged at the next reading (`Pool::read_queues`), and the
   failure is told the host (`PoolError::Store`).
7. **The sender's places come back.** The envelope refused is passed as one taken in is, so its place in the sender's
   window returns however often such a position is sent. A test sends more of them than the window holds.
8. **Where the deployment declares it.** `position_from` stays the one key (item 8 above). It is read from what a
   machine bound over the store sends as from a request, so the field is to be declared by a request the machine serves
   or by an event such a machine's document sends it, and is a `uint64` or an `optional<uint64>` in each that declares
   it. A field that is neither is refused under the code of item 8, `mesh/deploy-invalid-sessions`.
9. **A document reads `_x.position`.** It is a `uint64`: the greatest position of the entries the session has taken in,
   of all the journals it follows, whose positions are one sequence (item 9 above), and `0` before the first, a position
   no entry has and a question may carry, since it waits for nothing. It is read as `_x.now_ms` is (ADR 0172, D3): under
   `_x`, written by no statement, the same for the whole of a turn, and in the turn an entry begins it is that entry's
   own position, unless the session took a later entry of another journal in first, past one a `sce:takes` (ADR 0243,
   D5) held back. It is what the session's checkpoint already keeps (`Checkpoint::followed`), so a restored session
   reads what it read before.
   - **An entry begins a run of its own.** The pool tells the machine of an entry once what the machine was told before
     it has run: an answer posted to it, a delayed send that came due, what its endpoint held for it. Those turns read
     the position before the entry's, and when one of them leaves the state that takes the entry's journal the entry
     waits, unread, as ADR 0243 D5 says of an entry no configuration takes.
   - **Why the greatest.** What a session decides depends on entries at or below that position alone, so a question that
     carries it waits for all of them, and a client that hands on each answer's position never sees an older state
     (monotonic reads, and writes that follow reads: Terry, Demers, Petersen, Spreitzer, Theimer and Welch, "Session
     guarantees for weakly consistent replicated data", PDIS 1994). It is not a promise that every entry below it was
     taken in: `sce:takes` (ADR 0243, D5) may hold one back. What a decision had read of each journal is the fact's own
     read set (item 7 above).
   - **An answer to a question that carried a position** may tell the greater of the two: the session has taken in every
     entry of its key up to the question's position, and `_x.position` is the last of them. The document says which.
10. **Where `_x.position` is refused.** By every backend but Rust, by its name, as a document that reads the person is
    (`generate/unsupported-feature`): no other core follows a journal. Generated with a deployment that gives it no
    journal to follow, by `mesh/codegen-journal-mismatch` at the read, since it would read `0` for ever; and by the same
    code, at the `<invoke>`, where a child the machine starts locally reads it at any depth, since a session's entries
    are its own machine's: the parent hands the child the position by a `<param>`. A write to
    it and a read of it in an initial value, which no turn computes, are refused as those of `_x.now_ms` are. A formal
    model of the document is refused by its name (`formal/no-translation`), and a machine that reads it runs on the
    engine, not as a printed body.

### What is refused, and how it is told

| What | Told | As |
|---|---|---|
| A position above the horizon, from a machine bound over the store | the sending session | `error.communication`, `sendRefused`, `status` `invalidArgument` |
| Data with no unsigned integer in the field, or in a codec the pool does not read | the sending session | the same |
| A store that does not answer its horizon | the host | `PoolError::Store`; the envelope is read again |
| No place for the notice | the sending session, once its window is full | `error.communication`, `backpressureDrop`; the envelope is read again |
| The same positions on `https` and the other bindings | the client, or the host | as item 11 above says; nothing changes |
| A position field no request and no such event declares, or of another type | the author | `mesh/deploy-invalid-sessions` |
| `_x.position` in a machine that follows nothing, or in a child a machine starts | the author | `mesh/codegen-journal-mismatch` |
| `_x.position` on a backend other than Rust | the author | `generate/unsupported-feature` |
| `_x.position` written, or read in an initial value | the author | as `_x.now_ms` |

### What each engine does

The store binding and the keyed pool are the Rust host core's alone; every other backend refuses both by name
(`mesh/codegen-unsupported-transport`, `mesh/codegen-keyed-pool-unsupported`), as before. The pattern and the reason
join the vocabularies every core is generated from. A core that meets the pattern on a binding that is not the store's
drops it, as it drops the patterns of a published value: it is no message of that binding. The C++ router carries no
store binding, so its `PatternKind` leaves 24 out as it leaves 22 out, and its table of the catalogue has row 21, which
it never raises.

### What was considered and not taken

- **The pool answers in the session's place**, by a write that deletes the row and appends the notice, as it answers a
  client's request whose session it does not start. Nothing then decides between two processes whose horizons differ:
  one may refuse a row while the other's session waits for it. The session's write is the one place both meet. The price
  is that a refused envelope starts the session of a key the store holds nothing for, as every other envelope of a queue
  does.
- **A reply (`rpcReply`) with a failure status.** Nothing on a store binding waits for a reply (ADR 0182, D5).
- **The position of the mark, or of the question, in `_x.position`.** The mark is the pool's and moves inside a turn;
  the question's position is in its own data, and a checkpoint would have to keep the greater of the two for a restore
  to read the same.
- **One position for each journal.** The positions of a store are one sequence, so one number names a point of all of
  them (item 9 above); the read set, which an auditor needs, is recorded beside the fact (item 7 above).

## Decided while making a person cost nothing where none is read

Measured after step 5 (2026-11-28): a release C-ABI library built from documents that read no person was about 4 KB
larger, in the copy and the drop of a boxed person, the copy of every event's metadata, and the main loop and run state
of each machine. The scope of the record says that a machine that declares no principal is as it is; each decision
below makes that hold of its code as well as of its behaviour, by the zero-overhead principle (Stroustrup, *The Design
and Evolution of C++*, 1994, section 4.5: what you do not use, you do not pay for) and by the rule ADR 0154 followed
(a generation in the lent store alone, `()` in an owned one).

1. **The person is the machine's type.** `StatePolicy::Principal` names what an external event and the run it begins
   hold of the person they are said for: `Option<Box<Principal>>` for a machine whose document declares
   `sce:principal`, and `NoPrincipal`, a type of no size that needs no drop, for every other (`PrincipalSlot`). A
   type per machine and not a feature of the build: features are unified over a build, so one machine that reads a
   person would make every machine beside it pay (the Cargo Book, "Features", feature unification); a type parameter of
   no size costs nothing where it is unused (the Rustonomicon, "Exotically Sized Types"). Which machine holds which
   is decision 3, as replaced on 2026-11-28: a machine whose document declares none holds `Option<Box<Principal>>`
   too where its deployment proves a person to it.
2. **The person rides beside the event, not in `_event`.** D3 makes `_x.principal` the platform's variable and no
   field of `_event`, so `EventMetadata` holds no person. An event an instance sent waits on the external queue with
   its person beside it, as a typed payload does (ADR 0068); the internal queue, whose events are the machine's own and
   said for nobody, holds none. An autoforwarded copy (D4) is a copy of `_event`, so a child is told it as said for
   nobody by construction, and no copy of the metadata is made to leave the person out.
3. **A machine holds the person wherever one can be proved to it** (replaced on 2026-11-28). As first written, this
   decision told a machine whose document declares no `sce:principal` no person, so that its journal entries and the
   host-run invocations it starts named nobody, and asked a deployment that wants D7 to declare `sce:principal` on
   the document. That contradicted D7, accepted with the record: the pool writes who did it, and "a document neither
   writes nor leaves them out". Under the first text a document left the person out by declaring nothing, silently,
   and a person the edge had proved was dropped. Accountability, that an action is traced to the individual
   responsible for it, is the platform's (the TCSEC, DoD 5200.28-STD, 1985, its accountability requirement), and is
   decided where the person is authenticated, at the boundary that holds the delegation (Lampson et al. 1992), not by
   the document. The scope's "a machine that declares no principal is as it is" is read of what the machine reads
   and does (D3), not of what the platform records of it (D7).
   - `StatePolicy::Principal` is `Option<Box<Principal>>` for a machine whose document reads a person (D3), and for
     one its deployment binds where a person is proved, by D10's predicate: bound to an open machine's instances,
     under the `key` authenticator, with `sign:` and `verify:`, receiving durably (decision 4 of step 4). The edge
     tells such a machine the person (`PrincipalSlot::told`), and its journal entries and the host-run invocations
     it starts are recorded as made for the person the macrostep acts for, whatever its document reads.
   - Everywhere else it is `NoPrincipal`. No person can be told there, so nobody is the truth and nothing is lost,
     and the measurement above stands: a machine no deployment binds so, and one generated with no deployment, pays
     nothing (Stroustrup 1994, section 4.5: what you do not use you do not pay for; a deployment that proves a person
     uses it, by D7).
   - One predicate decides both, `mesh::principal::proof_of_person`: the refusal of D10 asks it (`check_bound`),
     and so does the slot (`proves_person`, which `apply_deploy_model_mutations` marks on the model and the Rust
     generation reads). A document that reads a person is bound nowhere its machine would hold none.
   - The slot lets the document read nothing more. What it reads is D3's, by its declaration: a machine that holds a
     person and reads none keeps the default `StatePolicy::admit_principal`, which takes the person into nothing,
     and a read of `_x.principal` a document does not declare is refused under a binding that proves a person as it
     is under none.
   - What holding a person costs a machine holds for this one too: an event of a person not yet run holds the save
     (D6, decision 5 of step 4), and a `no_std` Rust build, which holds no person, is refused by name where its
     deployment proves one (`generate/unsupported-feature`).

   `sce-build/tests/a_machine_holds_the_person_where_a_deployment_proves_one.rs` holds it.
4. **A host-run invocation is lent the person for its start.** A request holds no person: an invoker a host registers
   with `EngineState::register_invoker_for` is handed the person beside the start, a borrow for the call, and the
   engine keeps only that there was one, which holds the save (decision 6 of step 5). A request that held the person
   would put its drop into the registry of running invocations of every machine.
5. **A journal entry holds the person in the machine's type.** A document's send makes an entry said for nobody
   (`JournalEntry<NoPrincipal>`), the engine keeps it with the run's slot, and a host takes the record of it, an
   optional person, where it keeps it (`JournalEntry::into_record`, `ServedMachine::take_journal`).

## Amendment of 2026-12-27: a generated server judges the proof of a person itself

D8 left the identity provider's adapter to the application, so `sce-codegen orchestrate --server` refused a machine that
reads `sce:principal`: only a program written by hand could be asked. The check is the same for every application, and
one left out of it is a hole in all of them. So SCE has one adapter, of OpenID Connect, behind the port as any other. A
passkey, SAML, or a provider of another protocol stays the application's, with the kit. ADR 0212's seam is not this: its
document signs a person in for an answer it holds, its host draws the `nonce`, and here the `nonce` is the challenge of
the offer (D2). Its table of refusals and OpenID Connect Core 3.1.3.7 are the measure of what follows.

**What is a proof.** The authorization code grant with PKCE (RFC 6749 section 4.1; RFC 7636, `S256`). The page sends the
person to the provider with the offer's challenge as the `nonce`; the exchange that confirms the offer carries a JSON
object of `code` and `code_verifier`, and `iss` where the provider answered it (RFC 9207), and nothing else. The server
redeems the code as the confidential client, and drops every token once it is judged.

**How often one is judged.** Each judgement has the server call the provider with its own credentials, so whoever holds an
offer could have it beat on the provider until the client is locked out. So:

- What costs nothing is judged first, without a call: an object of other members, a `code` that is empty or past 4096
  bytes, a `code_verifier` that is not 43 to 128 of the characters RFC 7636 allows, an `iss` that is not the issuer or is
  missing where the provider says it states one.
- An offer is good for 5 judgements. Each is counted in the store before it is made, whatever comes of it, so a crash or
  a second server of the store gives none back. An exchange past the fifth ends the offer and is answered `412`, as one
  under any incarnation that does not stand; the page joins again, which its rate of joins bounds.
- 16 calls are under way at once in a server; a proof past them is answered `503`, and so is one whose code is being
  judged, since its first answer is on its way.

**An exchange repeated because its answer was lost.** The store is asked before the provider: an incarnation that stands
takes the exchange as one of its own, answers `200`, and drops its body, a JSON object, which no envelope begins as. A provider that
refuses a code asks the store once more before the refusal is said, for the server beside this one that redeemed it
meanwhile. A server that ends between the redemption and the write has lost the code, which is redeemed once: the
repeat is refused, the offer stands, and the person signs in again under the same challenge.

**What is verified**, in this order, all of it or nothing is bound:

- The token is a compact JWS whose `alg` is one of `RS256`, `PS256`, `ES256` and `EdDSA` (never `none`, never a MAC; RFC
  8725 sections 3.1 and 3.2), signed by a key the provider publishes whose type is that algorithm's and whose `use` and
  `alg`, where stated, allow it. A header that names a `crit` is refused.
- `iss` is the configured issuer, byte for byte. `aud` is the client id and no other audience, and `azp`, where stated,
  is the client id. `nonce` is the challenge, so the proof is of this server, instance, key and incarnation.
- `exp` is not past and `iat` not to come, and neither `nbf`; `auth_time` is stated and no older than `max_age_s`: each
  against the server's clock with a skew of 60 s.
- The claim the configuration names as the subject is a text of 1 to 255 bytes. `sub` is the only one the standard
  promises; a provider whose `sub` differs from application to application has another (its directory's object id),
  and choosing it is the operator's promise that it is never given to a second person.

**By which key.** The one the provider publishes: `<issuer>/.well-known/openid-configuration`, whose `issuer` is the
configured one, names the key set and the token endpoint. Nothing is pinned in the deployment. An unknown `kid` reads the
key set again, at most once a minute whoever asks, so a forged one costs the provider nothing. What was read is held as
long as the answer's `Cache-Control: max-age` says (RFC 9111), never less than a minute nor more than a day, and an hour
where it says nothing; past that nothing is judged by it. A key withdrawn is thus taken for that long at most. In an
emergency the operator starts the server again: keys are kept in memory alone, so the start holds none. Whoever was
bound by the key before that is ended by the directory's revocation, or by `person_ttl_ms`. Only the issuer's origin
and the origins of the addresses that document names are reached, over TLS; no redirect is followed; an answer is at most
256 KiB and 10 s. A provider within the operator's own network is reached where the configuration says so, its authority
beside it. The document and the keys are read at the first proof, never at the start: a provider that is away stops no
server.

**What the provider must be able to do** is judged as its document is read: `S256` among its
`code_challenge_methods_supported` where it states them; one of the four algorithms among
`id_token_signing_alg_values_supported`; the client authenticated at the token endpoint by `client_secret_basic`, or by
`client_secret_post` where the document offers that and not the first; addresses that are `https`. A provider that lacks
one, or whose token states no `auth_time` though `max_age` was asked for, judges nobody: it is counted as
`provider_invalid` and the server's log says which it was, once a minute at most, and never a secret, a code or a token. The
missing `auth_time` is the likeliest fault of an installation, since some providers state it only for a client set up to.

**Where each value stands** (ADR 0238, step 7, item 3). No key has a default, and one nothing reads is refused.

| Where | Key | What it says |
|---|---|---|
| deploy.yaml, the open machine | `members.person.login_ms` | how long an offer waits for its proof (D2) |
| | `members.person.proof` | `required`: every instance joins with a proof; `accepted`: one may join for nobody |
| the configuration file, `identity` | `issuer`, `client_id`, `client_secret`, `redirect` | the application as the provider knows it; the secret by `file` or `variable` |
| | `max_age_s`, `person_ttl_ms` | the oldest authentication taken, and how long an incarnation acts for the person |
| | `subject` | the claim that is the person's subject |
| | `authorities`, `reaching` | as wished: the authority of an intranet's provider, and the networks it may stand in |

`members.person` stands exactly where a binding of the open machine proves a person (D10's predicate) and a server is
generated for it. One server has one provider.

**What an unverified request gets.** Nothing of it reaches a machine or a store in any of these.

| The request | The answer |
|---|---|
| a join that announces no proof, where one is `required` | `401`, `SCE-Signature error="proof_required"`; no offer is made |
| an exchange that names an offer and carries no proof, or one refused | `401`, `error="invalid_proof"`, as today; the offer stands |
| one past the 5 of its offer | `412`, and the offer ends |
| one the provider did not answer for, or refused this server's own credentials for | `503` with `Retry-After`, as today |
| an exchange under an incarnation that acts for nobody, where a proof is `required` | `412`: the store renews no such member |

Why a proof was refused is not told to who sent it. `sce_server_person_proofs_total` counts each by `outcome`: `accepted`,
`required`, one for each reason of `ProofRefused` (a code the provider refused is a new one, `code`), and apart from them
`busy` (a bound of the server's own), `unreachable`, `client_refused` (a secret that ran out) and `provider_invalid` (a
provider that cannot do what is asked, or an answer that is not the protocol's), the last three the operator's to mend.
No count names a person.

**What the page is given.** `GET <base_path>/sce-mesh/login/<machine>`, `<machine>` the open machine, answers a JSON
object of `authorization_endpoint` and `parameters`, those the server will judge by, each a text: `response_type`,
`client_id`, `redirect_uri`, `scope` (`openid`), `max_age` and `code_challenge_method`. The page adds its `nonce`,
`state` and `code_challenge`. None is a secret. `503` while the provider's document has not been read.

**What the machine reads** is D3's and no more: `_x.principal`, the issuer, the subject as chosen, `auth_time`, and the
method, the first of the token's `amr`, or `oidc` where it states none.

**One issuer in one store.** A directory that is provisioned (`sce:std/scim/provider.scxml`) ends the incarnations of a
person by the issuer and the subject it was given. With another issuer than the proof's it ends nobody and nothing says
so, and with one changed later the persons already said are nobody's. So a value of the deployment may be *settled*: a
document marks it (`sce:settled="<name>"` beside `sce:from="deployment"`), the first start that brings it keeps it in the
store under that name, and a start that brings another is refused, saying both (exit 78). The endpoint settles its
`issuer`, `subject` and `group_key`; the proof settles its issuer under the endpoint's name for it, so the two are held
to each other whether one server runs both or two servers share the store. The proof settles its claim too, under a name
of its own (`identity.subject`): with `sub` today and an object id tomorrow the same person would be another. Where only
one of them is configured there is nothing to compare and the start is taken: proofs alone, a person who leaves is out
when `person_ttl_ms` ends; an endpoint alone, nobody is proved.

The store keeps with a value the machines it was settled for, and a value is *relied on* once one of them has a session
or an entry of its journal, or any member acts for a person. Until then the machines it was settled for, all of them,
may bring another: a value mistyped at the first start is corrected, and a server the value was not settled for corrects
nobody else's. From then on an operator changes one on purpose by `settled: { "<name>": { "replaces": "<the old value>" } }`
in the configuration: the start that finds the old value there ends every incarnation that acts for a person and keeps
the new one. The same file on a store already changed is taken. The values of one start are kept together or not at all.

Ending the incarnations is all the store can do: what a document kept under the old value is the document's. An endpoint
finds an account by the attribute it was kept with, so it is not carried over; it begins again on an empty store, which
holds nobody to anything. A value is judged as a server starts, and a server that runs is not told of a change: an
operator stops every server of the store first.

**Not in it**: whether the person stands in the directory (the document's to judge), groups and names of the token, a
second provider, a renewal without a login.

Order of work: (1) the verifier behind the port, with the kit and a provider of the test's; (2) `members.person`, the
configuration, the generated program and the page's address; (3) `proof_required` and the counts; (4) settled values. The
wire of (2) and (3) is entered in SCE_MESH.md sections 22.4 and 22.5 and in docs/SCE_WIRE_CONTRACTS.md with the step.

## Amendment of 2026-12-28: an address says for whom it was given

Accepted 2026-12-28, before any code of it.

D1 closed what is written late: an envelope names the incarnation its session knew. It left open what is sent on purpose
to an address kept too long. A session keeps `_event.origin`, `mesh://phone/a1`, of an event a person sent. They sign
out, another signs in at that device, the session hears of it and sends to the address it kept: the envelope is written
for the incarnation that stands now, and the other person reads it. The document cannot see it, since the address is the
same text for everyone who ever sat there. So the address says for whom it was given, and is good for nobody else.

### What is decided

**1. In a deployment whose open machine writes `members.person`, the address of an instance has three forms.**

| The address | Whom a send to it reaches |
|---|---|
| `mesh://phone/a1;for=<tag>` | the person the tag is of, while they stand at that instance, signed in again or not |
| `mesh://phone/a1;for=nobody` | whoever stands there for nobody (`proof: accepted`) |
| `mesh://phone/a1` | nobody: it does not say |

`;for=` is a parameter of a path segment (RFC 3986 section 3.3). Neither an instance id nor a session's key holds a `;`,
so no name is read two ways, and a build of before takes such an address for none it can reach. `_event.origin` of an
instance's event, an answer to an `<invoke>` among them, is one of the first two forms, by the delegation the edge read
where it took the envelope in (invariant 12): no field of an envelope says it. Nothing is changed on the wire.

**2. The tag** is HMAC-SHA-256 (RFC 2104) over the instance, the issuer and the subject, each after its length, and a
name of its own for this use, under a secret that the server's store keeps; its first 16 bytes in base64url, 22
characters. The name of an instance has its machine's in it, so one secret serves every open machine of the store.

- It names nobody: without the secret no guess of a person can be tried on it, and none can be made.
- Two addresses of one person at two instances cannot be linked by whoever holds them. Two at one instance are one text,
  and are meant to be: a document compares origins, and keeps them as keys. Whoever holds both learns that one person
  was there twice, which the session that was given them reads in `_x.principal` anyway.
- It is of the person and not of the incarnation, so whoever signs in again at the device is reached by what was kept
  for them. What was *sent* to their last incarnation still ends with it (D1).

**3. The secret** is 32 bytes a start draws and the store keeps, if it holds none; a start that finds one reads it. It
is kept with the sessions that keep the addresses, so both are backed up and restored together and two servers of one
store read one. A store that seals keeps it sealed, one that does not keeps it as it keeps the persons, in the clear; a
store in memory loses it with its sessions. It is no sealing key: `SealingKeys::rotate` and a re-seal pass write its
record anew and leave its value, as the index key is left, since no pass could rewrite an address in a document's own
data.

What somebody gains who reads the file of a clear store, by this record: of what the file holds, nothing, since each
person, each member and each session's state lies there as clear as the secret does. Of what left the store they gain
this: they can make the tag of any person at any instance, and so tell of an address they meet elsewhere (in a journal
another reads, a log, a page) whose it is, which the address alone tells nobody. An address they make sends nothing:
only a document of this server sends to one. A copy of the file taken once, a backup among them, gives this for every
address of later, until the secret is turned. Who may not have that keeps a store that seals.

**The write that keeps a secret ends every incarnation of the store**, for a person or for nobody, of every open
machine, as a revocation ends one: it stands at no moment after, and the sweep lets go of its outbox and leaves each
session its notes. That one rule is the first start, a deployment that gains `members.person`, a store that lost the
secret and a secret turned on purpose. After a turn every tag of before is of nobody: each send to one is refused and
told, there is no time in which both are good, and whoever signs in again gives a new address with their next event. No
operation that turns it is built with this; the rule is what one must do.

**4. It is judged where the envelope is kept.** What a session sends says beside the incarnation it knew (`under`) for
whom its address was given, and the place that keeps it judges both against the member it holds: the outbox in the
transaction that appends, a mailbox in memory as it is put in. An address that says for whom is taken only where a
member stands who acts for them: with nobody standing there, or none the mailbox was told of, it is refused at once, and
is not kept for whoever comes. A mailbox judges by whom it was last told of, by an exchange of theirs or by the word of
their confirmation. The router judges the same earlier, as a `<send>` or an `<invoke>` is made and by whom its session
was told of, which spares a write. It may refuse one the store would have taken: where the session was last told of
somebody else there, a person who signed in again since is not reached until it has heard of them, and it is told so as
of any other. A session that was told of no incarnation, or whose instance was unbound, is thus held as every other is.

**What is refused is told to the session that sent it**, by the rows D1 has: row 2, row 3 once it was tried under a
retry policy, row 15 by a note where an outbox judged it; an `<invoke>` ends as one whose peer cannot be reached. The
words say that the address was given for someone who does not act there now, and not who does.

### Each way a session comes to an address

| The way | What holds |
|---|---|
| `_event.origin`, answered in the same macrostep | says for whom; reaches them, or is refused as the incarnation ended |
| `_event.origin` kept: a variable, a table, a set, a `<send>` with a delay | says for whom; judged when it leaves |
| the reply to a request (`service.response.*`, `sce:answers`) | its address by this rule, and its request by §10.7: both |
| what the pool answers in a session's place | addressed to the incarnation that asked (`under`), by no text |
| a computed `targetexpr`, or `srcexpr` of an `<invoke>` | the text it computes, by its form; the plain one reaches nobody |
| `sce:targets="mesh://phone/{instance}"` | admits all three forms, `{instance}` being all past the `/`; it is a route and no grant |
| an entry of `sce:targets`, a `target` or a `src` that writes one instance | plain or with a tag: refused at generation (`mesh/topology-open-machine-named-literally`). `;for=nobody` is taken, and refused where `proof: required` lets nobody stand for nobody |
| `#phone` | refused at generation where it is written, told as a peer nobody bound where it is computed, as before |
| from `_x.principal.instance`, or an id an event carried | plain, so it reaches nobody; `;for=nobody` added, it reaches nobody's incarnation and no person |
| as data: an event, a journal's entry, a store queue, a value of the deployment | by its form. A tag another server gave is of nobody here |
| from a checkpoint | by its form; one of before is plain |
| the origin of a pool's session, a declared peer | no person stands behind either: unchanged |

A tag is no permission. Whoever is given an address may have the server send to it only by a document that does, and it
then reaches the person it was given for. **There is no address of "whoever is there now"**: a document that means the
device and not the person has none, and says it by a value its viewers read (ADR 0152). Neither is one kept for somebody
who is away: what is sent while they are signed out is refused, and the document sends it when it hears of them again.

### What an earlier build left

- **An address in a checkpoint or a table** is plain. It may be a person's, and nothing says whose, so it reaches
  nobody, not even where nobody signed in since. It is refused and told as any other; it is not read as nobody's, which
  would give a person's mail to the anonymous visitor after them.
- **An envelope a checkpoint holds** (`unreleased`) does not say for whom. It is refused as it is released.
- **What an outbox holds** may already be the leak: sent to an address kept too long, under the incarnation that stood.
  The first start ends every incarnation with its outbox (point 3), so none of it is carried, and each session is told.
  Everybody at a device joins anew once, a person by signing in.

### How long an address may be

The longest is the machine's name and 99 bytes: `mesh://`, a `/`, an id of 64, `;for=` and 22. It was 27 less. A script
document holds a text of any length. A `sce-static` one names a bound, and a text past it is never cut: the statement
fails with `error.execution`. Until now no build said that `string[72]` is too short for an address, and the first
device with a long id found it.

**So the build refuses it**, as a new `mesh/topology-origin-past-bound`: a document built with a deployment in which an
instance of an open machine with `members.person` may send to it, that stores an expression of `_event.origin` where the
bound is less than that expression can come to: a variable, a field, a key or an element, a `<param>` of an event's
schema, a `<param>` a child starts with. It names the place, its bound, the machine, and the bound it needs (104 for
`phone`), which is its fix. A shorter bound with a promise that ids are short is not taken: an id is the device's to
choose. A text assigned on from a variable that is long enough is held to its own bound as it runs, as today, and so is
a document built without a deployment.

### A deployment without `members.person`

Nothing of this is in it: every incarnation is nobody's, an address is `mesh://phone/a1`, a send to it reaches whoever
stands, `under` is judged as D1 has it, no secret is kept, nobody is ended by a start and no bound is refused. A test
holds each of these. One that drops the key again keeps addresses with `;for=`: `;for=nobody` reaches whoever stands,
who is nobody, and a tag no one.

### Every language that holds an origin

Only the Rust host core serves an open machine, so it alone makes and judges these addresses. What the others hold:

- **An instance's own machine**, on the Rust or the C++ client or in a page, is sent events by the server, whose origin
  names a machine or a session and no person. It is unchanged. What waits there is held to its person by ADR 0117.
- **An address with `;for=` reaches any of them as data**: a text. The table all of them read
  (`tests/mesh/mesh_target_cases.json`) gains both forms and those that are wrong (`;for=`, two of them, another name),
  and C11, C++, Go, Kotlin, Python and Swift answer all as they answer an instance's origin today: no peer, told as
  unaddressable. The Rust core of a device or a page reads both, has no open machine bound, and tells a send to one as a
  peer it cannot reach (row 1), as it does today. The build's own copy reads both, for the refusals above.

### The model

`docs/formal/PersonAddresses.tla`: a session that keeps an address and sends to it later, incarnations of two persons
and of nobody, told to the session late or never, a secret kept and turned, and the store of an earlier build with a
wrong envelope in its outbox. It checks that what is carried reaches only whom its address was given for
(`ReachesItsOwn`), that an address is good for its person while they stand (`GoodForItsOwn`), that nothing is carried to
a tag of a secret turned (`OfTheSecretInUse`), and that what was sent is carried or told (`Ended`). TLC visits 121,210
distinct states of it, and each of the nine configurations that take something out violates what
`docs/formal/models.json` says of it.

| Taken out | What TLC must find |
|---|---|
| the tag | a person whose own address is refused, since it says nothing |
| that it is of the person and not of the incarnation | a person signed in again, refused what was kept for them |
| the refusal of an address that does not say | one kept too long, carried to another |
| that nobody is one of those it may be of | what was for nobody, carried to the first person who signs in |
| the judgement where it is kept | a session told of no incarnation, whose envelope reaches another |
| the end of every incarnation as a secret is kept | what an earlier outbox held, carried; and what was sent to a tag of the last secret |
| the telling | a session that never hears of it |

### Considered and not taken

- **The incarnation in the address.** No secret is needed, and an address is of nobody after each login. What a document
  keeps of a person for the next day would then reach nobody, which is what it keeps it for.
- **A digest of the person.** Whoever holds an address tries every name of a directory on it.
- **A random tag for each person and instance, in a table.** Nothing says when a row may go.
- **A tag drawn anew for each event.** Two addresses of one person at one instance would not be one key.
- **The plain form for nobody.** It cannot be told from what an earlier build kept of a person.
- **Telling a session that the person changed, and leaving the rest to it.** Each document would have to be right, and
  the telling comes late.

### Order of work

(1) The model, checked. (2) The three forms, their table and every language's copy of it. (3) The secret in the store
contract, the store's layout and sealed form; the address judged in the append, the mailbox and the router; the
checkpoint's field. (4) The two refusals of the build, with their rows in docs/SCE_ACCEPTED_SUBSET.md and the wire
registry. (5) SCE_MESH.md sections 10.7, 10.11, 16.7 and 22.3, docs/SCE_SEALED_RECORD.md, and the entry for whoever
moves a pin. Steps 2 to 5 land together: any one alone refuses what is sent, or lets it pass.

## Open questions

Decided with the acceptance, each as recommended and with its reason.


1. A passkey (WebAuthn) verifier is the application's, with SCE's kit, since a relying party's policy is its own.
2. `_x.quoted` is in the first landing, as a refusal of every quote until a deployment lists one; the syntax is then
   fixed once.
3. The host's word alone renews, and moves `until` and nothing else (D6).

## Sources

Checked in the text on 2026-11-22: Lampson, Abadi, Burrows and Wobber 1992, the DEC report (principals, `speaks for`,
quoting, limited lifetimes and the two sources); RFC 8693 (section 1.1); RFC 9449 (sections 2, 8, 11.2 and 11.4); RFC
9700 (section 2.2); `draft-ietf-oauth-browser-based-apps-25` (sections 5, 6.1 and its abstracts); Pang et al. 2019 (the
two examples of the new enemy); Saltzer and Schroeder 1975 (the principles named); OpenID Connect Core 1.0 (`sub`, a
subject "locally unique and never reassigned" within its issuer; `aud`, `nonce`, `auth_time`; 15.5.2, a hash of a
session's value as the `nonce`); OWASP's Session Management Cheat Sheet (the session id renewed after a change of
privilege); OpenID Connect Back-Channel Logout 1.0 (what it is for). WebAuthn Level 3 (the relying party verifies that
the client data's `challenge` is the one it gave, and its `origin`). None was read through. **Not reached:** Hardy 1988,
for the confused deputy, cited for what is generally reported of it; and, for the decisions that make a person cost
nothing where none is read (2026-11-28), Stroustrup 1994 (section 4.5), the Cargo Book's account of feature
unification and the Rustonomicon's of zero-sized types, each cited for what is generally reported of it; and, for
decision 3 of those as replaced (2026-11-28), the Department of Defense's *Trusted Computer System Evaluation
Criteria* (DoD 5200.28-STD, 1985), cited for its accountability requirement (that actions be traceable to the
individual responsible) as it is generally reported.
