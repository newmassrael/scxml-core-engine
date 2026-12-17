# ADR 0079 — A device holds a shared list through one peer core with one C ABI, and the core does no I/O itself

- Status: Accepted (2026-11-02). Written and accepted at the owner's order of that day, under the rule of
  2026-10-26 and 2026-10-27: the most long-term correct structure, textbook in its foundations, cost ignored. The
  order of work below starts with ADR 0042's own steps, which this ADR does not change.
- Amended 2026-12-18: the cryptography of the bindings' TLS is `aws-lc-rs`'s, with a post-quantum key exchange, where
  it was `ring`'s (the last entry of "Status of the plan").
- Date: 2026-11-02
- Related:
  - ADR 0034 (a shared list is held by its members, and the hub only relays), whose section 6 already rules that
    cryptography is one Rust implementation behind a C ABI;
  - ADR 0042 (the shared record list is a standard part), steps 2 and 3;
  - ADR 0043 (a child session is a machine of the deploy, and its parent gives it its mesh endpoint);
  - ADR 0046 (a change to a shared list is one unit);
  - `docs/SCE_SHARED_LIST_TRUST.md`, `docs/SCE_SHARED_LIST_MLS.md` (section 6, the other lanes);
  - the owner's decision of 2026-10-18 that the Mesh's transport for deployment is a downstream zenoh
    implementation (called here the deployment transport).
- Scope: what a device runs to hold a shared list with other devices through a relay: the boundary between the
  machine (generated in the application's language) and the host's trust, key and relay code; the one C ABI an
  application lane links; how the relay is reached; where a device's secrets live; and the order in which the
  pieces that exist are joined. Not in scope: the relay's own storage and hosting, the cryptographic review, the
  user interface of linking a device.

## Context

Every piece a device needs to hold a shared list exists, and they do not yet make one thing an application can use.

- **The trust layer** (`sce-rust-trust`, type `Trust`) admits another device's operations (`take_operation`, and as
  the mesh `Admission`) and signs its own (as the mesh `Sealer`); it keeps the membership log, the per-device chains,
  checkpoints and settlement, and saves and restores its state as text. It knows the events it secures **by name**:
  `SIGNED_EVENTS = ["todo.write", "todo.supersede"]`, `FLOOR_EVENT = "todo.floor"`, and the signed bytes of a write
  and a note are laid out from those events' fields (`message.rs`). Those are the events of the test fixture
  `todo_peer`. The standard part an application invokes, `sce:std/shared/record_list.scxml` (ADR 0042), speaks
  `record_list.*`, which the trust layer does not accept.
- **The relay** (`sce-rust-relay`) verifies, keeps and hands back signed records; its protocol is request and
  response JSON texts (`protocol::VERSION = 1`). A host reaches it through a `Courier<L: Link>`, where
  `Link::call(&Request) -> Result<Response, LinkError>` is synchronous; the WebSocket link (`WssLink`) owns a
  current-thread runtime and blocks on each call. The relay admits only what `Trust::take_operation` admits, so it is
  as bound to `todo.*` as the trust layer is.
- **The group key** (`sce-rust-mls`) is reached by other languages through `sce-rust-mls-capi`, a hand-written C
  header checked against the exports, opaque handles, `int32_t` statuses with a per-thread message, buffers owned
  by the library, an ABI version, and one recorded scenario replayed from C, C++, Python, Go and Kotlin (JNA).
  Nothing else of the device has a C ABI.
- **The Mesh** (`sce-rust-mesh`) carries a machine's `<send>` through a `Sealer`, a router and a
  `Transport::transmit(peer, bytes)`, and takes what arrives through `receive`, `Admission` and `peer_ready`. Its
  WebSocket binding (`wss`) is the one in this repository; the owner decided that deployment runs on the
  deployment transport, a downstream project that depends on this repository, so its adapter cannot live here.
- **The world** runs `todo_peer` with `Trust`, `Courier` and an in-process relay between Rust devices
  (`a_shared_list_runs_through_a_relay_with_no_hub_machine.rs`, and the MLS variant). A Kotlin copy shares the to-do
  list with Rust copies without the trust layer or a relay.

An application that generates its machine in Kotlin (a phone) or Swift, and later in Rust for a desktop and the web,
needs all of this on its devices. What is missing is not a mechanism but a **shape**: which side of a boundary each
piece is on, what crosses it, who drives time and I/O, and in what order the existing pieces are joined so that the
protocol exists once.

## Decision

**A device holds a shared list through one peer core: one Rust library that composes the trust layer, the group key,
the relay's client side and the device's saved state, written once and reached by every lane through one C ABI. The
core performs no I/O and starts no thread; the host gives it bytes and time and carries away the bytes it emits. The
machine, generated in the application's language, stays where it is and talks to the core only in the record list's
own events.**

### 1. Two sides, one boundary

| Side | Holds | Written in |
|---|---|---|
| The machine | the record list and the application's rules: registers, observed-remove sets, digest, merge (ADR 0042, 0046) | the application's language, generated from the documents |
| The peer core | identity, membership log, per-device chains, sealing and opening, MLS, checkpoints and settlement, the relay's client protocol, the device's saved state | Rust, once |

What crosses the boundary is exactly what ADR 0034 section 3 says the host maps: the machine's outbound
`record_list.write` and `record_list.supersede` (addressed to `#hub` or `#people`) become the core's operations; an
operation the core admits becomes the inbound event the machine takes. Both are the event's name and its payload as
JSON text, the form the Mesh and the relay already use. The machine is not changed by having a core behind it, and a
machine with no core (a single device, the scenarios) runs as it runs today.

This is the textbook separation of an application's replicated data type from its authentication and delivery
layer: the merge is commutative and needs no trust, and the trust needs no knowledge of what is merged beyond the
fields it signs.

### 2. The trust layer secures the standard part, and the protocol exists once

Before the core is built, the trust layer is bound to the standard part:

1. ADR 0042 step 1 is verified (the standard part on every backend `todo_peer` runs on). Done 2026-11-02.
2. ADR 0042 step 3: the trust layer and the relay name the standard part's events, and only those. The table of
   signed events, the floor event and the field layout of the signed bytes follow **one declaration that belongs to
   the standard part** (its event schemas), held to it by a test, not written as names in `message.rs` alone. A list
   built on the standard part is secured without the trust layer learning the application. The tests that ran
   `todo_peer` under the trust layer or through a relay run the standard list as a copy a host starts.
3. ADR 0042 step 2 (`todo_peer` rebuilt on the standard part, its duplicated body deleted) follows ADR 0043, as that
   ADR orders; a device's core does not wait for it (ADR 0042, "The order of steps 2 and 3", the owner's order of
   2026-11-02).

The signed bytes keep their domain separation and layout rules (length-prefixed parts, the list's name and the
event's name first); the event names in them change, which is a new domain version (`sce-trust/event/2` in place
of `sce-trust/event/1`), since a signature must not verify under two meanings. The fields the list's second
revision added to a write and a supersede (`parts`, `atWallTime`, `atCounter`) are signed, and a field an event
leaves out is signed as its schema default (ADR 0046, "The trust layer").

### 3. The core is sans-I/O

The core is a state machine over inputs and outputs, in the manner of protocol libraries that leave I/O to their
host (QUIC's and TLS's state-machine cores are the reference examples):

- **Inputs:** an outbound event from the machine; a response or pushed record from the relay; the current time
  (wall clock and monotonic), given with every call; a request to start a round (`sync`, `resync`, `reread`).
- **Outputs:** an inbound event for the machine; a request for the relay, as the protocol's text; the instant at
  which the core next wants to be called; refusals, each with its reason (ADR 0046's refusal is the model).
- The core reads no clock, opens no socket, spawns no thread and blocks on nothing. A round is a sequence of
  requests the core emits and responses the host returns; the host may hold a response for minutes, lose the
  connection, or be suspended by its operating system, and the core resumes from what it was given.

Why: a phone's operating system decides when an application may run (a scheduled background job, a push, the
foreground) and kills it without notice; a core that owns a runtime fights that, a core that is driven fits it. The
same core then runs under a test's virtual clock and network in the world, deterministically, which is how the
protocol is verified at all. The present `Courier` keeps its synchronous `Link` form as a convenience for Rust hosts,
built over the sans-I/O core, and `WssLink` becomes one transport among others (section 5) rather than the only way a
round can run.

### 4. One C ABI, the conventions of the MLS ABI

`sce-rust-peer-capi` is the one ABI an application lane links. It follows `sce-rust-mls-capi` exactly, so a reviewer
learns one set of rules:

- a hand-written C header kept equal to the exports by a test; an ABI version constant in the header and the crate;
- opaque handles created and freed by the library, used by one thread at a time;
- every function returns `int32_t`, 0 for success; the reason is per thread (`sce_peer_last_error`); a panic is
  caught and reported and never crosses the boundary;
- buffers the library returns are the library's and are freed by a call;
- events, relay requests and relay responses cross as UTF-8 JSON texts in the forms the Mesh and the relay already
  define; no structure is laid out twice in C.

The group key's functions are inside the core and are not called by an application lane separately; the MLS ABI
stays as the surface the group's own replay tests drive. One recorded scenario of two devices, a relay and a removal
is replayed through the peer ABI from C, Kotlin (JNA), Swift, Python and Go, as the MLS scenario is; a lane whose
toolchain is missing is skipped unless the tools are required.

Bindings are thin and written per lane over the C header (a Kotlin class over JNA, a Swift module over a module map),
not generated by a second interface language: the C header is the contract, and every lane, including those a
generator does not serve, reads the same one.

### 5. The relay is reached through a transport the core does not know

The relay's protocol is transport-independent: a request text, a response text, and records the relay pushes. A
transport carries those texts and says when it is connected; it knows nothing of what they mean.

- **WebSocket** (`/sce-relay/1`, the existing `serve` and `WssLink`) is the reference binding: it is in this
  repository, it is what the world and the relay's own tests use, and it is the fallback for a deployment that has
  no other.
- **The deployment transport** (a downstream zenoh implementation) is what deployment runs on, by the owner's
  decision. Since it depends on this repository, its adapter (the relay's request and response over its key space,
  and the Mesh `Transport` where the Mesh is used) is a crate in that project, written against the transport trait
  defined here.
- A transport is Rust where it can be, linked with the core into the native library an application ships, and
  driven through the same ABI, so that framing, authentication and reconnection are not written again in each host
  language. A host language gives only what it alone has: the network's reachability, and the permission to run.

The token that binds a device to a list at the relay (`token.rs`) is carried by the transport's authentication, as it
is by the WebSocket's `Authorization` today.

### 6. A device's secrets are one sealed state, wrapped by the platform's key store

The core holds a device's secrets (its identity seed, its MLS state, the keys of the epochs it holds, its chain
position) and saves them as one opaque state it seals with a key the host gives it. The host keeps the sealed state
in its own storage and keeps the wrapping key in the platform's key store (Android Keystore, iOS Keychain, the
desktop's key store), where it is not exportable. The core never calls a platform API; the platform's key store never
sees a protocol secret in the clear. The passphrase backup of `sce-rust-trust::backup` is the recovery path, and is
the application's to offer.

### 7. A replay of the application's own log does not write twice

An application that keeps its own command log as its original rebuilds its machine by replaying it from the start,
and the machine sends its writes again. The core makes sealing **idempotent on the write's identity** (register and
stamp): a write it has already sealed and published is recognised and produces no new operation, so a device's chain
never grows by a replay, and never signs two different things at one number (which ADR 0034 freezes a device for).
Operations of other devices that the core admitted are kept by the core and handed to the machine again after a
replay; since the merge is commutative, the order in which a replayed device takes its own writes and the admitted
ones does not change what it holds.

### 8. Verification

- The world runs the core on every device of a list, with the relay, under the virtual network: a Rust device, a
  Kotlin device through the C ABI, and the relay's own policy, with loss, delay, reordering, a device suspended
  mid-round, a relay that withholds and a relay that forges. The present `todo_peer` relay tests move to the
  standard part in ADR 0042 step 3 and are the first of these.
- The C ABI's recorded scenario is replayed from every lane that has a toolchain.
- The core's state machine is fuzzed on its inputs (events, responses, times), as the trust layer is.
- ADR 0034's rule stands: nothing built on this is called production until the independent cryptographic review is
  done.

## Order of work

1. ADR 0042 step 1, then step 3 (section 2); step 2 follows ADR 0043 and is not on this path.
2. The sans-I/O peer core, with `Courier` rebuilt on it; the world's relay tests pass unchanged.
3. Idempotent sealing on replay (section 7), with a world test that replays a device's log against a relay.
4. The C ABI and its recorded scenario, replayed from C, Kotlin, Swift, Python and Go.
5. The transport trait; the WebSocket binding on it; the deployment transport's adapter in its own repository.
6. The world test with a Kotlin device through the ABI (section 8).
7. The sealed device state and the key-store wrapping, specified for each platform lane.

An application starts linking the core after step 4 and ships it after step 6; the review gate of ADR 0034 decides
when it is called production.

## Status of the plan

- **Step 1** landed 2026-11-02 (ADR 0042 step 1 verified, step 3 landed; see ADR 0042).
- **Step 2** landed 2026-11-02. A courier's round is `client::RoundMachine`, a state machine over the relay's
  requests and answers that does no I/O; what a courier keeps between rounds is `client::CourierState`, one text
  when saved; a publication (key package, commit, Welcome, checkpoint) is `client::Publication`. `Courier` keeps its
  API as a loop over the machine, and every existing relay and world test passed unedited. The device's core is the
  crate `sce-rust-peer` (`Peer`): the trust layer, the courier's state, the round machine and the MLS member
  (`with_group`), with events, data, requests and answers as JSON texts; it reads no clock and starts no thread.
  The one place a send is signed and remembered is `client::keep`, which step 3 makes idempotent.
- **A revision made in building it.** A round that fails or is abandoned used to lose the events and MLS records
  it had already taken in: the trust held them and the cursor had passed them, so the machine was told them only by
  a resync. They are now kept in the courier's state and handed over first by the next round (a resync drops them,
  since it reads everything again). A round that follows no failure makes the same requests, in the same order,
  with the same result as before.
- **Step 3** landed 2026-11-02. A write or note the device already sealed comes back as the operation it holds
  (`Trust::seal_sent`, `Kept::Held`): same number, same signature, nothing new for the relay. Another content at the
  same register and stamp is refused before anything is sealed or signed. A device whose state came back from a
  store (`Peer::restore`, or a host that calls `Trust::await_own_chain`) signs nothing new until a round has read
  back from the relay any of its own chain the relay holds beyond its own (`heads`, then `operations`): before this,
  a device restored from an older save signed its next write at a number it had already used, and froze itself on
  every host that saw both. What this rests on is the relay's word on how far a chain goes, which is ADR 0034's limit
  for a relay that withholds. Not done here: handing a rebuilt machine the other devices' operations from the core
  alone; a resync round from the relay tells it the list.
- **Step 4** landed 2026-11-02. `sce-rust-peer-capi` (`include/sce_peer.h`, ABI version 1, documented in
  `docs/SCE_SHARED_LIST_PEER_ABI.md`) gives `Peer` to a lane function for function, with the MLS ABI's rules: the
  two constructors return a handle or NULL and `free`, `abi_version`, `last_error` and `buf_free` return what the
  MLS ABI's do, as there; every other function returns `int32_t`. "Nothing waits" is an empty buffer with status 0.
  The recorded scenario (`tests/fixtures/two_devices_and_a_relay.json`) is two devices and the in-process relay:
  writes and a supersede taken, an unsigned event, another content under a signed stamp refused, a transport failing
  mid-round, a save and a restore that waits for its own chain, a replayed write held, a resync. A fresh run is held
  equal to it, and it replays with no relay from Rust, C, C++, Python, Go, Kotlin (JNA) and Swift (a module map).
  The CI lane that builds the Kotlin replays now starts when one of them alone changes. Two departures from section
  4: the scenario has no removal, and the group key is not in it. A removal is an administrator's operation and
  those are not yet on `Peer` (below), and the group key draws randomness, so the MLS ABI keeps its own scenario.
- **The administrator's acts** landed 2026-11-02, on `Peer` and on the ABI (version 2). `Peer::open_list` writes
  the genesis (the device's administrator's key, a quorum of one) and the grant of the device's person as owner, and
  makes the group when the core holds a device of it; `grant` gives a role; `add_member` admits a device to a list
  keyed by its group from the key package a round read; `remove_member` takes a device off; `standing` and
  `awaits_own_chain` say what the device stands at, so a lane no longer reads it from a refusal's reason. An act that
  writes the log and changes the group is one call, because the log is append-only and the group's roster must be
  the log's members at every commit: a grant without its commit, or a removal the group did not follow, would leave
  the two apart for good. The commit is made before any entry is written (the group's device now makes it against
  the log as it will be), so a refused act writes nothing. The entries go with the next round, and the commit and
  the Welcome after it, since the relay keeps a commit only once its log names it: the core keeps them as owed,
  gives them after each round that ends, keeps one the relay did not take, and saves them (save version 2). The
  recorded scenario now opens the list and grants bob through the ABI, and ends with bob taken off and a write of
  his reaching no one; the acts on a group are held through the ABI by their properties, without a recording.
  `Peer::trust` stays, for what a host reads of the trust; `Peer::group_mut` is gone. Not done: a list with several
  administrators, a linked device and an amendment through the core, and a removal from a list whose keys an
  administrator draws, which the core refuses.
- **A list keyed by its group is sealed from its first write** (2026-11-03). "Keyed by its group from its first
  entry" held for the group and not for the content: the log decides that content is sealed from the entry that
  begins the first epoch, and a group of one has no epoch the log names until its first member is added, so the
  store of a deployed relay held every write the first device made alone in the clear (genesis, its grant, a key
  package, the second grant, then `mls_epoch` 1; only the writes after it sealed). `Peer::open_list` now moves the
  group of one to epoch 1 with a commit that adds no one (an MLS self-update, `Member::update`) and writes the entry
  that names it right after the owner's grant, before the device can sign anything; the relay is owed that commit
  as any other. Naming epoch 0 was not taken: no commit stands behind it, and every member's group checks the log's
  epochs by their commits. A Welcome gives no key of the epochs before it, so `Peer::add_member` gives the device
  the key of every epoch before its own that the administrator's device holds (`Trust::grant_key`), carried by a
  new relay record (`key_grant`, kept for an epoch the log began, from a device that writes) that the device's
  courier takes in and retries its parked operations with. A core whose device is in its list's group says so to
  its trust (`Trust::keyed_by_a_group`), which then signs no write of its person's while the log names no epoch:
  what a list an earlier core opened does until its first member is admitted. The first member admitted joins at
  epoch 2, and a lane sees one more key and one more owed publication; the ABI's texts keep their shape and its
  version. A relay must run this code before a core of it admits a device, or the keys it is owed stay owed. What
  a relay already holds in the clear stays there: no epoch takes back a write. Drawn keys have the same shape (in
  the clear until the first `Trust::rotate_epoch`), but no API promises them from the first write, and the core
  opens no list under them.
- **Step 5** landed in this repository 2026-11-02. The transport trait is `Transport` of a crate of its own,
  `sce-rust-relay-transport`, with no dependency beyond the standard library, so that a binding written elsewhere
  depends on the contract alone: a request text out and the response text back by a deadline and until a
  cancellation another thread raises (`Signal`), what became of the connection and what the relay pushed
  (`Notice`), and the signal the host raises when the network changed; a relay's refusal is a response, and an
  error says only that the answer did not come back (`TransportError`: the link, the token refused at the
  endpoint, the deadline, the cancellation). Its contract is `docs/SCE_SHARED_LIST_RELAY.md` section 9. The
  core and a transport are joined by one driver (`sce_rust_relay::drive`) over an `Exchange`, which both
  `RoundMachine` and `Peer` are; `Courier` is that driver over its `Link` with no deadline, every transport is
  a `Link`, and every existing relay and world test passed unedited but one assertion: a token refused at the
  WebSocket upgrade is now read as the relay's refusal of the token (`unauthorized`), the answer to one that
  expires on an open connection, where it was a failure of the link. The WebSocket binding's client
  (`wss::WssLink`, feature `wss`, which `serve` includes) is the reference transport: it gives up its
  connection after anything that did not come to a response and when the network changed, and dials again on
  the next exchange. The C ABI gains a link the library holds (`sce_peer_link_wss`, and `sce_peer_link_host`
  for a transport a host carries through one function it gives), a run of the core over it that blocks on the
  calling thread by a deadline (`sce_peer_run`), a cancellation any thread raises (`sce_peer_cancel_*`), the
  network's change (`sce_peer_link_network_changed`) and the link's notices; all added alone, so the ABI's
  version stays 2 (`docs/SCE_SHARED_LIST_PEER_ABI.md` section 11, where the choice of a blocking run over a
  pumped one is argued from the bounded background jobs of both mobile systems). The deployment transport's
  adapter is written in that transport's own repository against `sce-rust-relay-transport`; nothing of it is
  here. `wss://` runs since 2026-11-02: both WebSocket bindings take their TLS from one module
  (`sce-rust-mesh`'s `tls`, re-exported as `sce_rust_relay::tls`), rustls with `ring`'s cryptography, which the
  owner chose over `aws-lc-rs` as the simpler of the two to cross-build for Android and iOS (`aws-lc-rs` since
  2026-12-18, by the amendment at the end of this section); the provider is passed to rustls in each
  configuration rather than installed for the process, so no host installs anything and a library elsewhere in
  the application that asks for another provider cannot make the choice ambiguous. A client believes Mozilla's
  certificate authorities compiled into the library, or a deployment's own (`WssLink::believing`), and the
  relay's server terminates TLS with the deployer's certificate (`serve_tls`).
  The operating system's trust store is not read, for the reasons `docs/SCE_SHARED_LIST_RELAY.md` section 9
  gives. Not done: a lane's replay of a run over a link (the Rust tests hold it through the ABI); a call of the
  ABI that names a private authority; and a relay that pushes, which protocol version 1 does not.
- **Step 6** landed 2026-11-02. The world runs the core on every device of a list
  (`a_shared_list_is_held_through_the_core_on_every_device`): three devices, each a copy of the standard
  record list and its core, and the reference relay with its own allowance, nothing composed by hand. Alice's
  device and carol's are Rust, their cores `Peer` in the test's process, driven by the world through the texts a
  host that carries them itself gives (`poll_request`, `respond`, `fail`), which is what a core that does no I/O
  allows. Bob's is Kotlin: his machine and his core run in the JVM of the world's step server, the core reached
  through the C ABI, and each round is the library's own driver, `sce_peer_run`, over `sce_peer_link_host`,
  whose every exchange the step server hands to the world as one more line of the step protocol (`peer_*`,
  `sce_rust_world::external`), so the Kotlin side writes no protocol and reads no outcome. The step server
  that hosted the to-do list hosts the record list and the device beside it; no second mechanism drives the
  JVM. The binding is a library of its own, `backends/kotlin/peer` (`:sce-kotlin-peer`), written against
  ABI 3, which the Kotlin replay now declares nothing beside and an application's Kotlin lane links as the
  world does. Between each device and the relay is a path on the world's clock, drawn from the seed: delays
  spread wide enough to bring one device's request to the relay after another's sent later, requests lost as
  a connection that breaks and responses lost or late as a deadline that passes, and a device whose job's time
  ends with a request on its way, which for bob is the run's cancellation raised and `SCE_PEER_ERR_CANCELLED`,
  while the relay still takes what reached it. Held by their properties: the copies agree on the list that was
  written and no core signs a send twice, through loss, delay and reordering, a suspension and a deadline;
  the allowance refuses rounds for the rate and the devices still agree; a relay that withholds a row leaves
  two devices without it and refuses them nothing, a sync does not read back what the feed's cursor passed,
  and a resync does; a write the relay made up is refused by the core of every device it is given to, once
  each, and reaches no copy; a list keyed by its group admits bob and carol from their key packages, bob
  joining and then applying the commit that admits carol, and the relay holds none of what they write in the
  clear. With no JVM the same tests run with bob's device Rust, unless `SCE_REQUIRE_TOOLS` is set. Not done:
  a deadline of `sce_peer_run` itself in the world (a run's `within_ms` is real time, so the world's deadline
  is the transport's, which ends a run with the same outcome and status `SCE_PEER_OK`); a device's sealed state
  and its restore in the world; a withholding seen by a device through its members' checkpoints, which the
  ABI does not report; a second relay to route around one that withholds; and a relay that pushes.
- **Step 7** landed 2026-11-02. What a device keeps is one sealed state: its person's key, the administrator's
  key it holds, the keys of its epochs, the group's device (its MLS state, and the commits, Welcomes and key
  packages it waits to use, which a member made again had lost), the log, the trust's text, the courier's state
  and what the relay is owed (`Peer::save_sealed`, `Peer::restore_sealed`). It is envelope encryption: the core
  draws a data key for each save, seals the state under it with the passphrase backup's cipher
  (`sce_rust_trust::backup::seal_state`, XChaCha20-Poly1305 under keys drawn by HKDF-Expand, with a synthetic
  nonce that is an HMAC of what is sealed, and the list, the node and the form as associated data), and gives the
  key to the host, which wraps it with a key its platform's key store does not export and keeps it beside the
  state. A key for each save and not for the device: no nonce is ever at risk, a leaked key opens one save, and
  a platform key the host rotates out retires every save wrapped under it. The synthetic nonce makes a state
  the same bytes under one key, which the recorded scenario holds with a data key it fixes
  (`Peer::save_sealed_under`), with no seam a test alone reaches. Another key, a changed or cut state and
  another list's or node's are each refused (`PeerError::NotOpened`), bytes that are none
  (`PeerError::Unreadable`), and the state is read whole before the core takes any of it. What the core cannot
  tell is an older state: nothing it keeps across runs, and no platform counter, says which is the last, so an
  older state and its wrapped key open as the last does; step 3's wait for the device's own chain is what keeps
  a restored device from signing at a number it used, and the key of an epoch destroyed since is zeroed when the
  next round reads the entry. The plain save is gone, not kept for the part that is no secret: a second way to
  keep a device is the one a host would take to keep its state in the clear, and the texts of versions 1 and 2
  were never written outside this repository's tests, so they are not read (save version 3). The C ABI is
  version 3: `sce_peer_save_sealed`, `sce_peer_save_sealed_under` and `sce_peer_restore_sealed` in place of the
  plain save and restore and of the group's state in the clear, `sce_peer_with_group` making a new device only,
  and two statuses appended (`SCE_PEER_ERR_NOT_OPENED`, `SCE_PEER_ERR_NO_RANDOMNESS`). How each platform wraps
  the key (the Android Keystore with StrongBox and its choices of user authentication, the Secure Enclave or a
  Keychain item of `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`, a desktop's TPM, DPAPI or Secret
  Service) is `docs/SCE_SHARED_LIST_PEER_ABI.md` section 6; no platform code is here, and the Kotlin replay wraps
  with a software key through the Keystore's `Cipher` calls. The recorded scenario seals bob's state and restores
  it into a core given nothing but the list and the genesis, and every lane replays it so. Not done: a
  known-answer vector of the sealed form, and the core drawing a device's keys itself, so that a host does not
  handle a seed even once at setup.
- **A send the core cannot sign yet is kept** (2026-11-02). The core refused what the device could not
  sign yet: an invited device's write before a round had read the log that lets it write, and a restored
  device's before its own chain was read back. The machine sends whenever its person edits, offline and
  right after the application starts, which for a device with a sealed state is a restore, so the
  refusal lost writes for every other device. The trust now keeps such a send (`Trust::keep_sent`, which
  the relay's `keep` and `Peer::outbound` are: `Kept::Waiting` with why, `SCE_PEER_KEPT_WAITING`), with
  every send after it, in order, and each round signs what waits as far as it may once the logs are level
  and again once the device's own chain is read back (`Trust::sign_waiting`), before the relay is given
  what it lacks, so the round that reads what a send waited for gives it the relay (`taken` in the
  outcome). It waits also for a log that grants the person nothing yet, and for the key of the epoch a
  list that keeps its content is in. The same send made again waits once and is signed once (step 3's
  idempotence: one that the chain read back holds is the operation held), and another content under the
  stamp of a write that waits is refused at once. What is final stays a refusal, and one more is final
  in the core: a send of a person the log the core holds does not let write (a reader, a device taken
  off, a key the log replaced) is refused by the device's own core, where it was signed and refused by
  the relay, since no host admits it and the number it took was one no host would hold; `Trust::seal_sent`,
  the `Sealer` behind a Mesh endpoint, is unchanged. When a round's log says the person never may, every
  send that waited is refused then, each with why (`dropped` in the outcome), and `rebuild` is true: the
  machine took the write in as made and no other copy will hold it, so its host builds it again and makes a
  resync, as for an evicted operation, and takes the send out of its own log of commands. What waits is in
  the trust's text and so in the sealed state, which is the core's version 4, bound into the state so that
  a core of version 3, which would lose what waits, does not open it; the standing counts it (`waiting`).
  The ABI is version 4: `sce_peer_outbound` gives an answer a lane of version 3 does not know, which the
  version policy makes a new number. The recorded scenario now has bob's write before his first round kept
  and taken, and his restored write kept and taken by the round that reads his chain back; it is recorded
  again from a fresh run.
- **A link that believes a deployment's own authority, through the ABI** (2026-11-02), which step 5 left
  to Rust: `sce_peer_link_wss_believing` takes the bytes of a file the application ships (an Android raw
  resource, a file of an iOS bundle), one or more certificates in PEM or one in DER, read by one function
  of the TLS module (`tls::authorities`) so that no lane parses a certificate, and believes them alone
  (`SCE_PEER_ROOTS_ONLY`, `tls::Roots::Only`) or with the public authorities (`SCE_PEER_ROOTS_AND_PUBLIC`,
  a new `tls::Roots::PublicAnd`). Both are wanted: a first deployment may run its relay under its own
  authority, and one that later moves it under a public authority, or keeps relays under each, strands
  every application it shipped believing its own authority alone on the day the certificate changes. A
  function added alone: the ABI stays version 4. The Kotlin binding has it (`PeerLink.wssBelieving`).
- **A known-answer vector of the sealed form** (2026-11-02), which step 7 left open:
  `backends/rust/trust/tests/fixtures/sealed_state.json` holds a fixed data key, list, node and contents,
  the keys and the nonce made on the way, and the sealed bytes. Its test holds what `backup::seal_state`
  gives equal to the recording and to the documented construction made again from the primitives alone
  (HKDF-Expand written as its one HMAC block, HMAC-SHA-256, XChaCha20-Poly1305), so it pins the
  construction and not only the bytes, and the recorded bytes open into the contents sealed. It is
  recorded with `SCE_SEALED_KAT=write` (`docs/SCE_SHARED_LIST_PEER_ABI.md` section 6).
- **A relay's refusal for the rate is flow control, waited out on the clock of whoever carries the
  texts, and every decision is logged** (2026-11-03). A phone pushing the log of a list it had just
  made (195 operations, one `submit` each) met the per-device allowance (`Limits::default`: a burst of
  120, 20 a second) and the relay's `rate_limited` with a wait of 20 ms; the driver handed it to the
  exchange, so the whole round ended `rate_limited` and the host had to schedule a round for a wait of
  20 ms, and neither side logged anything, so the diagnosis took inference. The driver now waits a
  `rate_limited` out and puts the same request again while the wait ends before the deadline (RFC
  9110's `Retry-After`), and gives the exchange the refusal only when it would end at the deadline or
  after, or never; a cancellation wakes the wait. Every path of the relay refuses for the rate before
  it does anything of the request, the login's included, whose node limit and used challenges are now
  asked before the entries it brought are appended (`docs/SCE_SHARED_LIST_RELAY.md` section 4). The
  WebSocket upgrade's `429` is the transport's `TransportError::RateLimited`, which a link reads as
  the relay's `rate_limited`, so both are waited out alike. The wait belongs to the clock of whoever
  carries the texts (`driver::Clock`, `drive_with`): the system's for a link the library holds, and
  through the C ABI the function a host's own transport gives (`sce_peer_link_set_pause`), so that a
  host whose time is not the system's (the world, whose relay counts virtual time) waits on its own
  clock rather than sleeping. Each decision of the relay (every refusal and limit, by name, with its
  wait and counts; admissions, appends, lapses), of the WebSocket link (dials, refusals, connections
  given up), of the driver (waits, refusals given over, failures, stops) and of the peer core
  (exchanges ended, what the relay is owed given or kept, logins and joins) is a record of the `log`
  facade, written in one form (`sce_rust_relay::logs`), naming a list by a digest and never a token,
  a key, a signature or anything a list holds; `sce-relay` writes them to the journal at the level
  `SCE_RELAY_LOG` says, and a host installs a sink through the C ABI (`sce_peer_set_log_sink`). The
  ABI is version 6 (`docs/SCE_SHARED_LIST_PEER_ABI.md` sections 11 and 14).
- **Amendment (2026-12-18): the TLS of the bindings runs on `aws-lc-rs`, decided in a crate of its own.** rustls
  0.23.48 deprecates `ring`'s provider, "no support for post-quantum algorithms". The note is right about what the
  step 5 choice costs: a connection whose keys are exchanged by X25519 alone can be recorded today and opened by
  whoever has a quantum computer later, and what crosses these links (login tokens, what a machine's clients say, a
  list's metadata) may have to stay secret for that long. So the choice is judged again, against its own reasons.
  - *Its reason, the cross-build for Android and iOS, no longer tells the two apart.* On 2026-11-02 `ring` was taken
    as the simpler build. From `aws-lc-rs` 1.15 the C library behind it (`aws-lc-sys` 0.33) carries bindings that
    serve every target, where a target outside a list needed bindgen before, and is compiled by the `cc` crate from
    generated sources: a build needs a C compiler for the target and no CMake, bindgen or Go. That is what `ring`
    needs, found through the same variables (`CC_<target>`), so an NDK's clang or Xcode's builds either.

    | Target | `ring` 0.17 | `aws-lc-rs` 1.20 |
    |---|---|---|
    | Linux, glibc or musl | a C compiler | the same, with the target's C headers: for musl `musl-gcc`, where the host's gcc served `ring` |
    | Android, iOS, macOS | the NDK's or Xcode's clang | the same |
    | Windows x86_64 | MSVC | MSVC; the assembly is assembled by NASM where it is on PATH, and is the crate's own prebuilt objects where it is not (`prebuilt-nasm`, which rustls turns on) |
    | Windows aarch64 | clang | clang-cl, a component of Visual Studio |
    | Windows i686 | MSVC | MSVC and NASM |
    | wasm32 | not built | not built: the `browser` feature of the Mesh links no TLS, and no crate built for that target reaches rustls (`cargo tree --target wasm32-unknown-unknown`) |

    No target these crates are built for stands in the way, by this reading. Every gate on a build machine that
    builds them runs on x86_64 Linux with glibc, the one target a build has verified; the Windows lane builds the
    generator, which links no TLS; Android, iOS and macOS are an application's builds. Windows i686 is the one
    target that asks for a tool `ring` did not, and nothing here is built for it.
  - *The targets a lane builds.* `tls-targets.yml` builds `sce-rust-tls`, the Mesh with `tls`, `wss` and `https`,
    the relay's client and `sce-rust-host-http` for aarch64 Android (the NDK's clang), aarch64 iOS and aarch64 macOS
    (Xcode), each on a hosted macOS runner, and x86_64 Windows (MSVC) on a hosted Windows runner (gate
    `tls-targets`), and for x86_64 Linux with musl (`musl-gcc`) in the host image (gate `tls-musl`), with the C ABI
    library of a device on Android and iOS and the relay's program on the others (scripts/lib/tls_targets.sh).
    Until a run of it is green for a target, the table above is a reading of the crates' documentation for that
    target and not a build's result.
  - *Licence.* `aws-lc-rs` is `ISC AND (Apache-2.0 OR ISC)`. `aws-lc-sys` is under ISC, Apache-2.0, MIT and
    BSD-3-Clause terms (some files offer MIT-0 as well), each of which both licences of this repository admit. Through
    0.38 it also held code under the OpenSSL licence, whose advertising clause the AGPL does not admit. The
    requirement is therefore written as rustls 0.23.44, the first release that asks for `aws-lc-rs` 1.18 (`aws-lc-sys`
    0.44), so no resolution gives a build the older terms. The repository has no gate over the licences of its Rust
    dependencies: its licence gates read the C++ dependencies and the visualizer's, so this is a reading of each
    crate's manifest and `LICENSE`.
  - *One crate decides it.* `sce-rust-tls` holds the default provider (`default_provider`, named `provider` until
    the amendment below) and is the one manifest that names a provider feature of rustls. `sce_rust_mesh::tls`
    re-exports it, for the Mesh's bindings and the relay's, and `sce-rust-host-http`, which had its own spelling of
    the choice, takes it from there. That crate does not depend on
    `sce-rust-mesh` for it: a server's HTTP transport would then link the Mesh's router and compile the generator in a
    build script for one function. `sce-rust-crypto` is not its place either: the generator links that crate, and its
    sources are part of the generator's digest. No target has a provider of its own, so there is no `cfg`.
  - *What is offered.* X25519MLKEM768 first, and after it X25519, P-256 and P-384 in the order rustls gives them, so
    an end that knows no post-quantum group is reached as before. The first place matters to a server that
    takes the first group of the client's list it has, as rustls 0.23.46 does; that release puts the hybrid last unless
    the feature `prefer-post-quantum` is on. 0.23.49 always puts it first, and its server prefers a post-quantum group
    wherever it stands. The requirement admits both, so the feature is named.
    Held by `the_hybrid_post_quantum_group_is_offered_first_and_the_classical_ones_after_it` (`sce-rust-tls`),
    `two_ends_settle_on_the_hybrid_key_exchange_and_a_classical_client_is_still_served` (a handshake of the Mesh's
    configurations) and `the_transport_runs_on_the_provider_its_caller_passes` (`sce-rust-host-http`). Signatures stay classical: a certificate is judged when the connection is made, so nothing
    recorded is opened by breaking one later, and no public authority the bindings believe issues a post-quantum one.
  - *What it costs.* A client's first message grows by the 1184 bytes of the ML-KEM key, past one TCP segment, which
    a middlebox that expects a `ClientHello` in one segment may drop; a cold build compiles AWS-LC, a larger
    library than `ring`. The certificates tests make (`rcgen`) are signed with `aws-lc-rs` too, so no build of
    the workspace compiles `ring`; `Cargo.lock` still names it, as an option of `rustls-webpki` that nothing
    turns on. AWS-LC's build script links an AWS-LC that `OPENSSL_DIR` or pkg-config names instead of the source
    the lock holds, where the machine has one; `AWS_LC_SYS_USE_SYSTEM=0` refuses that.
  - *Alternatives.* `ring` with the warning silenced, or rustls held below 0.23.48: each keeps a key exchange whose
    recordings are opened later, and the second also gives up the fixes of rustls. `ring` on the targets that are
    harder to build and `aws-lc-rs` elsewhere: no target is harder, and two providers would give two behaviours to
    test. An ML-KEM of another crate beside `ring` (`rustls-post-quantum` is itself `aws-lc-rs`, and any other is a
    key exchange this repository would write): code that most needs one well-read implementation, written here.
- **Amendment (2026-12-18): the provider is the application's choice, and SCE gives the default.** The amendment
  above decides what SCE runs on when nobody says otherwise. It does not decide for the application that links these
  crates: one may be held to a FIPS 140-3 module, may already link `ring` and not want a second library of the same
  cryptography, or may run on a platform whose own provider it is required to use. Before this amendment a consumer
  that turned on the Mesh's `tls` had `aws-lc-rs` compiled in with no way to choose.
  - *Where it is passed.* Every public constructor of a TLS configuration takes the provider
    (`Arc<rustls::crypto::CryptoProvider>`) from its caller, as its last parameter: `tls::client_config` and
    `tls::server_config` (the Mesh's, which the relay re-exports), `https::server::server_tls`,
    `https::adapter::HyperTransport::new`, `sce_rust_relay::wss::WssLink::new` and `believing`, and
    `sce_rust_host_http::NetworkTransport::new`. It is a parameter and not a field of the settings these take, which
    are `Default`, `PartialEq` and `Eq`, as a provider is not. The Mesh's dial (`wss::connect`,
    `connect_authenticated`) takes the client's configuration itself, made once by `client_config` and kept by the
    host for every dial, so that a dial again resumes the session of the last, as the relay's server takes the
    server's (`serve_tls`). Nothing installs a process default, and nothing reads one.
  - *The default, and turning it off.* `sce_rust_tls::default_provider` is behind the feature `default-provider`
    of `sce-rust-tls`, on by default. The crates that use it take it with `default-features = false` and have a
    feature of the same name, on by default, that turns it on (the Mesh's only where `tls` is on), and re-export
    the function. An application that brings its own provider takes `sce-rust-mesh`, `sce-rust-relay` and
    `sce-rust-host-http` with `default-features = false`; the libraries between (`sce-rust-trust`,
    `sce-rust-peer`, `sce-rust-mls`) take them without the default already, so no crate of the workspace brings
    AWS-LC or `ring` back. The programs and the library of the C ABI (`sce-rust-relay-server`,
    `sce-rust-peer-capi`, the world simulation) pass the default by name: a C host cannot hand the library a Rust
    provider, and one that needs another builds the library with that choice, when a lane asks for it.
  - *Held by* `without_the_default_the_tls_crates_link_no_provider` and
    `with_the_default_the_tls_crates_link_aws_lc_and_no_other_provider` (`sce-rust-tls`, test target
    `without_the_default_no_provider_is_compiled_in`, which reads `cargo tree` of each TLS crate for every
    target), `a_configuration_runs_on_the_provider_its_caller_passes` (a handshake of the Mesh's configurations,
    each end narrowed to one classical group in turn), `the_adapter_runs_on_the_provider_its_caller_passes` (the
    Mesh's HTTPS adapter) and `the_transport_runs_on_the_provider_its_caller_passes` (`sce-rust-host-http`).
  - *What else moves.* The HTTPS binding's secrets and incarnations are drawn from the operating system's random
    source (`getrandom`), where they read the provider's `secure_random`: they are no TLS, and a server that
    takes a provider only for its TLS draws them the same whichever it is given. The public authorities are read
    once and shared by every configuration that believes them, where the public configuration was one value.
  - *Alternatives.* SCE installing its provider as the process's default: it takes the choice from the application
    it belongs to, and fails the second library of a process that installs another. A provider chosen by a Cargo
    feature of each crate (`ring` or `aws-lc-rs`): features unify across a build, so two crates' choices meet in
    one, and a feature cannot name a FIPS module or a platform's provider. The provider as a field of the settings:
    the settings would lose `Default` and `Eq` for a value a parameter carries as well.

## Alternatives considered

- **Each language implements the trust layer and the relay client.** It is what a machine generated in five
  languages would invite. Rejected: it is five places for one flaw in exactly the code that most needs one place, and
  ADR 0034 section 6 already rules it out for the group key.
- **The core owns its I/O and a runtime** (as `WssLink` does today). Simplest to call from Rust. Rejected: it fights
  every mobile operating system's control of when an application runs, makes deterministic tests depend on real
  time, and ties the core to one transport.
- **A generated interface language for the bindings** (a binding generator that emits Kotlin and Swift). It writes
  less by hand. Rejected as the contract: it serves some lanes and not C, Python and Go, adds a second definition of
  the boundary, and the MLS ABI has already shown that a hand-written header checked by a test is cheap to keep. A
  generator may later write the thin per-lane wrappers over the same header without becoming the contract.
- **The transport written in each host language** (a Kotlin WebSocket, a Swift one). Rejected: framing,
  authentication, keepalive and reconnection would be written once per language, and the deployment transport is a
  Rust library in any case.
- **Peer-to-peer without a relay.** Rejected by ADR 0034: devices are not online together, and the relay is what
  lets them not be.
- **Securing the record list beside `todo.*` instead of replacing it** (two tables of signed events). Rejected:
  ADR 0042 step 2 exists so that the protocol is not held twice; a second table would undo it.

## Consequences

- An application links one native library per platform and one C header, and writes only a thin binding, its key-
  store wrapping and its scheduling. Its machine is unchanged.
- The trust layer's event names, the signed bytes' domain version and the relay's admission change once, with
  ADR 0042 step 3; recorded fixtures signed under the old names are re-recorded.
- `Courier` and `WssLink` stop being the only path a round can take; Rust hosts keep them as a convenience.
- The deployment transport's project gains an adapter crate that depends on the transport trait defined here.
- A device's chain no longer depends on its host never replaying; replay is safe by construction.

## Open questions for the owner

- Whether the deployment transport's client side builds for Android and iOS targets as a Rust library; if not,
  which of the two (making it build, or the WebSocket binding as the mobile transport until it does) comes first.
- Where the first relay is hosted (the two servers measured on 2026-10-18 are the candidates).
