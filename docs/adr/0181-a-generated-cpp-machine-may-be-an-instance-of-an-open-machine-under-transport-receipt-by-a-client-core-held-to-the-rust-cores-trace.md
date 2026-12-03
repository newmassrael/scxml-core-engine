# ADR 0181 — A generated C++ machine may be an instance of an open machine: it joins, is fenced and joins again under transport receipt, by a client core held to the Rust core's trace

- Status: Accepted (2026-12-03) by the main session under the owner's standing rule, after the requester confirmed the
  scope (transport receipt; durable receipt not needed now). Proposed the same day, under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided rather than asked). Nothing of it is built. Each step of "Order of work" lands
  alone, with the tests that fail without it, in the lane it names.
- Amended (2026-12-03) with step 5: the C++ client's own behaviours listed in D7, and step 10, which ends the first.
- Amended (2026-12-03) with D12: an envelope a link hands back keeps its count of attempts, in Rust on every binding
  that hands one back, in the C++ router and client of step 10, and in the Kotlin and Swift endpoints and their
  WebSocket clients; Go, Python and C11 have no Mesh endpoint that retries, so none of them resets a count. It
  amends ADR 0107 (the retry policy under which the `https` client's hand-back is sent again) and SCE_MESH.md §18.3
  and §22.4.
- Amended (2026-12-03) with D13: a status the server answered is of one class, which says what becomes of what the
  request carried, held by one shared vector in Rust and C++, the two lanes with an `https` Mesh client; Kotlin and
  Swift have WebSocket alone, and Go, Python and C11 no Mesh endpoint. An envelope refused for good is a dead letter,
  under durable receipt and in the browser node's store as well. It amends SCE_MESH.md §10.11 and §22.4 and step 5 of
  this record (a `413`).
- Date: 2026-12-03
- Requested by: a downstream consumer, routed by the owner on 2026-12-03. The requirement: per-device clients generated
  for C++, whose number and names are not known when the system is deployed, reach a server whose Mesh core is Rust's.
  That is an open machine (ADR 0113) whose instances are C++ machines; ADR 0113 D7 builds the instance in Rust alone and
  refuses it on C++ by name (`mesh/codegen-open-instances-unsupported`).
- Amends, once accepted (each amended document gains an "Amended by: ADR 0181" line in the landing that moves it, as
  with ADR 0113 and ADR 0117):
  - ADR 0113, Scope and D7: the dialing side of an open machine is built in Rust and in C++ (the generated
    `TransportRouter`'s `https` arm), the C++ side under `receipt: transport` alone; serving an open machine stays the
    Rust host core's (D2, D8).
  - ADR 0117, D1: the client core has a second implementation, in C++, held to the Rust core's trace by a corpus the
    Rust core's tests write (D7). D4: the client's rules of the freshness step are restated in C++ and held to
    `https/fresh_step.rs` by a corpus (D6).
  - ADR 0109, D0: "C++, the client side" includes the instance of an open machine under transport receipt, and does not
    include D10's durable receipt, which the generated C++ router refuses by name
    (`mesh/codegen-durable-receipt-unsupported`) until a record of its own (D2).
  - `SCE_MESH.md` §10.9 invariant 11, §16.7 row 20, §19 ("Open machines"), §22.8, §22.9 and the paragraph of envelope
    key 21; `docs/SCE_ACCEPTED_SUBSET.md` §2.8; `docs/SCE_SERVER_DEPLOY.md` section 0;
    `docs/SCE_CODEC_CONSUMER_MIGRATION.md` (what a C++ host implements and fills: `Credentials` and `ClientHost`, D3 and
    D4).
- Scope: the dialing side of the `https` binding (SCE_MESH.md §22) in the generated C++ router and the C++ client
  (`sce/include/mesh/transports/HttpsClient.h` and `HttpsSignature.h`, `sce/src/mesh/HttpsClient.cpp` and
  `HttpsSignature.cpp`), under `receipt: transport`. The server stays the Rust host core's.
- Related: ADR 0113 (D1 to D5, D7, D8), ADR 0116 (a person behind an instance, which needs a durable receipt, D2), ADR
  0117 (D1, D4), ADR 0109 (D0, D9, D10), ADR 0115 (D13: a core and its trace), ADR 0107 (D2: the C++ `https` client).

## Context

Read from the tree on 2026-12-03 (origin/main at 14b5b616b74):

- **The server already takes an instance that posts bare.** `client_of`
  (`backends/rust/mesh/src/https/server.rs`:1631-1636) takes `<base>/sce-mesh/<version>/<machine>/<instance>` under
  either version the server speaks, and its unit test holds `/sce-mesh/1/phone/a1` to `LinkVersion::Bare` (:2706-2710).
  The server suite's instances post under `1` (`tests/server/tests/open_instances_reach_a_pool_over_https.rs`:308),
  join, are fenced and join again there. The Rust instance client posts under `2` (`https/mod.rs`:73, `PATH_PREFIX`;
  `https/client.rs`:360 and its test at :879). SCE_MESH.md §22.1 and §10.9 invariant 11 wrote the path with `1`, as ADR
  0113 does (its "D2"); the two sections now say `<version>` (the commit "docs: Name an instance's path by the version
  its binding speaks", beside this record).
- **The build refuses every C++ machine of a deployment that declares an open machine.** `serves_open_instances`
  (`sce-build/src/mesh/codegen.rs`:1268-1278) answers Rust alone, and `generate_mesh` refuses with it (:1335-1342),
  after it has refused a keyed pool and a durable machine (:1317-1331; `keeps_durable_receipt` at :1280-1291). The C++
  path drops what it would need (:1667-1670: `open_machine`, `open`, `open_members`).
- **The C++ client knows nothing of membership.** It posts to `<base>/sce-mesh/1/<client>` (`kBindingVersion`,
  `HttpsClient.h`:105; `exchangeUrl`, `HttpsClient.cpp`:296-305). It writes and reads no `If-Match`, `ETag`,
  `Sce-Mesh-Mark`, `Sce-Mesh-Joining` or `Sce-Mesh-Fresh`. It reads every status it does not name, `412` among them, as
  a refusal (`HttpsClient.cpp`:748-749): right for a closed client, which is never fenced, and the place an instance's
  fence goes. It verifies a `200` alone (:724), where the Rust profile signs `200`, `401` and `412` (`SIGNED_STATUSES`,
  `https/signature.rs`). Its `ClientEvents` (`HttpsClient.h`:229-238) tells no fence, and its `Credentials` (:161-191)
  keys every secret by the server `peer` alone.
- **The C++ signature lists are two functions, not the table.** `responseComponents` and `requestComponents`
  (`HttpsSignature.cpp`:348-375) cover what a closed exchange carries. The Rust `TABLE` (`https/signature.rs`:741-874)
  has rows for `sce-mesh-fresh`, `etag`, `if-match`, `sce-mesh-mark` and `sce-mesh-joining`, and covers a response's
  `sce-mesh-epoch` when the response carries it, where C++ covers it always (and SCE_MESH.md §22.9's prose, too, lists
  it without the condition). For a closed client the two agree byte for byte: the one cross-language vector,
  `tests/mesh/https_signature_cross_language.json`, is a closed request, computed apart from both.
- **Without freshness a C++ instance under `key` is never admitted.** A binding to an open machine under `authenticator:
  key` must name `fresh_ms` (`validate_instances`, `sce-build/src/mesh/deploy.rs`:7797-7808; ADR 0117, open question 1),
  and its server refuses a request that signs no present value (`401`, `error="use_fresh"`, SCE_MESH.md §22.9). The C++
  client takes no value and signs none.
- **The C++ envelope leaves the instance out.** The generated codec holds key 21 (`sce/src/mesh/generated/envelope.h`,
  `instance`); `MeshEnvelope` has no field for it, and `MeshEnvelopeCodec.cpp` writes none (:179-204).
- **A durable receipt is not the C++ router's.** It holds no envelope for a checkpoint (SCE_MESH.md §22.8), and a
  machine that declares `persistence: checkpoint` or `receipt: durable` is refused on C++ by name
  (`DurableReceiptUnsupported`; `docs/SCE_SERVER_DEPLOY.md`:108-110).

What an instance does is one core's in Rust: `https/client_core.rs`, inputs to effects with no thread, lock or clock
(ADR 0117 D1). Its join, offer and confirmation (`take_offer`, :998), its low-water mark (`carrying`, :963), its fence
(`take_fence`, :1033), its freshness (`take_fresh` and `take_refusal`, :910 and :931, over the rules of
`https/fresh_step.rs`, which Verus proves), and its readiness, told at the first `200` under the offered incarnation and
not at the offer's (:709-734). The C++ runtime cannot link it: a C++ consumer builds with no Rust toolchain, which is
why `sce/src/mesh/generated/` is committed rather than generated at build time (`sce/src/mesh/generate_envelope.sh`). So
C++ restates the core, and what this record decides is how a restatement is held to the core it restates, and what of an
open machine the C++ side takes on.

## The textbook structure

- **One protocol, several implementations, one conformance suite.** Interoperation is shown by running each
  implementation against the same vectors and the same peer (the test vectors of RFC 8032 and RFC 9421 Appendix B; the
  interoperation matrices of QUIC's implementations). An implementation is held to behaviour, not to a shared source.
- **A deterministic core is compared by its traces.** A state machine with no thread, lock or clock is a function of its
  inputs (IronFleet, 2015; ADR 0117 D1), so the inputs of a run and the effects each gave are a test of any
  implementation of it: differential testing (McKeeman, 1998) over a corpus the reference writes.
- **One source, many readers.** A table that two languages must agree on is written once and read by both, or held by a
  test that fails when they part.
- **A fencing token, and an outcome that cannot be known** (Gray and Cheriton, 1989; Kleppmann, 2016; Birrell and
  Nelson, 1984). A client whose lease ended reports what it cannot know and starts again under a new token; it never
  repeats under the new token what it sent under the old.
- **Key separation** (NIST SP 800-57 Part 1): a credential proves one name.

## Decision

### D1. The binding's version is 1

A C++ instance posts to `<base>/sce-mesh/1/<machine>/<instance>`, bare: each message of a body is an envelope. Version 2
(`framed`) exists for a relay, whose frames name a member of a group (§18.2, §22.2); an instance is no relay and is
addressed alone. The server takes the pair under either version (Context), so nothing of the server moves, and the C++
client keeps `kBindingVersion` and its body's form; `exchangeUrl` takes the instance and writes `<client>/<instance>`
when there is one. The Rust instance keeps posting under 2. The path's version is the link's (§22.1); the pair is the
name.

### D2. Transport receipt only

A C++ instance's bindings are `receipt: transport`. What that gives is the §10.5 window keyed on the pair (invariant
11), and a fence that ends what was in flight as an outcome that cannot be known (D9). ADR 0113 D5 (completion records,
and a mark the store holds) is a durable receipt's guarantee, which the instance does not have: a request repeated after
it left the server's window is taken as new, as on every transport receipt, and the document says which it has by its
choice of receipt.

`receipt: durable` and `persistence: checkpoint` stay refused on C++ by the code that refuses them now, before the open
machine is judged (`codegen.rs`:1326-1331), so nothing new is written to refuse them. A durable receipt for the
generated C++ router, which needs the router to hold what it sends in a checkpoint and let go of it at the server's
`200` (ADR 0109 D10), is a record of its own, outside this one; with it would come the envelope numbers a durable mark
counts and at most once by completion records. A document that reads the person behind an instance (ADR 0116) needs
`receipt: durable`, so it is no C++ instance until that record lands.

### D3. The instance id is drawn and kept by the C++ host

As in Rust (`ClientSettings::instance`, ADR 0113 D1), the host gives the id and keeps it; SCE does not choose it. The
host hands it to the router in `ClientHost::instance` (`std::optional<std::string>`). SCE gives two functions in
`SCE::Mesh::Https`:

- `isInstanceId(std::string_view)`: 1 to 64 characters, each an ASCII letter or digit, `.`, `_` or `-`, the rule of
  Rust's `is_instance_id` (`backends/rust/runtime/src/helpers/send.rs`:143). One corpus of ids,
  `tests/mesh/instance_ids.json`, each with its answer, is read by a Rust test of `is_instance_id` and a C++ test of
  `isInstanceId`, so neither rule moves alone.
- `drawInstanceId()`: 16 bytes of the operating system's random source, the one the `install` secret is drawn from
  (`fillFromSystem`, `HttpsClient.cpp`:422-452), written in base64url without padding: 22 characters, every one of the
  id's alphabet, so `isInstanceId(drawInstanceId())` always holds. A host that has an id of its own (a serial number, a
  provisioning record) gives that instead.

A router refuses to start, as the Rust client does (`ClientError::NotAnInstanceId`), when its machine is open and the
host gives no id or one that is no instance id, and when its machine is not open and the host gives one. An id is a
name: one that changes is another instance to the server, and a credential pinned to the first (D4, trust on first use)
does not follow it. The host keeps the id with the credentials of D4, in the same store, and loses or replaces them
together.

### D4. A credential is keyed by the server and the instance

Every method of `Credentials` that reads or keeps what proves a name (`bearerToken`, `loadInstallSecret`,
`storeInstallSecret`, `requestKeySeed`) takes the name it proves as well as the server it is presented to, one value
`CredentialFor { std::string peer; std::optional<std::string> instance; }`, the instance absent for a machine that is
not open. `trustSet` stays keyed by the set's name: a trust set holds the server's keys, not the client's. Why the pair:

1. One process may host several instances: a gateway that speaks for several devices, a test that runs two. Their
   routers share the host's one store more often than not (a keychain, a file, a database), and keyed by `peer` the
   second instance's `storeInstallSecret` writes over the first's, which is then locked out of the name the server
   pinned (SCE_MESH.md §22.5, trust on first use) at its next start.
2. The server issues, pins and registers a credential for the pair (§22.5, "An instance's name"). A store keyed
   otherwise holds a credential under a name the server does not know it by.
3. One key proves one name. Two instances that share a key are one key pinned to two names, and one device taken then
   acts as every instance the key signs for.

One `Credentials` object per instance, with the interface as it is, was weighed: it leaves the separation to each host
and keeps the collision silent where a host does not make it, while an interface that names what it keys cannot be
implemented wrong that way. A closed machine's calls carry no instance, so a host that runs only closed machines keys
what it keyed before. The changed signatures are a change of the C++ API a consumer implements, told in
`docs/SCE_CODEC_CONSUMER_MIGRATION.md` in the step that makes it (step 5).

### D5. The authenticators in order: key, then install and bearer, then mtls

- **`key` first.** It is the authenticator a public deployment of an open machine is written for: no secret is issued
  per device, the server pins the pair to the key at the first exchange it answers `200`, and every request is signed
  end to end across a proxy that inspects TLS (§22.9). It is also the widest: it alone carries the rows of D7's table
  (`if-match`, `sce-mesh-mark`, `sce-mesh-joining`, `etag`, `sce-mesh-fresh`) and needs freshness (D6), so building it
  first leaves `install` and `bearer` a subset of code already tested.
- **`install` and `bearer` next.** Neither signs. A join still carries a nonce whatever the binding (§22.1), drawn from
  the host's cryptography when it gives one and from the operating system's source otherwise (the shell's `Draw`, D7),
  as the Rust core asks for a draw before every join (`client_core.rs`:553). The secret and the token are kept per pair
  (D4).
- **`mtls` last.** It sends no header: the pair is in the certificate the host configured on its adapter, one adapter
  per instance, and the server's certificate check names the client (`server.rs`, `Authenticator::Mtls`). Nothing of the
  client core differs from `bearer`'s but the absent `Authorization`; what must be shown is that the server maps a
  certificate to a pair, which the cross-language test of step 7 shows under a test authority before C++ claims it.

### D6. Freshness in C++ restates `fresh_step.rs`, held to it by a shared corpus

The rules over the numbers of the freshness step (ADR 0117 D4) are `admitted`, `Held::new`, `Held::give` and
`Held::again_at_once` (`backends/rust/mesh/src/https/fresh_step.rs`), proved by Verus. C++ restates them as
`SCE::Mesh::Https::FreshStep`, one function for each. The C++ core takes a value from a `200` it takes and from a
refusal `401` with `error="use_fresh"` that verifies under `verify:`, signs the latest value it holds, and after a
refusal sends again at once when it holds another value and after the lane's backoff when it does not, as the Rust core
does (`take_fresh`, `take_refusal`).

The restatement is not proved; it is held to the proved functions. A Rust test enumerates them over a bounded domain
(every `present` and `step` below a bound, every sequence of `give` up to a length, each with its answers), writes
`tests/mesh_corpora/https_fresh_step_corpus.json` under `UPDATE_GOLDEN`, and otherwise fails when the file differs from what the
functions answer: the repository's form of a golden (`sce-build/tests/forge_conformance.rs`). A C++ test reads the file
and answers every case. Below its bound the domain is exhaustive, so a C++ rule that differs anywhere in it is red.

### D7. A C++ client core that mirrors `client_core`, held to it by its trace

The C++ client is split as the Rust one was (ADR 0117 D1): `SCE::Mesh::Https::ClientCore` takes an input (started,
transmitted, drawn, signed, answered, woken, stop) and gives effects (count an exchange, tell the router, ask a lane to
draw, sign, carry, wake or stop), with no thread, lock or clock; the existing `Client` becomes its shell, over the port
and on the threads it has now. The vocabulary is the Rust core's (`Input`, `Effect`, `Task`, `Wait`, `Lane`), so a trace
of one is a trace of the other. Duplication across the two languages is held to zero by two sources, each read by both
sides:

- **The trace corpus.** A Rust test runs each scenario of the Rust core's own tests, writes the inputs of each run and
  the effects each gave to `tests/mesh_corpora/https_client_core_corpus.json` under `UPDATE_GOLDEN`, and otherwise fails when
  the core's trace differs from the file. A C++ test replays every run: it feeds the inputs to `ClientCore` and compares
  the effects. The corpus records a body's messages as the envelopes they carry and a request's path with its version
  left to the version, since a Rust core's exchange is framed and a C++ one bare (D1): the frame of an envelope that
  names no member and the path's version are the version's rule (§18.2, §22.1), not a decision of the core. A run the
  C++ core does not serve (a frame that names a member of a causal group; a durable receipt's `Carried` and `Held`) is
  listed by name in the C++ test with its reason, and the list is checked against the corpus, so a name that is no run
  is an error.
- **The signature vectors, as the one source of the signature table.** C++ replaces `responseComponents` and
  `requestComponents` with a table of rows in the Rust table's form (signer, field, read from the request a response
  answers, always or when carried), and verifies the statuses of `SIGNED_STATUSES`.
  `tests/mesh/https_signature_cross_language.json` becomes a list of cases, each computed apart from both
  implementations as its one case is now: the closed request it holds, whose bytes do not move; a join; a request under
  an incarnation, with its mark; a request that signs a fresh value; an offer's `200` with its `ETag`; a fence's `412`;
  a refusal `401` that gives a value. The Rust test and the C++ test read every case, and a Rust test fails when a row
  of `TABLE` is not covered, carried and not carried, by some case, so a row added in Rust without its case is red
  before C++ is asked to follow.

**What the C++ client keeps of its own.** Three behaviours of the closed C++ client have no counterpart in the Rust
core, and the generated C++ router relies on each. The C++ core keeps them as settings of its own
(`CoreSettings::retry` until step 10, `tellsRefusedName` and `bearer`), every one off in every run of the corpus, so
the replay compares the Rust core's behaviour and nothing else; the closed client is brought to the Rust core's
everywhere else (step 5). Each is a listed exception with an end:

1. **The retry policy** (deploy.yaml `retry:`, §16.7 row 3). The Rust core hands back what no `200` took
   (`LinkEvent::Unsent`), and its router sends it again under the policy; the generated C++ router hands the policy to
   its client, whose core puts back what may go again and raises row 3 for what may not. It ends with step 10.
   Ended by step 10 (D12): the C++ core hands back what no exchange took with the attempts it was transmitted with,
   and the generated router's `RetryingDispatcher` of the binding sends it again under the policy, counted on from
   them, as the Rust router does; `CoreSettings::retry` and `ClientConfig::retry` are gone, and the policy gives the
   client only its lanes' waits (`ClientConfig::backoff`).
2. **Row 10 for a name the server refused.** The Rust core sends again once what a `401` answered and then refuses
   it (D13), and tells nothing more; the C++ core does the same and tells its router row 10 once per run of refusals,
   which the generated router raises. It ends when the
   Rust core tells a refused name, or the C++ router reads one from what was handed back.
3. **A bearer token read for each exchange.** The Rust core's `Authorization` is fixed when its client starts; the
   C++ core asks its shell to draw the token with each exchange (`Credentials::bearerToken`), so a token the host
   renews is used at once. It ends when the Rust core reads its credential per exchange, or the C++ router restarts
   its client on a renewed token.

The models stand. The protocol of an instance (`docs/formal/OpenInstances.tla`, ADR 0113 D8) and of freshness
(`docs/formal/Freshness.tla`) does not change, and the C++ core is held to the Rust core's trace, which ADR 0115 D13
holds to them. No proof is restated in C++.

### D8. The generator's predicate is split by role

`serves_open_instances` answers two questions as one. It becomes two:

- `runs_as_instance(language)`: Rust and C++. A machine that is itself open (`MeshCodegenInputs::open`) is generated
  where this holds.
- `serves_open_instances(language)`: Rust alone, as now. Every other machine of a deployment that declares an open
  machine is generated where this holds, as now: the serving side needs the router's one lookup, the membership store
  and the completion records (ADR 0113 D3 to D6), which the C++ router does not have.

The refusal keeps its code and its fields (`OpenInstancesUnsupported { machine, backend }`, the machine the open one),
and its message stays true of each refusal that remains, a backend that does not serve an open set of instances. The C++
path of `generate_mesh` reads `open` (`codegen.rs`:1667-1670 stop dropping it), and the template's `https` arm
(`tools/codegen/templates/mesh/cpp/mesh_transport.h.jinja2`: the client's construction at :4808-4890,
`httpsRequestWaits` at :5523 and `onHttpsInbound` at :5544) writes the instance's client: the id from the host, the
router's envelopes stamped with it (Rust's `Router::speak_as_instance`), and the handler of a fence (D9). Addressing an
instance by its origin is the server's and stays Rust's (`serves_instance_origins`,
`sce-build/src/host_processor_analyzer.rs`:769).

### D9. A fence ends what left as row 20, before anything is sent again

The C++ core tells a fence as the Rust core does (`take_fence`). A `412` to an exchange made under the incarnation it
holds, verified under `verify:` when the binding names it, ends the incarnation; every envelope the server had not
acknowledged (carried under it and covered by no `200`, or waiting in the core's outbox) is told to the router once, in
`ClientEvents::fenced` (`std::function<void(std::vector<MeshEnvelope>)>`), and carried no more; the poll lane then joins
anew under a nonce of its own. A `412` of an incarnation the core has left changes nothing.

The generated router, told the fence, raises §16.7 row 20 (`outcomeUnknown`, already `ReasonCode::OutcomeUnknown` in
`sce/include/mesh/CommunicationError.h`) once for each envelope it was told: with `invoke_id` for a request still
waiting on the server, whose correlation it forgets as row 5 forgets one, and with `envelope_id` for any other. It lets
go of each in `WaitingRequests`, so none is sent again. A request the router holds that never reached the client (an
outbound buffer while the binding is not ready) waits on and goes under the next incarnation as a request of its own.

The order is the decision. The C++ router sends its waiting requests again when its client says the server restarted
(`ClientEvents::restarted`, `HttpsClient.h`:234-237; §22.4, "A new incarnation asks again"), and the incarnation the
next join is offered opens a mailbox that numbers anew, which the client reads as such a restart. Were the fenced
requests still waiting then, each would be sent again under the next incarnation and take effect twice. So:

1. The core gives the fence's effect in the step that takes the `412`, and a restart's only in the step of a later
   `200`; the core's steps are one sequence.
2. The shell runs `fenced` while it holds the response it is taking in, as it runs `restarted` now, so the router's
   handler of the fence returns before any later step's effects run.
3. The router forgets and lets go of each fenced request inside that handler, before it returns.

The corpus holds 1 (D7); the router test of step 6 holds 2 and 3, with a scripted client whose fence and restart come
back to back, red if a fenced request is sent again.

### D10. No new diagnostic code

Nothing new is refused. A C++ instance is refused, where it is, by codes that exist:
`mesh/codegen-durable-receipt-unsupported`, `mesh/codegen-open-instances-unsupported`, `mesh/deploy-invalid-instances`,
`mesh/topology-invalid-binding-field`. `acceptance_doc_covers_every_code`, the schema's list of codes and
SCE_ERROR_CONTRACT.md's row do not move. What moves with D8:

- `sce-build/tests/mesh_error_format_json.rs`, `every_backend_but_rust_refuses_a_deployment_with_an_open_machine`
  (:1489): C++ now generates the open machine `client` and still refuses the serving `server`; its expectation is by
  role, and its name says so.
- The same file, `a_backend_that_serves_no_open_machine_refuses_it_by_its_code` (:1538): it runs `--lang cpp` on the
  open machine, which C++ now generates. It is aimed at the serving machine, which C++ still refuses, so the record the
  command line writes keeps its code, stage, spec and machine on the backend whose predicate split.
- `sce-build/src/forge/diagnostic.rs`'s rendered record of the code (:22468-22476) does not move: the error it renders
  (`backend: "cpp"`) is one C++ still makes.
- `docs/SCE_ACCEPTED_SUBSET.md` §2.8, which says a deployment with an open machine is generated for Rust alone
  (:1729-1733), is amended in step 9.

### D11. No wire surface changes its status

Every wire surface this record touches stays `pre-release` (`SCE_WIRE_CONTRACTS.md`): the `https` binding, its signature
profile, the envelope and its key 21. Nothing is added to any of them; C++ comes to write what the Rust instance writes.
A C++ closed client's bytes do not change (the closed vector of D7, byte for byte), and the server sees from a C++
instance only what it sees from a Rust instance that posts bare.

### D12. An envelope handed back keeps its count of attempts

A transport that takes an envelope into a queue of its own and may hand it back unsent (the WebSocket link that
closed before writing it, the `https` exchange that did not deliver it, and the client core's outbox before them)
answers the core's transmission at once, so the core cannot count a later hand-back unless the count travels with the
envelope. Before this record it did not: the Rust core took each hand-back for the envelope's first failure
(`Endpoint::transmit_failed` with `Attempts::default()`), and a send its server kept refusing, or each link closed
on, went again at the first backoff for as long as that lasted, and row 3 was never raised.

The count travels with the envelope both ways. The core hands the transport the attempts made before each
transmission (`Transport::transmit_attempt`; a transport that answers at once keeps nothing of them), the transport
keeps them with what it queued, and hands them back with the envelope (`LinkEvent::Unsent`), from which the core
counts the failure on. Every Rust transport that queues carries them (`wss`, the `https` client and its core's
outbox, the simulated network of `sce-rust-world`), and every one that wraps another hands them on (the pool's
session transport, the reconnecting Zenoh transport). The C++ router and client of step 10 do the same, so the C++
core's own retry policy (D7's first exception) is not needed to end the loop. The Kotlin and Swift endpoints took each
hand-back for a first failure in the same way, and carry the count as Rust's does (`transmitAttempt`, `Unsent` with
its attempts, `transmitFailed` resuming them; Swift's `Attempts` becomes a value, as Rust's is), their WebSocket
clients keeping it with each frame they queue. Go, Python and C11 have no Mesh endpoint with a retry policy, so there
is no count there to lose. The trace corpus records the attempts a
transmission carries and a hand-back returns, so the C++ core is held to carrying them as it is held to the rest.

### D13. A status the server answered is of one class, which says what becomes of what the request carried

Before this record neither core asked what a status said. The Rust core took a `200`, a fence and load shed, and
handed back as not sent everything else a server answered (`client_core.rs` `take_outcome`, :751-829 before D13;
`link.rs` sends a hand-back again under the policy, :81-90), so under `retry:` a request its server had refused for
good (a `404` for a name it has no binding for, a `400`, a `401` for a credential that stays wrong) was sent again
until the policy ran out, every time costing the server the policy's attempts; the C++ router of step 10 did the same,
and SCE_MESH.md §22.4 said it ("as `404`" for every refusal). RFC 9110 section 15.5 makes a 4xx the server's answer
about the request, which the same request sent again does not change, save where a status says otherwise; section 15.6
makes a 5xx a failure of the server, which may pass. Each status is therefore of one class:

| Class | Statuses | What the status says | What becomes of what the request carried |
|---|---|---|---|
| taken | `200` | the binding's one answer that takes in (§22.3; RFC 9110 section 15.3.1) | taken in |
| shed | `429`, `503` | load shed, for this client or for all, with `Retry-After` (RFC 6585 section 4; RFC 9110 sections 15.6.4 and 10.2.3) | put back first and sent again after `Retry-After`, no attempt counted, as it is no failure |
| retry | `408`, `421`, `425`, `500`, `502`, `504`, `506` to `599` | the same request may be taken later: it timed out (RFC 9110 section 15.5.9), reached a server that cannot answer for the origin and may go on another connection (15.5.20), came before the handshake was whole (RFC 8470 section 5.2), or met a server or a gateway that failed (15.6.1, 15.6.3, 15.6.5); a 5xx RFC 9110 does not name is read as `500` (section 15) | handed back as not sent with its attempts (`LinkEvent::Unsent`, D12): sent again under `retry:`, row 3 past the last retry, row 2 without a policy; the lane waits its backoff |
| credential | `401` | the credentials were refused, and the request may be repeated under new or replaced ones (RFC 9110 section 15.5.2) | under `sign:`, a refusal that gives a fresh value is §22.9's (D6); otherwise each envelope is sent once more, first, after the lane's backoff, under the credential as it then stands, that send counted as a failed attempt; refused again, it is final |
| smaller | `413` | the content is larger than the server takes (RFC 9110 section 15.5.14) | a request of more than one envelope sends each again alone, at once, no attempt counted, since the split is the client's own bound; one envelope alone is final |
| fence | `412` | a precondition of the request did not hold (RFC 9110 section 15.5.13) | under an incarnation, the fence of D9 and §22.8; otherwise final |
| final | every other status, `400`, `404`, `405`, `415`, `501` and `505` among them, a 1xx, a 2xx other than `200` and a 3xx | the server's answer about this request: a client error (RFC 9110 section 15.5; a 4xx it does not name is read as `400`, section 15), a method or a version the server will not serve (15.6.2, 15.6.6), or a success or a redirect the binding never answers (§22.3; the client follows no redirect) | refused for good with its attempts (`LinkEvent::Refused`, with the status): row 3 at once under `retry:`, the refused send counted, row 2 without a policy; the lane waits its backoff |

- **One table, read by every lane that has an `https` Mesh client.** `tests/mesh/https_status_classes.json` holds the
  class of every status the table names and of each end of every range; the Rust test
  `every_status_is_of_the_class_the_shared_vector_gives` (`client_core.rs`) and the C++ test
  `HttpsClientCoreCorpus.EveryStatusIsOfTheClassTheSharedVectorGives` read every case, so a class changed in one core
  alone is red in its lane, and the trace corpus holds what each class does. Rust and C++ are the two lanes with such
  a client. Kotlin and Swift have a Mesh endpoint whose one client is WebSocket (`WssClient`), which answers no
  status after the upgrade; Go, Python and C11 have no Mesh endpoint, their `http` code being the SCXML BasicHTTP
  processor. A lane that gains an `https` Mesh client reads the vector.
- **A credential that stays wrong ends.** The one send again after a `401` is counted on the envelope's attempts
  (`Attempts::failed` in Rust, `made + 1` in C++) and marked on it, so a second `401` of it, or a count that cannot
  go on, is final: the send ends in row 3 with both sends counted, or in row 2 without a policy, rather than going
  again for as long as the credential is wrong. The core sends it once more whatever the policy, as a hand-back of
  the core's own; a binding without `retry:` therefore makes two sends of an envelope a credential refuses. The C++
  core tells its router row 10 once per run of refusals before that send, as D7's second exception keeps.
- **The routers.** Rust's link gives a `Refused` to `Endpoint::peer_refused`, with the words `HTTP <status>`, as a
  failure that is not retried, which ends in row 3 counted on from the attempts, or row 2. The generated C++ router
  is told it by `ClientEvents::refused` and gives it to `RetryingDispatcher::refusedBack`, which ends a retry of the
  id still pending and raises row 3 the same way; a C++ host that sets no `refused` gets row 2 through `fault`. The
  browser node's core tells its script `refused` with the peer, the envelope and the status.
- **A refused envelope is a dead letter wherever it is kept.** A final status refuses the envelope for good, so
  nothing keeps it to send again; without this, every keeper below sent it again forever and the row was never
  raised, the defect this record removes from the retry policy. Under `receipt: durable` in Rust the endpoint
  (`Endpoint::peer_refused`) has the router hold the envelope no more (`Router::refused`, by its sequence number, as
  an acknowledgement does) and raises its row once, row 3 counted on from its attempts or row 2 without a policy. The
  row and the envelope's leaving are applied together and sealed into the same checkpoint, so a restore from it
  neither sends the envelope nor raises the row again, and a restore from one sealed before the refusal sends the
  envelope once more, whose refusal is then the one row of that history: the refusal is one transaction with what
  records it. The browser node's script releases the envelope from its store on `refused` and, once that write is
  complete, publishes `{tell: "refused", peer, envelope, status}` to its pages once, so no page carries it again.
  SCE_MESH.md §10.11 gains the rule.
- **Attempts carried across hand-backs** stay as D12 has them: every class that sends an envelope again carries its
  attempts, and `Attempts` (`outbound/gate.rs`) and its proof do not change.

### Not in scope

A durable receipt and a checkpoint for the generated C++ router (D2: a record of its own, the owner's); a C++ server of
an open machine; an instance on Kotlin, Swift, Go, Python or C11, each of which keeps refusing by name until a consumer
needs it (ADR 0109 D0); a person behind a C++ instance (ADR 0116, after D2's record); ADR 0153's blobs from C++; and
every limit of one application.

## Consequences

- A device whose program is generated for C++ joins a Rust server as an instance it was never listed as, and is fenced,
  told the outcome it cannot know, and joins again, as a Rust instance is.
- The C++ client gains a core with no thread. Its closed behaviour is first kept as it is (step 2), then brought to the
  Rust core's wherever the corpus shows them apart (step 5), each such change named in that landing.
- A C++ host that implements `Credentials` changes its signatures once (D4).
- Two more corpora are read in two languages. A change of the Rust core's trace or of the freshness rules writes them
  again in the same commit and turns the C++ replay red until C++ follows.
- What a transport receipt does not give is unchanged and stated: a C++ instance's request repeated past the window is
  new, and a fenced request's effect is not known.

## Alternatives rejected

- **Version 2 (`framed`) for C++.** It would add §18.2's frame reader and writer to the C++ client for a member field no
  instance uses, and either change the closed C++ client's bytes or split its form by binding. The server takes the pair
  under 1.
- **The Rust core linked into C++** (a C ABI over `client_core`, built into the C++ runtime). The C++ runtime and its
  consumers build with no Rust toolchain, and the embedded C++ package would carry a Rust static library for every
  target. One implementation would be had at the price of a toolchain every C++ consumer then needs.
- **An amendment of ADR 0113 D7 alone** (`serves_open_instances` true for C++). It would generate a C++ machine that
  cannot join, posts under its machine's name, reads a fence as a refusal and signs no `If-Match` or fresh value, so a
  `key` server refuses it; under `bearer` it would send a fenced request again under the next incarnation through
  `restarted`: the double effect D9 exists to prevent.
- **One instance per host, `Credentials` as it is.** D4.
- **A C++ table checked against a copy of the Rust table.** Two copies kept equal by whoever reads them. The vectors are
  computed apart from both and fail either side that parts from them.

## Order of work

Each step lands alone with the tests that fail without it, in the lane named. A step that adds a file a test reads
widens that lane's filter in the same commit (`tools/git-hooks/gate_registry.py` and the workflow's `paths:`). No C++
header it edits is an input of the embed manifest (`embed/MANIFEST.inputs` names nothing under `sce/include/mesh/`), so
each step commits whole.

0. This record, accepted. The path of §22.1 and of §10.9 invariant 11 corrected (proposed beside this record).
1. **The signature table** (D7). The C++ rows; `SIGNED_STATUSES`; the verification of a refusal; a response's
   `sce-mesh-epoch` covered when carried; the vector file a list of D7's cases. Tests:
   `backends/rust/mesh/tests/https_signature_cross_language.rs` over every case and the coverage of `TABLE` (lane
   `workspace-tests`); `tests/mesh/HttpsSignatureTest.cpp` over every case (ctest `mesh_https_signature_verification`,
   lane `cpp-suite`). Red if the closed case's bytes move.
2. **The C++ core separated**, with no change of behaviour: `ClientCore`, and `Client` its shell. Tests:
   `tests/mesh/HttpsClientTest.cpp` unchanged and passing (ctest `mesh_https_client_verification`), and the core's own
   tests over its inputs and effects (`cpp-suite`).
3. **Freshness** (D6): `FreshStep`, the core's refusal and value, the corpus and its writer. Tests: the Rust corpus test
   (`workspace-tests`) and the C++ replay (`cpp-suite`).
4. **Envelope key 21 in C++.** `MeshEnvelope::instance`, mapped by `MeshEnvelopeCodec.cpp` (:179-230); nothing is
   generated again, the generated codec holds the field. Tests: `tests/mesh/MeshEnvelopeCodecTest.cpp`, a round trip
   with and without an instance and the bytes of an envelope a Rust instance wrote (`cpp-suite`).
5. **Membership in the C++ core** (D3, D4, D5's `key`, the core's half of D9). `ClientHost::instance`, `isInstanceId`,
   `drawInstanceId`; `exchangeUrl` with the instance; the join and its nonce, the offer, `If-Match` and `Sce-Mesh-Mark`
   by the Rust core's rule (`carrying`: the lowest `sequence_no` of what is carried and not covered, or one past the
   highest carried, 1 while nothing carried is numbered); the fence and `ClientEvents::fenced`; `Credentials` by pair,
   with its section of the migration guide; the trace corpus and its writer; the corpus of ids. Tests: the Rust writers
   (`workspace-tests`), the C++ replays and the ids (`cpp-suite`).
   The closed client takes the Rust core's behaviour wherever the two part, each change named in the landing: the
   first poll after a wait of no time; the headers in the Rust core's order, with no `Accept`; a send bounded by the
   binding's `max_body_bytes` rather than a count, and a `413` handed back as any refusal is (amended by D13: each
   envelope is sent again alone, and one alone is refused); readiness ended only when the client was ready; a stop
   that hands back what waits and tells the server lost; an envelope that does not decode handed on for the router to
   raise; a dated `Retry-After` waited until; a `200` that names no incarnation taken nothing of. D7's exceptions stay.
6. **The generator and the template** (D8, the router's half of D9). Tests: `sce-build/tests/mesh_error_format_json.rs`
   as D10 says (`workspace-tests`); a generated C++ instance router against a scripted client, a fence and a restart
   back to back, red if a fenced request is sent again, and the router's refusals of an id missing, malformed or not
   asked for (`cpp-suite`). The committed C++ the template writes is generated again by the session that merges.
7. **The cross-language test**, `tests/mesh/open_instances/`. A server example of `sce-rust-mesh` modelled on
   `https_echo` (which serves names, not instances, and keeps no membership): an open machine with `members:` and a
   store, under `key`, `install` and `bearer`, that prints one line of JSON before it serves and ends an instance's
   incarnation in its store when its standard input says so (`end_revoked(Revocation::Instance(..))`, as the server
   suite's `EndingBeforeASend` ends one in its process). A Rust instance and a C++ instance each run one scenario: a
   join, a request, a request left waiting, the fence, row 20, the next join, a request answered. What the server saw
   and what each instance was told are normalised and compared, per authenticator; `mtls` joins once the server's check
   names a pair (D5). ctest `mesh_https_open_instance_cross_language`, registered where the build finds cargo as
   `cmake/SCEBuildLowering.cmake` finds it, lane `cpp-suite`.
8. **The adapters.** The C++ kit (`tests/mesh/https_kit`) gains cases that a `412` reaches the client whole and that
   `ETag` and `If-Match` pass both ways: libcurl in `cpp-suite` (`mesh_https_curl_adapter_conformance`); WinHTTP
   (`mesh_https_winhttp_adapter_conformance`) has no CI job (`docs/SCE_SERVER_DEPLOY.md` section 0) and is run on a
   Windows host by hand, its result recorded in the landing.
9. **The documents** named in "Amends", each with its "Amended by: ADR 0181" line: SCE_MESH.md §10.9 invariant 11 and
   §19 (an instance's host is Rust's or C++'s), §16.7 row 20 (raised by both clients), §22.8's table, §22.9 (a response
   covers `sce-mesh-epoch` when it carries it, as the table says, and the C++ implementation of every row), the
   paragraph of key 21; `docs/SCE_ACCEPTED_SUBSET.md` §2.8; `docs/SCE_SERVER_DEPLOY.md` section 0; ADR 0113, ADR 0117
   and ADR 0109.
10. **Retry in the C++ router.** The generated C++ router sends again under `retry:` what its client hands back, as the
    Rust router does, and the C++ core's retry policy goes (D7's first exception). Tests: the hand-back cases of
    `RetryingDispatcherTest`; the router generated from `tests/mesh/https_instance/deploy_retry.yaml` against a
    scripted server (`mesh_https_instance_retry_router_verification`); and the corpus replay, which reads the attempts
    each transmission carries and each hand-back returns (D12).

11. **The status classes** (D13). Both cores class a status by one table and the routers end a refused send at once.
    Tests: `tests/mesh/https_status_classes.json` read by `every_status_is_of_the_class_the_shared_vector_gives` and
    `HttpsClientCoreCorpus.EveryStatusIsOfTheClassTheSharedVectorGives`; the cores' tests of a final status, a
    refused credential and a `413`; the Rust client's and the C++ instance router's sends given up after one exchange
    (`404`), after one counted retry (`401`) and after the policy's retries (`408`, `500`, `502`); and
    `RetryingDispatcherTest.ARefusalIsRowThreeAtOnceWithTheRefusedSendCounted`; the dead letter under durable receipt,
    with a restore after the refusal and one from before it (`checkpoint.rs`,
    `a_durable_envelope_refused_for_good_leaves_as_a_dead_letter`), and the browser node's kit case "what its server
    refused for good leaves the store".

Step 3 needs step 2. Step 5 needs steps 1 to 4, step 6 needs step 5, and step 7 needs step 6; step 8 may land after step
5, step 10 after step 6, and step 11 after step 10.

## Risks

1. **A fenced request sent again.** D9's order. Held by the corpus (the core) and step 6's router test; step 7 checks
   that the server took the fenced request at most once.
2. **When readiness begins.** The Rust core is ready at the first `200` under the offered incarnation, not at the
   offer's (`client_core.rs`:709-734). A C++ shell that called `ready` at the offer would release an outbound buffer
   before the instance is a member. The corpus holds the moment.
3. **An id that changes.** A host that draws a new id at each start is a new instance each time, its credential pinned
   anew (`install`, `key`) and its old incarnations left to their lease. D3 has the host keep the id with its
   credentials; `drawInstanceId` is for a first start, as its documentation says.
4. **A response's epoch row from always to when carried.** For a closed client every signed response is a `200`, which
   always carries the epoch (§22.2), so its bytes do not move; the closed vector holds that. SCE_MESH.md §22.9 lists
   `sce-mesh-epoch` without the condition, against the Rust table; step 9 makes the text the table's.
5. **How a test makes a fence.** The tree has two ways, both in the server suite: a lease that runs out
   (`an_instance_whose_lease_ran_out_is_fenced_and_joins_again`, `lease_ms: 1000`) and the store ending an incarnation
   (`end_revoked(Revocation::Instance(..))`, `EndingBeforeASend`). Step 7's server takes the second as a command, so the
   fence falls where the scenario puts it rather than when a clock says.
6. **The closed C++ client where the corpus parts from it.** Step 5 replays every run, closed ones among them, so
   wherever the closed C++ client does today what the Rust core does not, C++ moves to the Rust core's behaviour (the
   reference, ADR 0109 D0), named in that landing, or the run is listed with its reason (D7). A list that grows without
   reasons is the failure, and the list is checked against the corpus.
7. **WinHTTP has no CI job.** Step 8 runs it by hand; until a Windows lane exists, an adapter change that breaks `412`
   there is found on a host, not in CI.

## Open questions

1. A machine of a deployment that declares an open machine, which neither is that machine nor is bound to it, is refused
   on C++ now and stays refused (D8): it is judged as the serving side is. Judging it by the role it has, which is none,
   would generate it on every backend, which widens backends no consumer asked for; it is decided when a consumer has
   such a machine.
2. The durable receipt of the generated C++ router (D2): the owner's, in a record of its own.
