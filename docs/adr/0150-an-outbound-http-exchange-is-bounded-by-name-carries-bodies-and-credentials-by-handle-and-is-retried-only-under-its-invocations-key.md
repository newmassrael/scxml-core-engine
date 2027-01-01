# ADR 0150 — An outbound HTTP exchange is bounded by name, carries large bodies and credentials by handle, and is retried only under its invocation's key

- Status: Accepted (2026-11-28) under the owner's standing rule (the most long-term correct, textbook structure, cost
  ignored), by the main session the owner delegated the decision to, after an independent review; amended on
  acceptance as listed in "Amended on acceptance".
- Date: 2026-11-27
- Landed: step 2 of "Order of work" (2026-12-21), on all seven lanes: each reference host answers a start with
  `restarted` set of a `sce-host-http-fetch` `POST` or `PATCH` `outcome_unknown`, sends nothing, and sends every
  other method again; `outcome_unknown` joins the metrics' failure codes; a host-features scenario step may
  `restore` the machine, and `tests/host_features/scenarios/static_host_http.json` restores a held `POST`, `GET` and
  `PATCH`, replayed by the Rust, Kotlin, Go, Python, Swift, C++ and C drivers (the Interpreter, which keeps no saved
  state, replays it up to its first restore). Step 3 (2026-12-21), on all seven lanes: the incarnation of a root
  session, drawn with its id or given by its host with the id (see "Amendment, 2026-12-21"), is held by every session
  of its tree, carried by every request to a host, written once at the root of the saved state (format 5, read beside
  formats 1 to 4), and taken by each reference host's first result of a put-if, and by a key's generation and a
  token's tag on the hosts that serve sections 13 and 14; a format-4 state
  restores with the identity it had, none; the Rust and C++ hosts agree byte for byte on the token of an identity
  with an incarnation (`backends/rust/host-features/tests/credentials.rs`, `AStandardHostCredentials`). The session
  store's layout 19 keys a put-if's first result and an audit append's sequence by the identity with its
  incarnation, a row of an earlier layout by the identity with none. Step 4 (2026-12-21), on all seven lanes: the two
  records name their five bounds; `http_response_head` (65536) and `http_stream_body` (67108864) are the transport's
  bounds of the table `TRANSPORT_BOUNDS` (`sce-build/src/forge/standard_host.rs`), which a machine that runs a fetch
  declares among its bounds beside its records' (Swift now declares its bounds too, as `<Machine>Limits`); the
  relations `http_response_headers` at most `http_response_head` and `http_response_body` at most `http_stream_body`
  at most 2^30 are rows of `BOUND_RELATIONS`, refused by `codegen/standard-host-bound-relation` with the `--limit`
  that repairs them; each reference host holds the six numbers it judges by (Rust and C++ `NamedBounds`, Go
  `NamedBounds`, Kotlin and Python `NamedBounds`, Swift `HostNamedBounds`, C `sce_hf_named_bounds_t`), refuses a
  request past one and fails a response past one `response_too_large`; and the network transports read a body and,
  where the client lets them, a head to those numbers (Rust `NetworkSettings::bounded_by`, C++
  `CurlTransportSettings::boundedBy`, Go `NewNetTransportBoundedBy`, Kotlin `JavaHttpTransport`, Python
  `HttpTransport`). Step 5 (2026-12-22), on Rust (D7): `sce-host-http-exchange` with text bodies, its records
  `http_exchange_request` and `http_exchange_result` at the bounds a fetch names, and a row of the standard types
  table served by Rust, refused by name on every other lane; the reference host keeps each request before its first
  attempt under the invocation's identity (`ExchangeStore`, the session store's layout 20, sealed under `Sealed`),
  sends a kept request on a repeat, waits by the Mesh's `retry_next_backoff` and `retry_jittered`, spells the
  `Idempotency-Key` from the key ring's idempotency key (`sce_rust_crypto::idempotency`), and serves the
  operation only when given the deployment's `ExchangePolicy`; see "Amendment, 2026-12-22". Step 6 (2026-12-22), on
  Rust: the request names a `credential` (`string[64]`) the deployment configured (`OutboundCredential`, one of the
  five kinds, presented to the origins it names), whose secrets the operator provisions (`provision_credential`)
  into the outbound credential store (`OutboundCredentialStore`, the session store's layout 21, sealed under
  `Sealed`); the host writes its header at each attempt, refreshes an access token before `refresh_before_s` and
  after a `401` with `invalid_token`, redeems a rotating refresh token once across the processes that share the
  store, refuses a document's credential headers and leaves a server's `Set-Cookie` out of the result;
  `credential_refused` and `credential_unavailable` join the exchange's and the metrics' failure codes; see
  "Amendment, 2026-12-22, step 6". A kept request deleted by the write that keeps its invocation's end (2026-12-27),
  on Rust, whose session store alone keeps one; see "Amendment, 2026-12-27". The credentials of a generated server
  (2026-12-27): its deployment states them and each start provisions them from the places its configuration names
  (D5, "A start takes no rotation back"; ADR 0243, step 7). Steps 7 to 9
  (2027-01-02), on Rust: `sce-host-blob-put`, `sce-host-blob-read` and `sce-host-blob-release`, an exchange that
  streams its body from a blob and its response into one, and a multipart form (`sce:form`), over the store of ADR 0153,
  in a host given its blobs and in a generated server (`servers.<name>.blob_bytes`); see "Amendment, 2027-01-02".
- Amended by: ADR 0153 (D1 to D5 and D7), in D2, D3 and Open question 2, as its "What ADR 0150 must change" says,
  which D2 here is written in; and by its step 7, in D2: what an invocation that made a blob completed with is kept,
  and a repeat is answered with it. See "Amendment, 2027-01-02".
- Amended by: ADR 0243 (accepted 2026-12-21, step 6 of its order of work), D6: an exchange a call of a seam makes for
  the entry of a journal (`sce:for`) is identified by the entry, the array `["fact", store identity, position, machine,
  seam, operation]`, in place of the identity of its invocation, and its `Idempotency-Key` is drawn from that array.
  Its request (the session store's layout 22) is kept until the write that takes the session past the entry or removes
  it, so every start for one entry sends the bytes the first one sent. An invocation that carries no entry keeps D6 as
  it is.
- Written under the owner's scope rule of 2026-11-22: built on the backend a consumer needs, Rust first; the contract is
  general; what is special to one application stays in the application.
- Amends (each amended document gains an "Amended by: ADR 0150" line in the landing that moves it):
  - `docs/SCE_HOST_FEATURES.md` section 1: the identity of an invocation gains the session's incarnation (D6); a host
    repeats an operation only as its request states, and once after a credential refresh (D5, D6); the failure
    `outcome_unknown` is the one code that does not say nothing changed (D6).
  - Section 3 (the put-if's first result), section 13 (key generation) and section 14 (the token's tag, now the
    deterministic CBOR array `[session id, incarnation, invoke id, start, name]`): each keeps the identity of section 1,
    so each takes the incarnation (D6).
  - Section 5: the named bounds and their relations (D1); `sce-host-http-fetch` started again after a restore (D6);
    the new operation (D3 to D6).
  - Sections 7 to 9: the lanes, the scenarios, what is not provided.
  - Two new sections, blobs (D2) and outbound credentials (D5), numbered with the next free numbers of the document
    when this record lands. Section 16 is the event journal (ADR 0114).
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15: the saved state holds the session's incarnation (D6).
  - `stdlib/host/http_fetch_request.scxml` and `http_fetch_result.scxml` (D1).
  - ADR 0109 Open question 7: a store of blobs now exists (ADR 0153); signing one stays a record of its own.
  - ADR 0153 amends this record's D2, and D2 below is written in the form ADR 0153's "What ADR 0150 must change"
    gives it.
- Scope: the contract names no language. D1, and the incarnation and the restart rule of `sce-host-http-fetch` (D6),
  change what every lane's runtime and reference host serves, so they land on all seven. D2 to D6's new operations are
  built in the Rust host core (`sce-rust-host-features`, `sce-rust-host-http`, `sce-rust-session-store`) and
  `sce-build`; every other lane refuses them by name (D7).
- Related: ADR 0050 (a bound read by name), ADR 0077 (a bound is part of a type), ADR 0107 D4 (the identity of an
  invocation, a repeat answered with the first answer) and D6 (the conditional write), ADR 0109 (D0 the lanes, D3
  credentials, D4 the destination policy, D7 the key ring, D8 sealing at rest, D14 the audit log and
  `sce:sensitivity`, D17 named bounds of host records and their relations, Open question 7), ADR 0113 (at most once by
  the operation's identity), ADR 0114 (section 16, the event journal), ADR 0152 and ADR 0153 (the session store's
  layouts; the blob store), ADR 0158 (the message catalog, which numbers a new section of the same document).

## Amended on acceptance

Each line is one amendment of the independent review of 2026-11-28, decided by the main session.

1. D2 is written in ADR 0153's form: an address by SHA-256 in the store, a keyed handle per holder, a grant that ends
   with its holder, `sce:max-size` on every `record:BlobRef`, `body_blob` a `record:BlobRef`, chunks of 2^20 bytes
   sealed by chunks; "a blob shared between sessions or handed to a child" leaves "Not in scope" (review item 1).
2. The identity hashed into the key gains the session's incarnation, 16 random bytes drawn when the session is
   created and kept in its saved state; section 14's token tags take it too (review item 2).
3. The host keeps the request it first sent under the identity, and every repeat sends those same bytes (review item 3).
4. A POST or PATCH without a key, started again after a restore, completes with the new outcome `outcome_unknown` and
   is never sent again; `sce-host-http-fetch` ignoring `restarted` today is a defect the order of work repays first
   (review item 4).
5. `idempotency_window_ms`, written by the deployment with no default: a repeat past it completes `outcome_unknown`
   (review item 5).
6. The repeated outcomes are the transient ones; `409` is repeated for a keyed request; `400` and `422` are answers;
   the Idempotency-Key draft is cited as work in progress with its revision (review item 6).
7. A `Retry-After` longer than `retry_max_ms`, or a wait past the deadline, completes with the last attempt's outcome;
   the resend after a `401` refresh is not counted against `retry_max` and is recorded in `attempts` (review item 7).
8. A refresh token is redeemed by a conditional write on its generation; the window a crash leaves is stated; the
   `oauth2-refresh` kind carries client authentication (review item 8).
9. D1 no longer claims that no byte moves for the transport: the transport's bounds are their own named bounds, held
   to the records' by relations `codegen/standard-host-bound-relation` checks (review item 9).
10. The new sections take the next free numbers when this lands; the session store's layouts are assigned in landing
    order across ADR 0150, ADR 0152 and ADR 0153 (review item 10 and its cross-record finding).
11. Sources added: Dennis and Van Horn for the capability discipline, Hohpe and Woolf's Claim Check, Brooker's venue,
    RFC 9110 section 9.2.2's sentence quoted (review item 11).
12. D7 cites the owner's Rust-first scope rule of 2026-11-22, under which C++ is deferred against ADR 0109 D0 (review,
    "Conflicts with other records").

## Amendment, 2026-12-21: the incarnation is drawn with the id, by the seam that gives the id

Decided by the main session when step 3 was built; D6 already says the substance, and this records how each lane
holds it and corrects a premise of the brief that built it.

1. **One source, one seam.** The incarnation is part of a root session's identity and is drawn with its id, from the
   source the id is drawn from, and a host that gives the id gives it through the same entry: Rust
   `new_with_identity` and `open_with_identity` (a target without the operating system's randomness has no drawing
   constructor, and its host gives both), Kotlin the machine's constructor parameter `incarnation` beside `sessionId`, Go
   `SetSessionIdentity`, Python `create_engine(..., incarnation=)`, Swift `setSessionIdentity`, C++
   `bindSessionIdentity`, and C11 `<machine>_init_with_session_identity`. The C11 runtime reads no source of
   randomness, so a C11 root given an id alone holds no incarnation, as one restored from a state saved before
   format 5 holds none. No second random source is added, and no test-only member enters the saved state.
2. **A test fixes the incarnation as it fixes the id.** The shared saved texts name their root `fixture-root` with the
   incarnation of the bytes 0 to 15, `000102030405060708090a0b0c0d0e0f`, and a test that holds a run to those texts
   gives both through the lane's identity entry. Nothing is seeded.
3. **Nothing is drawn for a key or a token.** An idempotency key (D6) and a token (section 14) are HMAC-SHA-256 tags,
   under a key of the key ring, of the deterministic CBOR identity array; the only bytes drawn are the incarnation's,
   when the session is made. The array has one encoding, `sce_rust_crypto::credential::identity_array` in Rust and
   `SCE::StandardHost::identityArray` in C++ (`sce/include/host/CoseHost.h`), and an identity without an
   incarnation is the array without the member, so a token issued before is issued again as it was.
4. **Format 5.** The saved-state surface is `pre-release` (SCE_WIRE_CONTRACTS.md), so the format moves to 5: the root
   writes `incarnation` after `sessionid`, a child writes none and is refused if it holds one, and every backend
   reads formats 1 to 4 as before, a format-4 text as format 5 with no incarnation
   (`sce-build/tests/fixtures/static_datamodel/saved/format4/` and `host_processor/saved/format4/`).

## Amendment, 2026-12-22: a kept request outlives its invocation, and a host learns its deadline

Decided by the main session's delegate when step 5 was built; each item amends D3 or D6 where it says.

1. **A kept request is kept until its session is removed**, not dropped when the invocation ends (D6; amended again by
   "Amendment, 2026-12-27", which has the pool, that does know when an end is durable, delete it). The end of an
   invocation, its result taken in or its cancellation, is durable only once a checkpoint that records it is: a
   process that stops in between is restored from the checkpoint before, which starts the invocation again under its
   number. A request dropped at the end would make that start a first start, and a keyless `POST` would be sent
   twice. The host cannot tell when an end is durable; the removal of the session is the point after which no
   checkpoint of it is restored, so the store deletes the requests of the session's identities in the transaction
   that removes it (`ExchangeStore`, layout 20). What a session keeps grows with its exchanges, and ends with it.
2. **A host learns its deadline.** The runtime hands a host the milliseconds the invocation's `_sce_deadline_ms` left
   when it was started (`HostInvokeRequest::deadline_ms`, a restore handing what was left when it started it again).
   `_sce_deadline_ms` stays the engine's and no field of the request; a host that waits within an operation, as an
   exchange does between its attempts, makes no wait that would end past it. Section 1's "a host does not receive it"
   reads so. The Rust runtime hands it; a lane hands it when it serves an operation that waits.
3. **`unavailable` joins the exchange's failure codes** (D3): the store of kept requests or the clock could not be
   read, or the key ring made no key, before anything was sent, so nothing was.
4. **Two refusals join D6's** (`invalid_argument`): a retry (`retry_max` above 0) whose first wait is 0 or whose
   longest is below the first, the preconditions of `retry_next_backoff` and `retry_jittered`; and a request with
   `idempotent` true whose document writes `Idempotency-Key` itself, the field the host writes.
5. **The deployment's policy.** `idempotency_window_ms` and the spread of each wait (`jitter_pct`, 0 to 100, as the
   Mesh's `backoff_jitter_pct`) are the deployment's `ExchangePolicy` (Rust `ReferenceHost::set_exchange_policy`).
   A host given none does not serve the operation: it registers no invoker of it, and a start of it is answered as a
   start of a type no invoker serves.
6. **The records grow with the steps that serve them.** Step 5's records carry text bodies; `credential` (D5) joins
   the request in step 6, `body_blob`, `response_to_blob` and the result's `body_blob` (D2, D3) in step 7, and
   `form` (D4) in step 8, each with the host that serves it.

## Amendment, 2026-12-22, step 6: a refresh is claimed before the token endpoint is called

Decided by the main session's delegate when step 6 was built; each item amends D5 where it says.

1. **A refresh claims the credential before it calls the endpoint.** D5's conditional write, made after the token
   endpoint answered, does not keep two processes from both calling it with the token they both read: each would
   redeem it, and only the second write would be refused. So the conditional write is made twice. The first claims the
   row over the generation the process read, with a time until which it holds it (60 seconds, longer than a token
   endpoint takes to answer); only a process whose claim is written calls the endpoint, and it writes the tokens the
   endpoint answered over the generation of its claim. A process that finds the row claimed reads it again until the
   claim's write moved it, and uses the token it wrote; a claim that lapses, its process stopped, is taken by the next
   refresh. A process whose write over its claim is refused (its claim lapsed and another took it) reads the token the
   other wrote. D5's window that cannot be closed is still there: a process that stops after the endpoint answered and
   before its write leaves the spent token in the store.
2. **The store keeps a credential as one opaque value by its name** (`OutboundCredentialStore`, layout 21): the
   secrets as the host writes them (the provisioned secret, the refresh token it redeems next and the access token it
   obtained last), when that access token expires, until when a refresh is claimed, and a generation every write but a
   re-seal moves on, a number of the store's counter, so a credential removed and provisioned again takes none it
   had. `Sealed` keeps the name as its entry and seals the secrets; the expiry, the claim and the generation stay in
   the clear, as a conditional write needs them.
3. **What the deployment configures and what the operator provisions.** A credential's name (at most 64 bytes, the
   bound of the request's `credential`), kind, origins (each a scheme, a host and a port, no path), a `basic` user,
   a `header` field and a token endpoint (`https`, its client id and `refresh_before_s`) are the host's
   configuration; a configuration whose field is one the host writes, whose user holds a colon or whose endpoint is
   not `https` is not made. The secrets are provisioned into the store. A client authenticates to its token endpoint
   by HTTP Basic, its id and secret form-encoded (RFC 6749 section 2.3.1); an answer is taken only with
   `token_type` `Bearer`, and one without `expires_in` is used until a server rejects it.
4. **Which failure is which.** A name no credential is configured under, or a URL whose origin the credential does
   not name, fails `credential_refused` before the request is kept, so a refused request is not the mark that it may
   have been sent; a credential not provisioned, a store that could not be read, and a token endpoint that refused or
   did not answer fail `credential_unavailable`. Both join the metrics' failure codes (Rust `HostFailure`, C++
   `kHostFailureCodes`, `tests/metrics/metric_names.json`).
5. **The refusals of D5 hold on every exchange.** `Authorization`, `Proxy-Authorization` and `Cookie` are refused
   whether or not the request names a credential; the field of a `header` credential is refused when the request
   names that credential, and is the document's otherwise.
6. **Only a kind that obtains its token is refreshed on a `401`**: a static bearer token answered `invalid_token`
   has nothing to obtain, and the `401` is the answer.

## Amendment, 2026-12-27: a kept request is deleted by the write that keeps its invocation's end

Decided by the main session's delegate for the worked deployment of ADR 0243 (step 7 of its order of work), whose
machines never end: item 1 of "Amendment, 2026-12-22" deletes the requests of a session with the session, so a session
that pulls or carries facts out for as long as its server runs kept the request of every call it ever made. This
amendment replaces that item.

**The question.** A store may delete the request kept under an operation's identity once no start of the operation can
come that reads the store after the deletion. Such a start would find no request, take itself for the first, and send
what it is handed: for a request without a key a second effect; for a keyed one another body under a key the server
knows, or the same one kept again at a later time, from which the server's window would then be counted.

**The rule.** A process holds a session under a lease, whose number a store never gives twice and only raises (ADR
0107 D3). Let it write the session under that lease, keeping a checkpoint or removing the session. The write deletes
the request of an operation, in its transaction, when

- **(a) the session goes on without it.** For an invocation, the checkpoint does not hold that start of it running, in
  the session or in a child at any depth; for a call made for the entry of a journal (ADR 0243 D6), the session, as
  the checkpoint keeps it, is past the entry. A session that is removed goes on with none.
- **(b) no start of it is in hand.** A start is in hand from the moment the engine makes it until what runs it has
  returned, whether or not the session still waits for it: a call that was cancelled, or whose deadline passed, runs
  on. The request of one in hand stays, and a later write for which (a) and (b) hold deletes it.

and a store keeps a request only under the lease that is held: the keep names the lease its session is held under, and
the store refuses it, in the transaction that would keep it, when that lease is not the one held. A start whose keep is
refused completes `unavailable`, nothing sent.

**Why no start comes after the deletion.** Take a start of the operation that asks the store after the write W deleted
its request, and the lease it was made under.

1. *A lease before W's.* Its process lost the session. The lease held is W's or a later one, or none, so its keep is
   refused and it sends nothing.
2. *W's lease.* Made before W, it had returned by W, by (b), and asks nothing more. Made after W, it is made by an
   engine that has gone on from the state W kept. An invocation's next start takes the next number of its `<invoke>`, a
   count that only rises, and a child started again has another session id, which holds the number of the child's own
   start: it is another operation. A journal's entries are taken in order and each once, so no call is made for one the
   session is past. A session that was removed starts nothing, and a keep for it is refused from the moment its removal
   begins, so one in hand then keeps nothing after it.
3. *A later lease.* Its process restored the session from the checkpoint W kept or a later one. The restore starts again
   what that checkpoint holds running, which by (a) and 2 is not the operation, and the document's starts after it
   count on from the numbers it holds. After a removal the session made again draws another incarnation; a follower,
   whose calls are made for entries, is never removed, since its document declares no top-level `<final>` (ADR 0114 D4).

**What a deletion does not reach.** A start that read or kept its request before W still holds it, and may send it after
W: a process suspended between the two and resumed later. That is the attempt of a suspended process D6 always
allowed, and it stays harmless for the same reasons: it is under the key the operation has, no later than the window
counted from when the request was first kept, and for a request without a key it is the only send, since every other
start found the request and sent nothing.

**What still stays until the session is removed.** What a process that is killed leaves of the operations no durable
checkpoint tells of: one started since the last checkpoint that the document does not start again once it is restored,
and one cancelled whose body still ran. Of a child that ended by then nothing names it at the removal either. So what a
session keeps grows with the times its process is killed while a call of it is in hand, and no more with its calls. A
removal that deletes by the root's incarnation would reach these too; it needs an index of the store's, a layout, and is
not built.

**How it is built** (Rust, D7). `sce_rust_session_store::Tenure` is one process's holding of a session under one lease:
it is told each start as it begins (`Tenure::begin`), keeps a request under its lease (`ExchangeStore::keep_request`,
which names a lease and answers `Keeping::Superseded`), and names the operations a write is to delete the requests of
(`Tenure::over`, `Write::over`). The pool makes one each time it loads a session and hands it to what starts and
restores the session's machine (`SessionFactory`, `SessionHost`), which hands it to what serves the machine: the
reference host (`serve_under`), the runner of its seams' calls (`SeamCallQueue::under`), and the world a call makes its
exchange in (`ReferenceHost::exchange_for`). `SavedState::runs_host_invoke` answers (a) for an invocation; a state of
format 1 says nothing of its children's, whose requests stay. An engine served outside a pool (`serve`) has no lease and
nobody to tell its host when an end is durable, so what it keeps is kept as item 1 said. The other operations that keep
something under an invocation's identity, a put-if's first result (section 3) and an audit append's sequence (section
15), keep it until their session is removed, as before.

## Amendment, 2027-01-02, steps 7 to 9: what an invocation made is kept, and a form says its parts

What building D2, D3's streaming and D4 on the store of ADR 0153 decided beyond the text of those decisions. What is of
the store, the door of a session and a server is told in ADR 0153, "Decided while building", step 7.

1. **A repeat is answered with the result the first start kept**, which replaces "with nothing kept to make it so" of
   D2. A response asked for again may hold other bytes, and a document that puts a value may have moved on: either
   would make a second blob and a second answer. So the result of an operation that made a blob is written under the
   invocation's identity, with the grant of the blob, in one transaction (`ExchangeStore::keep_result`), and the write
   that keeps the session past the invocation deletes it, by the rule of "Amendment, 2026-12-27". A put keeps its
   result alone; an exchange keeps it beside its request.
2. **The kept request holds the blobs it names.** Every attempt and every repeat streams the blob the first start
   named, whatever the session let go of since.
3. **`response_to_blob` has no default**: a document says whether it reads the body or keeps it. The body is streamed
   whatever the status of the response, since a document asks for the bytes of an answer and not of a success; a
   response to `HEAD` names no blob.
4. **What a session may have counts what it was given.** `blob_bytes` is held against the blobs the session holds by
   any way, those of its clients and of other sessions among them, each once, with those a host answered with that the
   session has not taken in yet. The number is asked of a deployment exactly where a machine makes a blob
   (docs/SCE_SERVER_DEPLOY.md, section 2.6).
5. **A release ends the hold of a content**, with the write that keeps the session's next state. Two references of one
   content are one grant (ADR 0153, D3), so a variable left behind names nothing from then on.
6. **A form crosses as two fields of the request**: `form`, the record's JSON with its references in transit, and
   `form_parts`, which the build writes, each field's name and what its part is (`title=text;photo=blob;pages=blobs`).
   D4 had the build write the schema's id, which a host could read only with the schema beside it, and no host is
   handed one. Both have a named bound (`http_form`, `http_form_parts`).
7. **The parts are texts, integers, decimals, references and lists of references**, each of the first four also
   `optional`. A field that is absent and a reference that names nothing are no part. A real is refused, since it has
   no one spelling in decimal digits. A file whose reference names no media type is `application/octet-stream`, and
   one whose reference names no file name has the field's.
8. **The boundary is drawn before the request is kept**, so every attempt and every repeat sends one body. The host
   writes the `Content-Type`, and refuses a request whose headers write another, as it refuses a media type or a file
   name that would end the header it stands in.
9. **Every other lane refuses the three operations by name** (D7), as it refuses the exchange and the reference
   itself: `codegen/standard-host-type-not-served`.

## Context

An adapter that speaks to a service over HTTPS needs four things the standard HTTP operation does not give.

**The bounds are literals, written eight times.** `sce-host-http-fetch` (SCE_HOST_FEATURES.md section 5) takes
`stdlib/host/http_fetch_request.scxml` (`url` `string[2048]`, `headers` `string[2048]`, `body` `string[16384]`) and
answers `http_fetch_result.scxml` (`headers` `string[4096]`, `body` `string[16384]`). Each lane's reference host
repeats the numbers: Rust's `HEADERS_BOUND` and `HTTP_BODY_MAX_BYTES` (`backends/rust/host-features/src/http.rs`),
read again by the network transport (`backends/rust/host-http/src/lib.rs`, `max_response_bytes`); C++'s response
check (`sce/include/host/StandardHost.h`, `joined.size() > 4096 || payload.size() > 16384`) and
`CurlTransport.h`'s `maxResponseBytes = 16384`; and the Go, Kotlin, Python, Swift and C hosts (`http.go`, `Http.kt`,
`http.py`, `Http.swift`, `standard_host.c`). The network transport bounds the raw head of a response by a literal of
its own, `max_header_bytes` 65536, which is not the record's 4096. The records of signing and sealing had the same
shape and were given named bounds by ADR 0109 D17 (`bytes[cose_payload=4096]`, read by the hosts through
`NamedBounds`, `backends/rust/host-features/src/bounds.rs`); the HTTP records were not.

**A body is a text of at most 16 KiB.** A response that is not UTF-8 fails `invalid_body`, a larger one fails
`response_too_large`, and a request's body is a text of the record. There is no way to send a file or to receive
one, and nothing to build `multipart/form-data` from. ADR 0109 Open question 7 records the same gap for signing ("a
detached payload over a blob the host stores").

**A credential can only be machine data.** The host "keeps no cookies and answers no authentication challenge"
(section 5), so a document that authenticates writes `Authorization: Bearer ...` into `headers`. The token is then
in a variable, in the session's checkpoint, in its outbox if it is sent anywhere, and in every log line that writes
the variable; `sce:sensitivity="secret"` (ADR 0109 D14, `sce-build/src/forge/sensitivity.rs`) replaces it in a log
line and nowhere else. Nothing refreshes an expiring token but the document itself, by another exchange whose answer
holds the token in its text. The network transport refuses the fields that frame a message (`TRANSPORT_FIELDS`) and
none that carry a credential.

**A request is never repeated, and so a lost answer is a lost outcome.** Section 1: "A host does not repeat an
operation by itself"; section 5: the host "does not retry", the exchange "is not idempotent by itself", and a
statechart that cancels it "does not learn whether the server saw the request". A document that retries does it with
a new start of the `<invoke>`, which is a new identity (section 1), so nothing ties the second request to the first.
The identity exists (ADR 0107 D4: the session, the `<invoke>`'s id, its start number, kept across a restore), and
three operations already answer a repeat under it with their first result (`sce-host-kv-put-if`, key generation,
credential issue); HTTP is not one of them.

**A restore sends a request again that may already have been applied.** A restore starts a running invocation again
with `restarted` set (SCE Accepted Subset §2.15). No source file of `backends/rust/host-features/src` reads
`restarted`, so `sce-host-http-fetch` sends a POST again after a restore as if it were new. That is at least once
where the operation states nothing, and it is a defect of the current contract, not only of a new operation.

**The identity is not unique over time.** A keyed session that reaches a final state is removed, and the next request
for its key starts a new one (SCE_MESH.md section 14); a host may give the root session its id (SCE Accepted Subset
§2.15). So a new session can carry the id of an old one, and its starts count from 1 again: the triple
`[session id, invoke id, start number]` names two different operations. Every tag made from it (a key, a token, a kept
first result) then answers the new operation with the old one's.

SCE's earlier answer to this request, which this record keeps: the idempotency key is ADR 0107 D4's identity, and the
named bounds may land first.

## The textbook structure

- **A bound a deployment chooses is named once** and read by every party from one number (ADR 0050), so a build that
  moves it moves the buffer, the check and the host together. Two bounds that must agree are held to each other by a
  relation the build checks (ADR 0109 D17).
- **Data larger than a message is passed by reference.** A large value lives in a store, and what moves between
  parties is a reference to it, with its size and digest (the Claim Check pattern of Hohpe and Woolf, 2003); the bytes
  flow from store to network in bounded chunks with back-pressure, never whole in memory. Bytes that never change are
  named in the store by their digest (Quinlan and Dorward, Venti, FAST 2002), as ADR 0032 names a picture.
- **A name of content is not a right to read it, and a secret is held by the party that uses it.** Others hold a
  reference that the holder checks at each use (the capability discipline of Dennis and Van Horn, 1966). A store
  that tells a putter whether a content was already there tells one person what another stored (Harnik, Pinkas and
  Shulman-Peleg, 2010). An access token is short-lived and refreshed by its holder (OAuth 2.0, RFC 6749 sections 4.4
  and 6; RFC 9700, the current security practice, section 4.14 on rotating refresh tokens). A credential is bound to
  the resource it is for, so it is not presented elsewhere (RFC 8707).
- **A request may be repeated when repeating it is the same as doing it once.** RFC 9110 section 9.2.2 names the
  idempotent methods (GET, HEAD, OPTIONS, PUT, DELETE, TRACE), and says a client "SHOULD NOT automatically retry a
  request with a non-idempotent method unless it has some means to know that the request semantics are actually
  idempotent". A POST or a PATCH is made idempotent by an identity of the operation the server keeps (Birrell and
  Nelson, 1984; RIFL, Lee et al., SOSP 2015, which ADR 0113 follows), on HTTP the `Idempotency-Key` header field (an
  Internet-Draft of the IETF HTTPAPI working group, cited as work in progress). The same key must be sent for every
  repetition of one operation, with the same request (RIFL: a retried request carries the same arguments), and a
  different key for a different operation, ever.
- **At most once is decided by the caller when it cannot know.** An RPC whose answer is lost and which cannot be sent
  again reports that the call may or may not have run (Birrell and Nelson, 1984). A server keeps a key for a time it
  publishes, and a repeat past that time is a new request to it.
- **Which failures may be repeated is the protocol's: a transient one, not a permanent one.** No response leaves the
  outcome unknown; `408`, `429` (RFC 6585 section 4), `502`, `503` and `504` (RFC 9110 sections 15.6.3 to 15.6.5)
  report a condition expected to pass, and `Retry-After` (RFC 9110 section 10.2.3) is the server's advice of when; a
  `401` says the request "has not been applied" (RFC 9110 section 15.5.2). Whether a failed request was applied does
  not separate them: a gateway's `502` may follow an upstream that applied it, and a repeat is safe only because the
  request is idempotent or keyed. Waits grow exponentially and are jittered (M. Brooker, "Exponential Backoff and
  Jitter", AWS Architecture Blog, 2015), as the Mesh's retries already are.
- **The end decides** (Saltzer, Reed and Clark, 1984): whether the server honours a key is known to the author of the
  document, not to the transport, so the document states it.
- **A rotating secret is redeemed once by a conditional write.** Two holders that may redeem one refresh token agree
  through the store that keeps it, by a compare-and-set on its generation (ADR 0107 D6's conditional write), not by a
  lock of one process.
- **A multipart form is RFC 7578's**: one part per field, `Content-Disposition: form-data; name=...`, a file's part
  with its file name and media type, parts separated by a boundary that occurs in no part (RFC 2046 section 5.1.1).

## Decision

### D1. The bounds of the HTTP records are named, every host reads them, and the transport's bounds are held to them

The records' bounds become named bounds, with today's numbers as the library's:

| Record | Field | Type |
|---|---|---|
| `http_fetch_request` | `url` | `string[http_url=2048]` |
| `http_fetch_request` | `headers` | `string[http_request_headers=2048]` |
| `http_fetch_request` | `body` | `string[http_request_body=16384]` |
| `http_fetch_result` | `headers` | `string[http_response_headers=4096]` |
| `http_fetch_result` | `body` | `string[http_response_body=16384]` |

`method` (8) and `error` (24) keep their numbers: each is the length of the longest member of a closed set. Every
lane's reference host judges a request and an answer by the numbers the build resolved, in place of its literals:
Rust through `NamedBounds` and `ReferenceHost::set_named_bounds`; C++ through its bounds struct as `CoseHost.h` holds
its own; Go, Kotlin, Python, Swift and C each by the form its lane gives a machine's bounds
(`StaticTarget::limits_def`, `sce-build/src/forge/static_lowering.rs`). This is ADR 0109 D17 for HTTP.

**The transport's bounds are not the records'.** The network transport reads a response's raw head, its status line
and every field with its framing, which is longer than the record's `headers` that are made from it; and a body it
streams into a blob (D3) is not bounded by a record at all. So the transport keeps bounds of its own, named:

| Named bound | Library number | Read as | Relation the build checks |
|---|---|---|---|
| `http_response_head` | 65536 | the transport's `max_header_bytes` | `http_response_headers` at most `http_response_head` |
| `http_response_body` | 16384 | the transport's `max_response_bytes` for a body read into a record | the record's own bound |
| `http_stream_body` | 67108864 | the transport's `max_response_bytes` for a body streamed into a blob (D3) | `http_response_body` at most `http_stream_body`, at most 2^30 (ADR 0153 D7) |

Each relation is a row of the standard-feature table, checked as ADR 0109 D17's are, and a build that breaks one is
refused with `codegen/standard-host-bound-relation`, naming the two bounds, their numbers and the `--limit` that
repairs it. With the library's numbers no response that passes today fails, and none that fails today passes; a build
that moves a record's bound and not the transport's is refused, not served with a transport that disagrees.

### D2. A body larger than a record is a blob of ADR 0153's store, which a party names by its own handle

- **A blob** is ADR 0153's: immutable bytes, at most 2^30 of them, whose address in the store is their SHA-256 (ADR
  0153 D1), kept as chunks of 2^20 bytes (ADR 0153 D6) and sealed at rest by chunks under `Sealed` (ADR 0153 D8, ADR
  0109 D8). The bytes never enter the machine.
- **A statechart holds a reference**, `record:BlobRef` (`sce:std/host/blob_ref.scxml`, new): `handle` (64), `size`
  uint64, `sha256` (64, lowercase hexadecimal), `media_type` (255), `name` (255, the file name a form part gives it,
  empty for none). The platform writes `size` and `sha256` from the store, a document writes `media_type` and
  `name`, and `handle` is read by the platform alone. Every field or variable of type `record:BlobRef` carries
  `sce:max-size="<name>=<bytes>"`, the most bytes its blob may hold, with no default (ADR 0153 D7).
- **A handle is a grant to one holder, not a name of content.** It is `blob:` and the lowercase hexadecimal of the
  first 16 bytes of the HMAC-SHA-256, under the store's handle key (a `mac` key of the key ring, section 13), of the
  holder and the address (ADR 0153 D3). The store resolves a handle only under the holder that asks: another holder's
  handle, or one of no grant, is `unknown_blob`, whether or not the store holds the bytes. A handle's text carried to
  another session is `unknown_blob` there; a `record:BlobRef` carried by an event, a journal entry, a parameter or a
  result is translated into the receiver's own grant and handle (ADR 0153 D3). An address anyone can compute grants
  nothing.
- **Three operations** (Rust): `sce-host-blob-put` (`bytes` up to the named bound `blob_put`, `media_type`, `name`;
  answers the `BlobRef`), `sce-host-blob-read` (`handle`, `offset`, `length` up to `blob_read`; answers the bytes of
  that range, each chunk it covers checked, ADR 0153 D5) and `sce-host-blob-release` (`handle`; ends the session's
  grant, answers `released`). Failure codes: `unknown_blob`, `quota_exceeded`, `corrupt` (a chunk did not check, ADR
  0153 D5), `unavailable`.
- **A grant ends with its holder, and the bytes end when no grant names them** (ADR 0153 D4). The removal of a session
  ends its grants (`Write::sessions`); a release ends one sooner. The bytes are kept by ADR 0153's blob store, in the
  session store's file.
- **What a session may hold.** A deployment states `blob_bytes` (no default): the sum of the sizes of the distinct
  addresses the session's grants name. A put or a streamed body past it fails `quota_exceeded` and keeps nothing. A
  blob the store already held is charged as a new one (ADR 0153 D2, D7), so the putter learns nothing of another
  holder.
- **A blob made under an identity is made once.** The same bytes make no second blob and the same holder gets the same
  handle (ADR 0153 D2, D3), and a put or a streamed response repeated under one identity is answered with the first
  one's result, which is kept until the session is past the invocation ("Amendment, 2027-01-02", item 1). The
  invocation's grant holds the blob until then.

### D3. `sce-host-http-exchange`: one exchange that may stream

A new operation beside `sce-host-http-fetch`, which keeps its contract on every lane:

| Request `http_exchange_request` | Result `http_exchange_result` |
|---|---|
| `method` (8), `url` (`http_url`), `headers` (`http_request_headers`) | `error` (24), `status` uint16 |
| at most one of `body` (`http_request_body`), `body_blob` (`record:BlobRef`, its handle empty when unused), `form` (D4) | `headers` (`http_response_headers`) |
| `response_to_blob` bool | `body` (`http_response_body`) or `body_blob` (`record:BlobRef` with `sce:max-size` `http_stream_body`, its handle empty when unused) |
| `credential` (64, D5) | `attempts` uint8 (D6) |
| `retry_max` uint8, `retry_initial_ms` uint32, `retry_max_ms` uint32, `retry_multiplier_milli` uint16, `idempotent` bool (D6) | |

- **A request body from a blob is streamed** from the store, one chunk at a time, with `content-length` its size; each
  chunk is checked before it is sent, and one that does not check ends the exchange `corrupt` before the body is
  complete (ADR 0153 D5).
- **With `response_to_blob`, the response body is streamed into a new blob** through ADR 0153's upload, one chunk at a
  time, up to `http_stream_body` (D1); a longer one fails `response_too_large` and keeps nothing (ADR 0153 D2). The
  body may be any bytes; `invalid_body` is for a text body only. The host holds at most one chunk of a body at a time,
  whatever its size (ADR 0153 D6).
- **The rest is section 5's**: the methods, the refusals, the destination policy (ADR 0109 D4), no redirect followed,
  no cookie kept, `_sce_deadline_ms` bounding the whole operation, retries included.
- **New failure codes** of the operation: `unknown_blob`, `quota_exceeded`, `corrupt`, `credential_refused`,
  `credential_unavailable` (D5), `outcome_unknown` (D6).

### D4. A multipart form is a record whose fields are its parts

- `<invoke type="sce-host-http-exchange" sce:form="UploadForm">` names an imported event schema, and
  `<param name="form" expr="upload"/>` hands it the machine's value of that record. A request is text (SCE Accepted
  Subset §2.12), so the build writes the record's JSON into the request's `form` field (bounded by the named bound
  `http_form`) with the writer the composed lowering already has for a record, and the parts of the schema into a
  field the build writes and the document does not, as it writes `answer_schema` (`written_by_build`,
  `sce-build/src/forge/standard_host.rs`; "Amendment, 2027-01-02", item 6).
- **Each field is one part, in declaration order** (RFC 7578): a text or a number is a part of its decimal or UTF-8
  text, named by the field's id; a `record:BlobRef` is a file part with the blob's name and media type, its bytes
  streamed from the store; a `list<record:BlobRef>[N]` is several parts of one name (RFC 7578 section 4.3). A field of
  any other type is refused at the `<invoke>` (`validation/typed-invoke-request`, naming it).
- **The boundary** is the base64url of 32 bytes the host draws (43 characters of RFC 2046's alphabet). The host checks
  that no text part holds its delimiter; a streamed blob is not scanned, and the delimiter occurs in it by chance with
  probability below 2^-250 per position, which is how RFC 2046's duty is kept for a body the host does not read whole.

### D5. A credential is the host's, named by a handle, and never machine data

- **A credential is configured by the deployment** and named: the request's `credential` holds its name, never a
  secret. Its kinds are a closed set, each a row: `bearer` (a static token), `basic` (RFC 7617), `header` (a named
  header field and its value, for a key a service issues), `oauth2-client-credentials` (RFC 6749 section 4.4: a token
  endpoint, a client id and secret, a scope, a resource of RFC 8707) and `oauth2-refresh` (RFC 6749 section 6: a
  token endpoint, a refresh token the operator provisioned, and the client's authentication the token endpoint
  requires of a confidential client, RFC 6749 section 2.3).
- **A credential is sent only to its origins.** Each names the origins (scheme, host, port) it may be presented to;
  an exchange whose URL's origin is not one of them fails `credential_refused` before anything is sent, so a URL that
  came from a client cannot carry a server's credential away.
- **A document cannot write one.** On this operation, a header line named `authorization`, `proxy-authorization` or
  `cookie`, or the field a `header` credential writes, is refused (`invalid_argument`). The result leaves out
  `set-cookie`, `authentication-info` and `proxy-authentication-info`. `sce-host-http-fetch` is unchanged: its
  surface is every lane's, and section 5 says that a credential a document writes there is in its state.
- **The host refreshes.** It keeps an access token with its expiry and refreshes it once less than the credential's
  `refresh_before_s` remains (a deployment value with no default). A `401` whose `WWW-Authenticate` names the
  credential's scheme with `error="invalid_token"` (RFC 6750 section 3.1) makes it refresh once and send the request
  again: RFC 9110 section 15.5.2 says the first was not applied. A second `401` is the answer. The resend is not
  counted against `retry_max`, and `attempts` counts it (D6).
- **A rotating refresh token is redeemed once, across processes.** The store keeps each refresh token with a
  generation. A refresh reads the token and its generation, calls the token endpoint, and writes the new refresh token
  and access token by a conditional write that succeeds only while the generation is the one it read (ADR 0107 D6),
  in one transaction, before the access token is used. A process whose write is refused does not call the endpoint
  again: it reads the token the winner wrote. Within one process one refresh per credential is in flight, and every
  exchange waiting on it uses its result. So two processes sharing the store do not both redeem one token, which RFC
  9700 section 4.14.2's reuse detection would answer by revoking the grant.
- **The window that cannot be closed.** A process that stops after the token endpoint answered and before its write
  committed has redeemed the token and kept nothing; the store still holds the spent token. The next refresh is
  refused `invalid_grant`, and the credential fails `credential_unavailable` until the operator provisions it again.
  The token endpoint's answer cannot be made part of the store's transaction; a metric and the runbook say what the
  operator does.
- **A start takes no rotation back** (2026-12-27). A server that provisions from the place its configuration names does
  so at every start, and the refresh token there is spent once the endpoint rotated it: writing it again would lose the
  live one and have the next refresh present the spent one, which RFC 9700 section 4.14.2 answers by revoking the grant.
  So the store keeps, beside the refresh token a credential came to, the one it was given, and a start on the same one
  writes nothing (`keep_credential_provisioned`). Another refresh token replaces the row; another secret alone keeps the
  refresh token and waits for a refresh another process has claimed, whose answer it would lose. Of two processes that
  start at once over a store that holds no such credential one writes it (`provision_outbound_first`).
- A token endpoint that answers `invalid_grant`, or no answer, fails `credential_unavailable`.
- **Where a secret is.** In the host's outbound credential store (a contract of `sce-rust-session-store`,
  `SqliteStore` in a layout assigned as D8 says, sealed at rest under `Sealed`) and in the host's memory while it is
  used, in a type whose `Debug` writes `sce-secret` and which is wiped when dropped, as the key ring keeps its material
  (section 13). Never in a result record, a checkpoint, an outbox, a kept request (D6), a log line, the audit log, or a
  metric's label or value.

Section 14's tokens are another matter, and this record does not move them out of machine data: a token a statechart
issues to a client passes through the statechart to be sent, and so through its checkpoint and outbox, sealed by ADR
0109 D8. Their tags take the incarnation (D6).

### D6. A request is repeated only as it states, with the bytes it first sent, under a key no other operation has

- **The identity is unique over time.** Section 1's identity gains a fourth member, the session's **incarnation**:
  16 bytes drawn from the random source (section 11) when a root session is created, kept in its saved state (SCE
  Accepted Subset §2.15), and handed to the host with the other three. A restore keeps it; a new session, under any
  id, draws another. A child session takes its root's: a child's id is derived from the tree, and so is unique within
  one incarnation of its root. A target with no source of randomness takes it from the host, as it takes the root's id.
  Every operation that keeps or tags the identity takes it: a key's tag below, a put-if's first result (section 3), key
  generation (section 13) and a token's tag, the deterministic CBOR array `[session id, incarnation, invoke id, start,
  name]` (section 14). A saved state of the format before has no incarnation; its sessions keep the identity they were
  started under, the array without the member, so a repeat after the change answers what the first answered.
- **The document states the retry**: `retry_max` (0, none, to 10), `retry_initial_ms`, `retry_max_ms` and
  `retry_multiplier_milli` (at least 1000). The host computes each wait with the standard library's
  `retry_next_backoff` and `retry_jittered` (`stdlib/mesh/`), the functions the Mesh's sends use, drawing from its
  random source. A `Retry-After` longer than the computed wait and at most `retry_max_ms` is honoured.
- **When a wait is not made.** A `Retry-After` longer than `retry_max_ms`, or a wait that would end past
  `_sce_deadline_ms`, is not waited: the operation completes with the last attempt's outcome, its `status`,
  `headers`, `body` and `attempts`, as it would have after its last allowed attempt. `Retry-After` is advice (RFC 9110
  section 10.2.3), and the document reads the status and decides.
- **What is repeated: a transient failure.** An attempt that got no response (`network`) and the statuses `408`,
  `429`, `502`, `503` and `504`, each a condition expected to pass. For a request with `idempotent` true, also `409`,
  by which the Idempotency-Key draft says that a request with this key is still being processed. Nothing else: a
  `500` reports a condition the server did not expect, which a wait does not change; `400` and `422`, by which the
  draft answers a key missing or a key reused with another request, are answers; any other status is the answer. The
  last attempt's outcome is the operation's.
- **What `attempts` counts.** Every request the host sent for the operation: each attempt, and the one resend after a
  `401` refresh (D5), which is not counted against `retry_max`.
- **Which requests are repeated**: GET, HEAD, OPTIONS, PUT and DELETE, idempotent by RFC 9110 section 9.2.2. A POST or
  a PATCH only with `idempotent` true, by which the document states that the server takes the key below; a POST or
  PATCH with `retry_max` above 0 and `idempotent` false is refused (`invalid_argument`) before anything is sent.
- **The key is the invocation's.** Every attempt of a request with `idempotent` true carries `Idempotency-Key`, a
  string of RFC 9651 holding the base64url, without padding, of the HMAC-SHA-256, under the key ring's idempotency key
  (a `mac` key the host generates once and keeps, section 13), of the deterministic CBOR array
  `[session id, incarnation, invoke id, start number]`: the identity of the invocation (section 1, ADR 0107 D4). Every
  attempt of one invocation sends one key; a restore that starts the invocation again under its number sends it again;
  another start sends another; another session never sends it. The key names no session to the server, as section
  14's token names none.
- **The request is kept, and a repeat sends the same bytes.** Before its first attempt is sent, the host writes the
  request it is about to send (method, URL, the document's header lines, the text body, or the address of a body blob
  whose grant the invocation holds, ADR 0153 D3) and the host clock's time under the identity, in the store that keeps
  the session's checkpoints, so a restore finds it wherever it finds the checkpoint. A start under an identity that
  has a kept request is a repeat, with `restarted` set or not (a start the document makes after a restore from a
  checkpoint older than the first start takes the same number): the host sends the kept request, not the one the
  start hands it, whose parameters were evaluated again against restored data. The kept request holds no secret, since
  a credential is a name and its header is written at each attempt (D5); it is sealed at rest under `Sealed`. It is
  dropped when the invocation ends (its result taken in, or its cancellation), by the write that makes that end durable
  ("Amendment, 2026-12-27"). A start under an identity with no kept
  request was never sent, since the keeping precedes the send, and is a first start.
- **A request without a key is sent at most once across a restore.** A repeat of a POST or a PATCH with `idempotent`
  false, a start under an identity whose kept request exists, is not sent: the operation completes with the failure
  `outcome_unknown` (Birrell and Nelson, 1984: the call may or may not have run). A repeat of a request of an
  idempotent method sends the kept request.
- **The server's window is named.** A server keeps a key for a time it publishes. The deployment writes
  `idempotency_window_ms`, the time the servers it names keep a key, with no default: a host that serves this
  operation is not made without it. No attempt of a request with `idempotent` true starts later than
  `idempotency_window_ms` after its kept request's time: a retry or a restore past it completes `outcome_unknown` and
  sends nothing. Keeping a record longer on SCE's side does not make the server's effect happen once (ADR 0113's
  Context).
- **`outcome_unknown` is the one failure that does not say nothing changed.** Section 1's failure row says nothing the
  operation was asked to change has changed; this code says the host cannot tell, and the document decides what to do,
  as it decides after a cancellation (section 5).
- **`sce-host-http-fetch` takes the same rule on a restore.** It keeps no request and has no key. A start with
  `restarted` set of a POST or a PATCH is not sent and completes `outcome_unknown`, a new code of its closed set on
  every lane that serves section 5; a start with `restarted` set of another method is sent as a first start. Today's
  hosts ignore `restarted` and send a POST again; that is the defect step 2 repays.
- **What it does not promise.** A server that does not keep the key may apply a repeat. The document says it does
  (`idempotent` true); the host cannot know. A server whose window is shorter than `idempotency_window_ms` says may
  apply a repeat inside it; the deployment states the window, the host cannot measure it.
- Section 1's rule becomes: a host does not repeat an operation by itself, except as the operation's request states
  and once after a credential refresh a `401` calls for (D5); every request it sends is counted in the result where the
  operation has `attempts`. `sce-host-http-fetch` still repeats nothing.

### D7. Lanes

D1, the incarnation and the restart rule of `sce-host-http-fetch` (D6) land on every lane that serves section 5, all
seven: the saved state is one text on every backend (SCE Accepted Subset §2.15), and section 5 is every lane's.
`sce-host-http-exchange` and the three blob operations are rows of the standard types table
(`sce-build/src/forge/standard_host.rs`) served by Rust, so a build for another lane refuses a machine that runs one
with the existing `codegen/standard-host-type-not-served`. ADR 0109 D0 builds a new facility for Rust and C++; this
record builds the new operations for Rust alone under the owner's scope rule of 2026-11-22 (built on the backend a
consumer needs, Rust first; the contract is general). C++, ADR 0109's second lane, joins in the change that lands its
host and its scenarios, when a consumer needs it.

### D8. The session store's layouts

D5's credential table and D6's kept requests are tables of the session store. ADR 0152 (the changelog) and ADR 0153
(the blob store) add tables too. Each takes the next layout number after the highest `sqlite.rs` defines when it
lands (`LAYOUT_14` at this acceptance), in landing order across ADR 0150, ADR 0152 and ADR 0153; no record fixes a
number in advance.

### Not in scope

- Signing or sealing a blob (ADR 0109 Open question 7), which can now name one.
- A blob from a person's file picker (a platform's host).
- Cookies, client certificates (mutual TLS), DPoP proof-of-possession, and a credential a document supplies at run
  time.
- Moving section 14's issued tokens out of machine data.
- `sce-host-http-fetch` refusing credential headers, which would change a surface every lane serves.

## Consequences

- A build moves the HTTP bounds as it moves every named bound, no lane's host disagrees with its machine's records,
  and a build whose transport bound disagrees with a record's is refused.
- A file of megabytes is sent and received without passing through a machine or a record, and a form with a file is
  one `<invoke>`. A blob lives as long as a grant holds it, and a reference crosses between sessions by translation.
- No saved state, outbox, kept request, log line or snapshot of a session holds an outbound credential; a token
  expires and is refreshed without the machine, and two processes do not spend one refresh token twice.
- A request whose response is lost is sent again with the same bytes under the same key, and a restore sends it again
  with the same bytes under the same key, so a server that keeps keys applies it once. No new session sends an old
  session's key.
- A POST that was running when the process stopped is no longer sent a second time: it completes `outcome_unknown`,
  on every lane, for `sce-host-http-fetch` as for the new operation.
- The saved state gains the incarnation on every backend; a token, a key and a put-if's first result are tagged with
  it.
- The session store gains two tables of this record, in layouts assigned in landing order (D8), and a host process the
  credentials and blobs a deployment gives it.

## Alternatives rejected

- **Widening `sce-host-http-fetch`.** Its records are every lane's; a field added there must be served by all seven
  at once (ADR 0109 D0), and streaming, credentials and blobs are needed on Rust.
- **A body as a list of chunks in the machine.** The machine would hold and checkpoint the bytes it only forwards.
- **A blob owned by its session** (this record as proposed). A fact outlives its session (ADR 0153), and a reference
  could not cross to another holder.
- **The digest as the name a party asks by.** It grants nothing by itself and must be checked against grants anyway; a
  handle per holder does that and ties no URL to the content (ADR 0153).
- **A secret marked `sce:sensitivity="secret"` and kept in the machine.** The mark redacts a log line; the checkpoint,
  the outbox and the snapshot would still hold the secret.
- **One refresh in flight per process as the only guard.** Two processes sharing the store would both redeem one
  rotating token.
- **The host retrying every failure, or every method.** A POST repeated without a key the server keeps can apply
  twice; the end decides.
- **A retry made by the statechart as a new start.** A new start is a new identity, so the key would change and the
  server could not tell the repeat.
- **A key drawn at random per attempt, or per start and kept in the machine.** The first breaks the guarantee; the
  second is machine data the identity already is.
- **The triple identity without an incarnation.** A session made again under an old id sends an old key for a new
  operation.
- **Evaluating the request again on a restart.** The data may have changed, and a server would see two requests under
  one key.
- **Sending a keyless POST again after a restore.** That is at least once where the document asked for nothing.
- **The session id in clear as the key.** It names the session to every server the machine talks to.
- **Retrying a `500`.** It reports a condition the server did not expect, which a wait does not change.

## Order of work

Each step lands with a test that fails without it.

1. This record, accepted.
2. **The restart rule of `sce-host-http-fetch` (D6), on every lane.** The defect is repaid first. Test: a scenario of
   section 8 that saves a session with a POST running, restores it, and expects `outcome_unknown` with no second
   request at the scripted server, and a GET in the same place sent again; replayed by every lane's driver.
3. **The incarnation (D6), on every lane.** The saved state, the identity handed to the host, and sections 3, 13 and
   14. Tests: a session removed and made again under the same id issues a different token and generates a different
   key than the first under the same invoke id and start (Rust `backends/rust/host-features/tests/credentials.rs`, and
   C++ `AStandardHostCredentials`, which agree byte for byte); a saved state of the format before restores with the
   identity it had.
4. **D1, the named bounds, on every lane.** The two library records, each host's reading of the numbers, the
   transport's bounds and their relations. Tests: `a_build_moves_the_http_bounds_and_the_host_judges_by_them` (Rust,
   `backends/rust/host-features/tests`: a host given `http_response_body=65536` answers a 20000-byte body that today
   fails `response_too_large`; C++ the same, a case of `AStandardHostNamedBounds`),
   `a_statechart_reads_a_bound_by_its_name_and_a_host_reads_its_constant`
   (`sce-build/tests/a_limit_moves_every_bound_that_names_it.rs`) extended to the five names on every backend, and a
   build with `http_response_headers` above `http_response_head` refused with `codegen/standard-host-bound-relation`.
   The two records are read by committed generated trees, whose source hashes move (ADR 0094).
5. **D3 with text bodies and D6.** The operation, its records, the retry, the kept request and the key. Test:
   `a_lost_response_does_not_write_twice` (a scripted server that keeps keys and counts its writes; the first response
   is lost after the server applied the request, and the second attempt is answered from the server's record; then the
   process stops after sending, the session is restored from its checkpoint, its data changed, and the invocation
   started again under its number; one write in each case, every attempt with one key and the same body; a POST with
   `retry_max` 1 and `idempotent` false refused before it is sent; a keyless POST restored completes `outcome_unknown`
   with one request seen; a restore past `idempotency_window_ms` completes `outcome_unknown` with nothing sent; a
   `409` repeated for a keyed request and a `422` answered; a `Retry-After` past `retry_max_ms` completes with that
   attempt's status). Without the operation the machine does not build.
6. **D5.** Tests: `no_saved_state_log_or_snapshot_holds_a_credential` (a credential whose secret is a canary; a
   machine that exchanges under it through a refresh, a `401` with `invalid_token` and the request sent again,
   `attempts` 2 with `retry_max` 0; every checkpoint, outbox, kept request, audit entry, log line, metric, `Debug` text
   of the host, the machine and the result, and every byte of a `Sealed` store's file, searched for the canary as
   written, in base64, base64url and hexadecimal; an unsealed store holds it in its outbound credential table and
   nowhere else); `a_credential_is_sent_only_to_its_origins`; `one_refresh_serves_every_exchange_that_waits_on_it`
   (two exchanges, one call to the token endpoint); `two_processes_redeem_a_refresh_token_once` (two hosts over one
   store, one call to the token endpoint, both using the token it answered).
7. **D2 and the streaming of D3, on ADR 0153's store.** Tests:
   `a_response_larger_than_a_record_streams_to_a_blob_within_its_bound` (64 MiB in chunks; the largest write the store
   sees is one chunk; one byte past `http_stream_body` fails and keeps nothing);
   `a_blob_put_repeated_under_one_identity_is_stored_once`;
   `a_blob_handle_is_its_holders_alone` (a handle's text given to another session is `unknown_blob`).
8. **D4.** Test: `a_form_is_sent_as_rfc_7578_multipart_with_its_blob_streamed` (a fixed random source, the body
   compared byte for byte with the expected one), and the refusal of a field of another type.
9. **D7's refusal** for each other lane, and the documents named in "Amends".

## Open questions

Decided, each with its reason; the acceptance kept each, amended where "Amended on acceptance" says.

1. **Does `sce-host-http-fetch` refuse credential headers?** No (D5): it is a surface every lane serves (ADR 0109 D0),
   and the new operation is the way to keep a credential out of the machine.
2. **Is a blob named by its content?** Inside the store, yes; to a party, no: a party asks by a handle under its
   grants (D2, ADR 0153 D1 and D3).
3. **Which outcomes are repeated?** No response, `408`, `429`, `502`, `503`, `504`, and `409` for a keyed request
   (D6): the transient ones.
4. **Who says a POST may be repeated?** The document, by `idempotent` (D6): the end decides, and RFC 9110 section
   9.2.2 asks the client to know.
5. **Does a refresh after a `401` count as an attempt?** It is not counted against `retry_max`: the request was not
   applied, and the refresh is the credential's, once per attempt. `attempts` records the resend (D6).
6. **The library numbers of the new bounds**: `http_stream_body` 64 MiB (below ADR 0153's ceiling of 2^30, on the
   `BlobRef` field's `sce:max-size`), `http_response_head` 65536, `blob_put` and `blob_read` 16384, `http_form`
   16384; each is named, so a build moves it.

## Sources

- RFC 9110, HTTP Semantics (sections 9.2.1, 9.2.2, 10.2.3, 15.5.2, 15.5.9, 15.6.3 to 15.6.5); RFC 6585 section 4.
- J. Jena and S. Dalal, "The Idempotency-Key HTTP Header Field", Internet-Draft
  `draft-ietf-httpapi-idempotency-key-header-07`, IETF HTTPAPI working group, 2025-10-15, work in progress (RFC 2026
  section 2.2); the IETF Datatracker marks it expired on 2026-04-18 with no later revision. This record follows
  revision 07; a later revision, or an RFC, is taken by a record that amends this one.
- RFC 9651, Structured Field Values for HTTP.
- RFC 6749, The OAuth 2.0 Authorization Framework (sections 2.3, 4.4 and 6); RFC 6750, Bearer Token Usage (section
  3.1); RFC 8707, Resource Indicators for OAuth 2.0; RFC 9700, Best Current Practice for OAuth 2.0 Security (sections
  4.14 and 4.14.2); RFC 7617, Basic.
- RFC 7578, Returning Values from Forms: multipart/form-data (section 4.3); RFC 2046 section 5.1.1.
- A. D. Birrell and B. J. Nelson, "Implementing Remote Procedure Calls", ACM TOCS 2(1), 1984.
- C. Lee, S. J. Park, A. Kejriwal, S. Matsushita, J. Ousterhout, "Implementing Linearizability at Large Scale and Low
  Latency" (RIFL), SOSP 2015.
- J. H. Saltzer, D. P. Reed, D. D. Clark, "End-to-End Arguments in System Design", ACM TOCS 2(4), 1984.
- J. B. Dennis and E. C. Van Horn, "Programming Semantics for Multiprogrammed Computations", CACM 9(3), 1966.
- S. Quinlan and S. Dorward, "Venti: a new approach to archival storage", FAST 2002.
- D. Harnik, B. Pinkas and A. Shulman-Peleg, "Side Channels in Cloud Services: Deduplication in Cloud Storage", IEEE
  Security and Privacy 8(6), 2010.
- G. Hohpe and B. Woolf, *Enterprise Integration Patterns*, Addison-Wesley, 2003 (Claim Check).
- M. Brooker, "Exponential Backoff and Jitter", AWS Architecture Blog, 2015.
- ADR 0032, ADR 0050, ADR 0094, ADR 0107 D4 and D6, ADR 0109, ADR 0113, ADR 0114, ADR 0152, ADR 0153 and ADR 0158 in
  this repository.
