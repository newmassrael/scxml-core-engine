# ADR 0182 — The machines of one deployment that keep their sessions in one store send to each other through it: an envelope is appended by the write that keeps the checkpoint that sent it, and taken in once by the session it names

- Status: Accepted (2026-12-03) under the owner's standing order for this line of records (the most long-term correct
  structure, textbook in its foundations, cost ignored; decided rather than asked), the requester having confirmed the
  scope the same day (section "What the requester fixed"). Proposed the same day under that order. Step 1 of "Order of
  work" is built, a defect fix that needs no record (ADR 0109 D10, amended 2026-12-03); its model (D9) was written and
  checked before any code, as ADR 0113 D8 and ADR 0114 D7 were (step 3); steps 4 to 11, the queue in the store
  contract, the binding in the deployment, the pool's two sides, the window and the wake, the server suite, the
  world's connector and the documents, are built (2026-12-09), with what their building decided in section "Decided
  while building".
- Amended 2026-12-18, under the same order: D5's refusal is of every binding that carries one-way sends, the route of
  a causal group (`delivery: causal`, ADR 0085) among them, under one code, and `deadline_ms:` is refused on each of
  them under one code too.
- Amended 2026-12-20, under the same order: D3's receiver loses nothing across a restore, so a restore from a checkpoint
  that is not clean tells a machine bound over the store no `restored` (SCE_MESH.md section 16.7 row 17), as it tells a
  binding that receives durably and a causal route none.
- Amended 2026-12-25, by ADR 0116 (section "Amendment of 2026-12-25"): a session refuses, by a notice to the session
  that sent it, an envelope whose `sessions.position_from` names a position that will not come, and D6 gives such a
  notice places of its own.
- Amended 2026-12-25, under the same order: D2's key is judged by the build for what is sent by name, as a request's
  is, so a pool may take in the sends of its store alone.
- Date: 2026-12-03
- Requested by: a downstream consumer, routed by the owner on 2026-12-03. Its server holds several keyed pools (in its
  own records: licenses, machines, claims, users); its ADR 0003 D3 sends a command from a session of one pool to a
  session of another (a reservation, a seat, a compensation), and asks that SCE carry it as the deployment states it,
  with durable receipt, since a program that writes the wiring is host code that routes, which its ADR 0003 D1 forbids
  and for which SCE's ADR 0156 D1 (every lane's code generated from documents, seams and a deployment) has no place.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0182" line in the landing that moves it; the
  text each gains is in section "Amendments"):
  - ADR 0107 D3 (a pool sends to another pool of its store through the store) and D4 (an envelope on a store binding
    is keyed by its queue position, and a repeat is dropped by it);
  - ADR 0109 D10 (the write that keeps a checkpoint carries a third kind of append, beside the outbox and the
    journal);
  - ADR 0113 D1 (the key of a pooled sender is the second axis of its identity on a store binding, as the instance is
    on an open machine);
  - ADR 0114 "Not in scope" (the reader of journals reads queues too; a command channel is not a journal);
  - `SCE_MESH.md` §10.9 (a new invariant), §10.11, §14, §14.4, §16.7 row 9 and §19; `docs/SCE_SERVER_DEPLOY.md`
    sections 0, 1, 3 and 10.1; `docs/SCE_ACCEPTED_SUBSET.md` §2.8 and the appendix.
- Scope: the Rust host core (`sce-rust-mesh`), `sce-rust-session-store`, `sce-build` (the deployment, the
  registry, the peer table), `backends/rust/world`, `tests/server`, `docs/formal`. Every other backend refuses the
  binding through the existing registry path (`mesh/codegen-unsupported-transport`), as none of them serves a keyed
  pool (ADR 0109 D0; SCE_MESH.md section 14.4).
- Related: ADR 0045 and SCE_MESH.md section 10.11 (durable receipt), ADR 0107 (D3, D4, D6), ADR 0109 (D1, D10, D15,
  D16), ADR 0112 (a server program is each deployment's), ADR 0113 (D1, D2, D5), ADR 0114 (D2 to D4, D7), ADR 0156
  (D1, D8), ADR 0178 (D6).

## Context

### What a pool can do today

- **A pool sends through the one transport its program gives it.** `Pool::new(machine, config, factory, store,
  transport, environment)`; every session sends through `SessionTransport<T>`, which wraps it and notes each request
  so its reply finds the session. The transports on main are the `https` server's mailbox, `wss`, `zenoh_inbox`,
  the reconnecting wrapper and the simulation host's `SimTransport`. None hands an envelope to another pool. Two pools
  of one process are joined today only by a socket to itself, wired by the program.
- **The event journal (ADR 0114) is a durable channel between the pools of one store, of the wrong shape for a
  command.** Its entries are appended in the checkpoint's transaction and a follower takes each in once by a position
  kept in its checkpoint; that is the mechanism a command needs. But a journal is a broadcast of facts: a follower
  reads the whole journal of a machine, an entry names no addressee and has no answer, and every entry must carry the
  key field of every follower.
- **A request in flight does not survive a restore** (SCE_MESH.md section 10.11; `docs/SCE_ACCEPTED_SUBSET.md`
  §2.15), and a pool routes a reply to its session by an in-memory map of wire ids.

### Durable receipt from a pool collides (order of work, step 1)

Read from the tree and stated by a test (`backends/rust/mesh/src/checkpoint.rs`,
`two_senders_under_one_name_share_one_durable_stream_and_one_loses_its_envelope`):

- A router keeps durable receipt per peer *name*: `Peer` holds one counter (`next_sequence`), one sender's side
  (`DurableOut`) and one receiver's mark (`DurableIn`) for each name (`router.rs`, `struct Peer`); a durable
  envelope takes the peer's next number (`write_envelope`), and a received one at or below the mark is dropped as a
  repeat by its number alone (`Router::receive_from`).
- Every session of a pool has a router of its own, built by `peers::Machine::router` with the machine's one name
  (`Router::new(self.name, ...)`, called by `Pool::endpoint_for`).
- So two sessions of one pool sending durably to one peer both number from 1. The peer takes the second session's
  envelope for a repeat of the first's and drops it, and its acknowledgement, cumulative by number, then releases the
  second session's envelope too, which no checkpoint of the peer holds: the envelope is lost, and the sender holds
  nothing to send again. The mirror case is the same: one stream sent durably to a pool is spread over its sessions,
  none of which sees the numbers one after another, which is why a pool already refuses `ordering: required`.
- What kept it from happening in a generated deployment: the peer table applies durable receipt only to a dialing
  `https` binding (`Machine::router`), and a pool has no call that hands a `200`'s `LinkEvent::Carried` to a
  session, so a pool that dials durably holds what it sends until its window refuses every send; on `wss` and
  `zenoh_inbox` nothing of a pool declares it at all, though the deployment accepted the binding. The one durable
  binding that works from a pool is the `https` binding it accepts: its outbox is numbered by the store, one stream
  per client whatever session appended to it (ADR 0109 D10), and the server acknowledges a dialing client by the
  exchange, with no number of the session's.
- Step 1 therefore fails closed: every durable binding a keyed pool is an end of, other than an `https` binding it
  accepts, is refused (`mesh/deploy-invalid-sessions`, naming the binding). A durable stream *from a pool over a
  network* would need the sending session in the stream's identity, which ADR 0113 D5's completion records give an
  open machine; it is not needed now (section "What the requester fixed") and is left to a record of its own.

### What the requester fixed

The questions of the plan, answered by the requester on 2026-12-03:

1. **One store.** Every pool of its server keeps its sessions in one session store; a pool may run as several
   processes over that store. No network binding between pools is needed now.
2. **Client requests keep their immediate answer** (its ADR 0002: a management tool or a device asks and is answered
   at once). **A command between aggregates becomes a send whose result arrives later as a message** (Helland's form),
   not a request that waits.
3. **FIFO per (sending session, receiving key)** is enough. Order across keys is kept by the process manager, a
   statechart of the consumer's.
4. **The window is a setting of the deployment, with a default SCE chooses.** The consumer starts from the default.
5. (For a later record, section "Not in scope".) The key-encryption key, TLS files and credential stores are read
   from paths the deployment names, secrets come from service-manager credentials or the environment, and the only
   route beside the Mesh binding is one liveness and readiness path.

## The textbook structure

- **Entities that change one at a time, joined by messages** (Helland, "Life beyond distributed transactions", CIDR
  2007). An entity (here a session, one key of one machine) is the unit of serialisation; nothing is transacted across
  two of them. A message between them is delivered at least once and taken in idempotently, and what an entity knows
  of its partner it keeps in its own state. A command's result is another message, not a held call.
- **A write to two places is one transaction or is wrong** (the transactional outbox; ADR 0109 D10, ADR 0114 D1). The
  envelope a session sends and the state that sent it are written together.
- **The idempotent receiver keeps its position with its effect** (Kleppmann 2017, *Designing Data-Intensive
  Applications*, chapter 11; ADR 0114 D4): the consumer's offset is written in the transaction that applies the
  message, so a message handed again is dropped exactly, with no window.
- **A reader reads below the horizon** (ADR 0114 D3): a position may be taken before it is visible, and a reader that
  passes one never sees it.
- **A long-running process across entities is a saga** (Garcia-Molina and Salem, "Sagas", SIGMOD 1987): each step is
  one entity's transaction, and a failure is answered by a compensating step. Both are statechart transitions of the
  documents; the binding only carries the messages.

## Decision

### D1. A store binding joins two machines whose sessions are kept in one store

A binding may declare `transport: store`. It joins two machines of one deployment whose sessions one session store
keeps, each through its own handle of that store (`SessionStore::machine`, ADR 0114 D2). It is a registry entry
served by the host core (`served_by: HostCore`), Rust only; every other backend refuses it through the existing path
(`mesh/codegen-unsupported-transport`), with no code of its own.

- **Both ends are keyed pools.** A machine that is one session declares `sessions: { key_from: none }` (ADR 0114 D4,
  amended 2026-11-28), and is a pool of one key. A store binding with an end that is not a pool is refused.
- **One store is one device.** The deployment does not name stores; the program opens one per device it runs
  (`docs/SCE_SERVER_DEPLOY.md` section 1). A store binding between machines of two devices is refused where the
  deployment is read. At start the pool checks that the two handles are of one store: a store keeps an identity it
  draws when it is first created, and a pool given a handle of another refuses to start (`PoolError`), so a program
  that opened two files is told before anything is sent.
- **Several processes, one store.** A pool may run as several processes over the store (requester, point 1); each
  key is served by the process that holds its lease (ADR 0107 D6), as today.
- **No network.** Machines in two stores are joined by `https` or `wss`, never by this binding; a store shared by
  several devices is not in scope (ADR 0114 "Not in scope", kept).
- **What a pool already refuses, it refuses here:** `ordering: required`, `delivery: causal` (SCE_MESH.md section
  14.4). `receipt:` is not read on a store binding: its receipt is the store's, durable by construction (D2, D3), and
  a `receipt:` key on it is refused as a key the binding does not read.

### D2. Sending is an append in the write that keeps the checkpoint that sent it

An envelope a session sends over a store binding is not transmitted. The write that keeps the checkpoint holding the
macrostep that produced it appends it to the binding's queue in the store (`Write::queue`, beside `Write::outbox` and
`Write::journal`), in the same transaction, at a position the store gives (ADR 0114 D3's positions, one sequence per
queue). Nothing leaves before its checkpoint, which is SCE_MESH.md section 10.11's rule; here nothing else is needed to
make it durable: there is no acknowledgement, no resend and no sequence number of the router's. The group commit (ADR
0109 D15) batches the appends with the checkpoints, and the lease's fence (ADR 0107 D6) refuses a write, appends and
all, from a process that lost the key.

**A queue is one per store binding**, a pair of machines in one direction: the sender's machine and the receiver's.
Each row holds the envelope, its position, the **sending session** (machine and key, D4) and the **receiving key**,
both written by the sender's process when it appends, so the receiver never reads a field of the data to route it:

- an envelope addressed to a session by its origin (`<send targetexpr="_event.origin">`, D4) names its key;
- any other is keyed by the receiving pool's `key_from` applied to the envelope, by the one function the receiving
  pool reads a key with (`Pool::key_of`, moved where both sides call it; ARCHITECTURE.md, zero duplication). The
  build knows the receiving machine's `key_from` from the same deployment; `key_from: client` keys by the sending
  machine's name, as a link's name is the client on any binding. An envelope whose key cannot be read is refused at
  admit, in the sender's session, as `error.communication` with the reason the receiving pool would have given.

(Amended 2026-12-25.) **The build holds what is sent by name to the key.** A pool keyed by `data.<field>` was judged
against the requests it serves and the entries it follows alone, so one that takes in nothing but the sends of this
binding, which is what a command between two entities is (D5), was refused as a pool nothing gives a key to, and one
that serves requests too learnt at admit that a send carried none. The events a machine bound to it over the store
sends it by its name are read from that machine's document and held to the same rule as a request
(`stored_events`, `sce-build/src/mesh/topology.rs`; `mesh/deploy-sessions-key-not-in-request`): a schema the
receiving document imports, which declares the field as a key. A send whose event is an expression is no name the
build can read, and is refused at admit as before.

### D3. Receiving is the follow reader, generalised

The receiving pool reads each queue it is bound by in position order, up to the horizon (ADR 0114 D3), and hands each
envelope to the session its receiving key names, as an external event. The rules of the journal's reader (ADR 0114 D4,
amended on landing step 4) hold unchanged:

- each session keeps, in its checkpoint, the last position it took in of each queue, written with what the envelope
  did, and drops one at or below it as a repeat: exactly, with no window;
- the reader hands a key its envelopes in the order of their positions; one handed and lost is handed again before any
  later one of its key;
- the reader's mark (`keep_read`, kept in the store by the receiving machine and the queue) is the position through
  which every envelope it read was taken in by a durable checkpoint; a process that starts reads on from it;
- an envelope of a key another process holds is that process's to hand;
- `sessions.max_inbox` and `sessions.max_live` stop the reader, and nothing is dropped.

(Amended 2026-12-20.) **A restore loses nothing a peer sent over the store.** `restored` (SCE_MESH.md section 16.7
row 17) tells a restored machine that a peer's envelope may have been taken in after its checkpoint and lost with the
process, and so it is told of a route that can lose one and of no other. This one cannot: the row is in the store
before the receiving session takes it in (D2: appended in the transaction that keeps the sender's checkpoint), its
position is written only with what it did (the session's `queues`, in the same write as its state), and the reader's
mark, below which rows are deleted, passes it only once a durable checkpoint of that session holds the position. A run
that took the row in and was lost leaves the row above the mark and its position out of the restored checkpoint, so the
reader hands the restored session the row again, in its order (`pool/reader.rs`, a row lost is handed again), and it
takes effect once. The router's restore therefore exempts a machine bound over the store as it exempts a binding that
receives durably, an instance judged by its records and a causal route, by one question each restore asks of every
source (`Router::loses_nothing_across_a_restore`, `backends/rust/mesh/src/router.rs`). Before this amendment a session
restored after a kill was told `restored` of every store peer, and a document that read it as a lost answer acted on a
loss that had not happened.

**One reader for journals and queues.** The reader is moved out of `pool/follow.rs` into one module that both read
(order of work step 6), with no change of behaviour; a queue differs from a journal in what it routes by (a column the
sender wrote, not a field of the entry) and in what it keeps (D6).

### D4. A pooled sender is (machine, key)

On a store binding the identity of a sender is the pair **(machine, key)**, as on an open machine it is (machine,
instance) (ADR 0113 D1). It is what the store wrote from the write's own session, not what an envelope says: the store
appends a row for the session whose lease and fence the write was judged under, so no session can send as another
(the analogue of SCE_MESH.md section 10.9, invariant 10, and a new invariant 12: on a store binding every container of
sender state keys on the pair, and the pair is the write's).

- **An origin that answers.** `_event.origin` of an envelope from a pooled session is
  `mesh://<machine>/<key>`, the key percent-encoded as one path segment (RFC 3986 section 3.3), as ADR 0113 D2 encodes
  an instance. A document answers with `<send targetexpr="_event.origin">`, and no author builds an address. The
  empty key of a pool of one (ADR 0114 D4) is the empty segment, `mesh://<machine>/`.
- **A key is not an instance id.** It keeps its own bound (the pool's key bound, at most 256 bytes; SCE_MESH.md
  section 14.4), and never travels in envelope key 21, which stays the instance's: on this binding no envelope crosses
  a wire, and the pair is two columns of the row. A `sce-static` document's origin value is bounded by the build from
  the key bound and the machine names of the deployment.

### D5. A store binding carries sends; a command's result is a later send

A store binding carries one-way envelopes: `<send>` and the send that answers it. A request that waits for a reply
(`<invoke type="sce:mesh-rpc">`) whose target is reached by a store binding is refused where the document is checked
against the deployment, with a code of its own and its appendix row. The reasons:

- Helland's form, which the requester chose (point 2): a command between entities is a message, and its result
  another message, which the commanding session takes in as any event, keeps in its state, and may wait for with a
  timeout of its own (`<send delay>` to itself), so a restore loses nothing in flight.
- A held request is the one thing a store binding could not keep: its correlation lives in a router's memory and ends
  at a restore (SCE_MESH.md section 10.11), and keeping it across one would put a second, weaker promise beside D2's.
- Client requests are not touched: a client of the `https` binding still asks and is answered at once (requester,
  point 2).

(Amended 2026-12-18.) The rule is of a binding that carries one-way sends, whatever makes it one, and the route of a
causal group (`delivery: causal`, ADR 0085, section 3.2) is another. Every member of the group is delivered what is
sent on the route, so none of them is the responder a request waits for; and the route carries the changes its layer
tags, while every core wrote a request past the layer, so each member refused it on arrival and it was never answered.
No core could run a document the build accepted. The cause an author is told, and the repairs, are the same: the
binding holds no request, so ask with a send and take the answer as a later send, or bind the peer so that it carries
a request. So it is one diagnostic, `mesh/topology-request-over-one-way-binding`, which names the setting that makes
the binding one-way, and not a second code; the code it replaces named the store alone. It is made in one place, for
every backend, where the bindings a document reaches are known (`sce-build/src/mesh/topology.rs`).

A setting that can have no effect is not accepted, so the same judgement refuses the binding's `deadline_ms:`: it is the
deadline of a request whose `<param>` gives none (SCE_MESH.md section 9.5), no such request is held there, and nothing
else reads it, in the generator or in a host core. The refusal is `mesh/deploy-deadline-on-one-way-binding`, made when
the deployment is read and before any document is, over the store and over a causal group alike; the store's was
`mesh/deploy-invalid-store-binding` before. It stands at the key, and its fix removes it. Which bindings carry one-way
sends is asked of one function by both refusals (`BindingConfig::one_way`, `sce-build/src/mesh/deploy.rs`), so neither
can come to name a binding the other does not.

### D6. A window bounds a queue, and a queue keeps only what is not yet taken in

- **The window is the deployment's, with an SCE default.** The binding declares `window: <n>`, at least 1; absent, it
  is 1024, the default of an `https` client's `mailbox` (`HTTPS_DEFAULT_MAILBOX`), the other durable window a
  pool's sessions share. A send admitted while the queue holds `window` envelopes not taken in, with those this
  process's sessions produced and no write appended yet, is refused at admit as `BACKPRESSURE_DROP` (SCE_MESH.md
  section 16.7 row 9): a send that was never accepted is told, and nothing accepted is dropped. The places are taken
  at admit and given back when the reader's mark passes the envelope, or when the session that held it was dropped
  before a write appended it, as the `https` outbox's window is (`Outboxes::window`, `unreserve`).
- **Across processes the bound is per process.** A process counts the store's depth as last read and its own
  reservations; it cannot see what another process reserved and has not yet appended. A queue therefore holds at most
  `window` times the number of processes that send on it. The exact bound would take a write of the store per send,
  before the macrostep's own; the per-process bound costs nothing and is stated in `docs/SCE_SERVER_DEPLOY.md`.
- **A notice of a refusal has places of its own** (amended 2026-12-25; ADR 0116, "Amendment of 2026-12-25", item 5).
  The notice a session sends back for an envelope it refuses (`sendRefused`) is admitted while the queue holds fewer
  than twice `window`, so that two machines that refuse each other's envelopes never wait for each other's places; one
  that finds none leaves the envelope it answers in the queue, to be read again. A queue on which refusals are told
  therefore holds at most twice `window` times the number of processes that send on it.
- **Retention.** An envelope is deleted once the reader's mark passes it: unlike a journal, a queue keeps nothing taken
  in. There is no expiry: an envelope waits for its receiving key however long, as a command must.

### D7. A wake in one process, a poll across processes

The committer tells the receiving pool, after the commit that appended to a queue it reads, which queues moved, so a
hop within one process costs no poll interval. A pool in another process on the same store reads on its own loop, as a
follower does (`Pool::follow`, called by the host); its interval is the host's.

### D8. Order: FIFO per (sending session, receiving key)

A sending session's envelopes on one queue take positions in the order of its writes, and the reader hands a key its
envelopes in position order (D3), so the envelopes one session sends one receiving key are taken in in the order they
were sent. Nothing is promised across keys or across sending sessions (requester, point 3); a process that needs an
order across keys is a statechart that keeps it, the process manager of the requester's design.

### D9. The protocol is a model before it is code

`docs/formal/StoreQueue.tla`, judged by `sce-codegen formal models` and registered in `docs/formal/models.json`,
written and checked before any code of steps 4 to 11, as ADR 0113 D8 and ADR 0114 D7 were. It models two sending
sessions of one machine and two receiving keys of another, held by two processes that take over each other's leases,
crashes of either side at every write, positions taken in one order and committed in another, and the window.

- **Its bounds.** No one configuration holds all of that within what TLC explores: two keys with two fences of each
  lease did not finish in 90 minutes on 8 workers. The bounds are chosen by the small-scope method (Jackson, *Software
  Abstractions*): every dimension is at two in some configuration TLC explores whole. `StoreQueue.cfg` has two keys
  and one fence, so a lease is taken over only once its process stopped (236,105 states). `StoreQueue_two_fences.cfg`
  has one key and two fences, so a lease is taken from a process that still runs (7,186,564 states).
  `StoreQueue_two_sends.cfg` has two sends of each session and a window of one (288,938 states). `StoreQueue_live.cfg`
  has two fences and a window of one (2,794,391 states). Each part's mutation runs within the bounds of a
  configuration that holds, so a violation shows the part is needed where the whole is shown to keep its promise;
  the mutation of the fence needs the lease taken from a running process and runs in the bounds of the two fences.
- **What it refines.** For each stream of (sending session, receiving key), `ReceiptService.tla` (everything
  committed is taken in once, and nothing a durable checkpoint of the receiver took in is lost) and `OrderService.tla`
  with `Durable` (taken in in increasing order, nothing passed over). These are the connector's promise that ADR 0156
  D8 composes a deployment by, and ADR 0178 D6 generates the simulated store connector from it (step 10). A new
  promise module is written only if the refinement mapping shows the two do not state it.
- **What it checks.** `AppendOnce` (a send makes one row), `TakenOnce` (each row takes effect in exactly one durable
  checkpoint of its receiving session), `NothingLost` (no crash or lease takeover loses a row a durable checkpoint
  wrote), `FifoPerPair`, `Bounded` (a queue holds at most `window` times the processes), and, under fairness,
  `Delivered` (every row is taken in in the end).
- **Each part is shown to be needed** by a run with it taken out, which must find a violation: the append in the
  checkpoint's transaction; the fence on the write; the position written with the effect; the horizon; the mark kept
  only below what durable checkpoints took in; deletion only below the mark; the in-order re-hand of a lost row; and
  the sender's identity as the pair (with the machine alone, two sessions' rows are one stream, the failure of step 1).
- Its numbers (states, runs, what TLC found) are written into this record before step 4 starts.

## Amendments

The text each amended record gains on acceptance, under the decision it amends:

- **ADR 0107 D3.** A session of a pool sends to a session of another pool of its store through the store (ADR 0182):
  its envelope is appended by the write that keeps its checkpoint, and taken in once by the session the envelope's
  receiving key names. A pool still serialises a key's inputs by its own run to completion; the binding adds no lock.
- **ADR 0107 D4.** On a store binding a repeat is told by its queue position, which the receiving session keeps with
  its effect, so it is dropped exactly and with no window (ADR 0182 D3); a held request is not carried there (D5).
- **ADR 0109 D10.** The write that keeps a checkpoint carries the session's queue appends (`Write::queue`, ADR 0182
  D2) beside its outbox appends and its facts, one transaction for all. The window of a queue is shared by a pool's
  sessions as `mailbox` is (ADR 0182 D6). (The refusal of a pool's durable binding other than an `https` binding it
  accepts, amended 2026-12-03, stays: a store binding has no durable receipt of the router's.)
- **ADR 0113 D1.** On a store binding the identity of a sender is (machine, key): the key is the second axis of a
  pooled sender as the instance is of an open machine's, held to the write the store judged rather than to a link
  (ADR 0182 D4). Its origin is `mesh://<machine>/<key>`; envelope key 21 stays the instance's alone.
- **ADR 0114 "Not in scope".** A journal several stores share stays out of scope. A command between the pools of one
  store is not a journal's: it is ADR 0182's queue, addressed, one-way and deleted once taken in. The reader of D4
  reads both, from one module.

## Not in scope

- **Generating the server program.** A deployment's server program stays each deployment's, its composition root
  (ADR 0107 and ADR 0109 "Not in scope"; ADR 0112, confirmed 2026-11-22). Generating it from the deployment is the
  direction of ADR 0156 D1 and ADR 0178 D1, and it is a separate, later record, for three reasons. It comes after
  this one: the store binding removes the last wiring a program writes between machines, so a generated program has
  nothing between machines left to compose by hand only once this has landed. It reverses an owner's decision (ADR
  0112's composition root), which is a decision of its own and not a step of this one. And it needs decisions this
  record has no ground for: how a deployment names what stays outside the program by reference (the key-encryption
  key's source, TLS files, the credential stores, secrets from service-manager credentials or the environment), and
  the one route beside the Mesh binding the requester needs (liveness and readiness, its point 5). The requester's
  answers are kept for it.
- **A network binding between pools**, and with it durable receipt from a pool over `wss`, `zenoh_inbox` or a
  dialing `https` binding, which needs the sending session in the stream's identity (ADR 0113 D5's completion
  records). Refused today (step 1); a record of its own when a consumer needs it.
- **A request that waits across a store binding** (D5).
- **Order across keys or across sending sessions** (D8): the process manager's.
- **A store several devices share**, and a journal several stores share (ADR 0114).
- **The compensation of a saga**: a statechart transition of the documents, which the binding carries like any send.

## Consequences

- A command between the aggregates of one server is a `<send>` in a document and a `transport: store` line in the
  deployment; no program code routes it, and it is lost by no crash, restart or lease takeover.
- A session's send to another pool costs no round trip and no acknowledgement traffic: it is rows in a write the
  session makes anyway.
- A command's result is a message the commanding session takes in, so a document states its own timeout and its own
  compensation.
- The reader of journals becomes the reader of queues too; its rules are proved once (D9 and EventJournal.tla).
- A pool's durable bindings other than the accepting `https` one are refused (step 1), so a deployment that declared
  one, and was silently not kept, is now told.

## Alternatives rejected

- **An in-memory hand-off between the pools of one process.** It loses an envelope on a crash between the sender's
  commit and the receiver's, and is wrong once a standby takes a lease (`docs/SCE_SERVER_DEPLOY.md` section 6).
- **The journal as the command channel.** A broadcast, unaddressed, with no answer, and every entry would carry every
  follower's key field: the facts would carry the shape of the deployment that reads them.
- **A socket to itself** (`wss` within one process). A network failure mode inside one process, acknowledgement
  traffic the store makes unnecessary, and, from a pool, the collision of step 1.
- **Durable receipt keyed by (machine, key) in the router, over the existing links.** Each receiver would keep one
  mark per sending session for ever, or retire marks by a lease of the sender's it cannot see; ADR 0113 D5's
  completion records are that design, and they are a network binding's, not needed within one store, where the
  receiver's position with its effect is exact.
- **A request that survives a restore** (the plan's first D5). It keeps a weaker promise beside the store's for a
  shape the requester does not use (D5).

## Order of work

Each step is one commit with the tests that fail without it.

1. (landed 2026-12-03) test: two routers of one machine share one durable stream and one loses its envelope
   (`checkpoint.rs`); fix: a keyed pool's durable binding other than an `https` binding it accepts is refused
   (`mesh/deploy-invalid-sessions`; ADR 0109 D10, amended).
2. (accepted 2026-12-03) docs: this record, Proposed; accepted by the owner with the requester.
3. (checked 2026-12-03) docs: the model (D9), its configurations (each part taken out among them) and its row in
   `docs/formal/models.json`; TLC confirms it, and its numbers are written into D9, before any code.
4. (built 2026-12-09) feat: the queue in the store contract (`sce-rust-session-store`): `Write::queue`, positions and
   the horizon, `after`, the reader's mark, deletion below it, the store's identity (D1); `MemoryStore`, `SqliteStore`
   (a layout of its own), `Sealed` (a queue row sealed to its queue and position, with a re-seal pass); the conformance
   kit, with two transactions committed out of order, a crash at every write and two processes.
5. (built 2026-12-09) feat: `transport: store` in the registry, the deployment's parse and checks (D1, D5, D6), the peer
   table's link kind, and each refusal with its code and appendix row; diagnostic goldens of the refusing backends move.
6. (built 2026-12-09) refactor: one reader for journals and queues, moved out of `pool/follow.rs` with no change of
   behaviour.
7. (built 2026-12-09) feat: the pool's sending side (D2), receiving side (D3) and the sender's identity and origin (D4),
   with the shared key function.
8. (built 2026-12-09) feat: the window at admit and its places (D6), the committer's wake (D7), and the metrics names in
   the registry of `docs/SCE_SERVER_DEPLOY.md` section 10.1.
9. (built 2026-12-09) test: the server suite (`tests/server`): two pools on one store killed at random points of commit
   and reading, two processes on one store, a lease taken over with envelopes in the queue, a full window refused at
   admit, a command answered by a later send, and a compensation sent after a refusal; each run takes every envelope in
   once and loses none.
10. (built 2026-12-09) feat: the store connector in `backends/rust/world`, generated from D9's promise (ADR 0178 D6).
11. (built 2026-12-09) docs: `SCE_MESH.md`, `docs/SCE_SERVER_DEPLOY.md`, `docs/SCE_ACCEPTED_SUBSET.md`, and the "Amended
    by: ADR 0182" lines of ADR 0107, 0109, 0113 and 0114, held by a test to section "Amendments".

## Decided while building

What building steps 4 to 11 decided that the decisions above leave open, each with its reason.

1. **An envelope is given as a fact's data is** (`Enqueue::envelope` is a `FactData`): the bytes, or what makes
   them once the row's position is known. A sealing store binds a row to its queue and its position by the wrapped
   store's call inside the transaction that gives the position, as it binds a journal entry (ADR 0114 D8), so no
   second way of making bytes at a position exists. The committer (`sce_rust_mesh::commit`) holds bytes alone and
   refuses the other, as it refuses a fact whose bytes are made at its position: a store that makes them wraps the
   store the committer commits to.
2. **A mark above the horizon is refused as a journal's is** (`PastHorizon`, its message now naming the horizon of
   either), not by a second error of the same meaning.
3. **The mark deletes in its own transaction** (`QueueStore::keep_queue_read`) every row at or below it, so a queue
   holds only what is not yet taken in, and its depth (`QueueStore::queue_depth`, D6's count) is a count of rows.
   A queue's last position given is kept in its head, which a deletion does not move, so no position is given
   twice after its row is gone.
4. **The identity is drawn by the store, once.** `SqliteStore` draws sixteen random bytes from SQLite's own random
   source in the transaction that lays out layout 16, for a new file and for an earlier one brought to it, and no
   write moves them. The store in memory, which never leaves its process, draws its process's id and a number no
   other store of the process took, the first time it is asked.
5. **Under a sealing store** (`Sealed`, ADR 0109 D8) a queue is named by its two machines in the clear, as the
   wrapped store already names the sessions of a machine by the handle's machine in the clear; a row's sending key
   and receiving key are kept as their entries; and its envelope is the record of `[sending key, receiving key,
   envelope]`, sealed for the store `queue` and bound to the queue's two names, each after its length, and the
   position, so a record moved to another row does not open, nor one whose entries were changed. A re-seal pass
   (`Sealed::reseal_queues`) reads every queue a page at a time (`QueueStore::queues_after`) and replaces each row's
   envelope only from the bytes it read (`QueueStore::reseal_queued`), as every other pass does.
6. **The kit's out-of-order history is the journal kit's**, its `Commit` and `Forced` taken from
   `journal_conformance` rather than written again; the kit is itself held to a store that gives positions as a
   transaction begins and to five that break the contract, each of which it refuses. "Two processes" are two
   handles of one file, each a connection of its own; "a crash at every write" is a trigger that refuses each row a
   write that queues writes, the process that made it gone before another opens the file.
7. **Both ends declare a store binding** (step 5). Each end names the other (`#peer`, `transport: store`), and a binding
   the other end does not declare back is refused (`mesh/deploy-invalid-store-binding`): each end's peer table names the
   queue it appends to and the queue it reads, and a machine reads only the queues of the peers its table holds, so a
   binding declared by one end alone would append rows no session ever reads. The keys a store binding does not read are
   refused under the same code, its message naming the key: `receipt:` (D1), and `retry:` and `auth:`, since nothing is
   transmitted, sent again or refused by the peer; `deadline_ms:` is refused by D5 as amended.
   `window` is a positive integer that fits 32 bits.
8. **A send is keyed by the receiving pool's keying as its own build reads it** (step 5). The peer table of the sending
   machine carries, for a store peer, `PeerLink::Store { window, key_from, max_key_bytes }`, the last two read from the
   receiving machine's document by `topology::store_peer_pools`, the resolution that machine's own build makes, so the
   two ends cannot key one envelope two ways. The key is read by the one function the pool reads a received envelope's
   key with (`sce_rust_mesh::key`), moved out of the pool for both to call.
9. **A pool bound over the store is given its queues as it is made** (step 7; amended by ADR 0107, D3, of 2026-12-27,
   which gave every pool one constructor). `KeptIn::queues` takes the machine's `QueueStore` and a `Queues` the pools of
   one process share, and `Pool::new` refuses a machine with a store peer that was not given them
   (`PoolConfigError::Missing`), as it refuses one bound to an open machine. The check of D1 that the two handles are
   of one store is made there, before anything runs: the first pool joins the `Queues` to its store's identity, and a
   pool given a handle of another store, or of one that does not answer its identity, is refused as
   `PoolConfigError::StoreNotJoined`, a configuration error rather than a `PoolError` of a running pool.
10. **A session of a pool bound over the store is named `<machine>/<key>`, the key in one spelling** (step 7). A sending
    router holds what it sends a store peer under that name (`peers::store_session`), and a receiving one tells an
    envelope as sent by `mesh://<machine>/<key>`. The key is spelled one way (`key_segment` of the Rust runtime: each
    unreserved character of RFC 3986 as it stands, every other byte `%` and two uppercase hexadecimal digits, the empty
    key the empty segment), so one key has one name and an origin a document answers routes to the session it came from;
    a spelling that is not that one names no session. An instance id is spelled as it stands, so an instance's origin is
    a session's too, and the router tells the two by the binding the machine is bound by.
    `tests/mesh/mesh_target_cases.json` gains a `session` column, read by the cores that serve a keyed pool; every other
    core reads `peer` alone.
11. **A receiving session keeps its positions as a member of its checkpoint** (step 7): `queues`, the position of the
    last envelope it took in of each queue by the sending machine, beside `followed`
    (`schemas/sce-mesh-checkpoint.v1.schema.json`). A repeat is the session's to drop, so the core's duplicate window
    does not run on a store binding (its registry row supplies deduplication). The reader reads at most `QUEUE_PAGE`
    (256) envelopes of a queue in one call and holds at most `QUEUE_WINDOW` (4096) read and not yet taken in, as the
    reader of a journal is bounded.
12. **The window is counted by the process's `Queues`** (step 8): a queue's depth is read from the store at the queue's
    first use, when its window looks full and when the process's own reader passed what was taken in, and moved by what
    the process's writes appended since. The wake of D7 is `Queues::watch`: the receiving machine's watcher is called
    with the sending machine's name once a write that appended to a queue it reads is durable. The metrics names are
    `sce_pool_queue_depth` and `sce_pool_queue_refusals_total`.
13. **The invariant D4 adds is SCE_MESH.md section 10.9's invariant 13**, not 12: ADR 0116 had numbered its own 12 by
    the time this record's documents were brought to it.
14. **The server suite holds an order saga of two pools on one store** (step 9): an order reserves items of another
    pool, each item answers by a later send to the order's origin, and an order one of whose reserves was refused, or
    refused at admit by a full window, compensates by releasing what was reserved. Its runs are
    `pools_on_one_store_killed_take_every_envelope_in_once` (kills at random points of commit and reading),
    `two_processes_on_one_store_take_every_envelope_in_once` (a second process stalled past its lease, so a lease is
    taken over with envelopes in the queue) and `a_send_past_its_queues_window_is_refused_at_admit`.
15. **The world's store connector draws, and is not generated** (step 10). ADR 0178 D6 generates a seam's simulated
    world from the contract its document states, and has a connector's in-memory implementation draw its choices from
    the host under its promise. The promise of a store binding (`ReceiptService.tla`, and `OrderService.tla` with
    `Durable`) leaves the store one choice, when each envelope is taken in, which the world draws from the seed for each
    envelope, no earlier than the one its stream holds before it (`World::store_delay`); it loses, repeats and reorders
    nothing. A session of a keyed pool is an actor named as the store names it (`World::add_session`), whose checkpoint
    the world keeps after each drive, the write appending what it sent over the store, and a monitor is shown each
    append and each take as `Fate::Queued` and `Fate::Taken`. D9 said step 11; the connector is step 10's.
16. **What a dropped session was handed goes back with it** (2026-12-27). The model's `Drop`, with the part `InOrder`,
    hands a dropped session's key again from the mark. The pool did so for the rows the session had taken in, and left
    those that waited in its inbox to the session loaded next, which took them in first and dropped the lost ones as
    repeats, in a queue as in a followed journal. A session is now let go unsaved in one place (`Pool::let_go`), for a
    reason of a closed set (`LetGo`), and there its inbox gives back the rows it holds, under a new serial, so that a
    reader that judged the lost row to be out puts none behind it. `pool/tests/dropping.rs` holds each reason to
    `InOrder`, and does not compile without a case for a new one; the mutation that takes the part out of the code is
    in `sce-build/tests/mutations/a_dropped_sessions_rows_are_handed_again_in_order_rust.cases`.

## Open questions

Decided here as recommended, each with its reason; the owner may reverse any at acceptance.

1. Whether the binding is named `store`. Yes: it names what joins the two machines, as `https` and `wss` do.
2. Whether a queue is one per binding or one per receiving machine. Per binding: a receiving session then keeps one
   position per machine that sends to it, a number the deployment fixes, and a busy sender does not stand in front of
   another in one sequence.
3. Whether the window is exact across processes. No (D6): exact would cost a store write per send.
