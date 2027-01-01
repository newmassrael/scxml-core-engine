# Running an SCE server

A server, in the sense of `docs/adr/0107-a-server-keeps-a-durable-session-per-key-and-a-client-reaches-it-by-mesh-over-http.md`,
is a statechart served as a pool of sessions, one per key, kept across restarts in a session store, and reached by
clients over the Mesh `https` binding. This document is the runbook for the operator of such a server: what to
configure, what a restart and a standby process do, what the clients need of their network, what to back up, and how
to tell a session that is stuck from one that is idle. Every key name and default below is taken from the code or
from SCE_MESH.md, and each says where.

Amended by ADR 0112 (`docs/adr/0112-a-generated-machine-is-served-as-a-pools-session-by-sces-adapter-and-one-kit-holds-every-session-machine-to-the-pools-contract.md`):
a generated machine is served by SCE's adapter (section 1), and the upgrade in place is held under load (section 4.2).

Amended by ADR 0116 (`docs/adr/0116-a-person-stands-behind-an-instance-by-a-delegation-the-server-holds-and-what-a-document-reads-of-them-no-sender-can-write.md`):
the store keeps who each fact of the journal was said for (layout 13, section 3), and the audit log who each entry a
run appended was made for (D7); and what each fact was decided having read (layout 14, section 3; D5), and a follower
holds a request until it has read as far as the request asks (`sessions.position_from`, section 2.2; D5), and an
envelope a machine bound over the store sent it (section 2.2; amendment of 2026-12-25).

Amended by ADR 0109 (`docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md`),
and brought to every step of it that landed by its step 15:

- D1 and D2: what a client may cost the server, and the edge's rate limits (section 2);
- D3: the credential store, its tokens and its pins (sections 0, 1, 3 and 5);
- D4: the server's outbound HTTP, built with a destination policy (sections 0 and 1);
- D5 to D7: the key ring, its key-encryption key and its keys (sections 0, 1, 3 and 8);
- D8: the store sealed at rest, its keys, their rotation and what an SQL read of it shows (sections 3, 8 and 9);
- D9: message signatures, the `key` authenticator and the deploy keys `sign`, `verify` and `max_skew_ms` (sections 0,
  1, 2, 5 and 7);
- D10: `persistence:` and `receipt:`, a durable client's outbox in the store, its window and its expiry, and the
  orderly stop (sections 0 to 4, 8 and 9);
- D11: a server upgraded in place, each session migrated by the migration its document declares (section 4.2);
- D12: the values a machine's deployment supplies, `config:` and `config_file:` (sections 1 and 2.4);
- D13 and D14: the key-value feature's durable store and the audit log, kept in the session store's file (sections 0,
  1, 3, 4.1 and 8);
- D15: the checkpoints of many sessions committed together, `sessions.commit_delay_us`, and the host told per client
  (sections 0 to 3);
- D16: the metrics port, the registry of the names it reports and the health checks (sections 0, 1, 9 and 10);
- D17: the named bounds of the signing and sealing records, which a build moves and the host is given (sections 1 and
  11).

Amended by ADR 0114
(`docs/adr/0114-a-keyed-sessions-facts-are-kept-in-a-journal-written-with-its-state-and-a-follower-reads-them-in-an-order-that-misses-nothing.md`),
D1 to D6 and D8: the event journal's store contract, kept in the session store's file, the sessions of each machine
of a deployment kept apart in it, the facts a pool's sessions say appended with their checkpoints, and a pool that
follows a journal (sections 0, 1, 3 and 8).

Amended by ADR 0113
(`docs/adr/0113-a-machine-of-a-deployment-may-run-as-an-open-set-of-instances-and-a-server-binds-each-as-it-arrives.md`),
D1 to D7: a machine that runs as an open set of instances, whose server binds each as it arrives, keeps their
membership in the session store, fences an ended incarnation `412`, keeps an outbox per instance that ends with its
membership, and whose client joins and is told an unknown outcome (sections 0 to 2).

Amended by ADR 0181
(`docs/adr/0181-a-generated-cpp-machine-may-be-an-instance-of-an-open-machine-under-transport-receipt-by-a-client-core-held-to-the-rust-cores-trace.md`),
D1 to D9: the instance of an open machine may be a generated C++ machine under `receipt: transport`, whose client
core is held to the Rust core's trace; the server stays the Rust host core's (section 0).

Amended by ADR 0182
(`docs/adr/0182-the-machines-of-one-deployment-that-keep-their-sessions-in-one-store-send-to-each-other-through-it.md`),
D1 to D8: two keyed pools of one store send to each other through it, an envelope appended by the write that keeps
the checkpoint that sent it and taken in once by the session it names, each queue bounded by its window, and the
store's identity (sections 0, 1, 3 and 10.1).

Amended by ADR 0243
(`docs/adr/0243-an-outside-store-is-kept-in-step-both-ways-a-pulled-change-is-appended-once-with-its-cursor-in-one-write-and-a-fact-is-carried-out-once-under-a-key-drawn-from-its-position.md`),
D1 to D6: a call of a seam that waits runs off the engine's thread and is started again by a restore; an observed
stream is pulled by the sessions of a keyed pool, each change appended once by the write that keeps their cursor; an
observed entry holds from its source's time of change; a follower is handed an entry only where its configuration
takes it; and a call made for the entry of a journal is sent under a key drawn from that entry (sections 0, 1, 3 and
10.1).

Amended by ADR 0238
(`docs/adr/0238-a-deployment-is-a-target-assembled-from-its-declaration-a-seam-reaches-a-machine-only-through-its-generated-interface-and-the-build-holds-a-verdict-of-every-body-and-premise.md`),
D1, step 7 of its order of work: the server program is generated from the deployment's `servers:` (sections 0, 1, 2.6
and 2.7).

Amended by ADR 0153
(`docs/adr/0153-a-blob-is-bytes-named-by-their-digest-held-by-grants-kept-while-a-fact-or-a-state-reaches-them-and-stored-whole-or-not-at-all.md`)
and by ADR 0150, D2 to D4: the store keeps blobs by grants, a client uploads and downloads those its machine handed it
(sections 0, 1, 2.1 and 3), and the host of a session keeps, reads and releases them and streams its exchanges from one
and into one, within the bytes its deployment lets a session have (sections 1 and 2.6).
Amended by ADR 0158
(`docs/adr/0158-a-message-is-a-case-of-a-union-declared-beside-the-logic-that-raises-it-and-only-the-host-formats-it-from-a-catalog-checked-when-generated.md`),
D5: the languages an application's messages are written in (section 2.10).

SCE builds the parts of a server, as libraries of the Rust host core, and generates the program that joins them from
the deployment: `sce-codegen orchestrate --deploy <deploy.yaml> --server <name> --language rust` writes it, and section
2.6 says what of the deployment it is written from. A program written by hand joins the same parts, for a server the
generator refuses (section 0). What this document says of "the program" holds for both: the generated one does it, and
section 1 says from which key or value, and one written by hand must.

## 0. What is built and what is not

| Part | Where | Specified by |
|---|---|---|
| The keyed pool of sessions | `sce_rust_mesh::pool` (`backends/rust/mesh/src/pool.rs`) | SCE_MESH.md section 14.4, "Keyed session pool" |
| The session store contract, with lease and fence | `sce-rust-session-store` (`backends/rust/session-store/src/lib.rs`) | ADR 0107, D6 |
| The reference session store | `SqliteStore`, feature `sqlite` of `sce-rust-session-store` | ADR 0107, D6 |
| The credential store: installation pins and bearer tokens, each as its digest | `CredentialStore` of `sce-rust-session-store`, durable in `SqliteStore`; the `bearer` check `StoredTokens` of `sce-rust-crypto` | ADR 0109, D3; SCE_MESH.md section 22.5 |
| A store sealed at rest: every value a sealed record, every key an entry, the keys rotated | `Sealed<S>` of `sce_rust_crypto::sealed` over any of the stores above; its keys `SealingKeys` | ADR 0109, D8; `docs/SCE_SEALED_RECORD.md` |
| The checkpoint of a session | `sce_rust_mesh::checkpoint`, schema `schemas/sce-mesh-checkpoint.v1.schema.json` | SCE_MESH.md section 10.11 |
| The `https` server | `sce_rust_mesh::https::server::HttpsServer`, feature `https` | SCE_MESH.md section 22 |
| The `https` client, Rust | `sce_rust_mesh::https::client::HttpsClient` over `HyperTransport` | SCE_MESH.md sections 22.6 and 22.8 |
| The `https` client, C++ | the generated `TransportRouter`'s `https` arm over `SCE::Mesh::HttpsTransport`, with `CurlHttpsTransport` or `WinHttpHttpsTransport`; its decisions `SCE::Mesh::Https::ClientCore`, held to the Rust client core's trace | SCE_MESH.md sections 22.6 and 22.8; ADR 0181, D7 |
| Message signatures: a `200` signed by the server's `sign` key and verified by a client under `verify:`, a request signed under the `key` authenticator | `sce_rust_mesh::https::signature` (server and Rust client); `SCE::Mesh::Https::Signatures` (C++ client), on libsodium | ADR 0109, D9; SCE_MESH.md section 22.9 |
| A record signed and sealed by name and kept beyond the exchange: a machine's record signed, verified, sealed and opened as its deterministic CBOR, a record of an earlier revision read with the later revision's defaults | `sce:payload` on the four COSE operations; the record codecs `sce_rust_runtime::record_cbor` and `common/RecordCbor.h` | ADR 0109, D9; docs/SCE_HOST_FEATURES.md section 10 |
| A durable client's outbox: what a session sends it kept in the store, appended by the write of the session's checkpoint, until the client acknowledges it; its window and its expiry | `SessionStore::write` and the outbox calls of `sce-rust-session-store` (`SqliteStore` from layout 5, sealed under `Sealed`); `sce_rust_mesh::outbox::Outboxes`, kept by the pool (`Pool::outboxes`, `Pool::expire`) and answered from by the server (`HttpsServer::keep_outboxes`) | ADR 0109, D10; SCE_MESH.md sections 10.11 and 22.3 |
| The orderly stop: the server answers what it holds and takes nothing in, the pool saves every session as a clean checkpoint | `HttpsServer::stop`, `Pool::stop` | ADR 0109, D10; SCE_MESH.md sections 14.4 and 22.4 |
| Group commit: the checkpoints of many sessions and the acknowledgements of durable clients written in one transaction, each answered once it is durable; the server tells its host per client | `sce_rust_mesh::commit::Committer` (`Pool::committer`) over `SessionStore::write_many` (`SqliteStore`: one savepoint per write, one sync; sealed under `Sealed`); `ServerHost::deliver` called at once for different clients | ADR 0109, D15; SCE_MESH.md sections 10.11, 14.4 and 22.8 |
| The key-value feature's values kept durably, each put-if's first result in the transaction of its write, the first results of a session deleted with it | `KvStore` of `sce-rust-session-store` (`SqliteStore` from layout 6, sealed under `Sealed`), given to the host by `ReferenceHost::with_kv_store`; the pool names the sessions a removal ends (`Write::sessions`) | ADR 0109, D13; docs/SCE_HOST_FEATURES.md section 3 |
| An audit log: entries redacted by their schema, chained, checkpointed under the audit key, durable before the append answers, retained by segments | `AuditStore` of `sce-rust-session-store` (`SqliteStore` from layout 7, sealed under `Sealed`), `sce_rust_crypto::audit` (the chain, the checkpoints, `verify`, `retain`), given to the host by `ReferenceHost::set_audit_store` and `set_audit_streams`; `audit_stop` at the orderly stop, `audit_retain` on the host's schedule | ADR 0109, D14; docs/SCE_HOST_FEATURES.md section 15; docs/SCE_AUDIT_LOG.md |
| The event journal's store: a session's facts appended by the write that keeps its state, in one order of positions read up to the horizon and as of an earlier moment, and what another system's adapter observed or a session's pull read, once for each id it gave and each version of it | `JournalStore` of `sce-rust-session-store` (`SqliteStore` from layout 8, the version from layout 18, sealed under `Sealed`), appended to by `Write::journal`, `Write::observed` (ADR 0243, D2 and D3) and `JournalStore::observe`; a pool appends what its sessions say with the checkpoint that holds it, and a pool that follows a journal reads it (`KeptIn::journal`, `Pool::follow`), each session keeping its position in its checkpoint and the reader its mark in the store (`JournalStore::keep_read`, layout 12); the machines of a deployment keep their sessions in one store, each by its own handle (`SessionStore::machine`, `SqliteStore::of_machine`, layout 12) | ADR 0114 |
| A call of a seam that waits: run off the engine's thread, held by the session's saved state while it runs and started again by a restore under the identity it had, its answer taken in by a run the pool saves | `Engine::serve_seam_calls` over a `SeamCallRunner`, the reference one `SeamCallThreads` of `sce-rust-host-features`; `sce_rust_mesh::served` | ADR 0243, D1; docs/SCE_SEAMS.md section 3.7 |
| The pull of an observed stream: the changes a session's call reads of another system appended by the write that keeps its checkpoint, each once for its id and its version, with the cursor the next call reads from | `streams.<name>.pull`, whose writer the build generates in the machine (`EngineState::take_observed`, `cursors`); `Write::observed` and the checkpoint's member `pulled`, written by the pool | ADR 0243, D2 to D4; SCE_MESH.md section 10.11; docs/SCE_SEAMS.md section 3.7 |
| An observed stream a machine says: the changes another system tells a machine of the deployment, said by its document and appended by the write that keeps its checkpoint, each once for its id and its version | `streams.<name>.inbound` and `<send type="sce:journal" sce:origin sce:version>`; the pool names the stream to its sessions from the peer table (`Sessions::observes`, `Endpoint::observe_into`) | ADR 0238, order step 8; SCE_MESH.md section 10.11; docs/SCE_ACCEPTED_SUBSET.md section 2.15 |
| A person a machine says stands no more: every incarnation of an open machine that acts for them ended by the write that keeps the state that says so | `<send type="sce:revocation">` of a keyed pool's document; `Write::revoked` over a store that keeps members, written by the pool (`Endpoint::serve_revocations`) | ADR 0238, order step 8, item 14; ADR 0116, D6; docs/SCE_ACCEPTED_SUBSET.md section 2.15 |
| A call made for the entry of a journal (`sce:for`): identified by the entry and not by the start of its invocation, so every start for one entry, a restore's or a session made again's, sends the request the first one kept, under one key; an entry its session is not ready for waits, and no later one passes it (`sce:takes`) | `ReferenceHost::exchange_for` over `ExchangeStore` of `sce-rust-session-store` (`SqliteStore` from layout 22, sealed under `Sealed`); `Write::left` and `SessionMachine::takes`, by the pool | ADR 0243, D5 and D6; docs/SCE_HOST_FEATURES.md section 5 |
| The request an exchange keeps goes with the exchange: a session that never ends keeps none of a call that ended, and a process that lost the session keeps none for it | `Tenure` and `Write::over` of `sce-rust-session-store`, by the pool; `sce_rust_host_features::serve_under`, `SeamCallQueue::under` and `ReferenceHost::exchange_for`, given the `Tenure` by the `SessionHost` | ADR 0150, its amendment of 2026-12-27 |
| The key ring: the keys a host generates and derives, its issuing key of tokens and its audit keys, and the index and sealing keys of a sealed store, each kept wrapped under a key-encryption key the store never holds | `Keyring` of `sce_rust_crypto::keyring` over a `KeyStore` of `sce-rust-session-store` (`SqliteStore` from layout 2); the `KeyWrap` port and its reference adapter `KeyEncryptionKey` of `sce_rust_crypto::wrap` (`from_file`, `from_variable`); given to the host by `ReferenceHost::set_keyring` | ADR 0109, D7 and D8; docs/SCE_HOST_FEATURES.md section 13; section 3.2 |
| The standard host features a server's machine asks for, the clock, key-value, HTTP, signing and sealing, random bytes, keyed digests, keys, credentials and the audit log among them, served by one reference host | `ReferenceHost` of `sce-rust-host-features` (`ReferenceHost::new` or `with_kv_store`, and its setters, section 1), joined to a generated machine by `sce_rust_host_features::serve_under` | docs/SCE_HOST_FEATURES.md; ADR 0109, D3 to D7, D13, D14 |
| Outbound HTTP from a server: each request judged by a destination policy before anything is sent, connected to the address judged, no redirect followed, bounded in time and size | `NetworkTransport::new(policy, settings)` of `sce-rust-host-http`, the reference host's transport; `DestinationPolicy::allow_list` or `public_internet` of `sce_rust_host_features::destination` | ADR 0109, D4; docs/SCE_HOST_FEATURES.md section 5 |
| The edge's bounds and rate limits: client entries, connections and their timeouts, a response's size, the four limiters, `Forwarded` read from trusted proxies only; the pool's bounds on the sessions in memory and on one session's inbox | `ServerSettings` and `sce_rust_mesh::https::rate` (each decision a call of `sce:std/rate/gcra_admit`, generated into the crate); `sessions.max_live` and `max_inbox`, read by `Pool` | ADR 0109, D1 and D2; section 2 |
| The dialing side of a durable `https` binding in Rust: acknowledges only what a durable checkpoint of its own holds, keeps what it sent until a `200` carried it | `HttpsClient::received`, `HttpsClient::held`, `LinkEvent::Carried`, and the router `Machine::router` builds | ADR 0109, D10; SCE_MESH.md section 10.11 |
| An upgrade in place: a session saved by one version of its document restored into the next by the migration the document declares, from the shape files the author commits | `sce-codegen shape`; `<sce:migration>`, planned by the build and applied by the restore's upgrade (`saved_state::upgrade` in Rust, `upgradeSavedState` in C++) | ADR 0109, D11; SCE Accepted Subset §2.15, "A declared migration"; section 4.2 |
| The values a machine's deployment supplies, checked against the types its document declares | deploy.yaml's `config:` (checked by the build and written beside the machine as `<machine>.config.json`) or `config_file:`; the generated `<Machine>Deployment::read`, which every constructor of the machine takes the result of | ADR 0109, D12; SCE Accepted Subset §2.15, "A value the deployment supplies"; section 2.4 |
| The named bounds of the signing and sealing records, moved by `--limit` and given to the host as the build resolved them | the records' bounds `cose_payload`, `cose_signed`, `cose_plaintext`, `cose_sealed`, `mac_message`, `random_bytes`; `<Machine>Limits`; `NamedBounds` and `ReferenceHost::set_named_bounds` (C++: `CoseFeature(crypto, bounds)`) | ADR 0109, D17; docs/SCE_HOST_FEATURES.md section 10; section 11 |
| The metrics port: what the server, the pool, the store's committer, the reference hosts and the `https` clients report, by fixed names and closed label sets, and the reference adapter that renders the OpenMetrics text exposition | `sce-rust-metrics` (`Metrics`, `openmetrics::OpenMetrics`, `recording::Recording`), given by `HttpsServer::observed`, `Pool::new`, `ReferenceHost::set_metrics` and `HttpsClient::start_observed`; C++ `host/Metrics.h`, given by `ReferenceHost::setMetrics`, `AuditFeature::setMetrics` and `ClientHost::metrics` | ADR 0109, D16; section 10 |
| Health: whether a part takes work in, is stopping, and reaches its store | `HttpsServer::health`, `Pool::health` (`sce_rust_mesh::health::Health`) | ADR 0109, D16; section 10.4 |
| The members of an open machine: a join offered an incarnation, confirmed by the next exchange, leased, and an exchange under an incarnation the store does not hold fenced `412`; a run kept only under the incarnations it was made under; the person an incarnation acts for | `MembershipStore` of `sce-rust-session-store` (`SqliteStore`, sealed under `Sealed`); `HttpsServer::keep_members` and `keep_principals`, `Listening::admits`; `KeptIn::members`, `Pool::receive_member_for`, `Pool::stand`, `Pool::end_members` | ADR 0113, D3 to D6; ADR 0116; SCE_MESH.md sections 10.9 (invariant 11), 10.11 and 22.3 |
| An outbox per instance of a durable open binding, with its window, ended with its membership | `sce_rust_mesh::outbox::Outboxes`, kept by the pool and answered from by the server (`HttpsServer::keep_outboxes`), ended by the store with the member (`MembershipStore::end_expired`) | ADR 0113, D4; SCE_MESH.md sections 10.11 and 22.3 |
| The queues of store bindings: what a session sends a keyed pool of the same store, appended by the write that keeps the session's checkpoint and taken in once by the session its row names, each queue bounded by its window; the store's identity, which a pool bound over the store checks | `QueueStore` of `sce-rust-session-store` (`SqliteStore` from layout 16, sealed under `Sealed`), appended to by `Write::queue`; `sce_rust_mesh::queues::Queues` and `KeptIn::queues`, by which `Pool::new` is given the two, and `Pool::read_queues` | ADR 0182, D1 to D8; SCE_MESH.md sections 10.11 and 14.4 |
| The subscriptions of instances to the values a pool's sessions publish: each subscribe judged in the store under the instance's incarnation and its audience, what each is owed carried after the mailbox, a held exchange woken by a change; the client's cursors, named in every request, and the value told to its machine whole | `KeptIn::values` and `Pool::values`; `HttpsServer::keep_subscriptions`; `ValueStore` and `SubscriptionStore` of `sce-rust-session-store` (`SqliteStore` from layouts 15 and 17); the client's `Transport::subscribe`, `ClientSettings::subscribed`, `LinkEvent::Notified` and `Unsubscribed` | ADR 0152, D2 to D7 and D9; SCE_MESH.md sections 8.1 and 22.3 |
| The blobs a machine's clients send and are sent: each upload whole or absent, each download checked chunk by chunk and ended short where a chunk changed, by routes beside the client's exchanges and under its incarnation, within what the binding declares under `blobs` | `HttpsServer::keep_blobs`, given the store the pool keeps its sessions in and the pool's key of handles; on the dialing side `HttpsClient::blobs` over `BlobTransport`, which `HyperTransport` implements, and `upload`, `download` and `release` of a page's node | ADR 0153, D5 to D8; SCE_MESH.md section 22.10 |
| The dialing side of an instance: joins, makes every exchange under its incarnation with its low-water mark, and on a fence tells its machine an unknown outcome and joins anew | Rust: `ClientSettings::instance`, `Router::speak_as_instance`, `LinkEvent::Fenced`, `Endpoint::peer_fenced`. C++, under `receipt: transport`: `ClientHost::instance` (`isInstanceId`, `drawInstanceId`), `Credentials` keyed by `CredentialFor`, `ClientEvents::fenced`, and the generated `TransportRouter` of the open machine | ADR 0113, D4, D5 and D7; ADR 0181, D1 to D9; SCE_MESH.md sections 16.7 row 20 and 22.3 |
| The server program: the store, the pools, the addresses, the clock loop, the reference host, the metrics and the orderly stop put together from the deployment | `sce-codegen orchestrate --deploy <deploy.yaml> --server <name>` writes its composition root, its machines and the schema of its configuration; what the root calls is `sce-rust-server` (`backends/rust/server`) | ADR 0238, D1; sections 1, 2.6 and 2.7 |

The suite of ADR 0107 D10 holds these parts together, under `tests/server`, as the programs generated from its
deployments (`tests/server/deployments`), each run as a process of its own: sessions killed at random points and
restored, two processes against one store, the binding through proxies with responses lost on purpose, a durable
outbox through kills of its commit, acknowledgement and expiry, an orderly stop under load, the edge's rate limits,
an input killed at every write making one entry of the journal or none, and a follower of many sessions killed again
and again repeating entries and missing none, two pools on one store sending to each other killed at random points of
commit and reading, two processes on one store with a lease taken over while envelopes wait in its queue, a send
past a queue's window refused at admit, a session that pulls a scripted source, killed at every write and left with
each change once, and a deployment kept in step with another system both ways (`tests/server/deployments/outside`, the
worked example of a seam that reaches another server), killed at every stage while the other system loses answers and
left holding what the other one holds. It is a test suite, not a guarantee of a deployment's own composition.

Not built, and a server must not count on them:

- The journal's retention (ADR 0114, D8): a journal keeps every entry, and a reader's mark every position.
- A quote for anything but a read: a document that sends for another (`sce:on-behalf`) is refused, and an event or a
  request that quotes is taken in by no machine (ADR 0116, D4; section 2.9).
- An adapter for an observed stream that is pushed (ADR 0114, D6). A stream declared `pull:` is written by the writer
  the build generates, from the pages a session's call answers (ADR 0243, D2), and one declared `inbound:` by the
  machine another system's calls reach over a binding (ADR 0238, order step 8). What another system sends in a form no
  binding takes, a webhook, is given to the store through `JournalStore::observe` by an adapter the application writes.
- What a generated server does not do, each refused where the program is generated (section 2.6): a server in another
  language than Rust; a machine that takes its peers over another transport than `https`, `http_api` and the store, or dials one; one
  that posts notifications or has a model generate, for which the reference host has no adapter; one that runs a script
  engine, samples an input at each turn, calls a function of its host outside a seam, or reads a value its opener gives.
  A program written by hand can serve these.
- A C++ client that joins with a proof of a person: where a deployment requires one of every instance (`members.person`,
  section 2.5), its instance is a page's node or a Rust client, and is refused for C++. A build of the server says so.
- A store on media several machines share, and an exchange routed to the process that holds its key's lease (ADR
  0109, D18): its direction is decided and it is built only once a deployment measures one active process with a
  standby as not enough (section 6).
- The Windows CI lane of ADR 0107 D11. The WinHTTP adapter is built and has its conformance test
  (`tests/cmake/mesh_https.cmake`), but no CI job runs it.
- A durable receipt on any backend but Rust's: the generated C++ router, whose `https` client holds no envelope for a
  checkpoint, and the Kotlin and Swift host cores refuse `persistence:` and `receipt: durable` by name
  (`mesh/codegen-durable-receipt-unsupported`).
- A client of the `https` binding on the Kotlin and Swift host cores (SCE_MESH.md section 22.8).
- The server of an open machine on any backend but Rust's, and an instance of one on any but Rust's and C++'s (ADR
  0113, D7; ADR 0181, D8), each refused by name (`mesh/codegen-open-instances-unsupported`); and a C++ instance under
  `receipt: durable` (ADR 0181, D2), refused as every durable receipt on C++ is, or where the deployment requires a proof
  of a person of it (`mesh/codegen-person-proof-unsupported`).
- The build's refusal of an open machine's binding under `authenticator: key` that names no `sign:` on the
  server's side or no `verify:` on the instance's (ADR 0113, D4): a deployment that declares a document reading
  the person an instance acts for is refused without them (`mesh/codegen-principal-unproved`), and any other is
  not. The program names both.
- An instance's host that restores its router from a checkpoint of its own carries no incarnation across the
  restore: its client joins anew, and what the restored router held of the incarnation before is not ended as a
  fence ends it (SCE_MESH.md section 16.7 row 20).
- The removal of expired and revoked tokens from the credential store: a revoked token is kept so that an issue
  repeated under its identity cannot make it live again, and no call of the store removes one (section 5).
- What ADR 0109 leaves to records or steps of their own (its Open questions 5, 7 and 8): a migration from a state of
  another product-line configuration, a signed payload of megabytes, and a trace context in an envelope.
- The facilities of ADR 0109 on Kotlin, Go, Python, Swift and C11 (its D0): a build for one of them refuses a
  document that asks for one by name.

## 1. What the program supplies

| The program supplies | To | Read in | In a generated server, given by |
|---|---|---|---|
| The generated machine and its peer table (`sce-codegen generate --deploy`, `--lang rust`) | `Pool::new` | SCE_MESH.md section 19, "Peer table" | deploy.yaml: the `source:` and the `bindings:` of each machine `servers.<name>.machines` lists |
| How a session's machine is started and restored (`SessionFactory`, `SessionMachine`): for a generated machine, `sce_rust_mesh::served::Served` given a `SessionHost` (the policy of each session and the host operations it registers, each session named by the `Tenure` the pool holds it in), which owns the engine's clock, registers the endpoint and the host before the first macrostep, and restores through the declared migration; for a machine written by hand, a factory of the program's own, held to the kit `sce_rust_mesh::session_conformance` | `Pool::new` | ADR 0112; `served.rs`, `pool.rs` | the generated policy of each machine, served by `Served`; for a machine that calls a seam, the body and the world `servers.<name>.seams` names |
| For a machine that declares values its deployment supplies, those values: `<Machine>Deployment::read` of the `<machine>.config.json` the build wrote from `config:`, or of the file `config_file:` names, read once at start. A text that does not read is the lift's refusal and builds no machine | the `SessionFactory`, which builds every session's machine from it | section 2.4 | deploy.yaml: the machine's `config:`, which the program embeds, or `config_file:`, read at start from the configuration's directory |
| Its name as the holder of leases, the lease's length and its renewal period (`PoolConfig`: `owner`, `lease_ttl_ms`, `renew_every_ms`) | `Pool::new` | section 4 | deploy.yaml: `servers.<name>.lease`; configuration: `owner` |
| The session store, opened on a file, sealed under the keys of its key ring; a handle of it for each machine of the deployment that keeps sessions (`SqliteStore::of_machine`, each sealed), since a session is its machine and its key; and, as parts of that one handle, what the machine needs kept beside its sessions, by the write that keeps them: its members (a machine bound to an open one), its values (`subscribable:`), its queues and its journal (the rows below) | `Pool::new`, as `PoolStores::of(handle)` and `members()`, `values()`, `queues(..)`, `journal()` and `blobs(..)` of what that answers, the last given the key the handles of its blobs are made under (`HandleKey::from_keyring`, ADR 0153, D3); a program may give every part its store keeps, and a machine that needs one it was not given is refused by all it lacks (`PoolConfigError::Missing`) | section 3 | configuration: `store`, the file; deploy.yaml: `servers.<name>.store`, `sealed` or `clear`; the handles by the machines' names |
| For a machine that follows journals (`follows:`), or is asked at a position of one (`sessions.position_from`), the store they are kept in: the one its sessions are kept in, on the file the followed machines' pools write, sealed as they are | `KeptIn::journal` | SCE_MESH.md section 14.4, "The event journal" | deploy.yaml: the machine's `follows:`; the store is the server's one file |
| For a machine bound over the store (`transport: store`), the store its sessions are kept in as a `QueueStore`, and one `Queues` every pool of the process bound over that store shares | `KeptIn::queues` | SCE_MESH.md section 14.4, "Bound over the store" | deploy.yaml: `transport: store` on the machine's bindings; the server has one `Queues` |
| The key-encryption key (`KeyEncryptionKey::from_file` or `from_variable`), held apart from the store | the key ring the sealing keys are read from, and the host's | sections 3, 3.2 and 8 | configuration: `key_encryption_key`, asked for exactly when the server holds a key ring (section 2.7) |
| The authenticator's check (`StoredTokens` or a `BearerCheck`, a `PinStore`, `CertificateCheck`, or `KeyPins` over a `PinStore`), and the credential store it and the machine's host share | `HttpsServer::new`, `ReferenceHost::set_credentials` | section 5 | deploy.yaml: the binding's `authenticator`, and `servers.<name>.key_pins` under `key`; configuration: `listeners.<listen>.certificates` under `mtls`, `registered_keys` under `key_pins: registered`; the credential store is the server's store |
| For a machine bound with `blobs`, the store of its blobs and the key its pool's handles are made under, read from the key ring | `HttpsServer::keep_blobs` | SCE_MESH.md section 22.10 | deploy.yaml: the binding's `blobs`; the store and the key ring are the server's |
| The key that signs every `200` when the binding names `sign` (`ServerSettings::signer`, read from the key ring) | `HttpsServer::new` | section 5, "Message signatures" | deploy.yaml: the binding's `sign`; the key of that id is the configuration's `keys.signing`, or the key ring's where the configuration gives none |
| The server's certificate chain and key, and for `mtls` the client authorities | `server_tls` | section 5 | configuration: `listeners.<listen>.certificate` and `client_authorities` |
| The clock loop: `Pool::due`, `Pool::renew_leases`, `Pool::evict_idle` and `Pool::tick` on its own schedule, `Pool::expire` when a binding is durable, `Pool::end_members` when the machine is bound to an open machine, `Pool::follow` when the machine follows journals, `Pool::sweep_blobs` when its sessions hold references to blobs, and `Pool::read_queues` when the machine is bound over the store (and at once when the watcher the program set with `Queues::watch` is called, ADR 0182 D7), sleeping until `Pool::next_wake_ms` between them (which counts the outbox entries read in this process as they come to expire, and nothing a followed journal comes to hold: a follower's loop calls `Pool::follow` at an interval of its own, the longest its sessions may lag the journal; nor a session whose last save failed, which the run `Pool::tick` brings saves, so a program that never calls it leaves one unsaved until its next input), and `Pool::run` for each key they answer. A program renews its leases on a thread that does nothing else and lets its idle sessions go on another, since each writes to the store for session after session, and sleeps on the clock's until `Pool::next_due_ms`, which names neither | the pool | `pool.rs`, module documentation; `pool/follow.rs`, `pool/queue.rs` and `pool/reader.rs` | the program; deploy.yaml: `servers.<name>.read_every_ms`, how long a followed journal or a queue may go unread |
| The checkpoint each exchange waits for: `ServerHost::deliver` answers the endpoint's `sealed_through()`, and `HttpsServer::durable` is told each checkpoint reported durable. The server calls `deliver` at once for different clients and one at a time for each: a host over a keyed pool runs the sessions it is handed on the calling thread, and one over a single endpoint takes a lock of its own | the server | SCE_MESH.md section 22.8 | the program |
| The standard host features its machine asks for: a `ReferenceHost` over a clock and a transport (`ReferenceHost::new`), or over the key-value store it is given (`ReferenceHost::with_kv_store(clock, transport, store)`, the sealed store of section 3 for one that outlives the process) | the machine, through `sce_rust_host_features::serve_under` in `SessionHost::register`, with the session's `Tenure` | `docs/SCE_HOST_FEATURES.md` sections 3, 8 and 9 | the operations the machines' documents start; its store is the server's |
| The transport of the host's HTTP feature, built with the destination policy that says where the machine may reach: `NetworkTransport::new(DestinationPolicy::allow_list(..), NetworkSettings::default())`, or `public_internet()` | `ReferenceHost::new`, `with_kv_store` | `docs/SCE_HOST_FEATURES.md` section 5, "Destination policy" | deploy.yaml: `servers.<name>.destinations`, and `exchanges` for `sce-host-http-exchange` and for the world of a seam that makes exchanges, whose running calls each have a host of their own (section 2.6) |
| The host's stores beside the key-value one, each the sealed store of section 3 for a server: its key ring (`Keyring::new(Box::new(store), Box::new(kek))`), its credentials and its audit log, with the streams it keeps and their policies | `ReferenceHost::set_keyring`, `set_credentials`, `set_audit_store`, `set_audit_streams` | section 3.2; `docs/SCE_HOST_FEATURES.md` sections 13 to 15 | the server's store and key ring; deploy.yaml: `servers.<name>.audit`; configuration: `keys`, the keys the documents name that no ring made |
| For a machine whose documents start an operation on blobs, or an exchange that streams one, the blobs of the store its sessions are kept in (`Blobs::new` over the machine's handle of the store, with the key its pool's handles are made under and how long an upload nobody ended stands), and the most bytes those of one session may have | `ReferenceHost::set_blobs` | `docs/SCE_HOST_FEATURES.md` section 18 | deploy.yaml: `servers.<name>.blob_bytes`; the store and the key ring are the server's, and an upload stands for the lease's length and the longest an exchange may take |
| The audit log's two passes: retention on the program's schedule (`ReferenceHost::audit_retain(now_ms)`, which deletes each stream's segments older than its `retain_days`), and the signature of every stream's head at the orderly stop (`ReferenceHost::audit_stop(now_ms)`) | the host | section 4.1; `docs/SCE_HOST_FEATURES.md` section 15 | deploy.yaml: `servers.<name>.audit.<stream>.retain_days`; the program retains at its start and once a day, and signs at its stop |
| For a machine that calls a seam that waits, what runs its calls: a `SeamCallRunner`, `SeamCallThreads::runner()` of threads the program keeps for as long as it keeps the pool, `under` the session's `Tenure`; and a waker on the engine's inbox (`Engine::inbox`, `EngineInbox::wake_with`) that runs the session's key when an answer arrives, which no moment `Pool::next_wake_ms` names. A machine given no runner raises `error.execution` where the call starts | each session's engine, `Engine::serve_seam_calls` in `SessionHost::register` | ADR 0243, D1; docs/SCE_SEAMS.md section 3.7; `served.rs`, module documentation | deploy.yaml: `servers.<name>.seam_threads`; the program wakes the session |
| The numbers of the named bounds the machine's build resolved, read from the machine's `<Machine>Limits` | `ReferenceHost::set_named_bounds` | section 11 | the build: its `--limit`s, written into the program |
| For a machine reached over `http_api`, its door (`sce_rust_mesh::http_api::Door`), the tokens its client is taken with, and the word to the pool that the client is ready to be answered (`Pool::peer_ready`, once) | `DoorSettings::on`, `Door::observed` | SCE_MESH.md section 23.4 | deploy.yaml: the binding; configuration: `listeners.<listen>.tokens` |
| The adapter of the metrics port, and the route its exposition is served on; the readiness and liveness checks | `HttpsServer::observed`, `Pool::new` (`sce_rust_metrics::none()` for a program that reports nothing), `ReferenceHost::set_metrics` | section 10 | configuration: `metrics.address`; without it nothing is served |

`PoolConfig::renew_every_ms` must be above zero and below `lease_ttl_ms`; `Pool::new` refuses any other pair
(`PoolConfigError::Renewal`). Neither has a default: the program chooses both (section 4).

## 2. deploy.yaml

### 2.1 The `https` binding

The side that keeps the mailboxes, the server, carries `listen`; the side that posts the exchanges, the client, carries
`url`. A binding with both or neither is refused, and so is a key of the other side (`mesh/topology-invalid-binding-field`).
Both sides carry `authenticator`, and a binding without one is refused as `mesh/topology-binding-without-authenticator`.
The keys and their defaults are SCE_MESH.md section 22's table; the defaults are applied once, by the deploy parser
(`HTTPS_DEFAULT_*` in `sce-build/crates/emit/src/mesh/topology.rs`), and the same numbers are the `DEFAULT_*` constants of
`sce_rust_mesh::https`.

| Side | Key | Meaning | Default | Accepted values |
|---|---|---|---|---|
| server | `listen` | the `host:port` the server accepts on; an IPv6 host in brackets (`[::1]:8443`) | required | a host, and a port from 1 to 65535 |
| server | `authenticator` | who may claim a name (section 5) | required | `bearer`, `install`, `mtls`, `key` |
| server | `max_hold_ms` | the longest an exchange is held while the mailbox is empty | 30000 | a positive integer that fits 32 bits |
| server | `max_body_bytes` | the largest request body taken in; a larger one is answered `413` | 1048576 | a positive integer |
| server | `absence_ms` | how long a client may go without an exchange and stay ready | 120000 | a positive integer that fits 32 bits |
| server | `mailbox` | how many envelopes wait for one client at most | 1024 | a positive integer that fits 32 bits |
| server | `max_clients` | how many client entries the server holds in memory; an exchange for a name past it is answered `503` | 100000 | a positive integer that fits 32 bits |
| server | `max_response_bytes` | the most mailbox bytes one response carries; the rest go at the next exchange | `max_body_bytes` | a positive integer |
| server | `rate` | the edge's limiters, below | on, at the defaults below | `none`, or a map of `address`, `client`, `failed_auth`, `new_names` (each `{ interval_ms, burst }` or `none`) and `max_tracked` |
| server | `trusted_proxies` | the proxies whose `Forwarded` header names the client's address | none | a list of CIDR blocks (`10.0.0.0/8`, `2001:db8::/32`, or a bare address) |
| server | `sign` | the `sign` key of the server's key ring every `200` is signed with (section 5, "Message signatures") | none: nothing is signed | a key's id, 1 to 64 bytes |
| server | `max_skew_ms` | how far a signed request's `created` may lie from the server's clock | 300000 | a positive integer that fits 32 bits, beside `authenticator: key` only |
| server | `fresh_ms` | the freshness step a signed request of an instance signs a value of (SCE_MESH.md section 22.9) | none: required on the binding of an open machine under `authenticator: key` | a positive integer that fits 32 bits, beside `authenticator: key` only, on the binding of an open machine only |
| both | `receipt` | `durable` keeps each client's mailbox as an outbox in the session store (section 3), and a client acknowledges only what a checkpoint of its own holds | `transport` | `transport`, `durable`; `durable` needs both machines checkpointed (section 2.3) |
| server | `retain_ms` | how long an outbox entry is kept unless its client acknowledges it | 2592000000 (thirty days) | a positive integer, at least `absence_ms`, beside `receipt: durable` only |
| server | `blobs` | what a client holds of the blobs of the server's store, and how it carries them (ADR 0153): a map of the four keys below, `blobs.uploads` left out where the machine takes no event that holds a reference to a blob | none: required where the machine holds references to blobs, and refused where it holds none | as below |
| server | `blobs.grant_ms` | how long a client's grant of a blob stands from when it was given or last named in an exchange (ADR 0153, D4); a client away for longer asks for a blob it was sent and is answered as if it never held it (what it sends naming the blob is not handed to the machine, a request is answered `InvalidArgument`, and the host is told: SCE_MESH.md 22.3), so give at least as long as one is expected to keep a reference without using it; a client that says it holds a published value names every blob in it | required | a positive integer |
| server | `blobs.blob_timeout_ms` | how long one upload or one download may take from its first byte to its last: an upload past it is answered `408` and keeps nothing, a download past it ends short; give what the largest blob takes on the slowest link a client has | required | a positive integer that fits 32 bits |
| server | `blobs.blob_streams` | how many uploads and downloads the server carries at once; one past it is answered `503` with `Retry-After`. Each holds at most one chunk (1 MiB) of its blob | required | a positive integer that fits 32 bits |
| server | `blobs.uploads` | what one client may upload: `client_blobs` blobs of `client_blob_bytes` bytes together, of its grants and its uploads in progress, past which an upload is answered `507`; and `new_blobs`, the limiter of its uploads (`429` past it). One upload is at most the largest `sce:max-size` of a reference among the events the machine takes, which the build reads and writes into the machine's peer table (`413` past it) | none: required where the machine takes an event that holds a reference, and refused where it takes none | a map of `client_blobs` (a positive integer that fits 32 bits), `client_blob_bytes` (a positive integer, at least the bound of one upload) and `new_blobs` (`{ interval_ms, burst }` or `none`) |
| client | `url` | `https://<host>[:<port>][<base>]`, before the binding's path, with no query or fragment; `http://` only to a loopback host | required | as said |
| client | `authenticator` | as on the server | required | as on the server |
| client | `hold_ms` | how long a poll asks the server to hold it | 25000 | a positive integer that fits 32 bits |
| client | `verify` | the trust set of the client's host every `200` is verified under (section 7) | none: a `200` is taken as it comes | a trust set's name, 1 to 64 bytes |
| client | the retry keys every binding spells | SCE_MESH.md section 10.10; a request that failed at the transport is sent again under them | none | as section 10.10 says |

A value outside the last column is refused when the deployment is read, as `mesh/topology-invalid-binding-field`
naming the key and why; so is `max_skew_ms` or `fresh_ms` beside another authenticator, `fresh_ms` on the binding of a
machine that runs once, and `retain_ms` under `receipt: transport` or below `absence_ms`. The binding of an open machine
under `authenticator: key` that names no `fresh_ms` is `mesh/deploy-invalid-instances`. A key no side of the binding
reads is `mesh/deploy-unknown-binding-field`, with the nearest key it may have meant.

What these mean for an operator:

- **One address, one rule.** Several bindings may listen on one address only when they name one authenticator and one
  `sign` key (or none); a server built for the address keeps, of each bound, the smallest any of them declares (`Listening::on` in
  `backends/rust/mesh/src/https/server.rs`), so no binding is given more than it declared.
- **The hold and the intermediaries.** A held exchange is an HTTP request that stays open for up to `max_hold_ms`
  with nothing on the wire. Every intermediary between client and server (a load balancer, a reverse proxy, a client's
  explicit proxy) must let a request stay open longer than that, or it cuts held polls, which the client sees as a
  transport failure (SCE_MESH.md section 22.4) and answers with its backoff. Where an intermediary's limit cannot be
  raised, lower the client's `hold_ms` below it; the server grants the smaller of `Sce-Mesh-Hold-Ms` and
  `max_hold_ms` (SCE_MESH.md section 22.3).
- **A full mailbox drops; a full durable outbox refuses.** Under `receipt: transport` a send to a client whose
  mailbox holds `mailbox` envelopes is dropped as SCE_MESH.md section 16.7 row 9 (`backpressureDrop`). Under
  `receipt: durable` `mailbox` is the client's durable window: a send admitted while the client's outbox and what the
  pool's sessions produced for it and no write appended yet hold `mailbox` envelopes is refused at admit as row 9,
  told to the session that sent it, and nothing accepted is ever dropped. A client absent for longer than
  `absence_ms` is told to its machine as row 1 (`transportUnavailable`), and its mailbox stays (SCE_MESH.md section
  22.4).
- **A durable outbox expires.** An entry kept longer than `retain_ms` without its client acknowledging it is deleted
  by `Pool::expire`, which the clock loop calls on its schedule; the program is told (`PoolError::OutboxExpired`), and
  the session that sent it is told at its next run as row 15 (`outboundStaleDrop`). Choose `retain_ms` as the longest
  a client may be gone and still be owed what was sent to it. An instance's outbox (section 2.5) ends sooner, with the
  incarnation it was filled for: in the write that removes it once its lease ended (`Pool::end_members`), or in the
  one that confirms the instance's next; its sessions are told the same way and `sce_pool_outbox_expiries` counts its
  entries.
- **A client costs a stated bound** (ADR 0109, D1). A client's entry is removed once its mailbox is empty, no
  exchange of it is in flight and it is not ready, so the names that make one exchange and go away are forgotten
  `absence_ms` after; `max_clients` bounds the entries held at once, and a name past it is answered `503` with
  `Retry-After`. A response carries at most `max_response_bytes` of the mailbox, the rest at the next exchange. A
  mailbox made again after its entry was removed numbers anew, in an incarnation of its own (SCE_MESH.md section 22.3),
  which its client follows as it follows a restart.
- **The edge limits rate** (ADR 0109, D2), each limiter by the standard library's GCRA (`sce:std/rate/gcra_admit`),
  and a refusal is `429` with `Retry-After`, the limiter's wait rounded up to a second:

  | Limiter | Counts | Keyed by | Default |
  |---|---|---|---|
  | `address` | every exchange, before it is authenticated | the remote address (an IPv4 address, an IPv6 /64) | 100 a second, burst 200 (`interval_ms: 10, burst: 200`) |
  | `client` | every exchange that authenticated | the client's name | 20 a second, burst 40 (`interval_ms: 50, burst: 40`) |
  | `failed_auth` | each `401`; while it refuses, an exchange is answered `429` without running the authenticator | the name, and the address | 10 a minute, burst 10 (`interval_ms: 6000, burst: 10`) |
  | `new_names` | each name the `install` authenticator, or the `key` authenticator on first use, pins for the first time | the remote address | 20 an hour, burst 20 (`interval_ms: 180000, burst: 20`) |

  Each limiter tracks at most `rate.max_tracked` keys (default 100000), dropping the key of the earliest arrival to
  make room; a restart starts every limiter fresh. `rate: none` turns every limiter off, and `<limiter>: none` one.
  A guess at another client's name locks that name out for as long as the `failed_auth` limiter refuses it, which is
  the price of costing the guesser the rate; choose the rate with that in mind.
- **Behind a load balancer.** Every client of a server behind a reverse proxy arrives from the proxy's address, so the
  `address` and `new_names` limiters would count every client as one. Name the proxy's addresses in
  `trusted_proxies`: a connection from one of them has its client's address read from `Forwarded` (RFC 7239), the
  rightmost address it names that is not itself a trusted proxy, and its connections count toward
  `max_connections` alone. The proxy must set `Forwarded` (not `X-Forwarded-For`, which is not read) and strip any a
  client sent. A connection from any other address is keyed by its own address, whatever it sends.

The server has bounds deploy.yaml does not carry, the program's own (`ServerSettings` in `server.rs`). A generated
server reads each from its configuration, a member of `listeners.<listen>` under the setting's name, a duration with
`_ms` after it (section 2.7):

| Setting | Default | What it does |
|---|---|---|
| `base_path` | empty | the path before `/sce-mesh/`, matching the `<base>` of the clients' `url` |
| `max_exchanges` | 10000 | the most exchanges in flight at once; one more is answered `503` |
| `max_exchanges_per_client` | 3 | the most exchanges in flight for one client; one more is answered `429` |
| `retry_after` | 1 s | what a `429` or `503` asks the client to wait (`Retry-After`), and a `200` that names envelopes it did not take in before they are carried again (`Sce-Mesh-Untaken`) |
| `handshake_timeout` | 10 s | the longest a TLS handshake may take; the connection is closed past it |
| `header_timeout` | 10 s | the longest a request's head may take to arrive; the connection is closed past it |
| `body_timeout` | 30 s | the longest a request's body may take to arrive whole; the exchange is answered `408` |
| `max_connections` | 20000 | the most connections open at once; one more is closed at accept |
| `max_connections_per_address` | 64 | the most connections open at once from one address (an IPv4 address, an IPv6 /64), a trusted proxy's excepted; one more is closed at accept |

A program that accepts its connections itself rather than calling `HttpsServer::serve` hands each to
`HttpsServer::serve_accepted` with its remote address, so that the edge's address limits apply, and applies the
connection bounds and the handshake timeout itself; `serve_connection`, which takes no address, holds its exchanges
to no limiter of the address.

The Rust client has settings of its own beside `hold_ms` (`ClientSettings` in `backends/rust/mesh/src/https/client.rs`):
`exchange_timeout`, how long an exchange may take beyond the hold it asks for, 30 s; and `backoff`, the wait between
polls after a failed one, 250 ms doubling to 30 s with jitter (`Backoff::default` in
`backends/rust/mesh/src/reconnect.rs`, and SCE_MESH.md section 22.4).

### 2.2 The pool: `sessions:`

A machine entry declares (SCE_MESH.md section 14, schema; section 14.4, "Keyed session pool"):

```yaml
sessions:
  key_from: data.<field> | client | none  # where an envelope's key is read; none: one session
  idle_ms: <integer>                # an idle session is saved and dropped after this
  max_live: <integer>               # optional, 100000: sessions held in memory at most
  max_inbox: <integer>              # optional, 64: envelopes waiting in one session's inbox
  commit_delay_us: <integer>        # optional, 0: how long a commit waits for more writes
  position_from: data.<field>       # optional: where what it is asked carries a position of what it follows
  tables: rows                      # optional: the store keeps the machine's maps and sets by their rows
```

`key_from` and `idle_ms` are required when the block is present, and neither has a default; `max_live` and
`max_inbox` are at least 1 (ADR 0109, D1); `commit_delay_us` is at most 100000 (ADR 0109, D15; section 3.1). A
`key_from` that is none of the forms below, an `idle_ms` past what a Mesh core counts to, a `max_live` or `max_inbox` of 0,
and a `commit_delay_us` past its bound are each refused as `mesh/deploy-invalid-sessions`, with the reason.
`key_from: client` keys a session by the name the client posts under, so one client is one session; `key_from:
data.<field>` keys it by a field of the request's data, which the event schema of every `service.request.*` the
machine handles must declare as a `string[N]` of at most 256 bytes or as an integer, and so must that of every entry
it follows and every event a machine bound to it over the store sends it by its name
(`mesh/deploy-sessions-key-not-in-request`), so a machine may serve no request at all; `key_from: none` reads no key:
the pool keeps one session, whose key
is the empty key, and every input it takes is that session's, a request a client sends and an entry of each journal
and observed stream it follows alike, so a read model of the whole deployment needs no field shared by the entries it
follows (docs/adr/0114, D4, amended 2026-11-28), and it starts with the server where the store holds none, before any
input: a machine that pulls an outside source is such a session (amended 2026-12-27).

The block stands beside no `server:` block, no binding with `ordering: required`, no binding with `delivery: causal`,
and no binding under `receipt: durable` but an `https` binding the pool accepts, whose outbox the store numbers
whatever session wrote to it (`mesh/deploy-invalid-sessions`). Only the Rust host core serves it
as this document describes; a C11 host and a Rust one generated `--no-std` keep a pool keyed by `client` or `none` in storage they
lend, with no store and no transport of the deployment (ADR 0113, D7, amended 2026-12-05; `SCE_MESH.md` section 14.4), and every
other backend refuses it (`mesh/codegen-keyed-pool-unsupported`).

`position_from` (ADR 0116, D5) is for a machine that follows journals (`follows:`): it names the field of a request's
data that carries a position of them, which an earlier answer told the client, a `uint64` or an `optional<uint64>` in
every `service.request.*` that declares it and declared by at least one. The pool holds such a request in its session's
inbox until the mark the store keeps of its reader (`JournalStore::keep_read`) has passed the position, so the request
is decided on every entry at or below it; `Pool::follow` answers the sessions whose requests the mark passed, which the
program's loop runs as it runs every key `follow` answers. A request waits no longer than the reader takes to reach its
position: a follower whose reader waits at an entry (one of a key another process serves, until that process has taken
it in) holds every request past that entry with it. A position above the journal's horizon is answered
`InvalidArgument`, and a stop refuses what still waits as it refuses what waits for a lease (section 6): carried again
over `https`, answered `Unavailable` on a binding that acknowledges nothing. A `position_from` that is no
`data.<field>`, that names the key's field, or that stands on a machine that follows nothing is refused as
`mesh/deploy-invalid-sessions`, and so is a field that no request the machine serves, and no event a machine bound to it
over the store sends it, declares as a position.

An envelope a machine bound over the store sent (`transport: store`) is held in the same way, for the position its field
`position_from` names carries, the later envelopes of the same queue behind it (ADR 0116, "Amendment of 2026-12-25").
One whose position is above the journal's horizon, or is no position, is refused by the session it was sent to: the
session that sent it is raised `error.communication` with the reason `sendRefused` and its own send's id (SCE_MESH.md
section 16.7, row 21), and its place in the window comes back. A machine asked at a position is pooled only where its
store was given with its journal (`KeptIn::journal`). While the store does not answer the horizon the envelope is
neither handed nor refused, the program is told (`PoolError::Store`), and the next `Pool::read_queues` judges it.

`tables: rows` is for a session that holds a table: a directory, a list of who is a member of what, what a follower folds
of a stream (ADR 0249, D1). Without it each input that changes the session writes all of it, a table's every entry
included; with it the write carries the entries put and removed, whatever the table's size, and the rest of the session.
It covers every `map` and `set` variable of the machine and names none; one whose entries hold a reference to a blob
stays in the session's own write (ADR 0153, D4).

- **It is worth it by size.** A session of a few small variables is written whole for less than its rows would cost, so
  leave the key out for it. The document is the same either way and does not know.
- **It may be added and taken away.** Nothing is moved when the program starts: a session changes its form at its own
  next write, which writes each table whole, once, and holds the store's one writer while it does. A session nobody
  wakes stays as it is and is read as it is. Section 3.1 says how to measure how long that write is.
- **It is no smaller session.** All of it is in memory while the session is, a restore reads every row, and `limits` of
  the build still say how much a table may hold.
- A machine whose document declares no `map` and no `set` is refused it, as is one of another data model than
  `sce-static` (`mesh/deploy-invalid-sessions`).

`idle_ms` is how long a session stays in memory after its last event. A session is dropped only when it also holds
nothing pending (section 9), so `idle_ms` bounds the memory of quiet sessions and nothing else.

`max_live` bounds the sessions in memory whatever their activity. At the bound, a request for a key not in memory
saves and drops the session idle longest that holds nothing pending, and when none can be dropped the request is
shed: over the `https` binding its exchange is answered `503` and the client carries it again, and on a binding that
acknowledges nothing it is answered `RpcStatus::Unavailable`. `max_inbox` bounds the envelopes waiting for one
session, and one past it is shed the same way; each shed the program is told of is `PoolError::Shed`. A session started
for a key the store holds nothing for is written only if its first run does not end in a final state, so a document that
answers a key it does not know and finishes costs the store nothing. A store that is away as a session is to be saved
for the room is waited for once (section 3): the request is answered in the same two ways with what the store said, the
program is told `PoolError::Store` and `PoolError::Dropped`, and no shed is counted.

### 2.3 What is kept across a crash: `persistence:` and `receipt:`

SCE_MESH.md section 10.11 (ADR 0109, D10). A machine entry may declare

```yaml
persistence: checkpoint            # the host core checkpoints the machine
receipt: { window: 256, retry_ms: 1000 }   # optional: how its durable bindings send
```

and a binding `receipt: durable` (or `transport`, the default). A durable binding needs both machines it joins
checkpointed: by `persistence: checkpoint`, by being a keyed pool (`sessions:`, whose sessions are kept as their
checkpoints), or by being held in the tree of a machine that is; otherwise the deployment is refused naming the
machine that is not (`mesh/deploy-receipt-without-persistence`). A `receipt:` block with a field below 1, or on a
machine with no durable binding, is refused (`mesh/deploy-invalid-receipt`); `persistence: checkpoint` on a document
that saves nothing is refused when the machine is generated (`mesh/codegen-persistence-without-saved-state`); and
only the Rust host core keeps either, so every other backend refuses the machine by name
(`mesh/codegen-durable-receipt-unsupported`).

On the server, `receipt: durable` on the accepting `https` binding keeps each client's mailbox as an outbox in the
session store (section 3): nothing a session sent the client is lost by a crash or a restart, its numbering included,
until the client acknowledges it or `retain_ms` expires it. On a Rust client, it makes the client acknowledge only what
a durable checkpoint of its own holds and keep what it sent in its checkpoint until a `200` carried it: the program
reads `HttpsClient::received()` before it applies what the client handed it, takes its checkpoint, and, once the
checkpoint is durable, calls `HttpsClient::held(&received)`; it hands each `LinkEvent::Carried` to the endpoint as every
other event.

### 2.4 What the deployment hands a machine: `config:` and `config_file:`

ADR 0109, D12; SCE Accepted Subset §2.15, "A value the deployment supplies". A document declares each value its
deployment supplies, `<data id="limits" sce:type="record:ServerLimits" sce:from="deployment"/>`, and the machine reads
it and never writes it. The machine's entry gives the values in one of two places:

```yaml
machines:
  ledger:
    source: ledger.scxml
    config:                              # checked when the machine is generated
      limits: { max_rows: 200, label: "main" }
      hosts: [ "a.example", "b.example" ]
    # or: config_file: /etc/ledger/config.json   # read by the program at start
```

`config:` is checked when the machine is generated with the deployment, against the type each value's declaration
states, and written beside the generated machine as `<machine>.config.json`: a value the document declares and the
entry leaves out is `mesh/deploy-config-missing`, a key the document declares no value of is
`mesh/deploy-config-unknown`, and a value that is no value of its type is `mesh/deploy-config-invalid`, naming the
place by its JSON pointer. `config_file:` names a file of the same JSON, the operator's, which the build cannot see: the
program reads it at start through the same reader (a generated server takes a relative path from the directory of its
configuration), and a value that does not read refuses the machine's start with
the lift's code, pointer and bound. An entry with both, a `config_file:` that names no file, and a `config_file:` on a
machine that declares no value are refused as `mesh/deploy-config-invalid`.

The values are part of the machine's interface and not of its state: no checkpoint holds them, so a session restored
after a change of configuration runs on the new values, which take effect at the next start of the process. They are
in the machine's memory and in reach of `<log>`, so a key or a credential is never one: it stays in the host, named by
its id (sections 3.2 and 5). Rust and C++ build a machine from them; every other backend refuses the declaration by
name.

### 2.5 An open set of instances: `instances: open` and `members:`

A machine entry that runs as any number of copies, each an instance no deployment lists, declares (SCE_MESH.md
section 14; ADR 0113, D1, D4 and D6):

```yaml
instances: open
members:
  lease_ms: <integer>
  provisional_ms: <integer>
  max_instances: <integer>
  person: { login_ms: <integer>, proof: required }      # or accepted; see below
```

None of them has a default. A member a session kept a message of lives `lease_ms` past its last exchange; one
no session kept yet, and an offer, `provisional_ms`, at most `lease_ms`; and at most `max_instances` stand at
once. The machine's bindings are `https` and dialed by the instance; the server's binding to it names `fresh_ms`
under `authenticator: key` (ADR 0117, D4), and `sign:` with `verify:` on the instance's side are the program's to
name (section 0). Refusals: `docs/SCE_ACCEPTED_SUBSET.md` section 2.8.

`person` says how an instance comes to act for a person (ADR 0116, the amendment of 2026-12-27). It is written exactly
when a server of `servers:` is proved the person on its binding to the machine: under `authenticator: key`, with `sign:`
on the server's side and `verify:` on the instance's, and `receipt: durable`. `login_ms` is how long an offer waits for its
proof, as long as a person takes to sign in. `proof: required` takes an instance only with a proof, so no exchange is
said for nobody; `accepted` lets one join for nobody as well, whose events a document reads as `_x.principal === null`.
The identity provider is the configuration's (section 2.7, "Who the persons are").

What the program does for it:

- **The server.** It builds the pool of the machine bound to the open one with the store that keeps its sessions
  (`KeptIn::members`), gives the server the same store (`HttpsServer::keep_members`) and the pool's outboxes
  (`HttpsServer::keep_outboxes`), and takes `Listening::admits` as the server's `is_bound`, so no list of
  instances is written. The pool of a machine whose sessions publish values (`subscribable:`) is given the store as
  `KeptIn::values` too, and the server is given its values before it serves
  (`server.keep_subscriptions(Arc::clone(pool.values().expect("a publishing pool")), machine)`), under the `key`
  authenticator with its `signer`: a server that signs nothing answers every subscribe `notSigned`. Its
  `ServerHost::deliver_member` hands each envelope to the pool with the edge's judgement
  and the person it read (`Pool::receive_member_for`), tells the pool a confirmation (`Pool::stand`), and answers
  `Durability::Fenced` when a session found an envelope fenced. Its clock loop calls `Pool::end_members`, which lets
  go of each member whose lease ended, with its records and its outbox.
- **An instance that leaves** (a page that signs its person out, SCE_MESH.md section 22.4), or whose person is revoked,
  is ended in two steps. From the answer to its leave on the store holds it ended, for every process: each request it
  makes under the incarnation is answered `412`, an exchange still held gives it nothing that comes, a run it asked for
  that has not been kept keeps nothing, and its place among `max_instances` is free. The sessions that bind it are told
  by the next `Pool::end_members`, and until then may write to it, which reaches nobody. A generated server's clock
  calls it at most a tenth of a second after its last pass ended, for up to 256 members at a time, those that left or
  were revoked first; the period is the program's own and no key states another. A host of one's own chooses it by its
  clock loop, and one that never calls it leaves the sessions untold until they are next loaded.
- **An instance.** Its host draws the instance id once and keeps it, as it keeps a credential; it builds its router
  speaking as the instance (`Router::speak_as_instance`) and its client with `ClientSettings::instance`. The client
  joins, makes every exchange under its incarnation, and on a fence (`412`) tells the machine an unknown outcome
  for each request that left (SCE_MESH.md section 16.7 row 20); the document decides whether to ask again. A client
  built from its peer table (`ClientSettings::from_peer`) takes the values its binding lists (`subscribed`): the
  router hands it the machine's `event.subscribe.<value>`, and it tells the machine `field.notify.<value>`. Its
  cursors are kept in memory, so a client started again is given each value whole once more.
- **What a restart does.** The membership, the completion records and the outboxes are in the store, so a server
  started again on it answers a request asked again under a standing incarnation from its record, once; an
  incarnation whose lease ran out while the server was down is fenced.

### 2.6 A server program: `servers:`

ADR 0238, D1. A device declares the server programs its keyed pools are served by, each a process:

```yaml
topology:
  cloud:
    machines: { orders: { ... }, stock: { ... } }
    servers:
      desk:                                         # lower-case letters, digits and underscores
        machines: [orders, stock]                   # each a keyed pool (`sessions:`) of the device
        lease: { ttl_ms: 15000, renew_every_ms: 5000 }        # section 4
        store: sealed                               # or `clear`; section 3
        stop_within_ms: 20000                       # section 4.1
        read_every_ms: 250
        key_pins: first_use                         # or `registered`; section 5
        destinations: [{ url: "https://api.example" }]        # or `public_internet`
        exchanges: { idempotency_window_ms: 86400000, jitter_pct: 20 }
        credentials: { api: { kind: bearer, origins: ["https://api.example"] } }
        audit: { access: { checkpoint_every: 100, retain_days: 365, personal: pseudonymised } }
        blob_bytes: 67108864
        seams: { tracker: { body: "my_parts::Pull", world: "my_parts::Source" } }
        seam_threads: 4
```

`sce-codegen orchestrate --deploy deploy.yaml --server desk --language rust --output-dir <dir>` writes the program of
one: `main.rs`, its composition root; every module the root names, which are the machines and their peer tables, with
the documents they import; and `desk.config.schema.json`, the JSON Schema of its configuration (section 2.7). A crate
compiles the directory as a binary, with `sce-rust-server` and the crates of the seams' bodies among its dependencies;
`tests/server` does so for each of its deployments. The root states what the deployment declares and names the parts;
what a server does is `sce-rust-server`'s.

Nothing under `servers:` has a default. The first four keys are always written; each of the others exactly when the
machines ask for it, so a key that does nothing is refused as one left out is:

| Key | Written when | What it says |
|---|---|---|
| `read_every_ms` | a machine follows a journal or is bound over the store | how long a followed journal or a queue may go unread: another process of the store that writes to one tells this one nothing |
| `key_pins` | a binding is under `authenticator: key` | `first_use`: a name is pinned to the key of its first exchange, and an instance's of an open machine held by the key of its join for as long as its offer or its membership stands; `registered`: only a key the configuration registers for the name is taken |
| `destinations` | a machine starts `sce-host-http-fetch` or `sce-host-http-exchange`, or a seam's entry writes `exchanges: true` | where its requests may go: `public_internet`, or a list, each `{ url, reaching }`, `url` a scheme, a host (`*.` before a name for every name below it) and a port, `reaching` the special-purpose networks it may resolve to |
| `exchanges` | a machine starts `sce-host-http-exchange`, or a seam's entry writes `exchanges: true` | how long the servers it reaches keep an idempotency key, and the spread of its waits between attempts, in a hundred |
| `credentials` | as wished, where `exchanges` is written | by the name a request's `credential` gives, what an exchange presents to the servers of `origins` (below); a secret has no key here |
| `audit` | a machine starts `sce-host-audit-append` | the streams the audit log keeps: a signed checkpoint every so many entries (0 only at a stop), the days an entry is kept, and whether a value marked personal is written as its keyed digest or in the clear |
| `blob_bytes` | a machine starts `sce-host-blob-put`, or a `sce-host-http-exchange` whose `response_to_blob` is not the word `false` | the most bytes the blobs of one session may have together (ADR 0150, D2), each counted once however many places name it, those a client or another session gave it among them: an operation whose blob would pass it fails `quota_exceeded` and keeps nothing. What a client uploads is bounded by its own binding (`blobs.uploads`, section 2.1) |
| `seams` | a machine imports a seam | for each seam document by its name, the Rust types of the body and of the world below it, as paths from the root; the body starts at its `Default`, and the world is opened from the configuration (`sce_rust_server::SeamWorld`). `exchanges: true` beside them gives the world the outbound exchange (below) |
| `seam_threads` | a call of a seam waits | how many such calls run at once; one more waits, in the order the calls were started, and within its operation's deadline |

**A seam whose world calls another server** (ADR 0243, step 7) is one whose entry writes `exchanges: true`. The type its
`world` names implements `sce_rust_server::ExchangingWorld` in place of `SeamWorld`: `open` reads the configuration once
at the start, and `of_session` makes the world of one session, given its `Exchange`. A call hands `Exchange::make` the
identity it was handed (`type Call = CallIdentity`), the request's fields by the names of docs/SCE_HOST_FEATURES.md
section 5, and what is left of its deadline, and reads an `Exchanged`. The request is kept, keyed, sent again and
answered as one a document starts. An operation that does not wait has no identity to make an exchange under, so the key
is refused for a seam no machine calls such an operation of. A type of the other trait does not compile, and the
compiler names the key. The server makes `seam_threads` reference hosts for each machine whose worlds make exchanges, at
its start, so each call that runs has its own and a slow server holds up no other call.

**A credential** (ADR 0150, D5) states a `kind`, the `origins` it is presented to (each a scheme, a host and a port that
an entry of `destinations` reaches), and what its kind asks:

| `kind` | Beside `origins` | Its secret |
|---|---|---|
| `bearer` | nothing | the token |
| `basic` | `user` | the password |
| `header` | `field`, the header field that carries it | the field's value |
| `oauth2-client-credentials` | `endpoint`; `scope` and `resource` as wished | the client's secret |
| `oauth2-refresh` | `endpoint` | the client's secret; and the first refresh token |

`endpoint` is `{ url, client_id, refresh_before_s }`: the token endpoint, over `https` at a server `destinations` reaches,
the client it knows, and how long before its end an access token is obtained again. Where a secret is kept is the
configuration's (section 2.7): no key of deploy.yaml holds one, and one written there is refused.

A machine is served by one server, a server's machines are of one device, and processes of one server share its store
(section 6). A server is a program of a general-purpose operating system, so a machine of one says `platform:`, where it
says it, with `class: ap`; `class: mcu` is refused. A server takes a machine's peers over `https`, another system's client over `http_api` (SCE_MESH.md
section 23), each on an address of its own, and other machines over the store. One address leads to one machine, whose
`https` bindings on it name one `authenticator`, one `sign` and one `fresh_ms`. A server keeps one pin of a client's name, so a client proves its name to all the machines of a server by
`install` or to all of them by `key`, beside any it proves it to by `bearer` or `mtls`. A machine may be all a
deployment declares of one at once, over a store left clear or a sealed one: bound over the store, accepting an open
machine, keeping a journal, following one and publishing values (`subscribable:`).

The pools of two servers may meet in one store, when both configurations name its one file: a view in one then follows
the journal a machine of the other writes, and a machine bound to another over the store sends to it there.

One of the machines kept in one store binds an open machine (section 2.5). A store keeps an instance as one member,
whichever machine it joined, so a join at a second one would end the incarnation held at the first. Where the instances
need two machines, they join one of them, and that one sends to the other over the store (`transport: store`). Two
machines of one server that bind one open machine are refused, and so are two of different servers that meet in a store
by a journal or a store binding. Two servers the deployment gives no reason to meet are each given a store of its own.

What the deployment alone decides is judged where it is read, and what the machines' documents ask of a server where
the program is generated: `mesh/deploy-invalid-server` for a key left out, idle or of a value it cannot have, and
`mesh/codegen-server-unsupported` for a machine no generated server serves (section 0). A name `--server` gives that the
deployment does not declare is `cli/usage`.

### 2.7 The configuration of a server program

What belongs to the one place a process runs in is no key of deploy.yaml, which every run of the deployment shares. The
program reads it once at its start, from the JSON file its one argument names:

```json
{
  "owner": "desk-1",
  "store": "sessions.db",
  "key_encryption_key": { "file": "wrapping.key" },
  "listeners": {
    "0.0.0.0:8443": {
      "certificate": { "chain": "chain.pem", "key": "chain.key" },
      "max_connections": 5000
    }
  },
  "metrics": { "address": "127.0.0.1:9100" }
}
```

| Member | Given when | What it is |
|---|---|---|
| `owner` | always | the name the process holds its leases under: one no other process of the store uses, and the same at each start (section 4) |
| `store` | always | the store's file |
| `key_encryption_key` | the server holds a key ring: its store is sealed, a binding names `sign`, or a machine makes, imports, derives, exports or retires a key, issues an access token, sends a request by `sce-host-http-exchange` or by the world of a seam (`exchanges: true`), appends to the audit log, or holds references to blobs (ADR 0153, D3) | where the key is kept |
| `listeners.<listen>` | for each address of the bindings, by its `listen` | `address`, taken in its place; `certificate`, `chain` and `key`; under `mtls`, `client_authorities` and `certificates`, the SHA-256 thumbprint each client's certificate has; under `key_pins: registered`, `registered_keys`, each client's Ed25519 public key; and the settings of section 2.1. For an address of `http_api`, `tokens` beside `address` and `certificate`: where each token its client is taken with is kept, at least one; and `max_requests`, the most requests in flight at once, with the settings of section 2.1 that bound connections and time |
| `members.<machine>` | as wished, for each open machine a machine of the server is bound to (section 2.5) | `lease_ms` and `max_instances`, each at most deploy.yaml's, which is taken where one is left out, below |
| `identity` | a machine of the server is proved the person an instance acts for (section 2.5) | the identity provider, below |
| `settled` | as wished, where the store holds the server to a value | each value changed for good, by its name, and the one it `replaces`, below |
| `metrics.address` | as wished | where the metrics and the health checks are read (section 10) |
| `keys` | as wished, when a binding names `sign` or a machine signs, verifies, seals, opens, tags or derives | the keys the documents name by id: `signing`, `symmetric` and `mac`, each where a secret is kept, and `trust`, each set a list of `id` and `public_key` |
| `credentials.<name>` | for each credential of the deployment | `secret`, and for `oauth2-refresh` `refresh_token`: where each is kept |
| `seams.<name>` | as wished, for each seam | what its world is opened from, as the world reads it; `null` where it is left out |

- **No secret is in the file.** A member that needs one says where it is: `{"file": <path>}`, a file its owner alone may
  read, or `{"variable": <name>}`, an environment variable. A key is its 32 bytes, or their 64 hexadecimal digits.
- **A token of an `http_api` address** is the text of its file or variable without the white space around it, printed ASCII
  characters without a space. Several stand at once, and a request is taken with any of them: to change one, add the new
  one, start the server again, give the client the new one, and take the old one out.
- **A credential presented to another server** is the text of its file or variable without the white space around it. Each
  start writes it into the store where the configuration changed it, so to change one, give the new one and start the
  server again. A refresh token is spent once the endpoint answered with another, which the store keeps: a start on the
  same file leaves that one, and a start on another refresh token takes the new one. After `credential_unavailable`,
  which a revoked grant gives, obtain a refresh token, put it in the file and start the server again.
- **A path** that is not absolute is taken from the directory of the file.
- **Who the persons are** (ADR 0116, the amendment of 2026-12-27). `identity` names one provider of OpenID Connect, which
  every address of the server judges proofs by:

  ```json
  "identity": {
    "issuer": "https://login.example/tenant",
    "client_id": "desk",
    "client_secret": { "file": "client.secret" },
    "redirect": "https://desk.example/signed-in",
    "max_age_s": 3600,
    "person_ttl_ms": 28800000,
    "subject": "sub"
  }
  ```

  - Register the server at the provider as a confidential client with that `redirect`, and have its ID tokens state
    `auth_time`: some providers do so only for a client set up to.
  - `max_age_s` is the oldest authentication taken, and `person_ttl_ms` how long an instance then acts for the person:
    past it the person signs in again. An authentication made since the person was sent to the provider is taken
    however long they took over it.
  - **Where several people share a device, set `max_age_s` to 0**: everyone authenticates anew at every sign-in, by the
    server's own judgement. The provider remembers the last person of a browser for hours. Whoever left without signing
    out, their time over, is answered for by the provider when the next one presses "sign in", without a word, and the
    next one works under the name of the last. A sign-out asks a new authentication of the next sign-in by itself, so it
    is those who only walk away that this is for.
  - `signed_out`, where it is stated, is the address the provider sends a person to who signed out there, registered with
    it as such. A provider that publishes an `end_session_endpoint` has it given to the page, which decides whether to
    go: that ends the person's session with every application of their browser.
  - `subject` is the claim that names the person. `sub` is the only one the standard promises; another, as a directory's
    object id, is right only where the provider never gives one value to a second person.
  - A provider within the operator's own network needs two members more: `authorities`, a PEM file of who vouches for its
    certificate, and `reaching`, the networks it stands in, each a CIDR block. No other address is reached.
  - The provider is asked for nothing before the first page or proof, so one that is away stops no start. What it cannot
    do is said on the server's standard error, once a minute at most, and counted (section 10.3).
  - A page reads where to send the person, and with what, from `GET <base_path>/sce-mesh/login/<machine>` (SCE_MESH.md
    section 22.4); a browser node does so in `signIn()`. The page the person comes back to, `redirect`, has the code in its
    address until `takeRedirect()` ran: serve it with `Referrer-Policy: no-referrer`, and keep the query of that address
    out of the access log of whatever serves it. A code is of no use without the verifier the browser keeps.
- **Some values are settled by the first start** (ADR 0116, the amendment of 2026-12-27): what the store keeps is of
  them, so a later start that brings another is refused with the status 78, which says both and the two ways out: the old
  value again, or the new one for good. They are the `issuer` and
  the `subject` of `identity`, by the names `identity.issuer` and `identity.subject`, and each value of a machine's
  `config:` whose document names it with `sce:settled` (docs/SCE_ACCEPTED_SUBSET.md section 2.15). The issuer of an
  endpoint for provisioning is `identity.issuer` too (section 2.8), so proofs and directory cannot be of two issuers.
  - Until something was made under a value, a session, an entry of a journal or an instance that acts for a person, the
    server it was settled for changes it by bringing another: a mistyped one is corrected and no more.
  - From then on an operator changes it on purpose, by the old value:

    ```json
    "settled": { "identity.issuer": { "replaces": "https://login.example/tenant" } }
    ```

    The start that finds the old value in the store ends every instance that acts for a person, each of whom signs in
    again, and keeps the new one. The same file is taken by every start after it. What the sessions and the journal of
    the store hold is left as it is: whether a document's state may go on under another value is the document's to say,
    and an endpoint's may not (section 2.8).
  - A store that servers of two deployments share holds both to one value by one name. A value is judged as a server
    starts, so stop every server of the store before a change: one that runs goes on with the value it started with.
- **How long members live and how many stand** (ADR 0117, the amendment of 2026-12-27). An operator whose place asks for
  less than the deployment allows states it for each open machine:

  ```json
  "members": { "guest": { "lease_ms": 60000, "max_instances": 20 } }
  ```

  - `lease_ms` is how long the place of one who only went away stays taken, and how long a device that sleeps keeps it:
    a page on a laptop whose lid is closed past it joins anew. It is no shorter than `provisional_ms` of deploy.yaml.
  - `max_instances` bounds who may come. A start under a smaller number puts nobody out who stands: the next one is
    taken once fewer do.
  - A session is built to hold as many instances as deploy.yaml states, so the store holds the server to the greatest
    `max_instances` its sessions were built for. A later deploy.yaml may state more without a word. One that states fewer
    is refused with the status 78 while the store holds a session of the machine, and the refusal says both numbers and
    the way out: the old number in deploy.yaml, and the smaller one here.
- **What it may hold is closed.** The schema and the program follow one declaration: a member it asks for and the file
  leaves out is refused, and so is one nobody reads, by its JSON pointer. Check a file against
  `<server>.config.schema.json` before a start.
- **An address without a certificate** is served without TLS, and only on a loopback address: any other is refused.
- **How the program ends**: 0 told to stop; 2 no one argument; 69 an address that could not be taken, or ended; 70 a part
  that was not made, or a thread that ended by itself; 74 a store that does not read or write; 78 a configuration it does
  not take. What it says goes to its standard error, and names no session by its key.

### 2.8 An endpoint for provisioning: SCIM 2.0

ADR 0238, order step 8; RFC 7643 and RFC 7644. An organisation keeps its accounts and groups in a directory of its own
and has it write them into the services its people use, by a provisioning client that speaks SCIM 2.0 (Microsoft Entra
ID's is one). The machine that takes them in is a document of the standard library, `sce:std/scim/provider.scxml`, so
an endpoint is a declaration and no code:

```yaml
topology:
  cloud:
    machines:
      provider:
        source: sce:std/scim/provider.scxml
        platform: { class: ap, os: linux }              # keeps what a request holds on the heap
        sessions: { key_from: none, idle_ms: 600000 }
        config:
          address: "https://identity.example/scim/v2"   # what the client reaches it by; no slash at its end
          issuer: "https://login.example/tenant"        # who the persons are persons of
          subject: external_id
          group_key: external_id
        bindings:
          "#requester": { transport: http_api, listen: "0.0.0.0:8443", path: /scim/v2, authenticator: bearer }
    servers:
      identity:
        machines: [provider]
        lease: { ttl_ms: 30000, renew_every_ms: 10000 }
        store: sealed
        stop_within_ms: 20000
streams:
  directory:
    schemas:
      - sce:std/directory/person_changed.scxml
      - sce:std/directory/person_removed.scxml
      - sce:std/directory/group_changed.scxml
      - sce:std/directory/group_removed.scxml
      - sce:std/directory/member_added.scxml
      - sce:std/directory/member_removed.scxml
    inbound: provider
```

A deployment of this shape that is built and killed is `tests/server/deployments/provisioning`. The crate its program is
compiled in asks `sce-forge-runtime` for the feature `grammar-text`, as one with any machine that lifts a text by a codec
does: the endpoint reads the paths, the filters and the names of a request by their grammars.

**What the client is given**: `address`, and the token of the listener (section 2.7), of which two stand at once while
the client is changed over. Both forms of a patch are read, so a client needs no flag that chooses one.

**What the deployment chooses.** Each choice is a value of `config:`, checked when the machine is generated:

| Value | One of | What it says |
|---|---|---|
| `subject` | `external_id`, `user_name`, `employee_number` | the attribute of an account that names its person at `issuer`: the pair is what the person's tokens carry (section 5). What the client writes there is its own mapping of attributes, so set it to the identifier the issuer's tokens have as `sub` |
| `group_key` | `external_id`, `display_name` | the attribute a group is known by |

- **One program for many installations.** Where the build does not know the values, the entry names a file of the
  operator in place of `config:`, `config_file: scim.json`, taken from the directory of the server's configuration
  (section 2.4). It holds all four, `{"address": "...", "issuer": "...", "subject": "external_id", "group_key":
  "external_id"}`, and one that does not read refuses the server's start.
- The attribute chosen is unique, as `userName` is: two accounts of one subject would be one person, so the second is
  refused `409`. An account without the attribute is an account of no subject, and the fact says none.
- **`subject`, `group_key` and `issuer` are chosen once.** What a stream has said is not said again when a choice
  changes, and the endpoint compares a change with what the present choice reads. So the store holds a server to the
  three (section 2.7, by the names `scim.subject`, `scim.group_key` and `identity.issuer`), and refuses a start that
  brings another. A deployment that chooses otherwise later starts an endpoint of an empty store and a new stream, and
  has the client write everything anew: `replaces` would leave the accounts kept under the identifiers of the choice
  before.

**What the program of the consumer reads** is the stream, and nothing of SCIM. Each entry is one fact, in the write
that keeps the endpoint's own state, so a client that has an answer has what it says:

| Fact | When | Its origin |
|---|---|---|
| `directory.person_changed` | an account is new, or its subject or whether it is active changed | the account's id |
| `directory.person_removed` | an account is gone | the account's id |
| `directory.group_changed` | a group is new, or its key or its name changed | the group's id |
| `directory.group_removed` | a group is gone | the group's id |
| `directory.member_added`, `directory.member_removed` | an account became a member of a group, or is one no longer | `<group>/<account>` |

**Whoever acts for a person is out with the request that ends the person** (ADR 0116, D6; ADR 0238, order step 8, item
14). The write that keeps an account removed, made inactive or given another subject ends every incarnation of the open
machines of this store that acts for `issuer` and the subject the account no longer vouches for: its next exchange is
answered `412`, and nothing it asked for is kept that was not kept before. The program of the consumer calls nothing for
it. It holds where the machines that take the persons in keep their members in the store this endpoint writes, which the
machines of one server do (`servers:`), and where `issuer` is the issuer their proofs name. An account made active again
gives no incarnation back; the person signs in anew.

A request says the difference it made and not the operations it was written as, so one that comes again says nothing.
Its facts are in an order that a reader follows one by one: no beginning of the stream names a membership of an account
or a group it has not said, and the last entry of an origin is how that thing is now. An attribute no fact holds, a
title or an address, is kept and answered to the client, and said nowhere.

**The bounds** are of the build and not of `deploy.yaml`: a machine's variables have the size they were generated with.
They are named, each with the size the library gives it, and a build moves them in its limits file
(`sce-codegen --limits FILE`, docs/SCE_ACCEPTED_SUBSET.md section 2.15), `{"v": 1, "limits": {"scim_accounts": 4096}}`.
Written under the `limits:` of a machine of a server, where nothing would read it, a name is refused:

| Bound | Library | What it counts |
|---|---|---|
| `scim_accounts` | 1024 | accounts |
| `scim_groups` | 256 | groups |
| `scim_group_members` | 1024 | members of one group |
| `scim_memberships` | 8192 | members of all groups together |
| `scim_values` | 256 | values of one account or group: each part of each element is one |
| `scim_page` | 100 | resources on one page of a list |
| `http_answer_nodes` | 16384 | JSON values of one answer: a group shown with its members has three for each of them |

A request that would pass one is answered `507`, its detail naming the bound, and changes nothing. The client asks again
later, as it does after any failure, so what did not fit is not lost, and is not there either: `507` among the statuses
of `sce_server_requests` (section 10) is a bound to raise.

**Its size.** The session is one. Written whole, as the entry above has it, each request that changes something writes
all of it, which is right for a directory of some hundreds of accounts. For a large one add `tables: rows` to
`sessions:` (section 2.2): a request then writes the rows it moved, two for one member added to a group. Everything the
endpoint holds is in memory either way. A request that changes nothing writes nothing.

**What it does not serve** it says it does not: `/Bulk`, `/Me`, `/.search` and a method a resource does not take are
`501`, a filter of more than comparisons by `eq` joined by `and` is `400` `invalidFilter`, and `/ServiceProviderConfig`,
`/ResourceTypes` and `/Schemas` describe what there is.

### 2.9 The pages a client asks for: `readable:`

A keyed pool whose document holds a view with a page (`<sce:page>`) may let the instances of open machines read it a page
at a time (ADR 0194, D7 and its amendment of 2026-12-27). The machine entry lists each view with the request it is asked
for by:

```yaml
readable:
  - value: <variable>                  # the variable of the document that holds the view
    event: service.request.<name>      # the request; its answer is service.response.<name>
    audience: [<open machine>, ...]    # or viewer; see below
    waiting_reads: <integer>           # exactly where sessions: names a position_from
  - value: <variable>
    event: service.request.<name>
    audience: viewer                   # a view with a viewer: each shown the rows it may see
    viewer: principal                  # who asks is who the server itself knows them as
    kinds: { <kind>: <issuer>, ... }   # exactly for a view of="principal", each kind it names
    max_viewers: <integer>             # how many viewers are kept at once
    read_hold_ms: <integer>            # how long one is kept past its last read
    waiting_reads: <integer>
  - value: <variable>
    event: service.request.<name>
    audience: viewer
    viewer: quoted                     # who a gate asks for, which judged them itself
    by: [<open machine>, ...]          # the gates whose word is taken
    kinds: { <kind>: <issuer>, <kind>: single }  # single: a kind of one principal, such as anonymous
    max_viewers: <integer>
    read_hold_ms: <integer>
    waiting_reads: <integer>
```

No bound has a default, and what does not fit is refused as `view/readable-mismatch`, where the deployment is read or
where the machine is generated with it (`docs/SCE_ACCEPTED_SUBSET.md` section 2.8).

**The request.** Its schema, which the document imports, declares the view's parameters, `after` (an optional value of
the page's seek key) and `limit` (an unsigned integer), and nothing else but the fields `sessions:` reads its key and
its position from. The document takes no transition on it: the host answers it between two macrosteps, and it is in no
journal, no checkpoint and no trace of the machine. A client writes `after` as `null` for the first page and as the
`next` of the page before for each that follows.

A view searched by the members of a JSON object (`contains(col, $p)`; ADR 0194, the amendment of 2026-12-31) is asked with
that object as a field of the request, `{"labels": {"app": "a"}, "after": null, "limit": 20}`, and `{}` asks for every
row. Its answer has no `total`, and a read looks at no more rows than the view's `examines`: a page may hold fewer rows
than `limit`, or none, and still have a `next`, so a client that fills a screen reads until it has enough or until
`next` is `null`. One that asks for two labels many rows have and few have both makes many short reads.

**Who is shown what.** A view with no viewer shows every instance of its audience one page. For a view with a viewer the
request never says who asks: a field that did would be a claim of the client's. The server takes the viewer from what it
already knows of the instance, by the view's own declaration:

| `<sce:viewer>` | The viewer is | The deployment gives |
|---|---|---|
| `of="instance"` | the asking instance | an open machine joined to this one |
| `of="person"` | the subject of the person the instance acts for | the person proved on the binding: `authenticator: key`, `sign:`, `verify:`, `receipt: durable` (section 2.5) |
| `of="principal" kinds` | that subject, of the kind its issuer vouches for | the same, and `kinds:`, one issuer for each kind |

The relation tuples name a viewer by a `string[B]` or an unsigned integer, which that identity is read as.

**A gate in front of clients the server never meets** judges their credentials itself and says for whom it asks
(`viewer: quoted`; ADR 0194, A1). Its request carries the principal beside its own name, in the envelope and not in the
data, so a client of the gate's has no way to state one, and under the gate's signature, so nobody on the way has
either.

- **Whose word is taken** is `by:`, and nobody else's: another machine's request is answered `Unimplemented`, whether or
  not it quotes, and one of a listed machine that quotes nobody `no-viewer`. Each is an open machine whose binding here is under
  `authenticator: key` with `sign:`, and whose own names `verify:` (section 2.5). It proves no person, so it needs no
  identity provider.
- **Whom it may quote** is `kinds:`: a principal of one of these issuers, by the subject as the issuer writes it, or the
  one principal of a kind written `single`, such as whoever brought no credential. The tuples name that one `0`. A view
  `of="person"` names the one kind `person`; a view `of="instance"` is read for nobody quoted.
- **A gate can quote any principal of those kinds.** That is what being the gate means, and the server keeps no record
  of a read, so a gate that must answer for whom it asked logs it.
- **On the gate**, a Rust host gives its endpoint a `Quoter` (`Endpoint::set_quoter`), which is shown each request the
  machine starts and answers whom it is asked for. A quote is sent over `https` alone.

**What a client is told** in place of a page:

| Answer | Reason | What it means |
|---|---|---|
| `NotFound` | `no-session` | nothing yet: no request has begun a session of the key, and a read begins none |
| `NotFound` | `no-viewer` | the instance acts for nobody, or quotes nobody where it is to, or one no kind of `kinds:` is of |
| `Unavailable` | `viewers-full` | `max_viewers` others are kept; ask again after `read_hold_ms` |
| `Unavailable` | `reads-waiting` | `waiting_reads` of this viewer wait already; the client carries it again |

A read of a value the viewer may not name (a parameter with `<sce:visible>`) is answered as of a value nothing is of: no
row, a `total` of 0 and no `next`, so nothing tells the two apart.

**A read that waits.** Under `position_from` (section 2.2) a read whose session has not followed to the position it names
waits for it, and holds back only what the same viewer sends after it. The waiting reads of every entry together, by
`max_viewers` (or the instances an audience admits) times `waiting_reads`, stay below `sessions.max_inbox`, or the
deployment is refused: reads alone never fill an inbox.

**What a viewer costs.** The session keeps an index of the rows of each viewer it keeps, so memory grows with the sum of
the rows its viewers may see. Two choices of the document decide that sum:

- **Say once what everyone may see.** The rows of a table declared `public`, and those a tuple whose `subject_type` is
  `everyone` shows on a relation with `everyone="true"`, are kept once however many viewers read them, where each
  operator of the view reads one row at a time (no group, left join or cut).
- **Watch a view keyed by a person that lets a person see every row.** An administrator whose own tuples reach every row
  costs, while kept, a copy of the whole index, and ten of them ten copies. The remedy is one viewer for the role they
  read as, a kind of principal a gate that judged the person quotes (ADR 0194, A6). Where no gate stands before them,
  size `max_viewers` for the copies and keep `read_hold_ms` short: a viewer costs from its first read to that long past
  its last.

ADR 0194, "Measured", gives the bytes a row takes and the time a coming viewer takes; a viewer that comes back within
`read_hold_ms` finds its index kept. The pool lets go of the viewers whose time is over where it lets go of idle sessions
(`Pool::evict_idle`, which a generated server's clock calls); a session nobody else needs leaves memory after `idle_ms`
though viewers are kept in it, and the next read builds theirs again.

### 2.10 The languages an application speaks: `languages:`

An application whose build holds message catalogs names the languages it shows its messages in, and the one a person
is shown who prefers none of them (ADR 0158, D5; SCE_MESH.md section 14):

```yaml
languages:
  supported: [en, en-GB, ko]
  default: en
```

- **Every message is there in every one of them, or the build is refused.** Each supported language reaches a catalog of
  each message set the build holds, its own or one it inherits from, as `en-GB` does `en`, and the numbers, dates and
  plurals of its messages are checked in that language (`validation/message-catalog`, `validation/message-argument`).
  A language the pinned Unicode data does not hold is refused by its name.
- **It is a key of the build, and not of the running program.** To add a language, write its catalogs, add it here and
  build again; a server or a client that runs already speaks the languages it was built with. A checkpoint holds a
  message and never its text, so a session stored under the old build is shown in the new language.
- **The choice among them is made where the text is shown**, by each host for its reader (`docs/SCE_HOST_FEATURES.md`
  section 19): a client by the platform's preferences, and a server that writes to a person, as in a mail, by what it
  knows of them. Rust alone writes the texts.

## 3. The session store

The reference store is `SqliteStore` (`backends/rust/session-store/src/sqlite.rs`): one SQLite database file, opened
with `SqliteStore::open(path)`, which makes the file when it is not there.

- **The system's SQLite.** The store links SQLite 3.14 or later, found through `pkg-config`, or `vcpkg` on Windows
  with MSVC, and compiles no copy of its own (the crate documentation of `sce-rust-session-store` says how to build
  where none is installed). Its security fixes are the system's.
  - The store does not meet the "WAL-reset bug" of SQLite before 3.51.3 (<https://sqlite.org/wal.html>, section 11), by
    which a commit is lost where one connection writes the log back as another starts it again: its processes write it
    back only while they hold the write lock (ADR 0248, D8). A program beside them that writes to the file or writes
    its log back is not held to that: a backup tool, a person's `sqlite3` on the live file, and a server of a build
    before this one while an upgrade runs beside it. For such a deployment link SQLite 3.51.3 or later, or 3.50.7 or
    3.44.6 of the earlier ones, or a package whose maker says that it has the repair, and give the program the same.
- **Durable on return.** The database is in WAL mode with `synchronous=FULL`: a write that returned survives a power
  loss. The store refuses to open a file it cannot put in WAL mode, or that does not take `synchronous=FULL`.
- **A local file system.** WAL keeps an index in shared memory beside the database, so the file lives on a local file
  system, never a network one. Beside `<file>` SQLite keeps `<file>-wal` and `<file>-shm`; all three are the store.
  A fourth, `<file>-turns`, is empty and is the lock the processes of the store take turns by.
- **Waiting for a lock** (ADR 0248, D2). The writes of a process take turns at one connection, and a write that finds
  the database locked by another process's waits for that one to end. A write waits for both 5 s in all
  (`SqliteStore::BUSY_TIMEOUT`, or the bound given to `open_with_busy_timeout`) and then fails. A renewal of leases
  takes the next turn, ahead of the writes that wait, and not two turns in a row while one does. A session whose save
  failed stays in memory with what it did unsaved, and its run ends there: it asks a store that fails for one save, and
  leaves what else its inbox holds, and the save, to its next run, which `Pool::tick` brings if no input does (section
  1). A save that failed may be in the store all the same, its commit having failed as it was made durable; the next is
  then refused as made over a version that is gone, and the session is restored from what the store holds.
- **Processes take turns at the file** (ADR 0248, D7). A process that writes one transaction after another, as one under
  load does and one that stops, does not pass another process that waits to write. The turn is a lock on
  `<file>-turns`, which each write takes before it asks for the database and lets go of once it has it. Section 6 says
  what two processes may count on.
  - The file is made when a store is first opened, with the permissions and the group of the database. A store that
    cannot make or lock it does not open, and names it. Let the account of the server write the directory, and where two
    accounts share a store, give the database a group both are in.
  - Do not remove it while a process has the store open: the next to open the store makes a file of its own, and the two
    take no turns with each other.
  - Of the 5 s a write waits, it waits for the turn of its process half at most, and then asks for the database without
    it: a process that was stopped, and not killed, while it had the turn makes the writes of the others late and fails
    none.
- **A store that is away, and one that refuses** (ADR 0248, D4). A call the store did not answer within its bound (the
  database locked, its disk gone or full) fails for whatever is asked next as well, and one the store refused (a value
  it cannot hold) fails for its session alone: `Failure::kind` says which. What asks for one session after another, or
  one client's outbox after another, ends at the first and goes on past the second, and what ended goes on after the
  session it tried last when it is called again. So a pass over all of a pool's sessions waits for a locked store once,
  an exchange waits for it once whatever it carries, and a session that can never be saved holds up no other. A store
  written for a program says `Failure::refused` for what concerns the one session.
- **Reads wait for no write** (ADR 0248, D1). A store holds a connection to its file that writes and one that only
  reads. A read is answered from the last commit while a write waits or is made.
- **The log is written back by a write** (ADR 0248, D8). Once `<file>-wal` holds a thousand pages, 4 MB, the next write
  copies them into the database before its own, by a third connection, and the log starts again from its beginning. The
  writes of every process wait for that, on a disk under load as long as it takes to sync the file. A reader that stands
  for long, a copy made in one read transaction for instance, keeps the log from starting again: it grows by what is
  written meanwhile, and needs the room.
- **Many writes, one sync** (ADR 0109, D15). The pool writes the checkpoints of its sessions, and the acknowledgements
  of its durable clients, in batches (`SessionStore::write_many`): one `IMMEDIATE` transaction, one savepoint per write,
  one sync of the log at the commit. A write refused for its version or its fence, or one the database refuses part
  of the way through, is rolled back to its savepoint and answered alone; the others commit. Section 3.1 says when a
  batch holds more than one write, and how to measure what it buys.
- **Many leases, one transaction** (ADR 0248, D3). `Pool::renew_leases` renews the leases that are due a thousand at a
  time (`SessionStore::renew_many`), the ones that run out first before the others: one `IMMEDIATE` transaction and one
  sync for each thousand. A lease refused as lost leaves the others of its transaction renewed. A transaction that
  fails renews none of them and is told once (`PoolError::Store` with no key). It ends the pass when the store was away,
  and the next call asks again.
- **Many saves and many leases at a stop** (ADR 0248, D6). `Pool::stop` saves up to 250 sessions in one transaction and
  gives their leases back in the next (`SessionStore::release_many`), each lease judged alone. Section 4.1 says when it
  ends.
- **Its layout.** The database's `user_version` names the layout, `31` today. A file of layout `1` to `30` is brought to
  `30` when it is opened, in one transaction, its sessions, leases, keys, credentials, outboxes, values, audit log,
  journal and members kept; layout 12 keeps a session by its machine and its key (ADR 0114, D2), and the sessions of an
  earlier file are the one machine's the empty name stands for, which `SqliteStore::open` gives a handle of; layout 13
  keeps who each fact of the journal was said for (ADR 0116, D7), and an entry of an earlier file was said for nobody;
  layout 14 keeps what each fact was decided having read (ADR 0116, D5), and an entry of an earlier file read nothing;
  layout 15 keeps the changelogs of the values a session publishes to its subscribers (ADR 0152, D2), and an earlier
  file publishes none; layout 16 keeps the queues of store bindings and the store's identity (ADR 0182, D1 to D3), and
  an earlier file is given an identity when it is brought to it and holds no queue; layout 17 keeps the subscriptions
  of members to the values sessions publish (ADR 0152, D3), and an earlier file holds none; layout 18 keeps the
  version of an observed change and keeps an observed entry once per stream, origin id and version (ADR 0243, D3), and
  an entry of an earlier file is of no version; layout 19 keeps a put-if's first result and an audit append's sequence
  by the identity of an invocation with the incarnation of its session's root (ADR 0150, D6), and a row of an earlier
  file by the identity with none; layout 20 keeps the request each outbound exchange sent under the identity of its
  invocation (ADR 0150, D6), and an earlier file keeps none; layout 21 keeps the credentials outbound exchanges present,
  each by its name with its generation (ADR 0150, D5), and an earlier file holds none; layout 22 keeps the request each
  call a follower made for the entry of a journal sent, under that entry (ADR 0243, D6), and an earlier file keeps none;
  layout 23 keeps the credential an instance's name is held by in the row of its offer and of its membership (ADR 0113,
  D4), and one of an earlier file is held by the pin its first exchange wrote until its next exchange is taken in;
  layout 24 keeps the tables of a session by their rows, beside its state (ADR 0249, D6), and a session of an earlier
  file has its tables in its state until its machine writes them by rows;
  layout 25 keeps what a sealing store kept beside a published value's row and beside a subscription (ADR 0109, D8), and
  a row and a subscription of an earlier file have nothing beside them;
  layout 26 counts the proofs of a person judged for an offer in the offer's row (ADR 0116, the amendment of
  2026-12-27), and none is counted for an offer of an earlier file;
  layout 27 keeps the values of the deployment the store holds its servers to (the same amendment), and an earlier file
  holds none, so the first start over it keeps its own;
  layout 28 keeps when an offer was made and whether its join asked a new authentication (ADR 0117, the amendment of
  2026-12-27), and the proof for an offer of an earlier file is held to its age alone;
  layout 29 keeps how an address names the person of a member and the secret such names are made under (ADR 0116, the
  amendment of 2026-12-28), and the first start over an earlier file whose server proves persons ends every member;
  layout 30 keeps blobs by their chunks with the grants that hold them (ADR 0153, D2 to D4), and an earlier file holds
  none; layout 31 keeps the result of each invocation that made a blob (ADR 0153), and an earlier file holds none.
  A file of a layout this build does not know, or one that holds tables the store did not make, is refused. A later
  build that changes the layout makes a rollback to an earlier build refuse the file: a build before layout 31 refuses
  a file this one opened.
- **The tables of a session** (ADR 0249, D3, D4 and D6). A session may keep a table, a `map` or a `set` its document
  declares, by its rows beside its state, so that a write costs what it moved and not what the session holds. What a
  write moves (`Write::tables`), the rows removed and the rows put, or the table whole, is kept by the transaction that
  writes the session's state and what it says beside it, so either all of it is durable or none; a write refused for its
  version or its lease moves no row, and the write that removes the session removes every row of it. A row is an entry of
  the table: its key, its place in the table's order and its value, each of the first and the last as bytes the store
  reads nothing of. `SessionStore::load` reads the state and every row in one read transaction, so what a restore is
  given is one version.
- **A table too large for one transaction** (ADR 0249, D10). Every other write waits for one, at most 5 s. So a write
  moves at most `tables::IN_ONE_WRITE`, 16,384 rows and 4 MiB of them, and a table that moves more is given whole and
  put in the store beforehand, `tables::PIECE`, 4,096 rows and 1 MiB, to a transaction: the first write by rows of a
  large session, and a change that moves that much. Section 3.1 says how long it takes.
  - The callers of that session wait until it is written, and the others for one piece. Its lease is renewed meanwhile.
    A run that lost it, a store that is away and a stop whose deadline passes end it, and leave the session as it was;
    the next save begins again. A file that has no room left does too: the caller is answered as for a store that is
    away, the log says that the database or disk is full, and the rows staged so far are let go of.
  - The file holds the rows the session had before beside the new ones, and those of a write that ended early, until
    they are let go of (`Pool::let_rows_go`). A generated server deletes a piece in each tenth of a second. Give the
    disk room for two copies of the largest session, and for the log beside the file as long. SQLite uses the room again
    and does not give it back to the file system.
  - The commit of a piece does not wait for the disk; the write that names the rows does, and makes every piece before
    it durable. No other write is made so.
- **The outboxes** (ADR 0109, D10). Under `receipt: durable` what a session sends a client is appended to the
  client's outbox by the same transaction that writes the session's checkpoint (`SessionStore::write`), so either
  both are durable or neither; an acknowledgement deletes what it covers, and an expiry what is older than
  `retain_ms`, writing in the same transaction a note for the session that sent it and making that session due at
  once, so it is told at its next run. Under the sealed store every envelope is a record sealed for the entry of its
  client's name, the client's name and the sending session's key inside it.
- **The queues** (ADR 0182, D2, D3 and D6). What a session sends a machine bound to it over the store
  (`transport: store`) is appended to the queue of the two machines by the same transaction that writes the session's
  checkpoint (`Write::queue`), at a position the store gives, with the sending session's key and the receiving key
  beside it, so either both are durable or neither, and a write the lease's fence refuses appends nothing. The receiving
  pool reads the queue by position and keeps its reader's mark in the store (`QueueStore::keep_queue_read`), which
  deletes every row at or below it in the same transaction: a queue holds only what is not yet taken in, and its depth
  is a count of rows (`QueueStore::queue_depth`, which a sending process counts its window by). A queue's last position
  given is kept in its head, which no deletion moves, so no position is given twice. The store's identity, sixteen
  random bytes drawn from SQLite's random source, is written once by the transaction that lays out layout 16 and moved
  by no write; a pool bound over the store is refused a handle of another store (`PoolConfigError::StoreNotJoined`).
  Under the sealed store a row's keys are kept as their entries, and its envelope is a record of the sending key, the
  receiving key and the envelope, bound to the queue's two machines and the position.
- **Sealed at rest** (ADR 0109, D8; `docs/SCE_SEALED_RECORD.md`). SCE_MESH.md section 10.11 asks the host to store a
  checkpoint encrypted at rest, since the saved state in it holds the document's values in the clear. The program
  opens the store sealed: `Sealed::new(SqliteStore::open(path)?, keys)`, where `keys` is
  `SealingKeys::from_keyring(&keyring, now_ms, &mut SystemRandom)` over a key ring on the same file
  (`Keyring::new(Box::new(SqliteStore::open(path)?), Box::new(kek))`, `kek` the key-encryption key of section 3.2).
  Every value the sealed store writes is a record of XChaCha20-Poly1305 under a sealing key, bound to its store and
  its row, and every key (a session's key, a client's name, a key's id, a token's digest) is kept as its **entry**,
  the HMAC-SHA-256 of the key under the store's index key. The sealed store is the one handed to `Pool::new`, to the
  server's authenticator and to the host (`ReferenceHost::with_kv_store`, `set_credentials`, `set_audit_store`, and
  its key ring's store): it is a `SessionStore`, a `CredentialStore`, a `KeyStore`, a `KvStore`, an `AuditStore`,
  a `JournalStore`, a `QueueStore`, a `MembershipStore` and a `PublishingStore`, as the file is, so one `Arc` of it serves the pool, the authenticator and each store the host
  takes by `Arc`, and the key ring, which owns its store, takes a handle of its own (section 3.2). A store opened
  without the sealing keys reads every row as a record it cannot open; a record moved to another row, changed by a byte, or read under
  another key is refused (`Failure`), and the pool answers that session's requests as it answers a store that
  failed.
- **What the file shows.** Every value is a record, and every key an entry; in the clear are what the store compares
  or sets: a session's machine, version, earliest due and lease (owner, fence, expiry), a token's revocation, a key's
  use, algorithm, creation and state, an outbox's incarnation and numbers, a value's version, the audit log's
  sequences, moments and chain, the journal's positions and recorded moments, and the names, versions and generations of
  the values the sessions publish (the table below). The index key
  (`index:sealed`), the sealing keys (`sealing:<hex>`) and the digest key of each (`digest:<hex>`) are rows of the
  `keys` table wrapped under the key-encryption key, the one thing the sealed store keeps as it is given.
- **Rotation.** `SealingKeys::rotate(&keyring, now_ms, &mut SystemRandom)` makes a new sealing key with its digest key
  and retires the ones before, which still open and count what was sealed under them. Give each process the keys read again (`Sealed::set_keys`, or a restart),
  then run the re-seal passes: `Sealed::reseal_sessions(owner, lease_ttl_ms, now_ms)`, which takes each session's lease
  under the name `owner` and writes it again from the version it read, with the rows of its tables a page at a time,
  leaving one another process holds;
  `Sealed::reseal_credentials()`; `Sealed::reseal_values()`, the key-value feature's; `Sealed::reseal_outboxes()`, every
  durable client's outbox and every expiry's note; `Sealed::reseal_audit()`, every audit row's entry and every
  checkpoint's signature, each row's sequence, moment and chain kept, so a reader verifies the stream as before;
  `Sealed::reseal_journal()`, every journal entry's data, its position and its moments kept, so no answer changes;
  `Sealed::reseal_queues()`, every envelope a store binding's queue holds (ADR 0182), its position, its moment and its
  keys' entries kept; `Sealed::reseal_changelogs()`, every row and every removal's marker of the values the sessions of
  this handle's machine publish, so it is run for each machine, versions kept, so no subscriber is owed anything for it;
  `Sealed::reseal_subscriptions()`, every member's subscription; `Sealed::reseal_requests()` and
  `Sealed::reseal_results()`, what the outbound exchanges and the invocations that made a blob keep under their identities; `Sealed::reseal_blobs()`, every blob's row, every chunk of
  a blob or an upload, one in memory at a time, and every grant; and `Sealed::reseal_keys()`, never beside a rotation of the key-encryption key. Each writes a row
  again by the store's replacement from the bytes it read, so a row another process changed or deleted in between is
  left, not overwritten. Each answers `Resealed`: rows written again (`resealed`), rows `left` (run the pass again
  later), rows `refused` (they do not open: changed on the medium, or sealed under a key the process was not given).
  Once every pass answers no row left and none refused, the retired key opens nothing the store holds and may be
  destroyed with its digest key; a backup carries the keys its own rows were sealed under (section 8). Each record names the key that sealed
  it in the clear, after its magic (`docs/SCE_SEALED_RECORD.md` section 1), so a read confirms it:
  `SELECT count(*) FROM audit_rows WHERE CAST(substr(entry, 14, 40) AS TEXT) = '<the retired id>'`, and the same of
  `sessions.state`, `session_rows.value`, `outbox_entries.envelope`, `outbox_notes.envelope`, `audit_checkpoints.signature`,
  `journal_entries.data` and the other sealed columns of the table below. The index key is never rotated.
- **What sealing does not give.** Freshness against someone who can write the medium: a row replaced by an earlier
  sealing of the same row opens, and a token's revocation, kept in the clear, can be set back by hand. The lease's
  fence and the version stop a process that is wrong, not a medium written by hand; keep the file where only the
  server's account writes it. The rows of a session's tables are bound to its record (ADR 0249, D7): one put back, taken
  out or moved from elsewhere makes the session refused, not wrong. What still opens is a session put back whole, its
  record with every row, as it was at one earlier version.

The tables, by the layout that added them (the `LAYOUT_` constants of `sqlite.rs`), and what each column holds under
a sealed store (`docs/SCE_SEALED_RECORD.md` section 3). An entry is the keyed digest of a key, a record a sealed
value; a column the last column does not name is kept in the clear, since the store compares or sets it.

| Layout | Tables | Under a sealed store |
|---|---|---|
| 1, the sessions (ADR 0107) | `sessions` (`session`, `state`, `version`, `earliest_due`); `leases` (`session`, `owner`, `fence`, `expires_ms`); `numbers`, the one counter versions and fences are drawn from | `session` an entry, `state` a record |
| 2, the key ring (`KeyStore`, docs/SCE_HOST_FEATURES.md section 13) | `keys` (`id`, `key_use`, `algorithm`, `wrapped`, `label`, `created_ms`, `state`), each key's material wrapped under a key-encryption key the file never holds; `key_generations` (`generation`, `key`), which key each generation made; `key_naming`, the wrapped naming key of derived keys | `id`, `generation` and `key` entries, `wrapped` and the naming key records, `label` empty; the sealed store's own keys (`index:sealed`, `sealing:<hex>`, `digest:<hex>`) are kept as they are given, wrapped |
| 3 and 4, the credentials of section 5 (`CredentialStore`) | `credential_pins` (`name`, `digest`); `credential_tokens` (`digest`, `name`, `issued_ms`, `expires_ms`, `revoked`, and from layout 4 `sealed`); each digest the SHA-256 of a secret the file never holds | `name` an entry, a pin's `digest` and a token's `sealed` records; a token's `digest` the keyed digest of its digest, its moments 0 |
| 5, the outboxes of section 2.3 | `outbox_heads` (`client`, `incarnation`, `next`, `touched_ms`); `outbox_entries` (`client`, `number`, `at_ms`, `sender`, `envelope`); `outbox_notes` (`id`, `session`, `client`, `number`, `at_ms`, `envelope`), an expiry's note for the session that sent the entry | `client`, `sender` and a note's `session` entries, `envelope` a record |
| 6, the key-value feature (`KvStore`, docs/SCE_HOST_FEATURES.md section 3) | `kv_values` (`key`, `value`, `version`); `kv_numbers`, the feature's own counter of versions; `kv_first_results` (`session`, `invoke`, `start`, `outcome`, `version`), the first result of each put-if by its invocation's identity, deleted with the session that started it | `key`, and a first result's `session` and `invoke`, entries; `value` a record |
| 7, the audit log (`AuditStore`, docs/SCE_HOST_FEATURES.md section 15, docs/SCE_AUDIT_LOG.md) | `audit_heads` (`stream`, `sequence`, `chain`), each stream's last row, which retention leaves; `audit_rows` (`stream`, `sequence`, `at_ms`, `entry`, `chain`), never updated and deleted only with their segment; `audit_checkpoints` (`stream`, `sequence`, `chain`, `signature`); `audit_identities` (`session`, `invoke`, `start`, `sequence`), the sequence each append's identity was appended at, deleted with its session | `stream`, and an identity's `session` and `invoke`, entries; a row's `entry` and a checkpoint's `signature` records; the chain is kept as it is, so the log is verified without the sealing keys |
| 8, the event journal (`JournalStore`, ADR 0114) | `journal_head` (`issued`, `recorded_ms`), the last position given and the last moment recorded; `journal_entries` (`position`, `recorded_ms`, `name`, `key`, `origin`, `schema`, `revision`, `valid_ms`, `holds_ms`, `data`), a session's entry under its machine's `name` and its `key`, an observed stream's under its `name` and the other system's `origin`; `holds_ms` the valid time, or the recorded moment where there is none; an observed entry's valid time is its source's time of change, read from the field its schema marks `sce:valid-time="from"` where the stream is pulled, which every schema of one marks, and given by the adapter where it is pushed (ADR 0243, D4); never deleted | `name`, `key` and `origin` entries, `data` a record; `schema` empty, `revision` 0, `valid_ms` null and `holds_ms` the recorded moment |
| 12, a session by its machine and its key, and the journal's readers (ADR 0114, D2 and D4) | `sessions` and `leases` keyed by `machine` and `session`, the rows of an earlier file under the empty `machine`; `outbox_notes` and `outbox_entries` gain `machine`, that of the session a note is for or an entry was sent by; `journal_readers` (`reader`, `position`), how far each reader of the journal has taken in every entry it reads, which only rises | `machine` kept as the handle names it, and a session's record bound to it (`docs/SCE_SEALED_RECORD.md` section 3); a reader's `reader` an entry |
| 13, who a fact of the journal was said for (ADR 0116, D7) | `journal_entries` gains `actor_instance`, `actor_issuer`, `actor_subject`, `actor_proved_ms` and `actor_method`: the instance whose event the run that said the fact took in and the person its incarnation acted for, all five or none; none for an observed entry and for an entry of an earlier file | all five null: who a fact was said for is inside the entry's `data` record |
| 14, what a fact of the journal was decided having read (ADR 0116, D5) | `journal_reads` (`position`, `n`, `journal`, `through`): for the entry at `position`, the `n`th journal its session follows, in the order the write gave them, and the position of the last entry of it the session had taken in when its run said the fact; none for an observed entry and for an entry of an earlier file | no row: what a fact was decided having read is inside the entry's `data` record |
| 15, the changelogs of the values a session publishes (ADR 0152, D2) | `value_logs` (`log`, `machine`, `session`, `value`, `viewer`, `generation`, `floor`, `changed`, `dropped_early`), a changelog's head by its session, its value and its viewer; `value_rows` (`log`, `key`, `version`, `bytes`, `removed_ms`), a key of a changelog, its bytes or, for a removal's marker, none and the moment of the removal; until layout 30 `value_blobs`, which no build wrote a row of; none for an earlier file | `session` and `viewer` entries, an empty `viewer` as it is; `key` and `bytes` keyed digests of the changelog's names with the key, and with the key and the bytes, by which the store finds a row and tells one that did not change; `machine`, `value` and the rest in the clear; the key, the bytes and the addresses themselves are in the records of layout 25 |
| 16, the queues of store bindings and the store's identity (ADR 0182, D1 to D3, D6) | `store_identity` (`id`, `identity`): sixteen random bytes in hexadecimal, drawn by the transaction that makes the layout and moved by no write; `queue_heads` (`sender`, `receiver`, `issued`, `mark`), a queue's last position given and the position through which its receiving machine took its rows in; `queue_rows` (`sender`, `receiver`, `position`, `sending_key`, `key`, `at_ms`, `envelope`), a row not yet taken in, deleted when the mark passes it; none for an earlier file | `sending_key` and `key` are entries; `envelope` is a record of the sending key, the receiving key and the envelope (`STORE_QUEUE`), bound to the queue and the position; the machines' names and the identity are in the clear |
| 17, the subscriptions of members (ADR 0152, D3 and D8) | `subscriptions` (`incarnation`, `number`, `machine`, `session`, `value`, `viewer`), a live subscription by the incarnation that made it and the number it was given, naming the session, the value and the viewer; `subscription_heads` (`incarnation`, `highest`), the highest number an incarnation made, which outlives the subscriptions it counts; both deleted where the incarnation ends; none for an earlier file | `session` and `viewer` entries, an empty `viewer` as it is; the names themselves are in the record of layout 25 |
| 18, the version of an observed change (ADR 0243, D3) | `journal_entries` gains `version`, the version the source stated of an observed change, empty where it stated none, for a session's entry and for an entry of an earlier file; an observed entry is one per `name`, `origin` and `version` | `version` an entry, empty where the source stated none, and the version itself inside the entry's `data` record |
| 19, the incarnation of an invocation's identity (ADR 0150, D6) | `kv_first_results` and `audit_identities` keyed by `session`, `incarnation`, `invoke` and `start`: `incarnation` the 16 bytes of the session's root, empty for a session that holds none and for a row of an earlier file | `incarnation` in the clear, random bytes that name no one |
| 20, the request each outbound exchange keeps (ADR 0150, D6) | `exchange_requests` (`session`, `incarnation`, `invoke`, `start`, `request`, `kept_ms`), the request an invocation's first attempt was about to send and the moment of the host's clock it was kept at, under the invocation's identity; deleted by the write of the session that keeps the invocation's end, or removes the session; none for an earlier file | `session` and `invoke` entries, `request` a record bound to the identity; `incarnation`, `start` and `kept_ms` in the clear |
| 21, the credentials outbound exchanges present (ADR 0150, D5) | `outbound_credentials` (`name`, `secrets`, `expires_ms`, `claimed_until_ms`, `generation`), a credential's secrets by its name, when the access token they hold expires, until when a refresh of it is claimed, and the generation a conditional write is made over; none for an earlier file | `name` an entry, `secrets` a record bound to it; `expires_ms`, `claimed_until_ms` and `generation` in the clear, as a conditional write compares them |
| 22, the request a call made for the entry of a journal keeps (ADR 0243, D6) | `fact_requests` (`store`, `position`, `machine`, `seam`, `operation`, `request`, `kept_ms`), the request the first attempt of a follower's call for the entry at `position` was about to send and the moment of the host's clock it was kept at, by the store's identity, the entry, the follower's `machine` and the operation called; deleted by the write of the follower's session that takes a later entry of the journal, or removes the session; none for an earlier file | `request` a record bound to the identity; the identity and `kept_ms` in the clear, names the deployment gives and a position |
| 23, the credential an instance's name is held by (ADR 0113, D4) | `members` and `member_offers` gain `credential`: the thumbprint of the key, or the digest of the installation secret, the instance's join brought, kept for as long as the row is; null where the name is proved by something else, and in a row of an earlier file | `credential` an entry |
| 24, the tables a session keeps by their rows (ADR 0249, D6) | `session_tables` (`number`, `machine`, `session`, `name`, `standing`, `fence`), the number a table of a session is given by the write that puts it whole, never given again; `standing` 0 where the session finds the table by it, 1 while rows are staged under it and 2 once nobody has them and they are to be deleted, and `fence` that of the lease it was given under; `session_rows` (`number`, `key`, `place`, `value`), the rows of a table by its number, each an entry's key, its place in the table's order and its value; none for an earlier file | `session` and `key` entries, `value` a record; `machine`, a table's `name` and `place` in the clear; the rows are bound to the session's record (`docs/SCE_SEALED_RECORD.md` section 5) |
| 25, what seals a published value's row and a subscription (ADR 0109, D8) | `value_rows` gains `sealed_key` and `sealed`, what the write that keeps a row gives beside its key, which a removal's marker keeps, and beside its bytes, which end with them; `subscriptions` gains `sealed`, what the subscriber's write gives beside the names; empty in a store left clear and for a row of an earlier file | each a record: of the row's key, of its bytes and its blobs' addresses, and of a subscription's names, bound to the row or the subscription |
| 26, the proofs judged for an offer (ADR 0116, the amendment of 2026-12-27) | `member_offers` gains `judged`: how many proofs of a person were judged for the offer, counted before each is; 0 in a row of an earlier file | none: a number |
| 27, the values of the deployment that are settled (ADR 0116, the amendment of 2026-12-27) | `settled_values` (`name`, `value`), a value of the deployment the store holds every server to by the name it is settled under, and `settled_machines` (`name`, `machine`), each machine whose sessions are made under it, as its sessions and as its stream of the journal are kept | none: the deployment's own values, which name no person, and the names of its machines |
| 28, when an offer was made (ADR 0117, the amendment of 2026-12-27) | `member_offers` gains `offered_ms`, the moment of the host's clock the offer was made at, which the proof of a person is held to, and `fresh`, whether its join announced a proof of a new authentication; an offer of an earlier file has the latest moment there is, so that its proof is held to its age alone, and no `fresh` | none: a moment and a flag |
| 29, how an address names the person of a member (ADR 0116, the amendment of 2026-12-28) | `members` gains `person_tag`, the tag an address names the member's person by, made of the person under a secret the store holds, null where the member has none and in a row of an earlier file; `address_secret` (`secret`), that one secret, kept by the first start of a server that proves persons, which ends every member the file held | `person_tag` in the clear, since nobody reads the person out of it without the secret; `secret` a record |
| 30, blobs (ADR 0153, D2 to D4) | `blobs` (`blob`, `address`, `size`, `chunks`, `grants`, `collecting`, `corrupt`, `chunk_bytes`, `root`, `sealed`), a blob by its number, found by its `address`, the SHA-256 of its bytes, while it is kept: the number its chunks are under, how many grants name it, whether the last one ended and the sweep has it, whether a reader found a chunk of it changed, and the Merkle root over its chunks' digests; `blob_uploads` (`upload`, `kind`, `holder`, `bound`, `until_ms`, `chunks`), an upload that is not finished, until the end of its lease, or what one left that was finished over another blob; `blob_chunks` (`chunks`, `n`, `last`, `digest`, `bytes`), at most 1 MiB of a blob or an upload a row; `blob_grants` (`kind`, `holder`, `handle`, `blob`, `until_ms`, the five `actor_` columns of layout 13, `sealed`), who holds a blob, by what handle, until when and for whom; what the store keeps under numbers of its own, an entry of the journal (`kind` 3), an envelope of an outbox (6) or of a queue (7) and a row of a changelog (11), and an invocation (2), by its request and its result, holds each blob it names from the write that keeps it to the one that deletes it, its `handle` the address in hexadecimal; `value_blobs` ends; none for an earlier file | `blobs.address` and the `holder` and `handle` of `blob_uploads` and `blob_grants` entries, but for the five kinds the store names itself: their `holder` is made of what the store numbers them by, its names entries where the rest of this table says so, their `handle` is the blob's entry and their `sealed` empty; `blobs.sealed`, which holds the address, the chunk length and the root, `blob_chunks.digest`, `blob_chunks.bytes` and `blob_grants.sealed`, which holds who the grant was given for, records |
| 31, the results of invocations that made a blob (ADR 0153) | `invocation_results` (`session`, `incarnation`, `invoke`, `start`, `result`), what an invocation completed with, under its identity, so that a repeat of it is answered with the blob the first start made; the blobs it and the invocation's request name are held by the invocation's grants in `blob_grants`; deleted, and the grants ended, by the write of the session that keeps the invocation's end, or removes the session; none for an earlier file | `session` and `invoke` entries, `result` a record bound to the identity; `incarnation` and `start` in the clear |

Every moment is milliseconds since the Unix epoch.

### 3.1 Group commit

ADR 0109, D15; SCE_MESH.md sections 10.11 and 22.8. With `synchronous=FULL` every commit waits for the disk, so a
pool that wrote one checkpoint at a time would take as many inputs a second as the disk takes syncs. The pool instead
hands each write to its committer (`Pool::committer`), which writes everything handed to it since its last commit in
one transaction and answers each write once that transaction is durable. A commit starts as soon as the one before it
ended, and its batch is what arrived meanwhile: under load a batch holds as many writes as arrived while the previous
one was synced, and alone a write is committed at once, so nothing waits that would not have waited anyway. A reply is
released, and a `200` answered, only after the commit that holds it, as before.

- **What fills a batch.** Sessions of different keys that run at once. The `https` server tells its host the exchanges
  of different clients at once and those of one client one at a time (`ServerHost::deliver`), so a host that runs
  each session it is handed on the calling thread, as the pool's hosts do, lets many clients' checkpoints share a
  commit. One client's inputs are one session's, and are committed one after another.
- **`sessions.commit_delay_us`** (default `0`, at most `100000`): how long a commit waits before it takes its batch,
  as PostgreSQL's `commit_delay`. Leave it at `0` unless a measurement below shows that batches stay small under the
  load the server carries and the disk's sync is what bounds it; every reply then waits that much longer.
- **What it does not change.** Each write's durability, its version and fence checks, and what a crash loses: a
  process killed before a commit ended has released nothing that commit held, and its clients send again.

**Measuring it.** The suite has a measurement that is not run by default:
`tests/server/tests/group_commit_throughput.rs`. Each client is a thread with a key of its own that sends requests to a
pool on the reference store, one after another; one client is the serial baseline. Run it on the machine and disk the
server will run on, with nothing else writing to that disk:

```sh
SCE_SERVER_SUITE_CLIENTS=1,4,16,64 SCE_SERVER_SUITE_REQUESTS=200 \
  cargo test --release -p sce-server-suite --test group_commit_throughput -- --ignored --nocapture
```

It prints, for each count of clients, the inputs, the transactions they cost, the inputs a transaction held and the
inputs taken in a second. Its scratch store is under the system's temporary directory, and not in memory as the stores
of the suite's scenarios are; point `TMPDIR` at the disk the store will live on. Record the result here, with the
machine, the file system and the date:

Measured 2026-11-20 on a build machine, not a server's: 32 cores (Intel Core i9-14900KF), the store on btrfs over a
SATA SSD (Samsung 870 EVO), with other builds running on the machine. The shape is what carries over: the commits
stay near what the disk syncs in the run's time while each commit holds more inputs as clients are added.

| Clients | Inputs | Transactions | Inputs per transaction | Inputs per second |
|---|---|---|---|---|
| 1 | 200 | 200 | 1.00 | 130 |
| 4 | 800 | 402 | 1.99 | 335 |
| 16 | 3200 | 411 | 7.79 | 992 |
| 64 | 12800 | 401 | 31.92 | 2539 |

**Measuring the renewal of leases** (ADR 0248, D3). A pool renews the leases that are due a thousand at a time. How long
such a transaction keeps a checkpoint waiting, and how many leases are renewed in a second, depends on the disk as well.
The suite has a program that says both:

```sh
cargo run --release -p sce-server-suite --bin measure_lease_renewals
```

It runs for some eight minutes and prints two tables, each for a store in memory and for one on the disk, which is the
system's temporary directory (`TMPDIR`) as above. The first is a pass over the leases of a pool that holds 1, 100 and
1,000 sessions, renewed each in a transaction of its own and all together. The second is of 100,000 leases, for 1 to
10,000 of them a transaction: what a transaction takes with nothing beside it, the leases renewed in a second, and what
a save waits, in the same process and in two others on the same file, against its first row, which renews none. Its
second row, `saves`, renews none either: the process saves without a pause, as one under load does, and the row says
what that leaves the others. Under the disk's rows it names the most leases whose transaction lasts no more than twice
as long as one of a single lease, which is what ADR 0248 chooses by. `--held`, `--together`, `--leases`, `--others`,
`--row-ms` and `--places` ask for other counts, and a wrong argument is answered with what each means.

Measured 2026-12-26 on a build machine, not a server's: the disk an NVMe SSD, one core for the run, with other builds
running on the machine. The longest waits on the disk are those builds' as much as the store's. A pass over the leases
of the sessions a pool holds, its median and its longest in milliseconds:

| Sessions | Memory, each by itself | Memory, together | Disk, each by itself | Disk, together |
|---|---|---|---|---|
| 1 | 0.085 / 1.9 | 0.078 / 0.5 | 5.8 / 18 | 6.2 / 65 |
| 100 | 2.1 / 5.6 | 0.32 / 3.1 | 701 / 1,050 | 6.7 / 44 |
| 1,000 | 23 / 81 | 2.5 / 27 | 6,653 / 7,207 | 10 / 431 |

100,000 leases renewed, beside two other processes that save sessions into the file without a pause. A transaction with
nothing beside it is its median and its longest, and a save its median, the 99th of a hundred and its longest, in
milliseconds. No save failed:

| Place | Leases a transaction | A transaction alone | Leases a second | A save in the same process | A save in another |
|---|---|---|---|---|---|
| memory | none | | | 0.16 / 3.1 / 8.8 | 0.16 / 3.6 / 17 |
| memory | none, `saves` | | | 0.03 / 1.3 / 20 | 1.2 / 8.3 / 24 |
| memory | 1 | 0.022 / 7.6 | 26,686 | 0.19 / 9.1 / 18 | 0.17 / 10 / 34 |
| memory | 100 | 0.24 / 28 | 126,405 | 1.7 / 14 / 34 | 1.3 / 14 / 41 |
| memory | 300 | 0.69 / 23 | 209,209 | 1.9 / 9.2 / 19 | 1.2 / 6.8 / 18 |
| memory | 1,000 | 2.2 / 24 | 210,678 | 4.1 / 17 / 37 | 2.3 / 16 / 40 |
| memory | 3,000 | 7.0 / 25 | 246,991 | 6.0 / 21 / 44 | 6.8 / 30 / 78 |
| memory | 10,000 | 24 / 94 | 350,198 | 21 / 40 / 72 | 23 / 72 / 100 |
| disk | none | | | 52 / 174 / 1,367 | 54 / 310 / 1,306 |
| disk | none, `saves` | | | 40 / 145 / 162 | 41 / 142 / 196 |
| disk | 1 | 7.3 / 183 | 16 | 50 / 178 / 501 | 27 / 154 / 432 |
| disk | 100 | 7.4 / 1,928 | 1,264 | 48 / 449 / 866 | 30 / 306 / 897 |
| disk | 300 | 12 / 1,521 | 3,947 | 58 / 277 / 627 | 32 / 180 / 582 |
| disk | 1,000 | 10 / 126 | 7,583 | 81 / 337 / 352 | 49 / 195 / 246 |
| disk | 3,000 | 15 / 628 | 31,826 | 83 / 172 / 900 | 31 / 139 / 847 |
| disk | 10,000 | 34 / 8,728 | 47,544 | 142 / 762 / 1,170 | 51 / 555 / 1,173 |

What carries over: a pass on a disk is its transactions, so a thousand sessions are renewed about as fast as one, and
the leases renewed in a second are what the others leave of the file. The table is the load a pool meets at worst, since
both other processes write all the time. With the file to itself a pool renews a thousand leases in some 10 ms. Section
6 says how many sessions that is, and how to choose the lease by it.

**Measuring the first write of a table by its rows** (ADR 0249, D10). A session that is given `tables: rows` writes its
tables whole once, those of more than 16,384 rows or 4 MiB in pieces, and its callers wait for all of it, those of the
others for one piece at most. How long either is depends on the tables and on the disk. The suite has a program that
says it:

```sh
cargo run --release -p sce-server-suite --bin measure_first_write_of_rows
```

It makes a directory of 16,384 accounts, 4,096 groups and 262,144 memberships, which are 319,488 rows, and prints a row
for a store in memory and for one on the disk, beside the program or in the directory `--at` names, each in the clear
and sealed. It refuses to begin where the file system has less room than its stores need. A row has the write of the
session kept whole, the first write by rows, the median of one piece of it and the longest, the longest write that names
the pieces, the longest a save of another session took beside it, how many of those saves failed and the longest one
took alone after it, the write of one more membership, the read of all of it, which a restore begins with, and how long
its rows take to delete once it is removed. `--pieces` gives other sizes of a piece, one after another, and
`--in-one-write` another bound of the write that names them; `--accounts`, `--groups`, `--memberships`, `--times` and
`--places` ask for other directories and places. A wrong argument is answered with what each means.

Measured 2026-12-27 on a build machine under other builds, so the lines are to be compared with each other and not with
those of another day. The directory above, 47.7 MB, in milliseconds: the median of three, but a piece is its median and
its longest, and a save the longest one there was. No save failed:

| Place | Store | Rows a piece | Kept whole | First write | A piece | A save beside | A save alone | Two rows | Read | Let go |
|---|---|---|---|---|---|---|---|---|---|---|
| memory | clear | 256 | 132 | 903 | 0.35 / 23 | 134 | 8.1 | 0.16 | 280 | 617 |
| memory | clear | 1,024 | 218 | 1,159 | 1.3 / 86 | 326 | 33 | 0.16 | 270 | 699 |
| memory | clear | 4,096 | 444 | 1,253 | 6.4 / 87 | 191 | 13 | 0.18 | 269 | 615 |
| memory | sealed | 256 | 287 | 1,983 | 1.0 / 28 | 155 | 23 | 1.3 | 1,687 | 626 |
| memory | sealed | 1,024 | 320 | 1,930 | 3.8 / 29 | 154 | 4.2 | 0.29 | 1,227 | 528 |
| memory | sealed | 4,096 | 327 | 2,023 | 17 / 39 | 127 | 16 | 0.29 | 1,295 | 602 |
| disk | clear | 256 | 374 | 4,335 | 0.44 / 1,753 | 1,797 | 459 | 154 | 164 | 2,030 |
| disk | clear | 1,024 | 287 | 3,725 | 2.1 / 3,835 | 3,894 | 609 | 724 | 198 | 1,691 |
| disk | clear | 4,096 | 403 | 4,055 | 21 / 2,563 | 2,559 | 2,185 | 7.9 | 237 | 2,727 |
| disk | sealed | 256 | 1,027 | 9,991 | 1.3 / 494 | 506 | 3,623 | 8.5 | 1,327 | 2,295 |
| disk | sealed | 1,024 | 1,097 | 6,243 | 12 / 136 | 756 | 1,627 | 9.5 | 1,193 | 2,624 |
| disk | sealed | 4,096 | 1,001 | 4,467 | 26 / 1,267 | 1,097 | 264 | 13 | 1,228 | 1,859 |

What carries over, and what follows for a server:

- **The callers of the session that is written wait for all of the first write**: some 1 to 2 s in memory, and 4 to 10 s
  on this disk. It is once for each session, at its next write after the deployment is given the key, and again for a
  change that moves more than one write may. Give a deployment the key at an hour that bears it.
- **The order of the rows is what it depends on.** They are put in the order the store finds them by. In the order of
  the map the same directory took 14 to 51 s on this disk, under other builds of that hour, and 2 to 65 s to let go of.
- **The callers of the others wait for one piece or for the write that names them**, 0.13 to 0.33 s in memory. On the
  disk the longest wait was 0.5 to 3.9 s, and it is the disk's: a save with nothing written beside it took up to 3.6 s
  there, and of the pieces, whose median is some milliseconds, the longest took seconds: by the code one whose commit
  found a thousand pages in the log, wrote them back to the file and synced both. The write that finds them does so
  since, before its own (ADR 0248, D8), and the others wait for it as they did for the commit. The store bounds how long
  a save waits for its turn, 5 s, and fails it then. It does not bound a sync, and nothing does. A disk whose syncs take
  seconds is too slow for a server, with or without tables.
- **A piece is 4,096 rows and 1 MiB.** Its size makes no difference that stands out from that of the disk's load, and a
  larger one is let go of sooner. Its median is short beside the period leases are renewed in, which is looked at
  between two pieces.
- **One write moves 16,384 rows and 4 MiB at most.** Before there were pieces the same directory was written in one
  transaction, on another machine under other builds: 7.4 s, and 17.1 s sealed, and 3 and 8 saves beside it failed. By
  the row that is 0.4 s and 0.9 s for 16,384, less than a fifth of the 5 s a save waits. The write that names the pieces
  took 0.7 s here at the longest.
- **The disk holds two copies** of such a session until the rows it had are let go of, and beside them a log. A server
  deletes a piece in each tenth of a second at the fastest, so this directory's are gone after some 8 s.
- **A restore of a sealed session reads its rows in some 1.2 to 1.7 s**, against 0.2 to 0.3 s in the clear: every row is
  opened and counted. A session that is evicted pays it at its next input, so give one of this size an `idle_ms` that
  keeps it in memory.
- **A session kept whole holds the store for as long as it takes to write all of it, at every save**: this one 0.3 to
  0.4 s and 1.0 to 1.1 s sealed here, and 3.5 s and 5.7 s on the other machine, where a save of another session that
  waited for it could fail. By the slower of the two, a session of up to some 13 MB in the clear and 8 MB sealed stays
  under a fifth of the 5 s. Give a machine whose session grows past that `tables: rows`.

### 3.2 The key ring and its key-encryption key

ADR 0109, D7 and D8; docs/SCE_HOST_FEATURES.md section 13. Every key a server keeps in its store is a row of the
`keys` table, its material wrapped under a **key-encryption key** the store never holds: the keys a machine generated
(`generated:<hex>`) and derived (`derived:<hex>`), the key tokens are issued under (`issuing:credentials`, section 5),
the audit log's signing and pseudonymisation keys (`audit:sign`, `audit:pseudonym`), the key the handles of blobs are
made under (`handle:blobs`, ADR 0153 D3), and a sealed store's index key
and sealing keys (`index:sealed`, `sealing:<hex>`) with the digest key of each (`digest:<hex>`, section 3). A `Keyring` (`sce_rust_crypto::keyring`) reads and
writes them through a `KeyStore` and the `KeyWrap` port.

- **The key-encryption key.** 32 bytes the program supplies; a generated one reads them from the file or the variable
  its configuration names (section 2.7), and the file must be its owner's alone. The reference adapter,
  `KeyEncryptionKey` of `sce_rust_crypto::wrap`, reads them from a file the operator names (`KeyEncryptionKey::from_file(path)`: the 32
  bytes, or their 64 hexadecimal digits) or from an environment variable (`KeyEncryptionKey::from_variable(name)`:
  the 64 digits), and wraps each key with XChaCha20-Poly1305 under a 192-bit random nonce, bound to the key's id and
  use, so a row's material moved to another row does not unwrap. It is never printed. A key management service
  serves the same port by implementing `KeyWrap`.
- **Two rings on one file.** The sealed store's keys are read from a ring over the file itself (section 3,
  `SealingKeys::from_keyring`), and the host's from a ring over the sealed store, given with
  `ReferenceHost::set_keyring(Keyring::new(Box::new(Sealed::new(SqliteStore::open(path)?, keys.clone())),
  Box::new(kek)))`, so its keys' ids and labels are entries and records like every other row. Each ring takes the
  key-encryption key read for it.
- **Without a store.** A host given no key ring keeps one in memory (`Keyring::in_memory`) under a key-encryption key
  drawn for the process: its keys, its issuing key and its audit keys are gone when the process stops (section 4).
- **Rotating the key-encryption key.** `Keyring::rewrap_all(Box::new(new_kek))` on the ring over the sealed store,
  which holds the sealed store's own keys as they are given and opens every other row, wraps every key and the naming
  key under the new one, each in a write of its own, leaving a key that already unwraps under it; a rotation that
  stopped part of the way is finished by running it again with the same two keys. A ring over the bare file reads
  the host's keys as records it cannot unwrap and stops at the first. Run it with every other process of the store
  stopped and no re-seal pass running, then give each process the new key. A backup wrapped under the old key needs
  the old key to restore (section 8).
- **Retiring a key.** A machine retires the keys it generated (`sce-host-key-retire`); the operator retires the
  issuing key or an audit key with `Keyring::retire(id)` on the host's ring, after which it makes nothing new and
  still verifies and opens what it made (`key_retired`, docs/SCE_HOST_FEATURES.md sections 13 to 15). No call destroys
  a key: destroying one is the operator's, once nothing in the store or its backups was made under it.

## 4. What a restart does

A session is kept as its last durable checkpoint: its machine's saved state and its endpoint's state (the duplicate
window, the replies a duplicate request is answered with, what waits for a link or out a backoff), written with its
earliest due in one transaction (SCE_MESH.md sections 10.11 and 14.4). Nothing a session sends, a reply included,
leaves before the checkpoint that holds it is durable. So, when the process stops, whether it was told to or not:

- **Nothing is loaded at start.** A session is loaded at its next request, or when its earliest wait comes due
  (`Pool::due`, woken by `Pool::next_wake_ms`). The one session of a machine with `key_from: none` is started there when
  the store holds none. A delayed `<send>` that came due while the process was down is delivered once, after the load,
  and a restored machine arms a send already due as due now (SCE_MESH.md section 10.11, "Timers of sessions that are
  not loaded"). A session whose call of a seam that waits ran when the process ended is due at once: the first look
  loads it, and the call is made again under the identity it had (ADR 0243, D1).
- **`RESTORED` or not.** A session that was dropped as idle, or saved by an orderly stop (below), was saved as a
  clean checkpoint, and its restore raises nothing. A session that was in memory when the process stopped without
  one restores from a checkpoint that is not clean, and its machine receives SCE_MESH.md section 16.7 row 17
  (`restored`) once per peer source it holds state for whose envelopes may have been taken in after the checkpoint
  and lost with neither side told. A client over `https` is no such source: its exchange is answered `200` only once a
  durable checkpoint holds what it carried, so the client knows of what was lost (ADR 0107, D5); and neither is
  another pool of the store (ADR 0182, D3). A server of those two bindings alone, as a generated one is, receives no
  `restored`.
- **Repeated requests get the first answer.** A request the client's core sends again (under the binding's retry
  policy, after a transport failure) is answered from the reply cache the checkpoint holds (ADR 0107, D4), across the
  restart.
- **A durable client's mailbox outlives the process** (ADR 0109, D10). Under `receipt: durable` the mailbox is the
  client's outbox in the store, so the restarted server answers the client's next exchange with what it held, in the
  same incarnation and numbering, and the client acknowledges on where it stopped; nothing it was sent is lost, and a
  copy it took in before is dropped by its duplicate window. Give the server the pool's outboxes before it serves
  (`server.keep_outboxes(Arc::clone(pool.outboxes().expect("a durable binding")))`).
- **Other mailboxes start empty.** Under `receipt: transport` a mailbox draws a new incarnation when its entry is made
  and numbers from 1 again (SCE_MESH.md section 22.3); a client learns it from `Sce-Mesh-Epoch` and starts its
  acknowledgement over. What waited in such a mailbox at the stop is lost with the process: a `<send>` to the client
  among it is not delivered, and a request whose reply was among it ends at its deadline (SCE_MESH.md section 9.5).
- **Leases.** A process that starts again under the same `owner` takes each key's lease at once, with a new fence that
  refuses its previous life's writes (`SessionStore::acquire`). A process under another name waits for the old leases to
  run out, `lease_ttl_ms` after their last renewal; until then a request for such a key is carried again by its client,
  or answered `RpcStatus::Unavailable` on a binding that acknowledges nothing (section 6).
- **What the host kept in memory is gone.** A host given no store keeps each of its own in memory: pins and tokens in
  `MemoryCredentials` (section 5), the key-value store of `ReferenceHost::new` with its first results of a put-if,
  the key ring of `Keyring::in_memory` (section 3.2), so a `generated:` or `derived:` id a restored session holds
  names no key, and the audit log. The COSE keys the host is configured with (`ReferenceHost::set_cose_keys`) are the
  program's to give again. A host given the sealed store of section 3 for each keeps all of it.

### 4.1 Stopping in order

An orderly stop leaves only clean checkpoints, so the next start raises no `restored` and has nothing to recover (ADR
0109, D10; ADR 0248, D6; SCE_MESH.md sections 14.4 and 22.4). It is two calls, the server's first:
`HttpsServer::stop(within)` accepts no connection more, answers every new exchange `503` with `Retry-After` (the
clients send again to whatever serves next), answers every held exchange at once with what its mailbox holds, and waits
for the exchanges in flight to end; `Pool::stop(deadline)` admits nothing more, runs what each session's inbox holds,
saves every session as a clean checkpoint, and releases its lease. A session another thread runs is saved once its run
ended, and holds up no other.

`Pool::stop` reads its deadline before each run and before each transaction of saves, which holds up to 250 sessions
and is followed by one that releases their leases. Past the deadline it finishes what the store was asked for, and
saves nothing more. `N` sessions take `N / 125` commits, beside the time to write them: with a commit of 15 ms and 0.1
ms a session, 10,000 sessions take some 2 s. A store that is away (section 3) ends the stop's runs after one wait, and
its saves after one more. It answers a report: `saved`, and `not_saved` with the reason of each (the deadline passed, a
run still going, the store away or the checkpoint refused, a lease lost); a session not saved restores as after a
crash, so report them. The sessions the deadline or the store cut off share one reason: count them by it.

A generated server does both at `SIGTERM` or an interrupt, within the `stop_within_ms` its deployment declares: its
addresses have half of it to end what is in flight, and the pools have what is left to save their sessions. It writes
how many sessions it saved, and how many it could not for each reason, never a key, and exits with 0.

In a program written by hand, catching the signal is the program's. On Unix a service manager sends `SIGTERM` and waits
before `SIGKILL` (systemd's `TimeoutStopSec=`, 90 s by default; Kubernetes' `terminationGracePeriodSeconds`, 30 s):
give the two calls together, or `stop_within_ms`, less than that. With tokio's `signal` feature:

```rust
let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
tokio::select! {
    _ = terminate.recv() => {}
    _ = tokio::signal::ctrl_c() => {}
}
let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
server.stop(std::time::Duration::from_secs(5)).await;
let report = tokio::task::spawn_blocking({
    let pool = Arc::clone(&pool);
    move || pool.stop(deadline)
})
.await?;
let mut not_saved = std::collections::BTreeMap::new();
for (_, reason) in &report.not_saved {
    *not_saved.entry(reason).or_insert(0) += 1;
}
for (reason, sessions) in not_saved {
    eprintln!("{sessions} sessions not saved: {reason}");
}
```

`Pool::stop` blocks on the store, so it runs on a thread of its own (here tokio's blocking pool), not on a runtime's
worker. A process killed before it ends, or a session the report names as not saved, restores as section 4 says.

A host that keeps an audit log signs the head of every stream it keeps once the pool has stopped,
`ReferenceHost::audit_stop(now_ms)`, so that a cut of the rows written after the last periodic checkpoint is seen by
a reader (docs/SCE_HOST_FEATURES.md section 15). From the moment the server's stop begins,
`server.health().and(pool.health()).ready()` is false, so a load balancer that reads it sends the process nothing
more (section 10.4).

### 4.2 Upgrading in place

ADR 0109, D11; SCE Accepted Subset §2.15, "A declared migration". A server is upgraded by stopping it in order
(section 4.1) and starting the next build on the same store; each session is migrated when it is loaded, at its next
request or due, and saved under its new shape at its next checkpoint. A server that serves its generated machine
through `sce_rust_mesh::served` (section 1) restores each session through the migration by that adapter; the server
suite holds the whole move under load, a SIGKILL partway through it and a rollback the old build refuses
(`tests/server/tests/a_server_upgraded_in_place_under_load_loses_nothing.rs`; ADR 0112).

- **What decides whether a session restores.** A saved state names the shape of the document that saved it: its
  states with their kinds and parents, its histories, invocations and variables with their types and bounds. A
  change of a guard, an action, an initial value or a comment leaves the shape, and a session restores as it is. A
  state, history, invocation or variable renamed, re-typed, re-parented or re-bounded changes it, and a session saved
  before the change restores only through a migration the new document declares.
- **What a release commits.** `sce-codegen shape <document> -o shapes/<version>.shape` writes the shape of each
  version released; the next version declares each step from one released shape to the next, `<sce:migration
  from="shapes/2.shape" to="shapes/3.shape">` with its renames, mapped states, dropped and added variables,
  conversions and dropped invocations. The build refuses a chain that is broken, a step that is not total, and a type
  carried with no widening or conversion (`validation/migration-*`), so a build that generates is one that migrates
  every state a released version saved.
- **What is refused.** A session whose saved shape no step starts from is not restored: each request for its key is
  `PoolError::NotBuilt` and answered `RpcStatus::InternalError` (section 9), and its checkpoint is left as it is for
  a build that reads it. The old build refuses a state the new one saved, by its shape, so the old and the new build
  never serve one store at once, and a rollback after a session was saved under the new shape needs a migration
  back, which the old build does not have. A change of the store's layout (section 3) is a second reason a rollback
  is refused.
- **What is not migrated.** The Mesh endpoint's sections of a checkpoint, keyed by the deployment's machine names,
  which a migration does not rename: keep the names of deploy.yaml's machines across an upgrade. A state of another
  product-line configuration (ADR 0057 §7). A deployment value (section 2.4), which no checkpoint holds.
- **A moved bound is a change of shape.** A build that moves a named bound (`--limit`, section 11) moves the bound of
  every variable that names it: raising one is a widening, which a step from the old shape carries with no element;
  lowering one is refused unless the step drops or converts the variable.

## 5. Authentication and TLS on the server

Every binding names one of four authenticators (SCE_MESH.md section 22.5; `Authenticator` in `server.rs`). A generated
server makes each from its deployment and its configuration (section 1), with every credential on the session store's
file:

| `authenticator` | The client sends | The server's program gives | After a restart |
|---|---|---|---|
| `bearer` | `Authorization: Bearer <token>` | `Authenticator::stored_tokens(StoredTokens::new(store))` over the credential store its machine issues tokens into; or a `BearerCheck` of its own, `(client name, token)` to whether the token proves the name | with the store on the session store's file, every token as before |
| `install` | `Authorization: SCE-Install <secret>`, a 256-bit secret the client drew at its first run and keeps, in base64url | a `PinStore`: the server pins a name to the SHA-256 of the first secret it answers `200` and refuses any other with `401` | with the store on the session store's file, every pin as before; with `MemoryCredentials`, every pin is forgotten and the next secret a name brings is pinned |
| `mtls` | a TLS client certificate | client authorities to `server_tls`, and a `CertificateCheck`, `(client name, certificate DER)` to whether it names the client | as before |
| `key` | no `Authorization`: every request signed by an Ed25519 key the client's host generated once, the key offered in `Sce-Mesh-Key` (SCE_MESH.md section 22.9) | `Authenticator::Key(KeyPins::first_use(store))`: the server pins a name to the key of its first exchange answered `200` and refuses another key with `401`; or `KeyPins::registered(store)`, which takes only a key the program pinned for the name (`PinStore::pin(name, &KeyPins::pin_of(&public_key))`) | with the store on the session store's file, every pinned key as before |

- **The credential store** (ADR 0109, D3). `SqliteStore`, opened on the session store's file (section 3), is a
  `CredentialStore`: the pins of `install` and the tokens of `bearer`, each kept as the SHA-256 of its secret, never
  the secret, in the file's layouts 3 and 4; under the sealed store of section 3 a name is kept as its entry and a pin
  or a token as a sealed record. The program opens the store once and hands the same `Arc` (of the sealed store) to
  the server's authenticator (`Authenticator::Install(store.clone())`, or `Authenticator::stored_tokens`) and to the
  reference host of its machine (`ReferenceHost::set_credentials`), so a token the machine issued is the one the
  server takes and a revocation the machine made is the one the server reads. `MemoryCredentials` keeps them in
  memory, for a test or a server whose names do not outlive it. A store that cannot be read answers the exchange
  `503` with `Retry-After`, as load shed, rather than `401`.
- **An instance of an open machine is pinned to nothing** (ADR 0113, D4, amended 2026-12-27). Under `install`, and under
  `key` on first use, what its join brought is kept in the rows of its offer and of its membership (layout 23), and ends
  with them, so nothing is left of a join that no exchange confirmed, nor of an instance that is gone. A device that
  lost its key or its secret joins under a name of its own making; to give it its old name before the membership ran
  out, an operator ends that one (`MembershipStore::end_revoked(Revocation::Instance(name))`).
- **Tokens.** A machine issues a token with `sce-host-credential-issue` (docs/SCE_HOST_FEATURES.md section 14): `sce1.`
  and 43 base64url digits, the keyed digest of the invocation's identity and the name under the key ring's issuing
  key, so the same invocation repeated after a restore issues the same token. The machine sends it to its client
  once; the store keeps its digest, the name, the moment it was issued and its expiry. `StoredTokens` takes a token
  for the name the path claims until its expiry, and not after it is revoked. The issuing key is a key of the key
  ring (`issuing:credentials`, docs/SCE_HOST_FEATURES.md section 13), wrapped under the key-encryption key in the
  same file: issuing needs that key, and checking does not, since a presented token is compared by its digest.
- **Revocation.** `sce-host-credential-revoke` revokes a name's tokens and removes its pin in one transaction. A
  revoked token stays in the store as revoked, so a repeat of the issue that made it answers it revoked. The
  operator removes a pin by hand with `PinStore::unpin(name)`: a client that lost its secret (reinstalled) is refused
  `401` until then. Expired and revoked tokens stay in the store; no call of the store removes them yet.
- **One comparison.** Every comparison of a secret or a digest (a pin, a token's name, a relay token's tag) is
  `sce_rust_crypto::equal::same_secret`, in time that does not depend on where the two differ. A `BearerCheck` of
  the program's own compares its secret with it too.
- **Message signatures** (ADR 0109, D9; SCE_MESH.md section 22.9). A binding that names `sign: <key_id>` has every
  `200` signed, over its status, its body's digest, its numbering and the request it answers, so that a client under
  `verify:` takes nothing an intermediary altered or replayed. The key is a `sign` key of the server's key ring
  (docs/SCE_HOST_FEATURES.md section 13, `sce-host-key-generate`): the program reads it once
  (`Keyring::key(id, Purpose::Sign)`), sets `ServerSettings::signer` to `ResponseSigner::new(id,
  KeyPair::from_seed(&seed))`, and hands its clients the public key (`sce-host-key-public`, a COSE_Key) to put in the
  trust set their `verify:` names, under the same id. `Listening::on` names the key the bindings on an address name
  (`Listening::sign`) and refuses an address whose bindings name two. To rotate, generate a new key, add its public key
  to the clients' trust set beside the old one, move `sign` to it, and retire the old key once every client holds the
  new one: a client chooses the key by the signature's `keyid`. A request of the `key` authenticator is held to
  `max_skew_ms` of the server's clock, so the server's clock is kept by NTP; a client whose clock is further off is
  refused `401` until it is set.
- **The pin of a key.** Under `key`, the pin is the key's COSE_Key, which names its algorithm, so the pins of
  `install` and `key` cannot be read for each other. A client whose key is lost (reinstalled) is refused until the
  operator removes its pin (`PinStore::unpin(name)`), as with `install`.
- **TLS.** `server_tls(chain, key, client_authorities, provider)` builds the server's TLS: `chain` each certificate
  in DER, the server's own first; `key` in DER as PKCS#8, PKCS#1 or SEC1; `client_authorities`, each DER, for `mtls`
  only; `provider` the cryptography it runs on. It offers HTTP/2 and HTTP/1.1 (ALPN) on rustls. With the default
  provider, `sce_rust_mesh::tls::default_provider()` (`aws-lc-rs`), it exchanges keys by X25519MLKEM768 with a
  client that offers it, by X25519 or a NIST curve with one that does not. A server held to another provider (a FIPS
  module, `ring`) takes `sce-rust-mesh` with `default-features = false`, so that no AWS-LC is compiled in, and
  passes its own here, to `HyperTransport::new(settings, provider)` and to
  `sce_rust_host_http::NetworkTransport::new(policy, settings, provider)` (docs/adr/0079, the second amendment of
  2026-12-18). `HttpsServer::serve(listener, None)` serves
  without TLS, which is for a loopback test; a client reaches `http://` only on a loopback host (section 2.1).

## 6. One active process and a standby

A store may be shared by two server processes; the lease and the fence keep their sessions apart (ADR 0107, D6 and
Open question 2). The deployment this supports is one active process with a standby.

- **Distinct owners.** Each process has an `owner` no other process serving the store uses (`PoolConfig::owner`).
  Two processes under one name take each other's leases in turn.
- **One machine for the reference store.** `SqliteStore` serves several connections, in one process or several, but
  only on a local file system (section 3), so an active process and its standby on `SqliteStore` run on one machine. A
  standby on another machine needs a `SessionStore` on a medium both reach; SCE does not provide one. The contract's
  conformance kit, `sce_rust_session_store::conformance`, is what such a store is held to.
- **Every exchange of a client reaches the process that holds its session.** A mailbox is in the memory of the process
  whose server keeps it (under `receipt: durable`, a cache of the client's outbox in the store, whose held exchanges
  and reservations are still that process's), and routing a key to the process that holds its lease is not built
  (ADR 0107, Open question 2; ADR 0109, D18, which builds it only on measured need). Send all traffic to the active
  process, and move it to the standby only once the active one is gone.
- **What two processes on one file may count on.** Neither keeps the other from the store, however much it writes: a
  write waits for the one the other process is making and for no second one, and then takes its own time (ADR 0248, D7).
  With more than two processes that all write without a pause, a write waits for as many others as there are in the
  mean, and no number bounds it. The disk is shared all the same: each commit waits for a sync, so two processes under
  load each have about half of the commits a second that one would have. A process of an earlier build takes no turns,
  and under load may still make a write of the other fail; so may another program that writes the file.
- **What the standby does meanwhile.** A request that reaches it for a key the active process leases is not taken in,
  and the key is left alone until that lease runs out (`PoolError::LeaseHeld`). Over `https` its exchange is answered
  `503`, and the client's binding makes it again until it is served or its deadline ends it: the client is told of no
  failure (ADR 0248, D5). On a binding that acknowledges nothing it is answered `RpcStatus::Unavailable`, which tells
  the client to try again. All else of the client's that an exchange carries beside such a request is served and
  answered, and carried again with it, which is why the traffic moves only once the active process is gone. A session
  that comes due is left to the process that leases it (`Pool::due`).
- **Takeover.** When the active process stops, its leases run out `lease_ttl_ms` after their last renewal, and the
  standby then takes each key at its next request or due; the session restores from its last durable checkpoint, as
  after a crash (section 4).
- **A process that comes back.** A process paused for longer than its lease (a stopped virtual machine, a long
  collection) still believes it holds its keys. Its next renewal is refused, and the pool drops the session without
  saving it and refuses what waits for it as the standby does above (`PoolError::LeaseLost`); a write it makes before it
  learns is refused by the store, because its fence is no longer the current one.
- **Choosing the lease.** `lease_ttl_ms` is how long keys stay unserved after the active process dies, and also the
  longest pause the process survives without losing its keys. `renew_every_ms` must be below it (section 1); a period
  of a third of the lease leaves room for two renewals that fail or come late before the lease runs out. They are kept
  only by a thread that waits for nothing else (section 1): one that also saves idle sessions renews late by what the
  store takes for them. A renewal that failed counts for nothing, and the lease still runs out `lease_ttl_ms` after
  the last one kept. A lease's expiry is read by the wall clock of the process that gives the moment, so processes that
  share a store keep their clocks synchronised, no further apart than a tenth of `lease_ttl_ms`; the fence, not the
  clock, decides whose writes land.
- **What is answered without a write.** A request that left its session as the store keeps it costs no write (ADR
  0238, step 8; SCE_MESH.md section 10.11): a look up on the `http_api` binding is the common one. Nothing asks the
  store then whether another process took the key, so the process answers so only within nine tenths of
  `lease_ttl_ms`, counted by its wall clock and by its monotonic clock from before it asked for the lease or its last
  renewal; past that it writes, and the fence decides. With a period of renewal of a third of the lease this is met as
  long as one renewal in two is answered. It holds while the clocks are as near as the bullet above asks. A wall clock
  that is set forward past the end of a lease on the standby lets it take the key early, and until its next write or
  renewal the process that held the key may answer such a request from what it remembers; nothing it writes lands.
- **How many sessions a lease holds.** A pass over the leases of a pool must take less than half of `lease_ttl_ms`, and
  less than `lease_ttl_ms - renew_every_ms`: 7.5 s for a lease of 15 s renewed every 5 s. A pool renews a thousand
  leases in a transaction (section 3), so what a pass takes is how fast the disk commits and who else writes the file
  (section 3.1, on the disk measured there):
  - with the file to itself, some 10 ms for a thousand sessions: a second for the 100,000 of `max_live`;
  - beside two processes that write without a pause, 7,600 to 12,300 sessions a second: count on 50,000 sessions in the
    7.5 s. A pool that holds more there has a longer lease, more than twice what its pass takes (30 s for 100,000
    sessions), or a lower `max_live`.

## 7. Clients: TLS and proxies

A client takes its platform's network policy (SCE_MESH.md section 22.6): it believes the authorities the operating
system believes, so a network that inspects TLS with its own authority is honoured where the client's machine trusts
that authority, and it reaches the server through the proxy the platform's settings name, tunnelling with `CONNECT`.
A server key pin is not a key of this version of the binding. Each failure is reported by its kind (`Connect`, `Tls`,
`Proxy`, `Timeout`, `Other`), which is the first thing to read when a client does not reach its server: `Tls` behind an
inspecting proxy is a machine that does not trust the proxy's authority, and `Proxy` a proxy that refused the tunnel.

| Adapter | Trust | Proxy | What the host may set |
|---|---|---|---|
| Rust `HyperTransport` (`backends/rust/mesh/src/https/adapter.rs`) | `rustls-platform-verifier`: the Windows certificate store, the Apple trust settings, the Android platform, the system's certificate bundle on another Unix | `HTTPS_PROXY`, `https_proxy`, `ALL_PROXY`, `NO_PROXY` everywhere, and the system's settings on macOS and Windows (`ProxyPolicy::System`, the default) | `extra_authorities` (refused on Android); `ProxyPolicy::Through(url)` or `Direct`; `client_identity` for `mtls`; the TLS provider, the second argument of `HyperTransport::new` (`tls::default_provider()` or the host's own) |
| C++ `CurlHttpsTransport` (`sce/include/mesh/transports/https/CurlHttpsTransport.h`) | the CA bundle the system's libcurl was built to read | libcurl's reading of `https_proxy`, `HTTPS_PROXY`, `no_proxy`, `NO_PROXY` | `ca_bundle` (PEM, instead of the distribution's); `client_certificate` and `client_key` (PEM) for `mtls` |
| C++ `WinHttpHttpsTransport` (`sce/include/mesh/transports/https/WinHttpHttpsTransport.h`) | the Windows certificate store | the current user's proxy configuration, with its automatic configuration script and WPAD | `proxy` (`host:port`, replacing the user's configuration); `client_certificate_thumbprint`, of a certificate with its key in the user's `MY` store, for `mtls` |

- **Android.** The host initialises `rustls-platform-verifier` with the application's context before the first
  exchange, and no additional authority can be added there (`adapter.rs`).
- **The Rust adapter's threads.** It runs its own runtime and is called from threads that are not a tokio runtime's
  (SCE_MESH.md section 22.6).
- **Building the C++ adapters.** `SCE_MESH_HTTPS_CURL` and `SCE_MESH_HTTPS_WINHTTP` (`cmake/SCEMeshHttps.cmake`) are
  each `AUTO` by default: libcurl's adapter is built when `SCE_ENABLE_MESH` is on and the system's libcurl is found,
  WinHTTP's on Windows. `ON` makes the adapter required and `OFF` leaves it out. Neither is installed with SCE's
  headers; a host on an installed SCE implements the port on its own HTTP stack.
- **The installation secret.** A client of `install` draws its secret once (`draw_install_secret` in Rust) and keeps
  it where its host keeps secrets; a client that loses it cannot claim its name again (section 5).
- **What a client verifies** (ADR 0109, D9). Behind a proxy that inspects TLS, TLS says nothing of who wrote a
  response. A client binding that names `verify: <trust_set>` takes a `200` only when a key of that trust set of its
  host signed it for the request it came back on (SCE_MESH.md section 22.9); one that does not verify is taken nothing
  of, acknowledges nothing, and is raised once in the machine as `error.communication` with `reason`
  `responseUnauthenticated` (section 16.7 row 19). The Rust client takes the set's keys in `ClientSettings::verify`
  (`ClientSettings::from_peer` refuses a link that names `verify` without them); the C++ client asks its host's
  `Credentials::trustSet(name)` and refuses to start when the host holds none, or gave the router no
  `ClientHost::crypto` (libsodium's `SodiumCoseCrypto`). A run of `responseUnauthenticated` on a network with an
  inspecting proxy is that proxy rewriting the exchange; a client whose trust set lacks the server's current key is
  refused the same way, which a rotation in the wrong order causes.
- **The key of a client** (`authenticator: key`). The client's host generates the key once and keeps it as it keeps
  an installation secret: the Rust client takes it as `Credential::Key(RequestSigner::new(pair))`, the C++ client asks
  `Credentials::requestKeySeed(name)`, `name` the server and, for an instance of an open machine, the instance
  (`CredentialFor`). Every request then carries `Sce-Mesh-Nonce`, `Content-Digest`,
  `Sce-Mesh-Key`, `Signature-Input` and `Signature`, and no `Authorization`; an intermediary must pass them on as they
  are.

## 8. What to back up

| What | Why | How |
|---|---|---|
| The session store: `<file>`, with its `-wal` and `-shm` (`-turns` holds nothing, and is made again) | every session of every machine, its replies and its timers; every durable client's outbox; the blobs its sessions and clients hold; the credentials; the key ring's keys, wrapped; the key-value feature's values with their first results; the audit log; the event journal, with how far each reader of it has read | a consistent copy while the server runs, by SQLite's own backup (the `sqlite3` shell's `.backup`, or `VACUUM INTO` on SQLite 3.27 or later); a plain file copy only while no process has the store open. The store has no backup command of its own. |
| The server's TLS key and certificate chain | the clients' trust in the server | as the program keeps them |
| The client authorities of `mtls`, and the material a `BearerCheck` of the program's own verifies with | who may claim a name | as the program keeps them; the pins and tokens of the credential store are in the session store's file, backed up with it |
| The key-encryption key of the key ring (section 3.2) | the sealing keys and the index key of a sealed store (section 3), the issuing key of tokens, the audit keys, and the keys a host generated and derived: without it a copy of the store opens nothing, and with it beside the copy the copy is in the clear | apart from the store and from its backups, which hold every key it protects wrapped and none of them in the clear: in the program's secret store or a key management service, with a copy kept where a loss of the server's machine does not reach it |
| The COSE keys the host is configured with: signing seeds, sealing keys, trust sets (`docs/SCE_HOST_FEATURES.md` section 10) | what the machine signs and opens | as the program keeps them; never in the store, since a checkpoint holds no key (SCE_MESH.md section 10.11) |
| deploy.yaml, the documents, and the build of the program | what the store's checkpoints are a state of | with the release |

Nothing else of a server outlives its process: its mailboxes under `receipt: transport`, and whatever its host keeps
in a store of its own in memory (`MemoryCredentials`, the key-value store of `ReferenceHost::new`, a key ring of
`Keyring::in_memory`, the audit log a host was given no store for) are in memory (section 4).

The file does not shrink by itself. A blob nothing holds any more leaves it at the next sweep, and SQLite writes what
comes next into the pages it freed, but gives none back to the file system. After a large amount of blobs went, run
`VACUUM` on the file while no process has it open; it needs as much free space as the file has content.

A store sealed at rest (section 3) keeps its sealing keys and its index key in its own `keys` table, so a backup of
the file carries the keys its rows were sealed under, wrapped, whatever was rotated since: what restores it is that
file and the key-encryption key it was wrapped under, never one without the other. A rotation of the key-encryption
key rewraps the live store's keys and no backup's, so keep each key-encryption key as long as a backup wrapped under
it may be restored.

Restoring a copy of the store moves every session back to the moment of the copy. Stop every process that uses the
store first, and start them after: a process left running holds leases and fences from the newer store, and the copy's
counter of versions and fences is behind the numbers it handed out since. After the restore a session restores from a
checkpoint that is not clean, and a request it answered after the copy is no duplicate any more: sent again, it is
handled again. No client over `https` is told of what the copy lacks, since it was acknowledged before: a copy is no
last durable checkpoint, which is all a restore can tell of (section 4). The rest of the file moves back with it: a
token issued or a key generated after the copy is gone, a revocation made after it is undone, a durable client's
outbox holds what it held at the copy,
the audit log ends at the copy's last entry, and so does the event journal: the positions it gave after the copy are
given again to the entries made after the restore, while each reader's mark and the positions each follower's sessions
took in are the copy's, in step with the journal they read.

## 9. A stuck session or an idle one

What the program can read:

- `Pool::is_live(key)`: whether the session is in memory.
- `Pool::take_errors()`: what went wrong that only the host can act on, in order (`PoolError` in `pool.rs`).
- `Pool::next_wake_ms()`: the earliest moment the pool has work, and so the moment the clock loop must call it again;
  `Pool::next_due_ms()`: the earliest something comes due or expires, for a clock that leaves the leases and the idle
  sessions to threads of their own.
- `Pool::health()` and `HttpsServer::health()`: whether each takes work in, is stopping, and reaches its store
  (section 10.4).
- The metrics of section 10: the sessions in memory, what was loaded, restored and evicted, what was shed and why,
  the lease renewals refused, the outboxes' depth and expiries, and how long each commit took.
- The store, read only. In WAL mode a reader does not stop the server's writes: `SELECT session, earliest_due FROM
  sessions WHERE earliest_due <= <now>`, `SELECT session, owner, fence, expires_ms FROM leases`. Never write the
  tables by hand: a write outside the contract is outside its versions and fences.
- Under a store sealed at rest (section 3) those reads show **entries**, not keys: the `session` column of both
  tables holds the 64 hexadecimal digits of the key's HMAC-SHA-256 under the index key, and `state` a record no SQL
  read opens. To find the row of a key, ask the program's sealed store for its entry, `Sealed::digest_of(key)`, and
  select by it (`WHERE session = '<entry>'`); to read a session's checkpoint, read it through the sealed store
  (`checkpoint::load(&sealed, key)`), never from the column. An entry listed due names its key through
  `SessionStore::key_of(entry)`, which opens the row. A row that does not open is told as a `PoolError::Store` naming
  the refusal.
- Without a sealed store, a session's `state` is its checkpoint; its `clean` member says whether it was saved idle.

A session is **idle**, as it should be, when it is not in memory, holds no lease row, its checkpoint is `clean`, and
its `earliest_due` is empty or in the future. A session **waits**, as it may, when it is in memory past `idle_ms`
because its endpoint is not quiet (`Endpoint::is_quiet`): a request it sent waits for its answer, which its deadline
ends; a transmission waits out its backoff; envelopes are buffered for a peer that is not ready; or something is held
for a checkpoint. Each of these ends by itself.

A session is **stuck** in these shapes, each with what shows it:

| Shape | What shows it | What it means |
|---|---|---|
| Due and not woken | `earliest_due` in the past by more than the clock loop's period, and no lease row for the key | the program does not call `Pool::due` at `Pool::next_wake_ms` |
| Leased by a process that is gone | a lease row whose `owner` runs nowhere; `PoolError::LeaseHeld` on the live process | it is served again once `expires_ms` passes; a process that started again under that owner takes it at once (section 4) |
| Never saved | the session stays in memory past `idle_ms`; `PoolError::NotSaved` or `PoolError::Store` for it, again and again | its checkpoint cannot be written, so it is not dropped; the store's medium, or a machine that cannot be saved now |
| Not restorable | `PoolError::NotBuilt` for the key at each request, each answered `RpcStatus::InternalError` | its checkpoint is one this build does not read (`checkpoint` format other than 1, or a saved state the machine refuses), or the program could not build the machine |
| A client not reached | `transportUnavailable` (row 1) for the client, then `backpressureDrop` (row 9) on its sends | the client has made no exchange for `absence_ms`, and its mailbox filled; the session itself is well. Under `receipt: durable` the sends are refused at admit and nothing accepted is lost; once the client has been gone longer than `retain_ms`, `PoolError::OutboxExpired` and `outboundStaleDrop` (row 15) in the session that sent each, and `SELECT client, count(*) FROM outbox_entries GROUP BY client` shows who is owed what |

## 10. What the server reports: metrics and health

ADR 0109, D16. The parts of a server report what they do through a port, not a library: the `Metrics` trait of
`sce-rust-metrics` in Rust (`count`, `adjust`, `observe`) and the `SCE::Metrics::Metrics` interface of
`host/Metrics.h` in C++ (`count`, `observe`). SCE links no metrics library; the program gives each part the adapter it
chooses, and a part given none reports to `NoMetrics`, which reports nothing, so every constructor that takes no
adapter works as before.

| Part | Given the adapter by | Reports |
|---|---|---|
| The `https` server | `HttpsServer::observed(settings, authenticator, is_bound, host, metrics)` | `sce_server_*`, but for `sce_server_requests` |
| The door of `http_api` | `Door::observed(settings, tokens, host, metrics)` | `sce_server_requests`, `sce_server_sheds`, `sce_server_authentication_failures` |
| The keyed pool, its committer and its durable clients' outboxes | `Pool::new(machine, config, factory, stores, transport, environment, metrics)` | `sce_pool_*`, `sce_store_*` |
| The Rust reference host | `ReferenceHost::set_metrics(metrics)` | `sce_host_*` |
| The C++ reference host and its audit feature | `ReferenceHost::setMetrics(metrics)`, `AuditFeature::setMetrics(metrics)` | `sce_host_*` |
| The Rust `https` client | `HttpsClient::start_observed(settings, port, events, metrics)` | `sce_client_exchanges` |
| The C++ `https` client | `ClientHost::metrics` | `sce_client_exchanges` |

### 10.1 The registry of names

Every series is a family of the table below with a value for each of its labels. The names are fixed, and every
label value is a variant of a closed enum of the port (`ResponseStatus`, `ExchangeOutcome`, `AnsweredBy`,
`RequestStatus`, `BlobTransfer`, `BlobOutcome`, `ServerShed`, `PoolShed`, `AuthenticatorKind`, `RestoredFrom`, `Eviction`, `HostOperation`,
`HostFailure` in Rust, and their counterparts in C++), so no series carries a client's name, a session's key or any
other text a client chose: a caller has no way to hand a label a text of its own. Each enum holds only the values its
family's events produce: the `https` server builds every response from a `ResponseStatus`, a client's
`ExchangeOutcome` adds the two outcomes only a client meets, and a
`BlobOutcome` the two ways a transfer ends short. A machine asked over `http_api` answers whatever status its
document says, so a `RequestStatus` is each status registered with IANA, and `other`. The registry is a wire surface, `sce-metrics-2` (SCE_WIRE_CONTRACTS.md, "Server
metrics"), `pre-release`: a dashboard or an alert written against it reads the registry's name from
`sce_metrics_info`, and a change that renames or removes a family, a label or a value names a new registry. In Rust
the registry is `sce_rust_metrics::FAMILIES`; `host/Metrics.h` holds the families the C++ side reports, value for
value.

| Family (as exposed) | Type | Labels and their values | Moved by |
|---|---|---|---|
| `sce_metrics_info` | info | `registry`: `sce-metrics-2` | always 1, rendered by the reference adapter |
| `sce_server_exchanges_total` | counter | `status`: `200`, `400`, `401`, `404`, `405`, `408`, `412`, `413`, `415`, `429`, `503` | each exchange the server answered, by the status of its answer |
| `sce_server_requests_total` | counter | `answered_by`: `server`, `machine`; `status`: each status registered with IANA from `200` on, and `other` | each request the door of `http_api` answered, by whether the answer is the machine's or the server's own (SCE_MESH.md section 23.4), and its status |
| `sce_server_blob_transfers_total` | counter | `transfer`: `upload`, `download`, `release`; `status`: `200`, `206`, `400`, `401`, `404`, `408`, `411`, `412`, `413`, `416`, `429`, `503`, `507`, `cut`, `corrupt` | each transfer of a blob a client asked for (ADR 0153, D6), once, when it came to its end: by the status of its answer; or `cut`, where its connection went before its end or a download took longer than `blob_timeout_ms`, and `corrupt`, where a stored chunk did not pass its check |
| `sce_server_held_exchanges` | gauge | none | an exchange held open while its client's mailbox is empty, from its first wait until it is answered or its connection drops |
| `sce_server_sheds_total` | counter | `reason`: `rate`, `concurrency`, `max_clients`, `max_connections`, `max_connections_per_address`, `durability`, `unanswered`, `store`, `stopping`, `random_source`, `max_instances`, `identity_provider` | each `429` and each `503` a server answered of its own, and each connection it closed at accept, by why (below) |
| `sce_server_authentication_failures_total` | counter | `authenticator`: `bearer`, `install`, `mtls`, `key` | each `401`, by the authenticator that refused it |
| `sce_server_person_proofs_total` | counter | `outcome`: `accepted`, `required`, `malformed`, `challenge`, `signature`, `audience`, `issuer`, `time`, `not_fresh`, `code`, `busy`, `unreachable`, `client_refused`, `provider_invalid` | each proof of a person an instance brought (docs/adr/0116): bound to its incarnation, refused and why, or not judged and why; and each join that announced none where one is `required`. An exchange that carries no proof for an offer that waits for one counts here as nothing. No series names a person |
| `sce_pool_live_sessions` | gauge | none | a session brought into memory, and one dropped from it (finished, evicted, lost, stopped) |
| `sce_pool_loads_total` | counter | none | each session brought into memory, started or restored |
| `sce_pool_restores_total` | counter | `checkpoint`: `clean`, `not_clean` | each session restored from its last durable checkpoint; a `not_clean` one is told what SCE_MESH.md section 16.7 row 17 says of its peers (`restored`) |
| `sce_pool_evictions_total` | counter | `reason`: `idle`, `max_live` | each session saved clean and dropped: idle past `idle_ms`, or to make room at `sessions.max_live` |
| `sce_pool_sheds_total` | counter | `reason`: `max_live`, `max_inbox`, `waiting_reads`, `stopping` | each envelope shed before a session took it in (`PoolError::Shed`, or `Unavailable`, or a lost receipt) |
| `sce_pool_lease_renewals_refused_total` | counter | none | each lease renewal the store refused: a key this process lost (`PoolError::LeaseLost` from `Pool::renew_leases`) |
| `sce_pool_outbox_depth` | gauge | none | the envelopes the process holds of its durable clients' outboxes: read from the store at first use, appended, acknowledged, expired |
| `sce_pool_outbox_expiries_total` | counter | none | each outbox entry let go of unacknowledged: past `retain_ms` (`Pool::expire`), or with the incarnation of the instance it was for (`Pool::end_members`, and the exchange that confirms the next one) |
| `sce_pool_queue_depth` | gauge | none | the envelopes the queues the process sends on over the store hold (ADR 0182, D6), as it last counted them: read from the store at a send's first use of a queue, when its window looks full and when the process's own reader passed what was taken in; each envelope its writes appended since |
| `sce_pool_queue_refusals_total` | counter | none | each send over the store refused at admit as `backpressureDrop` (SCE_MESH.md section 16.7 row 9): its queue's window was full, or the queue's depth could not be read |
| `sce_pool_held_entries` | gauge | none | the entries of followed journals the sessions in memory hold unread because their configuration takes none of the journals (docs/adr/0243, D5), as each session's last run counted them |
| `sce_store_commit_duration_seconds` | histogram, seconds | none; buckets 0.0005 to 30 | each commit of the committer, durable on return (section 3.1) |
| `sce_store_commit_batch_size` | histogram | none; buckets 1 to 1024 | the writes and acknowledgements each commit held |
| `sce_host_operation_duration_seconds` | histogram, seconds | `type`: each standard host operation's type (`sce-host-kv-get`, ...) | each start of an operation the reference host answered at once; a start it holds is not observed |
| `sce_host_operation_failures_total` | counter | `type` as above; `code`: `unavailable`, `quota_exceeded`, `network`, `response_too_large`, `invalid_body`, `destination_refused`, `outcome_unknown`, `busy`, `context_exceeded`, `answer_too_large`, `declined`, `unknown_key`, `key_retired`, `unknown_stream`, `invalid_argument`, `credential_refused`, `credential_unavailable`, `unknown_blob`, `corrupt`, `other` | each start answered with a failure code, or refused (`invalid_argument`); a code no operation names (one injected) is `other` |
| `sce_host_audit_appends_total` | counter | none | each entry appended to the audit log; a repeat under one identity appends none |
| `sce_client_exchanges_total` | counter | `status`: the server's eleven, `other` and `none` | each exchange an `https` client made, by the status its server answered; `other` for a status no SCE server answers (an intermediary's), `none` when no response came |

Why a server sheds, each a value of `reason`:

- `rate`: a limiter of the edge refused the exchange (`rate:`, section 2.1), `429`;
- `concurrency`: `max_exchanges` in flight, or `max_requests` of `http_api` (`503`), or `max_exchanges_per_client` for
  the client (`429`);
- `max_clients`, `max_connections`, `max_connections_per_address`: the bounds of ADR 0109 D1 (`503`, or the connection
  closed at accept);
- `durability`: the envelopes the exchange carried were not made durable, or not within `max_hold` (`503`). An envelope
  the pool shed at one of its own bounds is counted in `sce_pool_sheds_total` where the pool shed it, and its exchange
  here, since the pool told the binding it is not durable. So is the exchange of a request whose key another process
  holds, which the pool told the program of (`PoolError::LeaseHeld`, `PoolError::Dropped`), and so is a request of
  `http_api` whose run was not kept;
- `unanswered`: the machine asked over `http_api` said nothing within `answer_ms` (`503`);
- `store`: a store the exchange reads could not be read or written: the pin store of `install` or `key`, or a durable
  client's outbox (`503`);
- `stopping`: the server is stopping (`503`, section 4.1);
- `random_source`: no incarnation could be drawn for a mailbox, or no id for a request (`503`);
- `identity_provider`: the port of proofs of a person could not judge the proof an exchange carried to confirm its
  instance's offer, since the identity provider it asks did not answer (`503`, ADR 0116 D8). Nothing was written, and
  the offer stands until `login_ms`; a proof the port judged and refused is a `401`, not a shed.

So each `429` and each `503` a server answers of its own is one shed, and the sum of `sce_server_sheds_total` less its
connection reasons is the sum of `sce_server_exchanges_total`, of `sce_server_blob_transfers_total` and of
`sce_server_requests_total` with `answered_by` `server`, each over `429` and `503`. A `503` a machine answers is its document's, and no shed.

### 10.2 The reference adapter and its route

`sce_rust_metrics::openmetrics::OpenMetrics` keeps every series in memory and renders the OpenMetrics 1.0 text
exposition (`render()`), which the program serves on a route of its own, with the media type
`sce_rust_metrics::openmetrics::CONTENT_TYPE` (`application/openmetrics-text; version=1.0.0; charset=utf-8`). A family
of no label is rendered at zero from the start; a family with labels shows only the series that moved. The same
adapter is handed to every part, and the gauges of parts that share it add up. A generated server whose configuration
states `metrics.address` serves it there as `GET /metrics`, beside the checks of section 10.4; the rest of this section
is for a program written by hand.

```rust
use std::sync::Arc;
use sce_rust_metrics::openmetrics::{OpenMetrics, CONTENT_TYPE};

let metrics = Arc::new(OpenMetrics::new());
let pool = Arc::new(Pool::new(machine, config, factory, stores, transport, environment, metrics.clone())?);
let server = HttpsServer::observed(settings, authenticator, is_bound, host, metrics.clone())?;
reference_host.set_metrics(metrics.clone());
// On a listener of the program's own (here 127.0.0.1:9443, apart from the binding's `listen`), a `GET /metrics`
// is answered `200` with `Content-Type: CONTENT_TYPE` and the body `metrics.render()`.
```

Keep the route off the address the clients reach: it shows how the server is used, which is the operator's to read.
A program on another metrics stack (a Prometheus client, OpenTelemetry) implements `Metrics` over it instead, with
the same names, and chooses its own buckets.

### 10.3 What to watch

- **Load shed**: a rising `sce_server_sheds_total` by `reason` says which bound is met; `rate` and
  `max_connections_per_address` under an attack, `max_clients` or `sce_pool_sheds_total{reason="max_live"}` when the
  server is too small for its clients, `durability` and `store` when the store is slow or failing.
- **Durability**: `sce_store_commit_duration_seconds` is the disk's sync; `sce_store_commit_batch_size` shows whether
  group commit fills (section 3.1).
- **Restarts that were not clean**: `sce_pool_restores_total{checkpoint="not_clean"}` counts the sessions restored after
  a process that did not save them; after an orderly stop (section 4.1) it stays flat.
- **A process that lost its keys**: `sce_pool_lease_renewals_refused_total` above zero (section 6).
- **Clients that do not come back**: `sce_pool_outbox_depth` rising and `sce_pool_outbox_expiries_total`.
- **A pool over the store that does not keep up**: `sce_pool_queue_depth` near the windows of its queues, and
  `sce_pool_queue_refusals_total` rising as the senders' sends are refused at admit. The notices of refused
  envelopes (ADR 0116, "Amendment of 2026-12-25") may take a queue above its window, to twice it.
- **A follower that does not return to a state that takes its journal**: `sce_pool_held_entries` above zero and not
  falling; the reader's mark stays below the entry it holds.
- **People who cannot sign in**: `sce_server_person_proofs_total` by `outcome`. `client_refused` is a client secret that
  ran out or was changed at the identity provider; `provider_invalid` is a provider set up without something the server
  asks for, which the server's log names; `unreachable` is a provider that is away; `code` alone is mostly a page sent
  again after its sign-in was used; `not_fresh` is a provider that answered for an authentication older than it was
  asked for without asking the person again, which the server's log says too: where it goes on, the provider does not
  heed `prompt` and `max_age`, and the way out is to sign out there.
- **A blob whose stored bytes changed**: `sce_server_blob_transfers_total{status="corrupt"}` above zero. The server hands
  on nothing past the chunk that did not pass its check, and nothing of the blob again until somebody uploads the same
  bytes, which repairs it: check the store's medium, and restore the file from a backup where the bytes have no other
  copy (section 8).
- **Guessing**: `sce_server_authentication_failures_total` with `sce_server_sheds_total{reason="rate"}`.

### 10.4 Readiness and liveness

`HttpsServer::health()` and `Pool::health()` answer a `Health`: `accepting` (it takes work in; false from the moment a
stop begins), `stopping` (a stop has begun and has not ended: the server still has an exchange in flight, the pool is
in `Pool::stop`) and `store_reachable` (the store it keeps its state in answered a read just now: the pool's store, and
for the server the pool's store when it answers durable clients and the pin store of `install` and `key`).
`Health::and` joins the two.

- **Readiness**: `server.health().and(pool.health()).ready()`, true while both accept and reach their stores. A load
  balancer that reads it sends nothing to a process that stops or cannot reach its store.
- **Liveness**: a route of the program that calls no part of the server (ADR 0248, D1), not even `health`, which reads
  the store. It is answered on the threads that serve the clients, so that it answers says that they run. A store that
  does not answer makes the process unready, not dead: restarting it reaches the same store.
- **Stopped**: `Health::stopped()` once both have stopped (section 4.1); the program may exit then.

A generated server answers both on `metrics.address`: `GET /ready` is `200` while every pool and every address is
ready and `503` otherwise, and `GET /live` is `200` and asks nothing of either.

`health` reads the store, and blocks for as long as the store does: a program on tokio calls it on the blocking pool
(`tokio::task::spawn_blocking`), as it calls `Pool::stop`.

## 11. The bounds of signing and sealing

ADR 0109, D17; docs/SCE_HOST_FEATURES.md sections 8 and 10 to 12. What a machine signs, seals and tags, and what it
draws, is bounded by named bounds of the library's records, each a number of bytes:

| Bound | What it bounds | Library's number |
|---|---|---|
| `cose_payload` | what `sce-host-cose-sign1` signs and `sce-host-cose-verify1` answers | 4096 |
| `cose_signed` | the object a signing makes and a verification reads | 4352 |
| `cose_plaintext` | what `sce-host-cose-encrypt0` seals and `sce-host-cose-decrypt0` answers | 4352 |
| `cose_sealed` | the object a seal makes and an opening reads | 4480 |
| `mac_message` | the message `sce-host-mac` tags and `sce-host-mac-verify` verifies | 4096 |
| `random_bytes` | the most bytes `sce-host-random-bytes` draws | 256 |

- **A build moves them.** `sce-codegen --limit cose_payload=8192 --limit cose_signed=8448 generate ...` moves each
  bound in the records and in every variable of the machine that names it, and a build given no limit keeps the
  library's numbers. Two relations hold, which the build checks on every `<invoke>` of an operation that reads both:
  `cose_signed` is at least `cose_payload` and 256, and `cose_sealed` at least `cose_plaintext` and 128
  (`sce_build::forge::standard_host::BOUND_RELATIONS`); a build that breaks one is refused as
  `codegen/standard-host-bound-relation`, naming the two bounds, their numbers and the `--limit` that repairs it.
- **The host is given the build's numbers.** The machine declares each bound it names as a constant of the number
  its build resolved (`<Machine>Limits::COSE_PAYLOAD` and its neighbours). The program gives the host those numbers,
  `ReferenceHost::set_named_bounds(NamedBounds { cose_payload: <Machine>Limits::COSE_PAYLOAD as usize, ..,
  ..NamedBounds::LIBRARY })` (C++: `CoseFeature(crypto, bounds)` with a `NamedBounds` of `host/CoseHost.h`); a host
  given none judges by `NamedBounds::LIBRARY`. A host given numbers below its machine's refuses requests the machine
  may make, and one given numbers above them may answer with an object the machine's record cannot hold, so the two
  are given one build's numbers.
- **Moving a bound of a running server** changes the shape of every machine that names it in a variable: a raised
  bound is a widening the next version's migration step carries with no element, and a lowered one is no widening,
  so the build refuses the step (`validation/migration-type-change`) unless it drops or converts the variable
  (section 4.2). The bounds of the `https` binding (`max_body_bytes`, `max_response_bytes`, section 2.1)
  are apart from these and are moved in deploy.yaml.
- **Not this mechanism.** A payload of megabytes, a detached payload over a stored blob, is a record of its own (ADR
  0109, Open question 7).
