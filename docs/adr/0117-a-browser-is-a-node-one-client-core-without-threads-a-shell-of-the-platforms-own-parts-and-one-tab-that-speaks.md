# ADR 0117 — A browser is a node: one client core without threads, a shell of the platform's own parts, and one tab that speaks

- Status: Accepted (2026-11-22, by the owner), as amended before it was accepted: the freshness step is a row of ADR
  0113 D4's table (D4), and a change of person is a change of incarnation whose store is not carried over (D6). Its
  model (D10) was written and checked before any code it is of, and amended D5; the separation of the core (step 1)
  needs none.
- Amended by: ADR 0181 (D6, D7), in D1 and D4: the client core has a second implementation, in C++
  (`SCE::Mesh::Https::ClientCore`), held to this core's trace by a corpus the Rust core's tests write
  (`tests/mesh_corpora/https_client_core_corpus.json`), and the client's rules of the freshness step are restated in C++
  (`SCE::Mesh::Https::FreshStep`) and held to `https/fresh_step.rs` by a corpus
  (`tests/mesh_corpora/https_fresh_step_corpus.json`).
- Amended by: ADR 0153 (D6), in D2: what each shell does to send and receive a blob. The requests and the judgement of
  their answers are one module both shells run (`https/transfer.rs`), apart from the core of the exchanges; the browser
  shell sends the `File` itself, and any page of the node makes a transfer, not only the one that speaks (D5), since it
  changes nothing the lock keeps to one page.
- Date: 2026-11-22
- Amended 2026-12-17 by D11 (the node hosts the machine its page is written against and serves its port), which
  fills what D7 left to the node; ADR 0152 D7 is the value its port presents.
- Amended 2026-12-27, and accepted that day before any code it is of: a page brings the proof of a person ADR 0116 has a
  generated server judge, and a person signs out (section "Amendment of 2026-12-27"; D1, D5, D6 and D11). It moves ADR
  0116 (an authentication asked for anew) and ADR 0113 (an instance that leaves, and who chooses its lease and count).
- Written under the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost
  ignored) and the owner's scope rule of 2026-11-22: the wasm32 target is the Rust lane, not another backend; the
  contract is general; what is special to one application stays in the application.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0117" line in the landing that moves it):
  `SCE_MESH.md` §18, §22.6, §22.8 and §22.9; ADR 0115 (D13 names its first module: the client core);
  `docs/SCE_ACCEPTED_SUBSET.md` where a generated surface is listed.
- Scope: the `https` binding's dialing side, the Rust lane on native and on `wasm32-unknown-unknown` in a browser, and a
  surface generated from a document for TypeScript.
- Related: ADR 0113 (an instance), ADR 0116 (a person behind it), ADR 0115 (D13), ADR 0109 (D9, D10).

## Context

A machine already runs on wasm32 as a test harness (`backends/rust/scenarios`), with no sockets. The `https` client of
the Rust core holds threads and waits on a condition variable (`backends/rust/mesh/src/https/client.rs`), and its port
is a call that blocks until the exchange ends (`HttpsTransport::exchange`). A browser's main thread may not block and
has no such thread, so no adapter of that port can be written there: the fault is in the shape of the core, not in a
missing adapter. ADR 0115 D13 asks the same core to be separated for another reason, that decisions be a synchronous
function a proof can be of.

## The textbook structure

- **Decisions are a pure step; input and output are at the edge** (IronFleet, 2015: a host is a state machine and a
  small loop moves its packets). One core, many shells.
- **An application decides what to do when an outcome is unknown** (Saltzer, Reed and Clark 1984). A browser that loses
  its storage has an outcome nobody else can know.
- **A key that cannot leave limits an attacker to the time they are inside** (RFC 9449 section 11.4), and a value the
  server chose limits what they can prepare (section 11.2). Neither stops code that runs in the page, and the OAuth
  working group's draft for browser applications says that nothing does but not running it.
- **What is a hint is not a guarantee**, and the platform's own words decide which is which.

## Decision

### D1. One client core, which moves nothing

The core of the `https` client is a state machine with no thread, lock or clock: it takes *inputs* (an event to send, an
answer, a thing stored, a signature made, a moment) and gives *effects* (carry this exchange, sign these bytes, store
this, deliver this event, wake me at this moment). It is the first module of ADR 0115 D13, and its trace is D4's.
Nothing of a browser is in it. The order of effects that matters is in their data: an exchange names the stored write it
waits for.

### D2. Two shells over it, held to one kit

- **Native**: the threads of today, moved out of the core. `HttpsTransport` stays as the port of this shell, so an
  embedding that implements it does not move.
- **Browser**: `fetch`, WebCrypto, IndexedDB and timers, on one event loop, written once and held to the kit. The
  request headers of the binding (`If-Match`, `Content-Digest`, `Signature`, `Signature-Input` and the `Sce-Mesh-` ones)
  are not among those the Fetch standard forbids a page to set.

The conformance kit of the binding runs on both, in Node and in headless browsers of two engines.

### D3. The key cannot leave the browser

The instance's key is an Ed25519 key pair of the Web Cryptography API, made with `extractable` false and kept as a
`CryptoKey` in IndexedDB. A browser without that algorithm is refused by name: a key in the page's own memory is one
that can leave, and a deployment does not fall back to it. The API says of a key shared with another origin that access
to it can no longer be taken back; the node never shares one.

### D4. A request cannot be prepared long before it is sent

A response carries `Sce-Mesh-Fresh`, a value the server makes from a key of its own and a step of time, for this machine
and instance; a request under `key` to an open machine signs the last one it was given (`fresh_ms`, the step, has no
default), and the server takes the present step and the one before. It holds no state for it. A request under an older
step, or none, is refused before anything of it is taken in, the refusal carries the present value, and the client signs
again; the value is one more row of the table of what is signed (ADR 0113 D4), so it can be neither changed nor taken
off, and the refusal is signed as every answer that changes what the client holds. A request signed with the page's key
while an attacker was inside is of no use after two steps, and, under ADR 0113 D4, none under an incarnation offered
later. What this gives is told in that form and no larger: an attacker who runs in the page acts as the page while it
runs.

### D5. One tab speaks

Several pages of one origin share its storage and its key; two that each join would fence each other (ADR 0113 D4). The
page that holds the exclusive Web Lock of the node's name is the node; the others are given what it publishes and hand
it their events, over a message channel of the origin. A page that ends releases the lock and another takes it, restores
from the store and joins if it must. The lock is a convenience of one storage bucket and no fence, and a page may not
have noticed that it lost it. So what must be one is in the store, and each is changed in one transaction of it, which
the store orders across pages: the nonce a join is made with, drawn by whichever page writes it first, so that two that
join are offered the same incarnation; the incarnation, written only where the store holds none and waits on the join
the offer answers, so that a page that did not notice does not bring back one that ended; the number of a request; and
the request, before its page is told. Then two pages that both believe they are the node lose nothing but time, and the
incarnation is the fence.

### D6. What was accepted is kept, as far as the browser keeps it

An event the page accepted is in the outbox (ADR 0109 D10) before the page is told so: an IndexedDB transaction with
durability `strict` completed. The standard calls `strict` a hint to flush, and a bucket is *best-effort* until it is
made *persistent*, after which it is not cleared without the person's consent. So:

- the node asks for persistence and publishes which it has;
- **the promise** is that a reload, a closed page or a crashed one loses no accepted event while the bucket stands;
- a bucket that was cleared is found by the absence of the key and the incarnation: the node joins as a new instance,
  and the document is told that the outcome of what it had waited for is unknown, as after a fence.

**One incarnation, one store.** What the node keeps is kept under the incarnation it was made in. A change of person
(ADR 0116 D1) is a new incarnation: when it is confirmed, the events, answers and published state kept under the one
before are deleted, in the transaction that records the new one, before anything of the new one is shown. The other
pages are told, and drop what they were shown. The offer that waits for a proof, and the challenge computed from it,
survive the redirect to an identity provider and back, since they are in the store. A browser gives no promise that what
was deleted is gone from its medium, and the record says no more than that a page is not shown it.

A page that is frozen is a process that stopped. Its timers are due when it runs again, as after a restore.

### D7. The surface is generated, and is not a backend

From the document a page uses: the type of what it publishes, the type of each event it takes, a function that raises
one, and a subscription to the published snapshot, as a JavaScript module with a TypeScript declaration. No rule of the
document is in it. It checks at the boundary what a type cannot hold at run time (a page is also written in JavaScript),
by the same schema, and refuses there what the machine would refuse. A wrong event is a compile error for a page in
TypeScript, held by a test that must not compile.

### D8. What is the application's

The pages, the routes, the framework, the content security policy, how a module is served and held to its digest, and a
service worker if there is one. SCE names what the node needs of them: a secure context, one origin, and a module served
whole.

### D9. Same origin

The binding in a browser is to the origin that served the page. Another origin is a question of its own (a preflight for
each signed exchange, who may read), and is refused where the deployment is built.

### D10. The protocol is a model before it is code

`docs/formal/BrowserNode.tla` is the client that is several pages of one store: a lock that moves while its holder goes
on, a page that stops between any two steps, a store that is cleared, a person who changes, a server that forgets. It
refines `AtMostOnceService`, so a page that stops and a lock that moves end no request unanswered, and `Ends` says that
every request a document was told is accepted ends. `docs/formal/Freshness.tla` is D4, with a thief who signs ahead.
Checked by TLC on 2026-11-23, before any code of the browser shell: one request, 268,075 states; two requests, 216,143;
`Ends`, 66,226; the freshness step, 3,482; no violation.

| Taken out | What TLC finds |
|---|---|
| the nonce of a join in the store | a lock that moved, and an outcome lost |
| an offer taken only for the join the store waits on | an answer to another request |
| the number of a request in the store | an answer to another request |
| the store before the page is told | a request accepted and kept nowhere |
| the fence | a request that takes effect twice |
| a cleared store told | a request that never ends |
| the deletion with a change of person | what was one person's shown to another |
| the freshness step | a thief served long after they left |
| the present value in a refusal | a page whose request is never taken |

**What TLC found** that this record did not have: the second row. With two requests, a page that had not noticed held an
offer of an incarnation that was confirmed, and then fenced, by another page; it wrote that incarnation again and
numbered from one, and a late answer to the first request was taken for the second's. **What was seen while writing the
model**, and is shown necessary by taking it out: the first and third rows, where the record said that two pages that
both believe they hold the lock lose nothing but time, which holds only with both.

### D11. The node hosts the machine its page is written against, and serves its port

Amended 2026-12-17, while a page surface was first bound to a machine across the wire. D7 left the port to the page's
node and named no one who gives it, so each application would have written its own: the envelopes of a request, the
answer matched to it, the values held between two of them, and what a fence does to a request in flight. Those are the
machine's router and the client core's, and one generated machine already does all four on a native host
(`ServedMachine`). The node hosts that machine, as a native host does, and is its link; it is one adapter, the node
package's, not one per application.

- **The machine runs in the node's module.** `sce_rust_mesh::page::Page` (feature `browser`) holds one generated
  machine on an endpoint whose transport is the node: what the machine sends is an envelope the node accepts, what the
  machine subscribes to is the node's subscription, and every tell of the node (`arrived`, `notified`, `fenced`,
  `joined`, ...) reaches the machine as its link's event, so a request's answer is correlated by the machine's own
  invoke id, and a fence tells the machine of every request in flight to the server that its outcome is unknown
  (`error.communication`, SCE_MESH.md section 16.7 row 20), as a native fence does. The module exports the machine as a class (`Machine`: `raise`, `told`, `woken`,
  `snapshot`), made by `sce_rust_browser_node::host` from the binding and the generated policy; an application's
  module exports its constructor beside the node's classes, built from its own documents.
- **The machine is built under a session id the host draws from its seed** (2026-12-18). The module has no randomness
  the runtime reads (docs/adr/0045), so a machine there is built under an id it is given. `Page::start` and `host`
  draw it from the 32 random bytes the node gives, before any envelope's, and hand it to `build` beside the slot:
  `|slot, session_id| Policy::new_with_session_id_in_place(slot, session_id)`. A `build` that took the slot alone
  called a constructor wasm32 does not compile, so no module could be built by it.
- **The node serves its port.** `node.port()` is the `MachinePort` of D7: `raise` steps the machine, `subscribe`
  hands each snapshot, `subscribeValue` each value the node presents (ADR 0152, D7). The page that speaks (D5) runs
  the machine; a page that does not hands what it raises to that page over the channel and is told each snapshot. The
  page's script carries the machine's effects and decides none of them.
- **The settings are the binding's.** A node whose settings name another server, or subscribe to other values than
  the machine's binding lists, is refused when the machine is made (`PageError::Settings`), so what the node asks of
  its server is what the machine was generated to ask. So is a machine with an `outbound_buffer:` (point 9 of the
  amendment of 2026-12-27).
- **Held by** the kit crate (`backends/rust/browser-node/kit/machine`): two documents, a page's machine that asks and
  subscribes and its server's, generated by its build script; a native test of the machine on a node's tells; and a
  case of the kit that runs the whole chain, page, surface, port, node and server, through an answer, a value, a
  `412` and a new incarnation, under Node and in both engines.

Left open: the machine's state is not yet kept in the node's store, so a page that reloads, or takes the lock from one
that ended, starts the machine anew while the store keeps what it accepted; whether a subscription the machine held is
owed again under a new incarnation is held by the kit's case alone, not by the model; and a document of
`datamodel="sce-static"` cannot read the `reason` of an `error.communication` (an `error.*` event carries no
schema), so it cannot tell a fence's row 20 from an interruption's row 1, and the kit's page ends its request on
either.

## Not in scope

Push to a page that is not running, WebTransport and WebSocket from a page (`wss` exists and its browser shell is its
own record), several origins, a shared worker as the node, other wasm hosts, and any one application's pages.

## Consequences

- The client core has one form, with no thread in it; a native consumer sees the same port.
- What proofs and traces ADR 0115 asks of the core hold of the browser too, since it is the same core.
- A page written against the surface is told of a wrong event before it runs.
- A browser without the algorithm is refused, and the deployment must know it.

## Alternatives rejected

- **A browser client of its own, in TypeScript.** A second core, and a second set of rules.
- **A blocking adapter in a worker.** It waits where the standard lets a worker wait, splits the node across two
  memories, and leaves the core as it is.
- **A software key when the platform has none.** It is extractable, and the refusal is the honest answer.
- **A lock as the fence.** It is per storage bucket, and a page may be stopped while it holds it.
- **The last exchange's nonce as freshness.** The server would hold state for each, and two exchanges in flight would
  race.

## Order of work

Each step lands with a test that fails without it.

1. The core separated from the native shell, with no change of behaviour; its trace and its first Verus contracts (ADR
   0115 D4, D13). Landed 2026-11-23: the core (`https/client_core.rs`), whose inputs and effects are the trace, and the
   proof of its numbers (`https/client_mailbox.rs`). Needs nothing of ADR 0116.
2. (2026-11-23) This record's model (D10), checked, with its failing configurations.
3. The freshness step (D4), server and native client. Landed 2026-11-28: the server's values and their key
   (`https/freshness.rs`), the server's refusal and the value every answer gives (`https/server.rs`), the value as one
   more component of each signature that carries it (`https/signature.rs`), the client core's input (a refusal that
   gives a value) and effect (the request signed again at once, or after its backoff) in `https/client_core.rs`, and
   the rules over their numbers proved by Verus (`https/fresh_step.rs`, ADR 0115 D13). deploy.yaml's `fresh_ms`
   reaches the peer table; the server reads it where it serves an open machine's binding, which is ADR 0113 step 5.
4. The browser shell: `fetch`, the key, the store, the lock; the kit in Node and two engines. Landed 2026-11-28: the
   module's half of the shell (`https/browser.rs`, feature `browser`, built as `sce-rust-browser-node`), which steps
   the core and makes the signature base the page's key signs (`signature::RequestKey`, the native signer's own
   code); the page's half (`backends/rust/browser-node/js/node.mjs`): `fetch` in mode `same-origin`, the key of D3
   in IndexedDB, the outbox of D6 in IndexedDB with durability `strict`, the Web Lock and channel of D5, the page's
   timers; and the kit (`backends/rust/browser-node/kit`) against the binding's own server, under Node and in
   pinned headless Chrome and Firefox, in the lane `wasm32-scenarios`. Decided in the landing: a browser node's
   binding is `receipt: durable` and its credential the `key` authenticator's, refused otherwise when the client is
   made, since what the page accepted is released only by the server's `200` that carries it (D6, ADR 0109 D10);
   and what of D5 must be one in the store is, in this step, the outbox and its numbers, the store's. The nonce of a
   join and the incarnation were made rows of the store on 2026-12-09, with the browser's join: the module takes the
   instance id the page gives (ADR 0113 D7, the host's) and what the page's store held of the membership when it took
   the lock; the core asks the store for each change of it (`Task::Keep`) and goes on under what the store answers
   (`Input::Kept`); and `node.mjs` makes each change in one transaction of the store, the nonce written only where it
   holds neither an incarnation nor a nonce, the offer only where it holds no incarnation and waits on the join of that
   nonce, a fence letting go of the incarnation, where the store still holds it, and deleting what was accepted under
   it (D6). The number of a request is the store's too, as the model has it: an instance's store accepts a request
   only while it holds an incarnation (`PAccept`), so a request handed before the join, or after a fence, is refused
   (`NodeRefused` `unjoined`), nothing of it is kept, and the page hands it again once the node publishes `joined`;
   and it numbers each request within the incarnation, from one at the offer it takes (`PTake`), in the transaction
   that accepts it, writing the number as the envelope's `sequence_no` (ADR 0113 D5; the module's `numbered`), so
   the core's low-water mark of a new incarnation starts at one. The kit holds two pages that both speak to one
   incarnation, a request refused before the join and numbered first once handed again, and a fence to that deletion
   and to the numbering from one after it (`docs/formal/BrowserNode.tla`: `PNonce`, `PJoin`, `PTake`,
   `PAccept`, `PFenced`). None of this is the C++ client core's (ADR 0181): it has a native shell and no browser
   one, keeps its membership itself as the native Rust shell does, and so takes no `Task::Keep`; the browser shell is
   this record's Rust module alone (D2). The engines' versions the kit runs in
   are the pins of `scripts/install_chrome.sh` and `scripts/install_firefox.sh`, which is where Ed25519 in WebCrypto
   is measured.
5. The generated surface, with the test that must not compile. Landed 2026-11-28: `sce-codegen surface`
   (`sce-build/src/page_surface.rs`, the templates `tools/codegen/templates/surface`) writes, from a
   `datamodel="sce-static"` document, `<name>.mjs` and its declaration `<name>.d.mts`. Decided in the landing:
   the events are those the machine takes from outside, the platform's own left out, each typed by the payload
   schema its schema unit declares (ADR 0087, section 1) and checked at run time by that very text, so the module
   and the machine's reader of a payload hold one language; every value is in that wire form (ADR 0086, section
   3.1), a 64-bit integer the text of its digits; what it publishes is the snapshot a host of every backend reads
   (every active state, the published variables, `truncated`); and the machine is reached through a port,
   `MachinePort` (`raise(name, data)` with the JSON text of the payload, `subscribe(listener)` with the JSON text of
   each snapshot), which the page's node gives and the surface does not implement, since it is not a backend. The
   test that must not compile is `backends/rust/browser-node/surface/pages/wrong.mts`: under the TypeScript
   `scripts/install_typescript.sh` pins (5.9.3, the last line of the compiler written in TypeScript, one archive
   that runs on the lane's Node), each line it marks wrong is an error and no other line is, beside `right.mts`,
   which compiles; Node runs the module's refusals of what a page in JavaScript hands it; both in the lane
   `wasm32-scenarios`. The documents named in "Amends" moved in the same landing: `SCE_MESH.md` §18 and §22.6, ADR
   0115, and `docs/SCE_ACCEPTED_SUBSET.md` section 2.15.

6. The node hosts its page's machine and serves its port (D11). Built 2026-12-17: `sce_rust_mesh::page`, the
   module's `Machine` and `host`, `node.port()` in `node.mjs`, and the kit crate `sce-browser-node-kit` with its
   chain case in the lane `wasm32-scenarios`. A generated policy tells a generic host what it publishes
   (`PersistentPolicy::published`).

Steps 3 and 4 need ADR 0113 step 4.

## Amendment of 2026-12-27: a page brings the proof of a person

ADR 0116 has a generated server judge the proof of a person. No client SCE generates can bring one, so a deployment that
requires it (`members.person.proof: required`) serves nobody through SCE's own page. This is the client's half: the core
of D1, and the browser's shell over it. The native shell over the same core lands after it; the C++ client core (ADR
0181) refuses the word by name (point 11).

### The textbook structure

- **The core knows no provider.** To it a proof is bytes for an offer. What makes them, an authorization code with PKCE
  (RFC 6749 section 4.1, RFC 7636), is the shell's, as the key and the store are. A passkey is another shell's proof.
- **One transaction of authorization, kept whole.** RFC 9700 section 2.1 binds `state`, `nonce` and the PKCE verifier to
  one transaction of one user agent. That transaction is a row of the node's store, not the memory of a page.
- **An exchange may be repeated, a code may not.** So the proof is sent again as it is until the server says what became
  of it, and only the server says that.
- **What waits belongs to whoever it was sent for, and is carried under no other.** This is an invariant of every shell
  and not a remedy: one person's act is never another's, nor is what was sent for nobody a person's who signs in after
  it. Whoever acts next, what waited is let go of and told as undone, before they act. An incarnation is what says who
  acts, since no client is told who a person is. So one who comes back after their time ended is another here, even a
  few seconds later, and what waited for them does not go on under their next incarnation, in a page and on a native
  host alike. Were the server to answer whose proof it took, that one case could be kept; it is not decided here.
- **Who stands behind an incarnation is the server's to say, each time a node starts.** What a store kept for a person is
  shown to nobody on the store's word alone.

### What is decided

**1. The node joins for a person when the page asks, and not before.** The generated settings say what the deployment
says, `required` or `accepted`. Under `required`, a node whose store holds no incarnation makes no exchange: no offer is
spent on a page nobody signs in at, and no address grows stale on the screen. It tells `person_needed` as it starts, so
a page opened for the first time knows that it has to ask. The page calls `node.signIn()` and is answered the address to
send the person to. The node never navigates. It is one call for the first person and for the next: a node that already
stands, for nobody or for a person, goes on under what it holds until the new proof is confirmed (ADR 0116, D2).

**2. The trip is a row of the store.** Beside the incarnation, and not in its place, the store's membership keeps
`proving`: the nonce of the join, the incarnation offered, `state` and the PKCE verifier, and once the person is back the
code. Each step of it is one transaction that reads the row it changes:

| Step | Written, if | |
|---|---|---|
| ask | no trip stands, or its offer's time has passed, or a fresh sign-in is asked and it is of none (point 9) | the nonce of the join |
| offered | the row waits on that join | the incarnation, `state`, the verifier |
| returned | the row's `state` is the one that came back | the code, and `iss` where one came; `state` is gone |
| confirmed | the row is of that incarnation | the incarnation becomes the store's and the row goes; what was kept under the one before is deleted (D6), if any |
| refused | the row is of that incarnation | the code, the verifier and `state` go, the offer stays |
| ended | the row is of that incarnation | the row goes |

The store takes no event before *confirmed* (`PAccept` asks for an incarnation): what a person does before they are known
is not sent for whoever comes.

**3. No tab owns the trip.** This is the answer to several tabs. `signIn()` in a second tab finds the row and is
answered the same address, so there is one offer, one `state` and one verifier however many ask, and none is overwritten.
A tab that is closed on the trip leaves nothing to release: the row stands, the person returns into any tab of the
browser, or asks again in another and is given the same address. A lock would need an owner that can die on the trip and
a bound to take it from them. If two tabs both leave, the first return spends the `state`; the second is told `stale`,
and that tab is as signed in as the other by what the node publishes. After a refusal the next address has a `state` and
a verifier of its own.

*One `state` in two tabs is no weaker against a forged return.* What `state` proves is that the browser a return comes
into is the one the request left from (RFC 6749 section 10.12), and the two tabs are that one browser: they share the
origin, the store and the key, and either could read the other's value if it had its own. Whoever forges a return is
outside it, and has to know the value, which is 256 bits of the platform's random source, written nowhere but in the
store of this origin and in the request to the provider. A second tab puts the same bytes into a second request to the
same provider, as a reload of the first does. It gives a forger no second value to hit and no second try: the row is one,
its `state` is compared and removed in one transaction, and the first return that matches ends it for both. And a return
that did carry it would still bring a code whose token must state this offer's challenge as its `nonce` and whose
redemption needs this row's verifier, so another person's code signs nobody in.

An address is good while its offer is. The server gives `login_ms` with what a person signs in with, as the member
`offer_ms` beside `parameters`; `signIn()` answers the row's address until that has passed since the offer came, by the
page's clock, and asks for a new offer after it. An earlier renewal would take the verifier from a tab that is on its
trip. Whoever returns too late is told `offer_ended`: a wrong clock or a slow person costs a second trip, not a wrong
answer. While a code waits for its answer `signIn()` answers what becomes of that one.

**4. The return is read by the node, and first.** `takeRedirect()` of the module, one synchronous call the page makes
before any other script of its own, reads the query of the address and replaces the address and the entry of the history
by the same one without it. The page gives what it answered to `startNode`. The page has to make the call because no
module runs before it is called; what is taken, and that it is gone from the address, is the module's. The page of the
redirect is served with `Referrer-Policy: no-referrer`, which is the operator's to set and is said in the deployment
guide.

`state` is compared in the transaction above. `iss` is carried as it came and is judged by the server, before its first
call (RFC 9207 asks the check of whoever knows the issuer, and here that is the server alone). An answer without a code
spends the `state` and keeps the offer: `access_denied` is told as `cancelled`, any other as `not_signed_in` with the
error's code of RFC 6749 section 4.1.2.1. `error_description` is text of whoever made the address and is dropped.

**5. What is sent.** The join announces the proof (`Sce-Mesh-Joining: proof`); the core computes the challenge from the
offer and gives it to the shell, which writes it as the `nonce`. The proof goes as the body of the exchange that names
the offer, a JSON object of `code`, `code_verifier` and `iss`. Both are exchanges of the lane that carries, since the
other may be holding a poll under the incarnation that stands. Nothing else is carried in them, and no exchange names an
offer without a proof.

**6. What the page is told.** Events, each published to every page of the origin, and none closes the link:

| Tell | When | What the node does |
|---|---|---|
| `person_needed` | as it starts, where a proof is `required` and the store holds no incarnation and no code; or the server answered a join `proof_required` | waits for `signIn()` |
| `signed_in` | the confirmation is in the store; and, in a node that starts under a person's incarnation, the server's first `200` under it | goes on under the incarnation, and shows (point 7); `joined` is told as before |
| `cancelled`, `not_signed_in` | the return carried no code | waits for `signIn()` |
| `stale` | the return's `state` is no trip's | nothing; told to the page that returned alone |
| `proof_refused` | `401 invalid_proof` | drops the code; waits for `signIn()` |
| `not_fresh` | `401 not_fresh`: the proof is good and of an authentication older than was asked for (point 9) | the same |
| `provider_away` | `503` to a proof, once until it ends otherwise | sends the same proof again after `Retry-After` |
| `offer_ended` | `412` to a proof | drops the trip; waits for `signIn()` |
| `person_ended` | an incarnation that was confirmed by a proof is over, `by` the page's clock, the server or the next confirmation | point 8 |
| `signed_out` | `signOut()` let go of it | point 9 |

`signed_in` says for how long, `for_ms`, a duration, so that a page offers the next sign-in before the time ends under an
open form. The server gives `person_ttl_ms` as the member `person_ms` beside `offer_ms`, and the node counts it from when
it first sent the proof, which is before the server counted, so a page is told a little less and never more. A page that
opens while another speaks asks it over the channel, and is told the same with the last snapshot and values.

**The same code again.** A server that redeemed the code and lost its answer holds the member, and answers the repeat from
its store, `200` (ADR 0116, the amendment of 2026-12-27). One that ended between the two has a spent code, the provider
says so, and the repeat ends in `proof_refused`: the person signs in again. A transport that failed is repeated the same
way and told as `interrupted` is. The code is in the store, so another page, or this one after a reload, repeats it; it
is of use to nobody without the verifier, the node's key and the secret the server holds.

Why a proof was refused is not in the answer and so not in the event, but for `not_fresh`. The server's log has it.

**7. A person's values are shown once the server has answered for the person.** Today a page that takes the lock presents
what the store kept and starts the machine at once, before any exchange (`#lead`). For an incarnation of nobody that
stays: its values are the instance's, and a page without a network shows them. For one that was confirmed by a proof, the
node that starts reads the store and shows nothing of it. The kept values are presented, the machine is started and the
port gives a snapshot at the first `200` under that incarnation since this node started. A `412` in its place deletes them
(point 8), so whoever opens the browser after the first person's time sees nothing of the first, and nothing while the
server is not reached either. `accept()` is refused as `unjoined` until then: nothing is sent for a person by whoever sits
there meanwhile. What was accepted before stays in the store and is carried once the server has answered.

The same rule holds a node that goes on running. When the person's time (`for_ms`) has passed by the page's clock, as
after a laptop slept through the night, the person's time ends as point 8 says, but for the store: nothing is deleted,
since the clock is the page's and the word is the server's. The node is then where a start is, and the next exchange
brings the word: a `412` deletes, and hands back what was not carried as `fenced` does today; a `200`, under a clock that
was wrong, starts a new machine and is told as `signed_in`.

**8. When the person's time ends.** There is one order of an ending, whoever says that it is over: the page's clock
(point 7), the server, the person (point 9), or the next person's confirmation. The server fences the incarnation:
`person_ttl_ms` passed, the directory took the person out, or the lease of a member that stopped polling ran out. They
are one answer and the node cannot tell them apart. For an incarnation the store knows was confirmed by a proof the node
tells `person_ended` with what `fenced` hands back today, and joins no more by itself: where a proof is only `accepted`
it would otherwise go on for nobody while the page still shows a name. In the transaction of the fence everything kept
under the incarnation is deleted (D5, D6), so the store has nothing of the first person to hand to the second. The node
is not told who a person is and treats whoever comes as the next one.

**The machine the node hosts ends with them** (D11), in this order:

1. the store has let go, except where the page's clock alone says that it is over;
2. the machine, where it runs, takes the fence as it does today: each request in flight has an unknown outcome
   (SCE_MESH.md section 16.7, row 20). What it sends in that step goes nowhere;
3. the snapshot it ends that step with is told to the pages that show it, which may need what is in it: the key a save was
   asked under, whose outcome is now unknown, and the version a draft was made from. It is the last, and is kept in no
   store;
4. the machine is ended, the values presented are dropped, and the port tells `null`, which the generated surface
   declares, so a page is written for a moment with nothing to show;
5. `person_ended` is told, `by` whom, with what was let go of. At the next confirmation the node makes a new machine.

What a person typed, and what a page kept from that last snapshot, is the page's own and is not touched. A machine that
does not run, since the server had not answered yet, tells no snapshot, and none of it was shown.

**A confirmation over one who still stands** is such an ending too: `for_ms` is told so that a page can offer the next
sign-in early, under an open form, perhaps in another tab. The server ends the incarnation before in the write that
confirms the next one (ADR 0116, D1), so what the store holds is carried *before the proof is sent*, under the incarnation
that still stands. The proof waits for that, 5 s at most and no longer than it takes to know that the server is away or
the exchange refused, since a code is good for as little as a minute and a lane that is broken must not hold up a sign-in.
What is not carried by then, and what is accepted until the transaction of *confirmed*, that transaction lets go of and
hands back with its number, as `signed_out` does. The old machine then ends by steps 2 to 5, and only after them the new
one is made and `signed_in` is told. For an incarnation of nobody the same holds, and `fenced` is told in place of
`person_ended`.

**On a native host** the same invariant is held in two places, since its machine's endpoint and its client run beside each
other and there is no store between them that takes an event under an incarnation. The client tells who acts, a person
confirmed or a person over (`signed_in`, `person_ended`, whose `by` may be the leave of the host or the stop of its
client), and the endpoint lets go of everything it holds that has not left as another acts: what waits for the link in an
`outbound_buffer:`, for its backoff, for a checkpoint to be durable or for a durable binding's next send. A request is row
5 of SCE_MESH.md section 16.7 and any other envelope row 2, and what had left was row 20 by the fence before it. The
endpoint hears of a change later than the client makes it, so it says of each envelope it hands over whom it acts for,
and the client refuses one that is not of whoever acts by then, a refusal no retry repeats. An interrupted link ends
nothing: the same person's goes on waiting. An endpoint is therefore given every event of its link, those of the person
among them (`sce_rust_mesh::https::deliver`); one that is not told who acts sends for nobody, and the client takes none
of it for a person.

A raise and a sign-out in one turn of a page that does not speak go by two ways, and the raise may reach the page that
speaks after the store let go. It is then counted by nobody, is not accepted, and the last snapshot tells it as undone.

**9. A person signs out.** `node.signOut()` does what the fence does, by the person's hand:

- **It lets go here first.** One transaction of the store takes the incarnation, the trip if one stands, and everything
  kept under them, and writes that a person left. Then steps 2 to 4 of the order above, and `signed_out`, with the
  envelopes that were let go of. Any page can do it, whether or not the page that speaks answers, and without a network.
- **What was accepted is not lost unasked** (D6). Everything accepted and not carried is counted in one place, the
  store, and a sign-out asks it. So nothing a page's machine sends waits anywhere else: the store accepts without a
  network, a machine with an `outbound_buffer:` (SCE_MESH.md section 10.10), whose sends would wait in its router, is
  refused when it is made (`PageError::Buffered`), and what the machine sent before the sign-out was asked is accepted
  before it is counted. `node.uncarried()` answers how many events the store holds that the server does not.
  `signOut()` while it holds any is refused by name with their number, in that same transaction, so one accepted in
  between is counted too; `signOut({ discard: true })` says that they may go.
- **Then it leaves at the server.** The page that speaks sends one signed exchange, once, after the store let go; nothing
  waits for it, and it is sent so that it outlives the page (`keepalive`). Lost, the member stands until its lease ends,
  as it would have without it.
- **It answers where the provider signs out**, `logout`, or `null`. A provider that publishes an `end_session_endpoint`
  (OpenID Connect RP-Initiated Logout 1.0) has it given to the page with what a person signs in with, as the address
  with `client_id` and, where the configuration names one, `identity.signed_out` as `post_logout_redirect_uri`. The node
  keeps it from the sign-in, so it is there without a network. Whether the page goes there is the page's to decide: it
  ends the person's session with every application of that browser. No `id_token_hint` is sent, since no browser holds
  the token, so a provider may ask the person to confirm.

**The leave.** The protocol has none today: a member ends by its lease, by a revocation of the host's or by the next
confirmation. The smallest one adds no header and nothing to what is signed: `DELETE` on the resource the instance posts
to, `<base>/sce-mesh/<version>/<machine>/<instance>`, under the incarnation in `If-Match`, with no body. The method, the
address and `if-match` are covered by the signature already (SCE_MESH.md section 22.9), which holds the method as the
one value `POST` today and then holds two. A leave refused for its fresh value (`use_fresh`) is signed once more with
the present one; no other answer has it repeated. The server ends exactly that incarnation, by the store's `end_revoked`
with the `Revocation::Incarnation` that is there for it, and tells its pool as of a lease that ended, so nothing more is
written for whoever left and their place is free. It answers `200`, and `412` where the incarnation does not stand,
which a repeat gets; the node does nothing with either. Where the proof of a trip was sent and its answer had not come,
the node leaves under that incarnation too, since the server may have confirmed it; and where it has not yet, the leave
ends the offer, so a proof that arrives after it is answered `412` and nobody stands who signed out. A leave that arrives
after the next person was confirmed names the incarnation before theirs and ends nothing. A server that does not know the
method answers `405`, as today.

**The next sign-in is a fresh one.** A provider that still knows the person would answer the next trip without a word, and
the same person would be back. So the `signIn()` after a `signOut()` asks for a fresh authentication, until somebody is
confirmed; `signIn({ fresh: true })` asks for one at any other time, as a page does that offers "somebody else". It is
said in two places:

- *in the address*, for the provider: `prompt=login` and `max_age=0` (OpenID Connect Core 3.1.2.1). Whoever has the
  browser can cut them;
- *in the join*, for the server: `Sce-Mesh-Joining: fresh-proof`, a second value of the header that is signed already.
  The server keeps with the offer when it was made, and takes for it only a proof whose `auth_time` is not before that
  moment, with the skew of 60 s every moment of a token is read with. A proof without a new authentication is refused,
  and the offer stands.

**A provider that ignores what the address asks** would leave whoever signed out once refused at every try, in that
browser. So a proof that is good but of an authentication older than was asked for, by the offer or by `max_age_s`, is a
refusal of its own: `not_fresh` among the outcomes of `sce_server_person_proofs_total`, a line of the server's log that
names the provider as the cause, once a minute at most, and `401 error="not_fresh"` to the page. That gives nothing
away: it is said only of a token that verified for this very offer, to whoever holds that offer and knows what they
asked. A page can then say that the provider did not ask again, and offer the way out that is left, `logout`.

So an address that was cut gets nobody in as the person who left, except within a minute of their having signed in.
What this stops is a mistake, and whoever has only the page. Someone who runs code of their own in that browser can
have the node ask without the word, or take a new instance: the server cannot tell their join from an honest first one.
**A deployment that must exclude that asks a fresh authentication of everyone:** `identity.max_age_s: 0`. To make that
exact, the oldest authentication taken is measured from the offer and not from the judgement where the offer is the later
bound: `auth_time` must be within `max_age_s` of now, or not before the offer. With 0 it is the second alone, and the time
a person takes at the provider does not count against them. No further key is needed. It is also what a deployment sets
whose devices several people share: whoever left without signing out may otherwise be answered for by the provider when
the next one sits down (docs/SCE_SERVER_DEPLOY.md, section 2.7, `max_age_s`).

**10. How long and how many are the operator's to choose, under what the deployment states.** `lease_ms` and
`max_instances` stand in deploy.yaml and so in the one program every installation runs, while `person_ttl_ms` is each
operator's. The configuration may give both, `members.<machine>.lease_ms` and `members.<machine>.max_instances`; one left
out is the deployment's.

- **deploy.yaml states the most**, and a start whose configuration gives more is refused (78), saying both. A lease below
  `provisional_ms` is refused as it is in deploy.yaml.
- **Why there is a ceiling.** The routers of the generated machine are built for `max_instances`, the networks the
  deployment's properties are checked on have at most that many instances, and `lease_ms` is what the author of the
  deployment promises about a device that was lost. A smaller number is within all three.
- **The configured number bounds the members of the store**, and a session's router keeps the deployment's. A session that
  was kept with more instances bound than the new number would otherwise not be restored.
- **A deployment that states fewer than before is refused by name at the start** (78), where sessions of the machine are
  kept. Today such a session is found when it is loaded, by an error of its checkpoint. The store keeps the largest
  `max_instances` its sessions were kept under, so the start compares two numbers and reads no session. The refusal says
  both and the way out: the old number in deploy.yaml, and the smaller one in the configuration.
- **A start under a smaller configured value puts nobody out.** Members past a smaller `max_instances` stand, and a new
  one is shed `503` until fewer do. A member keeps the end its last exchange gave it and has the new lease from its next
  exchange on, so one that never comes again stands at most as long as it would have.
- An open page renews its lease with nobody at the desk. A long lease therefore gives up no limit on idleness; there is
  none in it.

**11. Who refuses.** `orchestrate --server` says in its report, where `proof: required` stands, which clients can join. A
C++ binding of an instance of an open machine whose deployment requires a proof is refused when it is generated, with the
machine and the key named, until ADR 0181's core has the word.

### What it costs

- **A person who is signed in has no use of the page offline.** A page opened, reloaded or taken over without the server
  shows nothing of theirs and takes nothing from them until the server answers (point 7). One that is open and loses its
  connection goes on until their time ends. A deployment that needs work without a network lets its instances act for
  nobody.
- A laptop that sleeps longer than `lease_ms` is signed out, since a delegation ends with its membership (ADR 0116, D1),
  and what it had not carried is handed back as undone. The trip is short where the provider still knows the person, but
  is one. The operator chooses `lease_ms` with that in mind (point 10); the deployment guide says so.
- A page that holds the node's lock and is frozen by its browser answers no `signIn()` of another tab, as it makes no
  exchange of any other kind today (D5). A sign-out in another tab lets go all the same; its leave waits, and may be lost.
- A sign-out without a network leaves the member at the server until its lease ends. Nobody but this browser holds its
  key, and this browser's store has forgotten the incarnation.

### The protocol is a model before it is code

`BrowserPerson.tla` is a module of its own beside `BrowserNode.tla`, which has the pages as one node and keeps its
promises. It has the row `proving`, a person who leaves and returns to any page or to none, a return somebody forged, a
code that is redeemed once, a server that ends after redeeming, a provider that answers for whom it knows without
asking, `signOut` as a step of any page, and a leave in the network that is lost, repeated or late. Its promises:

- an incarnation of the store that acts for a person was confirmed by a return to this browser;
- what is shown was made for who is there, and **what a page shows of a person the server has answered for since the node
  that speaks started**;
- a leave ends no incarnation but the one it names, and nobody who signed out stands on once it arrived;
- every ending of a person tells the last snapshot of what was shown, or nothing was ever shown;
- no accepted event is let go of in silence: by a sign-out only where it says so, and otherwise handed back;
- whoever returns with a code ends signed in or told by name.

Parts to take out, each of which TLC must then miss: the trip in the store, the comparison of `state`, the comparison of
the incarnation at *confirmed*, the store asked before the provider, the refusal of an authentication from before the
offer, the deletion, the wait for the server's answer before anything is shown, the last snapshot at an ending by the
clock, the incarnation a leave names, the leave under a trip whose proof is out, the offer a leave ends, the count in the
transaction of a sign-out. `PersonSends.tla` is the invariant on a native host, whose endpoint hears of a change later
than its client makes it: what the endpoint lets go of, what the client judges and lets go of, and that nobody is one of
those who act, each of which TLC must miss as well. It also says that what was sent is in the end carried or told as
undone, which rests on every letting-go being told and on none of those four. What `BrowserPerson` takes as given is
said in it; one thing no part of this can hold: another person who sits down within the time of one who did not sign out is that
person to the browser, and one who comes after it gets a fresh authentication only if the page asks for one.

### Order of work

1. The model, checked.
2. The server: `offer_ms`, `person_ms` and `logout` in what a person signs in with, the leave, `fresh-proof` and the
   measure from the offer, `not_fresh`, the two values of the configuration, the refusal of a smaller deployment, the
   report's word, the refusal of C++; SCE_MESH.md sections 22.1, 22.4, 22.5 and 22.9 and the deployment guide with them.
3. The core: the announced join, the proof, the four answers, the leave, with the trace. Its shell in the browser module.
4. `node.mjs`: the row, `signIn()`, `takeRedirect()`, `signOut()`, the tells, the wait before anything is shown, the
   machine's end; the kit's cases against the server's own binding with a provider of the test's, under Node and in both
   engines: each row of point 6, two tabs, a tab closed on the trip, an answer lost after the redemption, a second
   person who is shown nothing of the first with the server reached and not, the last snapshot before the `null` for
   each of the four endings, a second tab that holds a form with an event not carried while the first makes the trip, a
   sign-out with events waiting and without a network, a provider that answers the next trip without asking.
5. The native shell: `HttpsClient::sign_in` answers the challenge, `prove` takes the bytes, `leave` ends it, the same
   events.

## Open questions

Decided with the acceptance, each as recommended and with its reason.

1. `fresh_ms` is required of every `key` binding of an open machine, since a native client is as able to be read.
2. The surface carries its run-time checks always; they are the schema's and small.
3. The engines of the kit are Chromium and Firefox; WebKit when a host can run it.

## Sources

Checked in the text on 2026-11-22: the Web Cryptography API Level 2 (Ed25519, `extractable`, and the remark on a key
shared with another origin); the Fetch standard (the forbidden request-headers); the Storage standard (a bucket's modes
and what clears it); Web Locks (exclusive locks, their scope, and a crashed page's); Indexed Database API 3.0 (the
durability hint and its note); RFC 9449 (sections 2, 8, 11.2 and 11.4); `draft-ietf-oauth-browser-based-apps-25`
(section 5, and the sentence that nothing prevents a hijacked client). None was read through. **Not verified:** which
browser versions ship Ed25519 in WebCrypto, how each engine throttles a page that is not seen, and how long it keeps a
best-effort bucket; each is to be measured in step 4 and not assumed.
