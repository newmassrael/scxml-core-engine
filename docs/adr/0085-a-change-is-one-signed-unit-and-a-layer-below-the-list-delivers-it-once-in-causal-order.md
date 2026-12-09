# ADR 0085 — A change is one signed unit, and a layer below the list delivers it once, whole and in causal order

- Status: Accepted (2026-11-03). Written at the owner's order of that day, which chose this structure over an
  earlier draft (recorded in "Alternatives rejected"), under the rule of 2026-10-26 and 2026-10-27: the most
  long-term correct structure, textbook in its foundations, cost ignored. The owner accepted the draft the same day
  with the answers recorded in "Owner's answers". Amended after acceptance on 2026-11-08, at the owner's order: the
  Mesh core's causal route is written to the owner's answers Q1 to Q8 of that day (sections 3 and 3.2 rewritten,
  section 3.3 new, section 9.2, "Landing order", "Owner's answers"). The author of a dot is a replica, membership
  is a numbered view, a copy keeps its own highest number in its journal and begins a new incarnation when it cannot
  know it, and landing 3 is split into a codec step and one step per Mesh core. Amended again on 2026-11-09, under
  the same rule: landing 4 is split into lettered steps by what depends on what, the core's delivery by the rule and
  its signing of a change move from landing 5 into landing 4, which cannot be green without them, and the
  prerequisites landing 4 waits on in ADR 0086 are named ("Landing order", "Owner's answers"). Amended again on
  2026-11-29, under the same rule: a `causalVector` names one repair partner, which alone answers it, to its
  sender alone (pull anti-entropy with a named partner), since section 3.2's rule, every receiver answering to the
  group, costs a lacked change up to (n - 1)^2 copies per vector (section 3.4, new; envelope key 22); each
  transport of each core says how it reaches that one member. Amended again the same day, under the same rule:
  the WebSocket and HTTPS bindings gain version 2, whose messages are link frames that name the member a relay
  forwards an envelope to alone (`sce:std/mesh/link_frame`), so the answer reaches one member on every transport
  and the relay's group send, which section 3.4 had kept as an exception, is gone. Amended again on 2026-12-09,
  under the same rule: the stable cut is computed by indexing `known` once, each member a bit and each author one
  walk, so no walk of `known` stands inside another and a call holds the default budget of ADR 0169 (section 3.5,
  new); its answer is the one the body before it gave.
- Date: 2026-11-03; amended 2026-11-08, 2026-11-09, 2026-11-29 and 2026-12-09
- Amends:
  - ADR 0046 sections 1 to 4, 6 and 7: a change of several operations is no longer parts held until whole; it is one
    message, and the list keeps no tombstones and no held parts;
  - ADR 0042 (the settle round, the digest and its walk leave the list for the delivery layer);
  - ADR 0083 sections 1.1, 1.2, 1.5, 2.2, 2.5, 2.6, 3.1, 4.3, 6 and the landing order: the journal reports one
    effector per change, recall takes a whole change, the history is given in causal order, the snapshot at a floor
    is a state, and step 2 is reworked to change units;
  - ADR 0079 (one peer core): the core is the list's delivery layer.
- Scope:
  - `stdlib/shared/record_list.scxml` and its schemas: `record_change` and `record_op` (new); `record_write`,
    `record_supersede`, `record_part`, `record_keep`, `record_node`, `record_visit`, `record_share`,
    `record_settle`, `record_propose`, `record_ack`, `record_floor`, `record_compact` and `record_answer` retired
    from the list; `record_made` revised; `record_room`, `record_refusal` read anew;
  - the event-schema grammar: an event schema's field may be a bounded list of records (section 6), in the forge
    AST, `sce-build`'s validation, every generated backend's payload codec, the Interpreter's lowering and the Mesh
    codec;
  - the Mesh core (`SCE_MESH.md` section 10): a causal delivery setting beside `ordering:` and `receipt:`, its
    group and view, the envelope's tag entries and the control message `causalVector`, the standard Mesh algorithms
    of the rule (`stdlib/mesh`), and the four Mesh cores (Rust, C++, Kotlin, Swift);
  - the CBOR codec (`sce-build/src/forge/cbor_codec.rs` and every backend's CBOR codec): an entry may be a bounded
    list of records (answer Q1);
  - `sce-rust-trust` (`message.rs`, `chain.rs`, `trust.rs`), `sce-rust-relay`, `sce-rust-peer`, `sce-rust-peer-capi`;
    `docs/SCE_SHARED_LIST_TRUST.md`, `docs/SCE_SHARED_LIST_RELAY.md`, `docs/SCE_SHARED_LIST_PEER_ABI.md`;
  - the list's scenarios and the seven drivers that replay them, the world tests of the list, the saved-shape pin,
    and every generated tree of the list.
- Related: ADR 0034 (a shared list is held by its members; the relay only relays), ADR 0044 (the revisions of a
  schema), ADR 0045 (a standard statechart that saves is a promise about its shape), ADR 0077 (a declared bound is
  part of a field's type), ADR 0078 (a consumer follows SCE one landing at a time), ADR 0080 (a device's relay token),
  ADR 0086 (an event's field may hold a bounded list: landing 1 of this decision), ADR 0093 (a copy's durable state is
  its journal, and its own change is taken in once its layer accepts it).

## Context

A change of more than one operation travels today as parts (ADR 0046 section 3): one `record_list.write` or
`record_list.supersede` per operation, each with `parts` and the change's stamp, which a receiver holds in `waiting`
until it holds every part, then takes in together. `record_list.arrive` decides that a part has arrived partly from
the receiver's registers: a part whose dot a tombstone names, or whose value is held, is `already`, is not held,
takes in what is held of its change at once, and is not counted (`stdlib/shared/record_list.scxml` at `bf3c2cafa5`,
lines 1059-1091; on the branch of ADR 0083 step 2, `adr0083-l2-journal`, lines 1251-1283).

Another change can produce that state, and the set the list is makes it happen:

- **(a) Two changes clear one value at once.** Bob writes over `x`; Alice, not having seen it, writes over `x` and
  `y` (two parts). A copy that took Bob's in is sent Alice's `wo x` first: `already`, nothing held, nothing taken, not
  counted. Then `wo y` is held as 1 of 2 and waits for a part that came and went. `y` stays live.
- **(b) A change arrives before the change it writes over.** O2 writes `12/1` and `12/2`; O3, made after seeing O2,
  writes over `12/2` and reaches a copy first. O2's `12/2` then arrives before its `12/1`: `already`, not counted;
  `12/1` waits for good.

A stuck part leaves only at a resync or a floor that passes it, and no floor passes it: the stuck copy answers a
settle with another hash, so no tombstone is forgotten anywhere until the host resyncs that copy. The rebuild of
ADR 0083 meets case (a) deterministically: it recalls in the order of the changes' stamps through the same `arrive`,
and the later of two concurrent clears is then `already`. ADR 0083 section 2.2's sentence "a tombstone recalled first
keeps the add out" holds for a change of one operation only.

Reading the defect against the textbooks shows a second thing: it is not a defect of `arrive` alone, but of where
the list's delivery is done.

- **A unit is cut into messages and glued back by the receiver.** A change is one update (one effector, one
  outcome, ADR 0083), sent as n messages, signed as n operations (`message.rs`: each `record_list.write` and
  `record_list.supersede` is a signed event of its own), stored as n records by the relay, and reassembled by every
  receiver. The receiver can hold half a change; a host can build half a change from the relay's records.
- **The list does its own delivery, without the delivery's metadata.** It deduplicates (a part "already taken in"),
  orders (a tombstone kept until a settle so that a write-over that arrives before its write still keeps it out),
  and repairs (the digest and its walk) from its own registers, because nothing below it says which updates it has
  received. Meanwhile two layers below it already number every update per author: the trust layer's chains (`Link {
  seq, prev, log, log_hash }`, `backends/rust/trust/src/message.rs:254`; numbers from 1 per device, no gap) and the
  Mesh core's per-source sequence (`SCE_MESH.md` section 10.6).

The defect was read from the code while landing ADR 0083 step 2; it was not observed in a run. It predates ADR 0083.

## The textbook structure

**An operation-based object assumes a delivery layer.** Shapiro, Preguiça, Baquero and Zawirski define an
operation-based CRDT by a prepare phase at the source and an effector applied at every replica, and assume that the
layer below delivers each effector exactly once and in causal order ("A comprehensive study of Convergent and
Commutative Replicated Data Types", INRIA RR-7506, 2011, section 2.2.2; "Conflict-free Replicated Data Types", SSS
2011, LNCS 6976). Under that assumption the observed-remove set needs no tombstones: a remove is delivered after every
add it observed, and removes exactly those tags (Specification 15 of the report).

**Causal broadcast is that layer.** A message carries its sender's identity, its number among the sender's messages
and the sender's vector of what it had delivered; a receiver delivers it when it is the next of its sender and its
vector is covered by what the receiver delivered, holds it otherwise, and discards one it delivered already (Birman
and Joseph, "Reliable Communication in the Presence of Failures", ACM TOCS 5(1), 1987; Birman, Schiper and Stephenson,
ACM TOCS 9(3), 1991). The vector is a version vector of per-author contiguous numbers (Lamport, "Time, Clocks, and the
Ordering of Events in a Distributed System", CACM 21(7), 1978; Mattern, "Virtual Time and Global States of
Distributed Systems", 1988, in *Parallel and Distributed Algorithms*, North-Holland, 1989): a pair (author, number)
is delivered exactly when the number is at most the vector's entry for the author. Gaps are repaired by exchanging
vectors and sending what the other lacks (anti-entropy: Demers et al., "Epidemic Algorithms for Replicated Database
Maintenance", PODC 1987).

**Tagged causal stable broadcast, the PO-log and compaction.** Baquero, Almeida and Shoker make the layer's
interface explicit ("Making Operation-based CRDTs Operation-based", DAIS 2014, LNCS 8460; "Pure Operation-Based
Replicated Data Types", arXiv:1710.04469, 2017): the layer delivers each operation with its tag (its vector
timestamp), and also reports **causal stability**, when an operation is known to be delivered at every replica. The
object keeps its recent operations with their tags (the PO-log) and, at stability, folds them into a plain state and
drops their metadata. The effect phase is then pure: it is given whole, causally ready operations, once each.

**A unit is a message.** An update is atomic because it is one message of the layer, not because the receiver
reassembles it. Where a frame is smaller than a message, fragmentation is the transport's, keyed by the message's
identity and invisible to everything above (Postel, RFC 791, 1981, fragment identification and offset).

Measured against this, the list has the effect right (`record_list.take` is idempotent by dot) and does the layer's
work above itself, with less information than the layer has. The decision moves the work down.

## Decision

**One change is one effector, one message and one signature. The list sends it as `record_list.change`, which
carries the change's operations in their order and nothing of its delivery. A layer below the list (the peer core
for a host that has one, the Mesh core for a copy that has none) tags each change with its dot and its causal
context, delivers it to every copy exactly once and only when every change in its context was delivered there,
repairs what was lost, and reports causal stability. The list keeps only the effect: no parts, no held changes, no
tombstones, no digest, no settle round. Compaction happens at causal stability, in the layer and the host's journal.**

### 1. One change is one message: `record_list.change`

1. **The event.** `record_list.change` (`record_change`, new) carries: `by` (the author's node), `wallTime` and
   `counter` (the change's stamp: the dot of every write in it, ADR 0046 section 1), and `ops`, a list of
   `record_op` (new: `kind` 0 for a write and 1 for a write-over, `id`, `field`, `value`, `text`, and for a
   write-over the dot it names, `wallTime`, `counter`, `nodeId`), in the fixed order of ADR 0046 section 3 (every
   write-over in the order of the source's `adds`, then every write in the order of the commands). `ops` is bounded
   by `shared_parts` (64 by default; the name stays, and now bounds the operations of one change only). An empty
   change is never sent (ADR 0046 section 1: a change that names nothing is no change).
2. **The source.** `record_list.close` builds the change as today and takes it in through `take` at once (the
   effect at the source, op-based); then a copy joined with `journal` reports it (section 7), and a copy without a
   journal sends it whole to its delivery layer on the route `#people` (section 3). Nothing else is sent for it.
3. **The receiver.** `record_list.change` from the delivery layer queues one `record_list.take` for each operation
   of `ops` in their order and the change is told to the parent once, after the last (ADR 0042's telling, unchanged).
   A receiver can neither receive nor build half a change, because no half of one exists on any wire.
4. **The one-operation forms retire.** `record_list.write` and `record_list.supersede` are no longer sent, by any
   copy, for a change of one operation either. Keeping them would leave two shapes of one fact with two signed
   events and two delivery paths, and a change of one operation would be the only change whose identity is not a
   message's; the cost of one shape is a list of one element. They stay readable in one place only: the core's
   one-time fold of a list's history signed before this decision (section 8.3). The revision-1 fixture `todo_peer`
   (ADR 0046 section 7) is rebuilt on `record_list.change` with the world replay that maps its afternoon.

### 2. The list keeps only the effect

1. **What goes.** `record_list.arrive`, `already`, `listed`, `count`, `waiting`, `kept`, `passing` and
   `record_list.pass`, the hub's relay, `late`, `tombstones`, `stable`, `digest` with `record_list.keep`,
   `record_list.resync`, `record_list.visit`, `record_list.node` and `record_list.share`, and the settle round
   (`record_list.settle`, `propose`, `ack`, `floor`, `compact`, `pending`, `members`, `answers`, `frozenFor`,
   `frozenHash`, `agreed`, the variable `floor`, `stale`). Each did the delivery layer's work: dedup, ordering by
   tombstone, repair by digest, and stability by agreement on a hash.
2. **No tombstones.** Under causal delivery a write-over is delivered after every write it names, so `take` removes
   the named value from `adds` and `values` at once (`OrsetLive` and `MvValueDrop`, as today) and keeps nothing: no
   later delivery can bring the value back, because a write is delivered once. A write-over whose value is already
   gone (case a: another change removed it) changes nothing. A write whose register is not held is added. ADR 0046
   section 2's observed-remove rule ("an edit not seen wins") is the same rule, now without the tombstone that paid
   for out-of-order delivery.
3. **What stays.** The commands and their judgement (`record_list.edit`, `clear`, `retire`, `close`, `staged`, the
   room, the refusals), `take` (one effect path, ADR 0083 section 1.5), `values`, `adds`, the clock (moved by every
   stamp taken, ADR 0083 section 1.6), the roster and roles, the telling, and the journal.
4. **The roster.** A change whose author the copy's roster does not let write is taken as an empty effect and counted
   in `denied`, on every copy, where only the hub judged it before: there is no hub relay left to judge for the
   others. On a host with a core, the core admits by the membership log before it delivers (ADR 0034), so the list's
   judgement is a second check that never fires there.
5. **The room.** `history` is read anew as the most changes the copy's delivery layer may hold not yet stable
   (section 4), which the host gives the copy from its layer; a change past it is refused `noRoomForHistory`, whose
   meaning ("a settle frees it") is kept: stability frees it. `digest` and `noRoomForDigest` are no longer used; the
   enum keeps the variant declared (a parent built earlier reads it) and the list never tells it.

### 3. Delivery is a layer below the list, with one rule in two places

(Amended 2026-11-08, answers Q2, Q3, Q6 and Q7: the author is a replica, the members are a numbered view, the
source's change is answered by a verdict, and a copy's own highest number is durable. Section 3.3 is new.)

**The tag.** The layer tags each change it accepts from its source with its **dot**, `(author, seq)`: the author is
the source's **replica identity**, one incarnation of one member of the group (section 3.3), and `seq` is the change's
number among that replica's changes, from 1 with no gap. It also tags it with its **causal context**, the layer's
version vector of what it had delivered to that copy when it accepted the change: one `(author, seq)` entry per
replica of the current view it delivered anything of, so at most the view's size (section 3.3), which `shared_roster`
bounds for the list. The list never sees the tag. A context taken when the change is handed down may name a change
delivered to the copy's queue that the list had not yet taken when it prepared; that overstates the change's causal
past, which only orders more than needed and is never unsafe.

**The rule, the same in both places.** For a copy whose delivered vector is `D`, a change tagged `(a, s)` with
context `C`:

- if `s <= D[a]`, it is delivered already: it is dropped;
- if `s = D[a] + 1` and `C[b] <= D[b]` for every author `b` other than `a`, it is delivered to the list, whole, and
  `D[a]` becomes `s`;
- otherwise it is held until it is deliverable; a gap is repaired by asking a peer for the changes the copy's vector
  lacks, never skipped.

**The source's own change: offer and verdict.** The layer answers each change its source offers with a verdict
(ADR 0093 section 3.1), and the copy takes the change in only after it. The core's verdicts are ADR 0093 section
6.4's. The Mesh route answers `Accepted(dot)`, the dot it tagged the change with, or `Refused(reason)`. An accepted
change counts as delivered at the source when it is tagged (`D[self]` becomes its `s`). A refused change takes no
number and is taken in by no copy; a layer whose log has no room left for a change not yet stable refuses it, and
the list tells that refusal as `noRoomForHistory` (section 2.5).

**A copy's own number is durable.** On the Mesh route the host records each accepted change with its dot in the
copy's journal, in the transaction of ADR 0093 section 1.3, and the layer releases the change to no peer before that
record is committed. A restart reads the replica identity and its highest number from the journal and continues
after it. A crash between the tag and the commit loses a number no peer has seen and no copy took in, so using it
again names no second change. A copy that cannot know its highest number (restored from an older save, or set up
again from its seed) does not ask its peers for it: it begins a new incarnation, with a new replica identity
(section 3.3). The core's numbers are its chain's, which it keeps in its sealed state (section 3.1).

**Stability.** A change is stable when every member of the current view has delivered it. The stable cut is the
pointwise minimum, over the replicas of the current view, of the latest delivered vector known from each; a member
whose vector is not known yet holds its column of the cut at 0. Every member's vector is known from the contexts of
its changes and, for a member that has not written since, from a mark the layer sends of its own vector.

#### 3.1 For a host with a core: the core is the layer

- **The dot is the chain's link.** One change is one signed operation, so the chain's `seq` (`Link`, `message.rs:254`)
  is the change's number, and a device's chain is its column of the version vector. The core already numbers,
  verifies, stores and syncs per-author chains with no gap; what it adds is the context.
- **The context is signed in the link.** `Link` gains `context`, the core's delivered vector at signing, as a field
  of the link's bytes (`operation_bytes`), so that a relay cannot change the order a change is delivered in. It is
  delivery metadata and travels with the link, not in the event the list reads.
- **The core delivers by the rule.** A round, `Peer::history` (ADR 0083 section 2.5) and every hand-over of others'
  operations give the machine only deliverable changes, in a causal order; a change the core holds whose context it
  cannot meet waits in the core, which asks the relay for what it lacks. ADR 0083's history order (by change stamp,
  then author, then part) becomes a causal order (a linear extension of the contexts, ties broken by stamp then
  author), and is a condition of the result no longer, since the list is given only ready changes.
- **Stability.** A member's delivered vector is known from the context of its latest operation; a device that has
  not written for a while signs a mark of its vector, an operation of its chain that carries no change and that the
  core never delivers to a machine (the trust layer's mark kind, beside its membership entries).

#### 3.2 For a copy without a core: the Mesh core is the layer

(Rewritten 2026-11-08 to answers Q1 to Q8.)

- **A binding setting that names its group.** A route a deploy binds with `delivery: causal` (a Mesh-core setting
  beside `ordering:` and `receipt:`, `SCE_MESH.md` section 5, "Mesh-core delivery settings") is a causal broadcast
  group, and names the group and its initial view:

  ```yaml
  bindings:
    "#people":
      transport: wss
      delivery: causal
      group:
        name: people
        view: [phone/phone_list, laptop/laptop_list, tablet/tablet_list]   # the initial view, epoch 0
  ```

  `group:` is the binding's own key. `members:` keeps its one meaning, the members of a DDS or Zenoh pool
  (`SCE_MESH.md` section 14.4), and is not read on a causal binding. Each entry of `view` names one instance the
  deploy declares, as `<device>/<machine>`. A machine name is one entry of the whole deploy
  (`mesh/deploy-duplicate-machine`), so the copies of one document are machines of their own, named apart, each
  with the same `source:`. Every member sends to the route and reads it.
- **The tag on the envelope.** The sending side stamps each envelope with the tag, as optional CBOR envelope entries,
  as `sequence_no` is (section 10.6.3): the author's replica identity, the number, the view's epoch, and the context
  as a bounded list of `(author, seq)` records in the envelope's own CBOR map. A CBOR codec entry holds a scalar
  only today, so the codec gains entries of a bounded list of records first (Landing order, step 3a; answer Q1). A
  context written as bytes inside a byte string is not offered: it would be a second encoding of one value, outside
  the type grammar every backend generates from.
- **The rule before dispatch.** The receiving side applies the rule of section 3 before the engine sees anything. An
  envelope tagged with another epoch than the receiver's current view, or by a replica the view does not hold, is
  not delivered and is raised as `error.communication` (a row of `SCE_MESH.md` section 16.7 that the landing adds).
- **One control message, `causalVector`.** A new variant of `PatternKind` (`stdlib/mesh/pattern_kind.scxml`) is
  the layer's only control message and never reaches an engine. It carries its sender's replica identity, the view's
  epoch and its delivered vector, and it serves two ends: the **anti-entropy summary**, to which a receiver answers
  with every change of its log that the vector lacks, sent as the original envelopes with their tags intact; and the
  **mark** of a member that has not written since, which the receiver records as that member's latest known vector
  for the stable cut. (Amended 2026-11-29: the vector names one repair partner, the only receiver that answers it,
  and the answer goes to the vector's sender alone; section 3.4.)
- **Repair, not skipping.** A causal route has no gap timeout: section 10.6's fast-forward drops a gap, which would
  lose an effector for good. Each member sends `causalVector` on a period and when a link is back. That is what
  `record_list.resync` and the digest walk did, done once in the layer for every document that needs it.
- **Retention until stable.** The layer keeps every change it sent and every change it delivered until the stable
  cut passes it, to answer repairs, and drops it there (section 4.2). The log's room is a bound the deployment sets;
  an offer the log has no room for is refused (section 3, "offer and verdict").
- **No machine-level relay.** The route `#people` is one group every copy sends to and reads; a transport without a
  topic is realised by the Mesh core forwarding envelopes at a relay node with their tags intact. A hub machine that
  passed changes on would re-send them under its own identity, which is why the hub's relay goes (section 2.1). The
  hub flag of `record_list.join` keeps no role in the list and is retired.
- **One delivery rule per binding.** Section 10.5's dedup window and section 10.6's per-source buffer are subsumed
  on a causal route by the vector, which dedups exactly and orders causally. A causal binding skips the dedup window
  (the build's `needs_dedup` is false for it). `ordering:` beside `delivery: causal` on one binding is refused with
  a new code, `mesh/deploy-delivery-conflict`, and so is a machine's `dedup:` section when every binding it would
  reach is causal: that section would read as configured and filter nothing, which is why `window_size: 0` is
  refused too (section 10.5).
- **One rule on every core.** The rule, the merge of a delivered vector, what a vector lacks and the stable cut are
  written once, as standard Mesh algorithms (`stdlib/mesh`), and generated for each language; each core keeps the
  state they are applied to and the envelopes themselves, as it does for sections 10.5 and 10.6. Four cores take the
  route: Rust (the reference), then C++, Kotlin and Swift, all before landing 4. Until its core has landed, a
  language refuses `delivery: causal` at build time, by name; no build ignores the setting.

#### 3.3 Views and incarnations

(New 2026-11-08, answers Q2, Q3 and Q6.)

1. **A replica is one incarnation of one member.** The author of a dot is a replica identity that is unique within
   the group and never used again (ADR 0093 section 4). It is not the machine name, the envelope's `source`
   (`SCE_MESH.md` section 10.9): a machine name names a kind, and two instances of one machine would share a column
   of every vector, while a refusal of the duplicate would forbid running a machine more than once. It is not
   `routing_id` either (section 10.9): a router draws that at each construction, so it changes at every restart
   while a replica's numbers continue, and it keeps its own role, the self-filter of an echo. The replica identity is
   a 16-byte UUID v7 the layer draws when an incarnation begins, kept in the copy's journal (ADR 0093 section 1.1)
   from that moment, beside the highest number the incarnation used. Section 10.9's invariant 5 keys a sender's
   window and buffer on `source` and foresaw a second axis for a machine hosted more than once; the causal route
   keys on the replica identity, a stable axis.
2. **A copy that cannot know its own highest number begins a new incarnation.** A normal restart continues from its
   journal (section 3). A copy restored from an older save, or set up again from its seed, draws a new replica
   identity, so no dot is used twice, which is crash recovery with incarnation numbers. Asking the peers for the
   highest number is unsafe: the change with that number may be held only by a member that is offline. The members
   that answer report a lower number, the copy gives its next change the dot of the change that member holds, and
   when the member comes back one dot names two contents. The rule then drops whichever arrives second as delivered
   already, so copies that took the first never take the second, and the group diverges for good. No answer from
   the members reachable now bounds what an unreachable one holds; the copy's own journal does, and a fresh identity
   needs no bound. The old incarnation's changes stay delivered, and its column stays in the view until a view
   change removes it.
3. **Membership is a numbered view, `(epoch, members)`.** As in virtual synchrony (Birman and Joseph 1987; Chockler,
   Keidar and Vitenberg, "Group Communication Specifications: A Comprehensive Study", ACM Computing Surveys 33(4),
   2001), the group's members are a view with an epoch. The deploy gives the initial view, epoch 0. Each member of a
   view is held by one incarnation at a time, whose replica identity the member's first envelope of the epoch
   presents. Every tagged envelope and every `causalVector` carries its epoch; stability and the cut are computed
   over the current view's members; a context holds at most one entry per replica of the view.
4. **Changing the view may land later; the model is view-based from the start.** Join and leave (and a member's new
   incarnation, which is the old incarnation's leave and the new one's join) are a protocol of their own (Landing
   order, step 7). The data model, the envelope and the rule carry the epoch from landing 3 on, so that protocol adds
   messages and changes none. Until it lands, epoch 0 is the only view: a second replica identity for a member is
   not delivered, so a copy restored from an older save or set up from its seed is cut off from its group, and its
   old incarnation's column holds the stable cut where it stopped. A deployment plans for that until step 7.

For a host with a core, ADR 0093 section 4.1 governs a device's incarnations: a device set up from its seed alone
joins as a new node, and one that holds an older sealed state waits for its own chain. That wait is on the relay,
which holds every link a chain published, since a link reaches every other device through it; on a Mesh route no
one place holds every change, which is why the copy there does not wait (decided while writing, below).

#### 3.4 Repair by one named partner

(Amended 2026-11-29, at the owner's order, under the rule of the decision: the structure that is correct longest
and is the textbook one, cost ignored. Sections 3 and 3.2 are kept as they were written; where they say that a
receiver answers a `causalVector`, this section says which receiver answers it, and to whom. Amended again the
same day, under the same rule: a relay over WebSocket or HTTPS forwards an answer to the one member it is for,
"Where the group is a relay" below, and no transport keeps the group send it had kept.)

**What section 3.2 costs.** Section 3.2 has every member that receives a `causalVector` answer it with every
change of its log the vector lacks, and the router sends that answer on the route, which is the group. In a view of
n members, a change that one vector lacks and every other member holds is answered by n - 1 members, each answer
reaching n - 1 members: up to (n - 1)^2 copies of it for one vector, and n(n - 1)^2 in a period in which every
member's vector lacks a change every other member holds. That is the implosion the reliable-multicast literature
names (Floyd, Jacobson, Liu, McCanne and Zhang, "A Reliable Multicast Framework for Light-weight Sessions and
Application Level Framing", IEEE/ACM Transactions on Networking 5(6), 1997). In a crowd of 64 it is 254,016 copies
of one change in a period; a world of 64 copies of the to-do list carried about 2.3 million envelopes under it
(`a_crowd_costs_what_its_repair_rule_lets_a_change_cost.rs` in `backends/rust/world`). The answers repair one
copy, and every other copy they reach holds the change already.

**The decision: pull anti-entropy with a named partner** (Demers, Greene, Hauser, Irish, Larson, Shenker, Sturgis,
Swinehart and Terry, "Epidemic Algorithms for Replicated Database Maintenance", PODC 1987). A copy's vector is its
request to one partner for what it lacks, and stays the mark section 3.2 makes it for every other member:

- **The vector names its partner.** `causalVector` keeps its epoch and its delivered vector and is sent to the
  group, as section 3.2 says, and gains one field: the repair partner, one member of the current view other than
  the sender, named by its replica identity.
- **The partner rotates.** A copy's vector names the member after the one its previous vector named, in
  replica-identity order (the identities' 16 bytes compared as one unsigned number), and the first member again
  after the last: one step for each vector, so one each period, and one more for each link that comes back. The
  members it rotates over are the replicas of the view it has heard from: a replica identity is learned from the
  first envelope or vector a member presents (section 3.3.3), so a copy cannot name a member it has not heard of,
  and a vector sent before it has heard from any member names no partner and is a mark alone. The choice is the
  standard Mesh algorithm `sce:std/mesh/causal_partner`, generated for every language as the rule is (section
  3.2, "One rule on every core").
- **Only the partner answers, and to the sender alone.** The member a vector names answers it with every released
  change of its log the vector lacks, as the original envelopes with their tags intact (section 3.2), sent to the
  vector's sender and to no other member. A member the vector does not name records the mark and sends nothing.
- **A unicast within the group.** A causal route's binding is the group (section 3.2), and a send on it reaches
  every member. The answer is the one send of the route that goes to one member: the router names the binding and
  that member's machine, the vector's `source`, which a deploy holds unique (`mesh/deploy-duplicate-machine`),
  and the transport reaches that member so that it reads the answer as it reads what the group carries, by the
  binding's name, and hands it to its causal binding and no other: Rust `Effect::TransmitTo` and
  `Transport::transmit_to`, Kotlin `Effect.TransmitTo` and `Transport.transmitTo`, Swift `.transmitTo` and
  `Transport.transmitTo`. The method has no default on any core: each transport says how it reaches one member, so
  a new transport cannot fall back to the group without deciding to. A lost answer is not sent again: the copy's
  next vector asks again, so a host neither retries the answer nor raises its loss.
- **Where the medium addresses one member, the answer goes to it alone.** The Zenoh binding (Rust `ZenohTransport`
  and its reconnecting binding, Swift `ZenohInbox` and `ZenohReconnectingInbox`) puts it on the member's own inbox
  under the group's name, `sce-mesh/1/to/<member>/<group>`, whose last chunk the member reads as the peer it came
  from; a causal binding names no sender (its changes are told apart by their tags), so the group's name in the key
  claims nothing of who wrote them. The simulated world carries it over the one link between the two, read by the
  group's name. The C++ router serves a causal binding per peer machine and gives its route only that machine's
  envelopes (SCE_MESH.md section 10.12), so the answer goes the binding's way to the machine that asked
  (`sendCausalTo`) on `local`, `shm`, `custom_tcp`, `dds` and `zenoh_keyexpr`, and is sent to no machine the
  binding does not target; on a SOME/IP pool binding it goes to the instance the deploy places that machine on, by
  the pool's table of members and instances, and to no other instance of the pool.
- **Where the group is a relay, the answer goes to the relay in a frame that names the member.** A WebSocket link
  and an HTTPS exchange are read under the name the end that opened them gave them: a member reads a link to
  another member, or to a server it dialled by that server's name, as its binding to that machine, never as the
  group. Only its link to the node that realises the group (section 3.2, "No machine-level relay"), which every
  member dialled by the group's name, is read as the group. So the answer cannot go on a link to the member; it
  goes on the link to the relay, addressed. Version 2 (`framed`) of both bindings writes every message as a link
  frame, `sce:std/mesh/link_frame`, a standard Mesh document every host core generates: the envelope's bytes as
  their author wrote them, and the member the node at the other end forwards them to alone, or none (SCE_MESH.md
  sections 13, 18.2 and 22.2). Rust `WssTransport`, `HttpsClientTransport` and `MailboxTransport`, and Kotlin and
  Swift `WssClient`, write the answer in a frame that names the member; the relay forwards its envelope over that
  member's link and no other, written as a frame for the group, and the member reads it under the group's name, as
  it reads every change. The relay's rule is one state machine that moves nothing, Rust `relay::GroupRelay`, which
  the real-socket test's relay and a relay over HTTPS (a server whose host forwards through its mailboxes) both
  run. A node that forwards nothing takes the envelope of a frame that names it and drops one that names another
  member.
- **The relay's wire is versioned so that an old relay refuses it.** A client of version 2 opens, or posts to,
  `/sce-mesh/2/<client>`, and a server answers `404` to a version it does not speak (SCE_MESH.md sections 18.1 and
  22.1), so a relay of version 1, which would read a frame as a bare envelope and forward it to every member, never
  takes one. The frame's own key 0 is its version, a number where an envelope's key 0 is a byte string, so a frame
  is never read as an envelope nor an envelope as a frame, and a reader refuses a frame of a version it does not
  read. A server of version 2 serves version 1 too, whose messages stay bare envelopes and which has no place for a
  member: an answer to one member on a link of version 1 is refused, not sent to the group. The frame is no surface
  `SCE_WIRE_CONTRACTS.md` registers, as the envelope is none; its keys are SCE_MESH.md section 13's, beside the
  envelope's.
- **Pooled machines bind no causal group.** A keyed pool would be as many replicas as it holds sessions, and the
  deploy refuses a causal binding on one, so the pool's session transport only hands the method to the pool's own.
- **The wire.** The partner is envelope key 22, `causal_partner`, an optional 16-byte byte string beside keys 19
  and 20: the replica identity the vector names, carried by a `causalVector` that names one and by no other
  envelope. The envelope carries an identity as its 16 bytes, as it carries `id`, `correlation_id`, `invoke_id`
  and `routing_id`; an entry of the vector spells one as two halves because a record's fields are fixed-width
  scalars (`sce:std/mesh/causal_entry`), and a core converts at the one place it reads the key. The envelope is
  not a surface `SCE_WIRE_CONTRACTS.md` registers; its keys are SCE_MESH.md section 13's, which gains the row.

**What it costs.** For a view of n members, in a period:

- The vectors are n(n - 1) copies on a transport that carries a group send to each member, as under section 3.2:
  each member's vector reaches every other, since it is every member's mark for the stable cut.
- Each vector is answered once, by its partner, and the answer reaches its sender alone. A change that k members
  lack costs at most k copies a period, one for each vector that lacks it, so at most n - 1, where section 3.2 let
  it cost n(n - 1)^2. In the crowd test's schedule (a change made in the instant every member sends its vector, on
  links that lose nothing), a change costs at most 2(n - 1) copies: n - 1 as it is sent, and at most one answer to
  each of the n - 1 vectors that lack it.
- These bounds hold on every transport of every core: no transport sends an answer to the group, so a lacked
  change costs one copy per lack wherever the group is realised. On a relay (WebSocket, HTTPS) the copy crosses two
  links, the partner's to the relay and the relay's to the member that asked, and reaches no other member; on a
  medium that addresses each member (Zenoh, the simulated world) it crosses one. No multicast medium is left on
  which a send to one member reaches the group: the C++ router's bindings target one machine, and its SOME/IP pool
  addresses the instance.

**Liveness.** Among any n - 1 consecutive vectors of a copy that has heard from every other member, each member is
named once. A partner that lacks the change too, or whose link to the copy is broken, delays the repair by one
vector; a member that holds the change and can reach the copy is named within n - 1 vectors, and a copy sends one
each period, so a broken link to one partner delays a repair and never blocks it. Only a copy that no member holding
the change can reach stays unrepaired, as under any rule. A copy hears every member that can reach it within one
period, since every member sends its vector to the group each period.

**Why not randomized suppression.** SRM (Floyd et al. 1997) bounds the implosion by having each member that holds a
lost message wait a random time before it multicasts the repair, and cancel its own when it hears another's. Its
bound holds in expectation over the timers; which member repairs, and when, is drawn at random; and each repair is
multicast to the whole group. The rotation is a function of what a copy has heard, the same on every core, so a
world run replays exactly from its seed, a test bounds what every schedule costs and not its expectation, and an
answer reaches the one copy that asked. Demers et al. draw each partner at random; a rotation keeps their guarantee
that every member is asked, and makes it a bound.

**Tests**, beside section 9.2's, on each core that has the layer's tests:

- **The partner.** A copy's vectors name the members it has heard from in replica-identity order, one step each,
  never the copy itself, and none before it has heard from any. Red if the rotation does not move, or names the
  sender.
- **Only the partner answers.** A vector is answered by the member it names, and a member it does not name records
  the mark and answers nothing. Red if a member the vector does not name answers, which is section 3.2's rule.
- **To the sender alone.** The router sends the answer to the vector's sender, not to the group. Red if the answer
  is sent on the route.
- **Each transport's way to one member.** Every transport with a test harness holds what its `transmit_to` does:
  an answer reaches the member's own inbox under the group's name on Zenoh (Rust, Swift, and their reconnecting
  bindings), the asking machine and no other through the C++ router (on a SOME/IP pool, that machine's instance),
  and the link to the relay in a frame that names the member on WebSocket (Rust, Kotlin, Swift) and HTTPS (Rust
  client and server); and the endpoint of each host core hands an answer to `transmit_to`, never to `transmit`,
  and does not send a lost one again. Red if an answer is put on the group's inbox, under the sender's own name, on
  a link to the member, in a frame that names no member, or to a machine the binding does not target.
- **Through the relay.** A relay forwards a frame that names one member to that member's link alone and a frame for
  the group to every other member (`relay::GroupRelay`), and end to end over real sockets (WebSocket) and over the
  HTTPS server's mailboxes an answer one member sends another reaches that member, under the group's name, and no
  other. A server refuses at the path a version it does not speak, and serves version 1 as it was. Red if the relay
  forwards an answer to the group, or a client's frame names no member.
- **The crowd.** In `backends/rust/world`, a change in a crowd of 16 costs at most 2(n - 1) copies in the schedule
  above, and a change one member lost is repaired by one copy that reaches that member alone. Red under section
  3.2's rule, whose answers there are (n - 2)(n - 1) copies.

#### 3.5 Computing the stable cut

(Amended 2026-12-09, under the rule of the decision: the structure that is correct longest and is the textbook one.
The cut section 3 defines is unchanged; this section says how `sce:std/mesh/causal_cut` computes it, and why its
answer is the one the body before it gave.)

**What the body of 2026-11-29 costs.** That body judged each author once, at its first entry, by one walk of
`known`, so a run of it is linear in `known` for each author judged. The walk that judges stands inside the walk
of `known` that finds each author's first entry, and the cost of a call is computed over the body's structure, not
over its runs (ADR 0169, D2 item 5): about `64 * 16 * |known|^2` ticks, 1.7e10 at `|known|` = 4096, the bound
ADR 0169 D9 gives `known` (64 members of a view, each naming at most 64 authors), past the default budget of an
algorithm call, 2^24, by three orders of magnitude.

**The decision: `known` is indexed once.** The textbook structure is the matrix clock, keyed by member and by author,
whose column minimum is the cut (Wuu and Bernstein 1984; Raynal, Schiper and Toueg 1991). An algorithm's nested
map is not lowered on every backend the rule is generated for (`SCE_FORGE.md` section 4.12), and no algorithm
writes a list at an index, so the index is two lists beside `known`, each written once, in order:

1. **The members.** One walk of `known` gives each member a bit of its own, the i-th member to appear the bit
   2^i, found by a walk of the members seen so far (at most 64); it writes each entry's member bit at the entry's
   position (`bitOf`), gathers every member's bit (`everyone`), and lists the authors of the first member's
   entries (`named`), in that member's order.
2. **The judgement.** For each author `named` lists, one walk of `known`: the least number of the entries that
   name it, the position of the first of them, and the union of their member bits. The author is in the cut when
   that union is `everyone` and the least number is above 0.
3. **The order.** The authors in the cut are written in the order of their first entries, by a selection over at
   most 64.

No walk of `known` stands inside another walk of `known`: a call is `O(K * V)` for K entries and a view of V
members, in its structure as well as in its runs.

**Why the answer is the same.** For every `known` within the bounds the document states (at most 64 members, at
most 4096 entries, at most 64 entries of the first member), each part of the answer is the one the earlier body
gave:

- **The members** are taken in the order they first appear in both bodies, so the count compared with `members`
  and the first member are the same.
- **The authors judged** are the authors of the first member's entries in both. The earlier body listed each once;
  this one lists an author the first member names twice two times, and judges it twice over the same entries, to
  one verdict, which the selection writes once, since both judgements carry the same first entry.
- **Every member names it.** The earlier body counted the distinct members among the entries that name an author
  and compared the count with the number of members; this one joins their bits and compares the union with
  `everyone`. Distinct members hold distinct bits, so the union is `everyone` exactly when every member is among
  them, and an entry of a member counted twice adds the bit it already added.
- **The least number** is the minimum over the same entries in both.
- **The order.** The earlier body walked `known` and wrote an author at its first entry, so it wrote the cut in
  the order of first entries; this one sorts by those same positions, and two authors' first entries are two
  positions.

Past those bounds (a 65th member, a 4097th entry, a first member with more than 64 entries) a call is outside its
contract, as it was before: the bounded lanes refuse it with their capacity failure, as the earlier body refused a
65th member, and the lanes whose lists grow give no promised answer.

**What a call costs**, counted by the rules of ADR 0169, D2 item 5, at `|known|` = 4096 and the bounds the body's
lists state:

| Part | Ticks | Of which |
|------|------:|----------|
| The members | 4,689,922 | 4096 entries, 1145 each; 17 for each member a search walks |
| The judgement | 9,701,698 | 64 authors, 151,589 each; 37 for each entry a judgement walks |
| The order | 170,242 | 64 rounds of a selection over 64 |
| The rest | 28 | the lists declared and the answer returned |
| **A call** | **14,561,890** | 87 percent of 2^24 = 16,777,216 |

The call holds the default budget of an algorithm call, and declares none. Its runs make about 5.2e5 innermost tests
at those bounds (a member's search and a judgement's walk, `2 * 64 * 4096`), where the earlier body's structure
counted about `64 * 4096^2`.

**Tests.** A property test in the Rust core (`backends/rust/mesh/src/causal.rs`) holds the generated rule to the
earlier body, written in the test as it was: the same cut on small random `known` of up to five members and six
authors (vectors full, partial, malformed with an author twice or at 0, shuffled or row by row), and on full views
of up to 64 members of up to 64 authors, shuffled. Red if the order, the minimum, the count of distinct members or
the test against `members` differs from the earlier body's.

### 4. Compaction at causal stability

1. **The list.** Nothing to compact: it holds live values only. It has no floor and no `late`; the clock is raised
   by every stamp it takes.
2. **The layer's log is the PO-log.** What the layer keeps of changes not yet stable (the core's store of operations
   past the cut, the Mesh core's log for repair) is dropped at the stable cut. The core keeps the sealed records the
   relay holds as proof (ADR 0083 section 4) by the relay's own rules, which this decision does not change.
3. **The host's journal (ADR 0083 section 2.6)** is folded at the stable cut: the host takes a snapshot of the
   list's state at the cut (the live values with their dots, the clock), records it with the cut in one transaction,
   and drops the journal's changes at or below the cut. A rebuild gives the copy the snapshot, then the changes after
   the cut in causal order.
4. **A snapshot is a state, not changes.** ADR 0083 section 2.6 recalled the snapshot's live writes as recalled
   parts, before giving the floor. A live write of a change whose other parts were write-overs, or were written over
   since, was then held for parts that the snapshot does not hold, and the floor given next dropped it: a live value
   lost on every rebuild past a settle. Here the snapshot is given as `record_list.restore` (new, with the fields of
   `record_change` and `by` 0): its operations are the stable state's live values, taken by `take` as writes, told to
   the parent once. It is a state handed over, as ADR 0045 hands over a saved state, and no change identity is
   claimed for it.
5. **A copy behind the cut** (restored from a save older than the cut its peers compacted at) cannot be repaired
   from the logs; the layer says so, and its host gives it a snapshot at the cut and the changes after it, which
   replaces the list's `stale`.

### 5. Size: the change bound is the event's bound

A change is bounded where it is made (`shared_parts` operations, each with at most `merge_text` bytes of text;
`changeTooLarge` refuses one past it), so the largest `record_list.change` is a number the build knows. The bound
belongs to the event's type (ADR 0077) and is the machine's to hold:

- **The machine holds a whole change.** The generator derives the largest encoded payload of every event a machine
  accepts from its schemas' declared bounds. A backend whose event slot is sized by hand (C11's `SCE_MAX_DATA_LEN`,
  256 bytes by default, `backends/c/runtime/include/sce/types.h:76`) refuses at build time a slot smaller than the
  machine's largest payload (a static assertion the generated code carries), rather than truncating at run time. A
  deployment on a small device lowers `shared_parts` and `merge_text`, which lowers the change bound, and the build
  follows.
- **Fragmentation is the transport's.** A transport whose frame is smaller than a change (a datagram, a radio or a
  bus frame) fragments the envelope below the delivery layer, keyed by (dot, fragment number, fragment count),
  reassembles it before the layer sees it, and drops an incomplete one, which the layer then repairs as any loss.
  The list and the layer never see a fragment.

Fragmenting at the list's level is what this decision removes, so it is not offered as the general answer; raising the
slot to the change bound is, and fragmentation is kept for links that cannot carry the bound.

### 6. An event field may be a bounded list of records

An event schema's field is a scalar or an optional scalar today (docs/SCE_ACCEPTED_SUBSET.md, "Optional
variables"), and "an event cannot carry a list" (ADR 0042 section 2). `record_change.ops` needs a field of type
`list<record:Op>` whose element is a record of an event schema the schema imports, with a declared bound
(`sce:capacity`, `sce:limit`), carried as a JSON array of objects in `_event.data` and as a CBOR array by the Mesh
codec, decoded with the bound enforced (ADR 0077), and, under ADR 0044, `sce:since` with the empty list as its only
default. The trust layer encodes it in `operation_bytes` as its length and then each element's fields in their
declared order and kinds. The decision needs this and does not specify the grammar change in full: it is a property
of the toolchain, not of the list, and lands before the list moves (Landing order; Owner's answers, 1).

### 7. ADR 0083: the journal, recall and the core, at change units

1. **The journal.** A copy joined with `journal` reports each change it makes as one `record_list.made` (revised:
   the fields of `record_change`, with `command`), and every outcome as `record_list.closed`, as ADR 0083 section
   1.2 says. There is one report per change, not one per part; `ordinal` goes.
2. **Recall.** `record_list.recall` takes a whole change, with the fields of `record_change`: the host's own journal
   and the core's history give changes, already deduplicated and in causal order (section 3.1), and the list takes
   each through `take`. A hub is not special: there is no hub relay.
3. **The core.** `Peer::made` takes one change and signs one operation; `Kept::Taken` and the records of ADR 0083
   section 3 are per change; `Peer::history` gives changes in causal order with their tags read from the links.
4. **Two notes naming one write** (ADR 0083 section 4.3) become two changes of one author whose write-overs name one
   dot: admitted, idempotent, a link each.
5. **ADR 0083 step 2 is reworked.** The branch `adr0083-l2-journal` (not pushed) reports and recalls per part
   (`record_made` with `ordinal`; recall through `record_list.arrive`); it is reworked to change units in the landing
   of this decision, and lands with it, not before it.

### 8. Migration

1. **One protocol cut, one domain bump.** The signed events become `record_list.change` and the trust layer's mark;
   `record_list.write` and `record_list.supersede` are no longer signed by a core of this decision. That is the domain
   version `sce-trust/event/3` ADR 0083 section 6.2 already plans; it is made once, here, and covers ADR 0083's
   changes too. `Link` gains `context`, which is a new domain of the link's bytes as well.
2. **Lists without a core** (Mesh deployments, scenarios, world tests) hold no deployed data (the list is pre-release
   under ADR 0042, and no saved state that holds it can exist yet, ADR 0046 section 7): they move with the landing.
3. **A list whose relay holds operations of the second domain** (a deployed list: the measured device of ADR 0083 has
   765) is folded once, at its first start under this decision: the core reads every operation of the list it holds
   or fetches, of either kind, computes the state they make (the live writes are the writes no write-over names:
   the observed-remove rule is order-independent, so no order is needed), and gives it to the host as the list's
   first stable snapshot (section 4.4), at a cut of every chain's highest number. From then on only changes are
   accepted for that list; an operation of the second domain the core meets after the cut is refused and kept as
   proof, as ADR 0083 section 4 keeps a conflict. A device not yet moved is therefore cut off from the list until it
   moves, which a deployment plans (ADR 0078).
4. **Every lane.** The list's document and schemas, its saved shape (the pin in
   `sce-build/tests/fixtures/standard_saved_shapes.json` moves, ADR 0045), the committed generated trees (Rust, Go,
   Kotlin and Swift `static_datamodel`, `scripts/regen_static_datamodel_{rust,go,kotlin,swift}.sh`; the Go
   round-trip tree, `backends/go/forge-runtime/round_trip/generate.sh`, where its source set holds the list's
   schemas), and the lanes that build it at test time (Python, C++, C11, the Interpreter). The scenarios move as
   section 9 says, and every driver registers them: Rust (`backends/rust/tests/tests/static_scenarios.rs`,
   `backends/rust/scenarios/src/machines.rs`), Kotlin (`StaticScenarioTest.kt`), Python
   (`test_static_scenarios.py`), Go (`static_scenarios_test.go`), C11 (`test_static_scalars.c`), the Interpreter
   (`AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`); C++ derives its suite from the directory.
5. **What leaves with the list's delivery.** The scenarios of the walk and the settle (`record_list_hub`'s and
   `record_list_person`'s steps of `resync`, `node`, `share`, `settle`, `propose`, `ack`, `floor`), the parts steps
   of `record_list_change`, `record_list_retire`, `record_list_journal` and the three `record_list_recall*`, and the
   world tests that hold the walk or the settle (`a_resync_reaches_every_wall_time_and_every_field_number.rs`,
   `a_copy_restored_from_an_old_save_is_repaired_by_resync.rs`,
   `a_shared_calendar_forgets_what_its_copies_agree_on.rs` among them) are moved to the layer that now does the
   work (the Mesh core's causal route, or the core), not dropped: each property they hold is still held, one layer
   down.
6. **What a host changes** (ADR 0078): it gives `record_list.made` changes to `Peer::made` whole, recalls changes
   whole, gives the list its layer's room, folds its journal at the stable cut, and gives a snapshot as
   `record_list.restore`.

### 9. Verification

Every test below is written so that today's rule turns it red, which the landing checks once by running it against
today's list (parts over a route with no causal layer, the per-part recall) before the new structure is trusted.

1. **The cross product, in the world.** `backends/rust/world`, a simulated network over the list's copies, for one
   change C of three operations (two write-overs and a write) and its neighbours, over every product of: the order
   the network delivers C's message relative to the changes around it; concurrent clears (each write-over's target
   removed first by a concurrent change: four subsets); out-of-causal-order arrival (a later change that writes over
   C's write reaching a copy before C); redelivery (none, C twice, C again after the cut); a stable cut (none, one
   before C, one past C); and a rebuild by recall (none, from the journal and the history after the cut, from a
   snapshot at the cut). Run once through the core (a relay, three devices) and once through the Mesh causal route
   (three copies, no core). Every schedule ends with every copy's `values` and `adds` equal, each register told once
   per change, and the clock at or past every stamp held; a rebuild ends with the state before it. On today's rule
   the schedules of cases (a) and (b), and the snapshot past a settle, fail.
2. **The rule, per layer.** In `sce-rust-trust`/`sce-rust-peer`: a change is not delivered before its context, is
   delivered once whatever the relay repeats, and a gap is fetched, never skipped. In the Mesh core, on each of the
   four cores as it lands (amended 2026-11-08), the tests below; each names the change to the rule that turns it red,
   which the landing checks once against that mutant:
   - **Drop.** A change with `s <= D[a]`, given again after it was delivered, is not delivered a second time. Red if
     `<=` becomes `<`.
   - **Deliver.** The next change of an author whose context is covered is delivered once and raises `D[a]` to `s`,
     so that author's following change is delivered next. Red if `D[a]` is not raised.
   - **Hold, a gap of the author.** A change with `s > D[a] + 1` is held, and delivered once the change before it is.
     Red if `s = D[a] + 1` is weakened to `s > D[a]`.
   - **Hold, an uncovered context.** A change whose context names a change of another author not yet delivered is
     held until that change is. Red if the check `C[b] <= D[b]` is removed.
   - **No gap timeout.** A held change stays held however long the world's time runs, and is delivered only after
     the change before it is repaired. Red if a gap timeout fast-forwards the author's column.
   - **Repair by vector.** A copy that lost a change receives it after one `causalVector` exchange, on the period
     and when its link is back. Red if what a vector lacks is computed as empty, or if a link that comes back sends
     no vector.
   - **The stable cut.** The cut is the pointwise minimum over the current view, with a member not heard from at 0.
     Red if the minimum becomes a maximum, or if a member whose vector is unknown is left out.
   - **The mark.** A member that has not written moves the cut by its `causalVector` alone. Red if a received
     vector is not recorded as that member's latest.
   - **Retention.** The log drops a change once the cut passes it and not before, and a repair asked for a change
     the log still holds is answered. Red if the log is pruned at the copy's own delivered vector instead of the cut.
   - **The verdict.** An offer the log has no room for is answered `Refused` and takes no number, so the copy's next
     accepted change is delivered at every peer. Red if the number is taken before the refusal.
   - **Write-ahead.** No accepted change reaches a peer before the host commits its journal record. Red if the core
     transmits at the tag.
   - **Incarnation.** A copy started without a trustworthy journal tags under a new replica identity, and a world in
     which the old incarnation's last change sits at an offline member ends with no dot naming two contents. Red if
     the copy reuses its previous identity, or continues from the highest number its reachable peers report.
   - **The view.** An envelope of another epoch, or of a replica the view does not hold, is not delivered and is
     raised. Red if the epoch check is removed.
   - **The settings.** `ordering:` beside `delivery: causal`, and a machine's `dedup:` section that reaches only
     causal bindings, are refused with `mesh/deploy-delivery-conflict`; a causal binding's `needs_dedup` is false.
     Red if either refusal is removed, or if the build's per-binding policy ignores `delivery:`.
   - **The language refusal.** A language whose core has not landed refuses `delivery: causal` by name. Red if the
     refusal is removed, which builds the binding as a plain route.
   - **The wire.** An envelope with the tag entries is written to the same bytes by every core (one golden vector).
     Red if one core numbers an entry's key otherwise.
   - **The world.** In `backends/rust/world`, three copies on links that lose, duplicate and reorder deliver every
     change exactly once, in an order that is a linear extension of the contexts, with no gap skipped, and their
     logs drop to the cut once the links are quiet. Red if the hold branch delivers, or if repair is removed (a lost
     change then never arrives).
3. **The list, on every lane.** New scenarios `record_list_concurrent_clears` (case a given as two concurrent changes
   in both orders: `y` gone, nothing held, the parent told once), `record_list_out_of_causal_order_is_not_given` (a
   change and the one it writes over, given in their causal order, the only order a layer gives), and
   `record_list_restore` (a snapshot at a cut, then changes after it, a live value of a change whose write-overs the
   cut forgot kept). They replay on Rust, Kotlin, Python, Go, C++, C11 and the Interpreter.
4. **The bound.** A C11 build of the list with `SCE_MAX_DATA_LEN` below its largest `record_list.change` is refused at
   build time; one at the bound carries a change of `shared_parts` operations whole.
5. **The fold.** A core given a relay's history of the second domain (the recorded scenario of ADR 0083 section 6.3,
   with multi-part changes and concurrent clears) folds it into the same snapshot whatever order it reads it in.
6. **Mutation casefiles** under `sce-build/tests/mutations` for the delivery rule's three branches in each layer, the
   stability cut, the build-time bound, and `take`'s write-over without a tombstone.

## Landing order

1. **The event-schema list field** (section 6), on every backend, with its own scenarios; nothing of the list moves.
2. **The relay** (ADR 0083 landing 1, protocol 2 and `conflict`), unchanged and independent.
3. **The Mesh core's causal route** (sections 3.2 and 3.3), with its tests; nothing uses it yet. Amended 2026-11-08
   (answers Q1 and Q8) into lettered steps, so that landings 4 to 6, which other decisions cite by number, keep their
   numbers:
   - **3a. CBOR codec entries of a bounded list of records** (answer Q1), before every core: ADR 0086's one type
     grammar applied to a CBOR codec's entry, in `sce-build/src/forge/cbor_codec.rs` (whose entries take a scalar
     only today) and in the CBOR codec of every backend that generates one (Rust, Kotlin, C++, Go, Python, C11,
     Swift), with C11's sizing, fixtures and conformance. The envelope does not move in this step.
   - **3b. The route on the Rust core, the reference**: the setting with its group and view, its refusals and
     `mesh/deploy-delivery-conflict`; the envelope's tag entries and `causalVector`; the standard Mesh algorithms of
     the rule, the merge, what a vector lacks and the cut; the Rust core's offer and verdict, write-ahead release,
     repair, retention, cut and mark, and its replica identity and incarnations; the tests of section 9.2 and the
     world test. Every Mesh tree is regenerated from `stdlib/mesh` in the same step, and the other three languages
     refuse `delivery: causal` by name.
   - **3c. C++**, **3d. Kotlin**, **3e. Swift**: each core applies the same generated algorithms, takes the tests of
     section 9.2, and lifts its language's refusal. All three land before landing 4.
4. **The list at change units, with ADR 0083 step 2 reworked**: `record_list.change`, the effect-only list, the
   journal per change, recall and restore, the scenarios on seven lanes, the world tests over the causal route, the
   saved-shape pin, every generated tree regenerated. The branch `adr0083-l2-journal` is reworked into this landing.
   Amended 2026-11-09 into lettered steps, as landing 3 was, so that landings 5 to 7 keep their numbers. Each step
   leaves every lane green and no protocol half moved. The split follows two facts read from the tree at
   `8de85a1ec8`:
   - **The list and the core speak one wire.** The world tests through the core run the list itself
     (`backends/rust/world/tests/common/devices.rs`: the machine's sends are given to `Peer::outbound`, and what a
     round brings back is raised into it), and the trust layer signs `record_list.write` and
     `record_list.supersede` (`backends/rust/trust/src/message.rs:34-38`). A list that sends `record_list.change`
     while its core signs parts leaves those tests red; a core that signs both leaves two shapes of one fact alive
     (section 1.4). The list's wire and the core's signing of a change are therefore one step (4c).
   - **The effect without tombstones is correct only over causal delivery.** The core's relay may reorder and may
     answer less than it holds (`Dishonesty` in the same file): a write-over given before the write it names leaves
     that write live when it arrives, once no tombstone keeps it out. The core's delivery by the rule therefore
     lands before the list loses its tombstones (4b), not after it in landing 5.

   Two prerequisites are ADR 0086's own steps, and landing 4c waits on both:
   - **Composed payloads on C11 and Swift** (ADR 0086 step 3, its C11 and Swift lanes). `ComposedLowering::of`
     (`sce-build/src/forge/event_schema_check.rs:281`) lowers a read, a copy and a send of a composed payload on
     Rust, Kotlin, Go, Python and C++ only, and C11 and Swift refuse such a statechart by name. The list reads
     `_event.data.ops` and sends `ops`; it is built on C11 (`test_static_scalars.c`) and has a committed Swift tree.
   - **C11's slot** (ADR 0086 step 5). C11's event slot is sized by hand at 256 bytes
     (`backends/c/runtime/include/sce/types.h:76`), and the largest `record_list.change` of the list as written is
     47,900 bytes (4a pins the number). Step 5 derives the slot from the machine's largest payload. It carries the
     build-time refusal of section 5, and the C11 lane builds the list with `shared_parts` and `merge_text`
     lowered.

   The steps:
   - **4a. The change's schemas and their sizes.** `record_op` and `record_change` (`record_list.change`), with
     `ops` typed `list<record:Op>[1..shared_parts=64]`, so an empty change cannot be written on any wire (section
     1.1). Nothing imports them yet and no protocol moves; a generated tree changes only in the generator's source
     hash its header carries, since the standard library is part of that hash. Their sizes are pinned on
     every backend that generates a schema unit, as the number section 5 says the build knows and ADR 0086 step 5
     sizes C11's slot by. Files: `stdlib/shared/record_op.scxml`, `stdlib/shared/record_change.scxml`,
     `sce-build/tests/a_change_of_the_shared_list_is_one_event_of_a_known_size.rs`.
   - **4b. The core delivers by the rule** (section 3.1), over the operations it signs today: `Link.context`, the
     core's delivered vector at signing, in the link's bytes (a new domain of the link); every round, the history
     and every hand-over give the machine only operations whose context it has delivered, in a linear extension of
     the contexts; a held operation waits in the core, which asks the relay for what it lacks; nothing is skipped.
     The rule is the layer's and does not read the event kind, so it lands before the list moves, and the list's
     tombstones are then redundant until 4c drops them. Tests: section 9.2's three tests of the core, and a
     round over a relay that withholds a write from its feed and gives its write-over, in which the core holds
     the write-over, asks for the write, and tells both in causal order. The recorded scenario of the C ABI is
     recorded again, and the six lanes that replay it (C, C++, Python, Go, Kotlin, Swift) replay it. Files:
     `backends/rust/trust/src/{message,trust}.rs`, `backends/rust/relay/src/client.rs`,
     `backends/rust/peer-capi/tests/fixtures/two_devices_and_a_relay.json`, the trust tests that pin bytes
     (`a_byte_format_does_not_drift.rs`), `docs/SCE_SHARED_LIST_TRUST.md`, `docs/SCE_SHARED_LIST_RELAY.md` section
     6. Decided while landing it (2026-11-09): the core tells its machine operations when a round ends, by the
     delivered vector it keeps beside its operations and saves in its own text, and not as it takes each in; a
     context entry naming what no machine is ever told (past a freeze, or past the last operation the
     administrators accepted of a device that may write no more) is met once the machine was told the device up
     to there, since the rule would otherwise hold an honest device's operations behind a frozen one for good; an
     operation sealed under an epoch before the first one a host holds the key of, which a member that joined
     later is given no history of, is passed over and told never, so what follows it in its chain is not held for
     it (and is not told later should an older key come); a
     context names neither its own author nor a device the log had not granted, and is refused otherwise; and an
     operation the Mesh endpoint admits (`Admission`, a copy on a Mesh route) is not held by the core, since on a
     causal binding the Mesh core's own layer delivers it (section 3.2).
   - **4c. The list at change units, on both layers.** After 4a, 4b and both prerequisites. The list of sections 1
     and 2: `record_list.change` sent on `#people` and taken whole, the effect without tombstones, digest, settle or
     hub relay, the hub flag of `record_list.join` retired, and the schemas section 2.1 lists retired. In the same
     step the trust layer signs one `record_list.change` as one operation under `sce-trust/event/3`, its
     `operation_bytes` holding `ops` as section 6 says, and the core gives and takes `record_list.change`; the
     shape of the events an outcome holds changes, so the ABI takes the next number by its version rule
     (`docs/SCE_SHARED_LIST_PEER_ABI.md`, the paragraph on numbers). The scenarios move as section 8.5 says:
     the parts steps of `record_list_change` and `record_list_retire` are rewritten as changes, the walk and settle
     steps of `record_list_hub` and `record_list_person` leave the list (each property is held by landing 3's
     tests of the Mesh core and 4b's of the core), and `record_list_concurrent_clears` and
     `record_list_out_of_causal_order_is_not_given` (section 9.3) are new; all replay on the seven lanes. The world
     tests: the devices of `common/devices.rs` on change units; the Mesh tests of the walk and the settle
     (`a_resync_reaches_every_wall_time_and_every_field_number.rs`,
     `a_copy_restored_from_an_old_save_is_repaired_by_resync.rs`,
     `a_shared_calendar_forgets_what_its_copies_agree_on.rs`) moved onto a `delivery: causal` binding, with what
     each held stated of the layer; `todo_peer` rebuilt (section 1.4). The saved-shape pin moves, a mutation
     casefile holds `take`'s write-over without a tombstone, and every generated tree of the list is regenerated.
     Files beyond those named: `stdlib/shared/record_list.scxml` and its schemas, `record_list_parent.scxml` and
     `todo_peer.scxml` under `sce-build/tests/fixtures/static_datamodel`, the scenarios and their seven drivers
     (section 8.4), the relay's, the peer's and the MLS crate's tests that build operations, and
     `sce-build/tests/fixtures/standard_saved_shapes.json`.
   - **4d. The journal per change, recall, restore and the verdict.** ADR 0083 step 2, reworked from
     `adr0083-l2-journal` to change units (section 7), with ADR 0093 step 2 folded in as that ADR asks: `journal` on
     `record_join` (default `true`), `command` on the three commands, `record_list.made` per change (the fields of
     `record_change` and `command`), `record_list.closed`, the offer and its verdict with the four outcomes,
     provisional changes, withdrawal, `record_list.raise`, `record_list.recall` and `record_list.restore` (section
     4.4), and the own write-over's clock (ADR 0083 section 1.6). Every throwaway copy (the scenarios, the world
     tests of 4c, the devices of `common/devices.rs` until landing 5 gives the core `Peer::made`) joins with
     `journal: false`. Scenarios on seven lanes: `record_list_journal`, `record_list_recall`,
     `record_list_restore` (section 9.3), and ADR 0093's `record_list_verdict`, `record_list_provisional` and
     `record_list_raise`. The saved-shape pin moves again and every generated tree is regenerated. Files: the
     schemas named, `stdlib/shared/record_list.scxml`, the scenarios and their drivers,
     `docs/SCE_ACCEPTED_SUBSET.md` where it lists the list's events.
   - **4e. The cross product in the world, over the causal route** (section 9.1, the Mesh half): three copies with
     no core, each with a host journal that gives every `record_list.made` to its Mesh core's offer and gives the
     verdict back, over every product section 9.1 names, the rebuild by recall and by restore included. Its
     negative arm, kept for good as ADR 0093 step 1 keeps its own, runs the same schedules over a binding without
     `delivery: causal`, and must end with copies that differ: that is the run against a rule with no causal
     layer that section 9 asks for. Files: `backends/rust/world/tests/` (a new test and its harness in
     `common/`).
5. **The core** (ADR 0083 landing 3 at change units): the outbox, stability and its mark, history in causal order,
   the fold of the second domain, the next ABI number. Amended 2026-11-09: one operation per change,
   `sce-trust/event/3` and `Link.context` with delivery by the rule moved into landing 4 (steps 4b and 4c).
6. **The hosts**, one landing each (ADR 0078); a host that pins SCE takes landings 4 and 5 together.
7. **View changes on the Mesh route** (section 3.3.4, added 2026-11-08): join, leave and a member's new incarnation,
   on every core, with their tests. It may land after landing 4; until it does, a member restored from an older save
   or set up from its seed is cut off from its group, and a deployment of a causal route plans for that.

## Consequences

- A change is atomic on the wire, in the signature, in the relay's store, in the journal and in every copy; no copy
  or host can hold or build half of one.
- The list is the effect and nothing else; it holds no tombstones, which ADR 0046 section 2 kept until a settle.
- Dedup, causal order, repair and stability are one layer's, with one rule, in the core and in the Mesh core.
- A settle needs no round of hashes among the copies: stability is read from the vectors the layer keeps.
- One more list-valued event field kind in the toolchain, on every backend, and a CBOR codec entry of a bounded list
  of records (landing 3a).
- On the Mesh route a dot's author is a replica of a numbered view; a copy that lost its journal begins a new
  incarnation and, until view changes land (landing 7), is cut off from its group.
- A deployed list moves across one protocol cut, folded once into a snapshot; a device not moved is cut off until it
  moves.

## Alternatives rejected

- **The earlier draft: record each part's arrival by its change's stamp and a signed `ordinal`** (an earlier draft of
  this decision, written the same day and withdrawn before it was accepted). It fixed cases (a) and (b) by giving
  the list a delivery layer of its own (an arrival list per change, a list of changes taken whole, a forgetting rule
  at the floor). Rejected as the wrong layer: it kept a unit cut into n messages and n signatures and reassembled
  by every receiver, built a second dedup and buffering mechanism above two layers that already number every update
  per author, and kept the tombstones that pay for non-causal delivery. The textbook places dedup, causal order and
  stability below the object, where the metadata is.
- **Keep the one-operation `write` and `supersede` beside `record_list.change`** for a change of one. Two shapes of
  one fact, two signed events, two delivery paths (section 1.4).
- **Fragment a change at the list's level when an event slot is small.** It is the parts machinery again. A bound too
  small for a change is a build error; a frame too small is the transport's (section 5).
- **Keep the list's digest walk as the repair for Mesh copies.** It repairs from a state hash because the layer below
  knew nothing; with a vector the layer repairs exactly what is missing, for every document, not for the list alone.
- **Explicit dependencies instead of a version vector** (each change names the dots of the changes whose values it
  writes over). Smaller, but it orders only what a change names, needs a map from a value's dot to its change's
  number, and gives no stability; the vector is bounded by the roster and gives all three.
- **The deploy's machine name as the author of a dot** (answer Q2). Two instances of one machine would share a
  column of every vector; refusing the duplicate would forbid running a machine more than once.
- **Learn one's own highest number from the peers before tagging** (the text of section 3 before the amendment of
  2026-11-08; answer Q6). The change with that number may be held only by a member that is offline, so the peers'
  answer can be too low, and a number used twice names two changes by one dot.
- **The context as bytes inside a byte string** (answer Q1). A second encoding of one value, outside the type
  grammar every backend generates from.
- **A fixed roster without an epoch** (answer Q3). A change of membership would then change the meaning of every
  vector in flight; a numbered view says which members a vector and a cut are over.
- **Keep the settle round of hashes.** Agreement on a hash of the state is a stability test for a layer that has no
  vectors; it stalls behind any copy that differs, as case (a) showed.

## Owner's answers

The draft asked five questions, each with a recommendation. The owner accepted the ADR on 2026-11-03 with every
recommendation as the answer; the sections named are written to the answers.

1. **The list-valued event field is an ADR of its own, landed first** (Landing order 1). It changes the grammar of
   every event schema and every backend's codec, and its rules (bounds, revisions, defaults, the trust encoding) are
   not the list's; section 6 states only what this decision needs of it, and this ADR cites it once it exists. Its
   number is assigned when it is written.
2. **The causal context is a version vector**, not a set of explicit dependencies: one structure gives exact dedup,
   causal order and stability, bounded by `shared_roster` (section 3; "Alternatives rejected").
3. **The Mesh hub's machine-level relay is retired.** `#people` is one group every copy sends to and reads, and a
   transport without a topic is forwarded by the Mesh core with the tags intact; carrying the tags in the list's
   event so that a machine could pass them on would be the layer leaking upward (section 3.2).
4. **A deployed list's second-domain history is folded once at a hard protocol cut**, announced with the landing
   (ADR 0078): a device not yet moved is cut off from the list until it moves, and no copy reads both domains for a
   period (section 8.3).
5. **The C11 bound is a build-time refusal now** (ADR 0077's rule: a slot smaller than the machine's largest payload
   is refused when the machine is built). Out-of-line payload storage is not part of this decision; it is a later,
   separate C11 backend decision, taken only if a device needs changes larger than it can slot (section 5).

No question is left open.

Scoping landing 3 raised eight more questions. The owner answered them on 2026-11-08, under the same rule (the
structure that is correct longest and is the textbook one, cost ignored); Q2, Q3 and Q6 differ from the
recommendations put to the owner, and Q8 is wider than recommended. Sections 3, 3.2, 3.3, 9.2 and the landing order
are written to them.

- **Q1. The context is a bounded list of records in the envelope's CBOR map.** CBOR codec entries gain that type in
  a step of their own before the route (landing 3a), as ADR 0086's one type grammar applied to the codec. A context
  carried as bytes inside a byte string is not acceptable.
- **Q2. The author of a dot is the instance's stable replica identity, not the deploy's machine name.** A machine
  name is a kind, not a replica: two instances of one machine would share a column, and refusing the duplicate would
  forbid scale-out. The identity is unique within the group and never used again (ADR 0093), and section 3.3.1 says
  how it relates to `routing_id`, which is not stable across a restart.
- **Q3. A causal binding names its group, whose membership is a numbered view `(epoch, members)`**, as in virtual
  synchrony. The deploy gives the initial view, epoch 0; stability and the cut are computed over the current view.
  The protocol that changes the view may land later (landing 7), but the data model, the envelope and the rule are
  view-based from the start. The binding's key does not collide with `members:`, which names a DDS or Zenoh pool.
- **Q4. One control message of the layer, `causalVector`**, a new `PatternKind`: both the anti-entropy summary and
  the mark of a member that has not written.
- **Q5. `ordering:` beside `delivery: causal` on one binding is refused with `mesh/deploy-delivery-conflict`.** A
  causal binding skips the dedup window, and a machine's `dedup:` section that reaches only causal bindings is
  refused with the same code.
- **Q6. A copy keeps its own highest number durably in its journal, written before the change is released** (ADR
  0093: the journal is the durable state). A normal restart continues from the journal; a copy restored from an
  older save or set up again from its seed does not wait for its peers, and joins as a new incarnation with a new
  replica identity, so no number is used again (crash recovery with incarnation numbers). This replaces the sentence
  of section 3 by which such a copy learned its number from its peers: an offline member may hold its latest change.
- **Q7. A causal send is answered `Accepted(dot)` or `Refused(reason)`**, under ADR 0093's offer and verdict; a
  full retention log is a refusal, told as `noRoomForHistory`.
- **Q8. The rule is written once, as `stdlib/mesh` algorithms, and generated per language.** All four Mesh cores
  land before landing 4: Rust, the reference, then C++, Kotlin and Swift. Until its core has landed, a language
  refuses `delivery: causal` at build time.

Decided while writing, within those answers, and open to the owner's review: the binding's keys `group:`, with
`name` and `view` (section 3.2); the replica identity as a 16-byte UUID v7 drawn when an incarnation begins and kept
in the journal (section 3.3.1); a member of a view bound to the replica identity its first envelope of the epoch
presents, a second identity being a view change (section 3.3.3); the epoch carried by every tagged envelope; a
member not heard from holding its column of the cut at 0; the layer releasing an accepted change only once the
host's journal record is committed (section 3); landing 3's steps lettered so that landings 4 to 6 keep their
numbers, and view changes as landing 7; and Q6 read for the Mesh route alone, a device with a core keeping ADR 0093
section 4.1's wait for its own chain, which waits on the relay that every published link reached (section 3.3).

Decided while splitting landing 4 (2026-11-09), under the same rule and open to the owner's review:

- **The core's delivery by the rule and its signing of a change move into landing 4.** Landing 4 as written, with
  the core left to landing 5, is red: the list's wire and the core's signing are one wire, and the effect without
  tombstones needs the core to deliver causally ("Landing order", item 4). Taking the core with the list keeps
  every step green and no protocol half moved. Landing 5 keeps its number and the rest of its work.
- **No step of parallel change.** A core that signs both the parts and the change for a while, or a list that
  takes `record_list.change` beside the parts, is the textbook migration between deployed parties, and here no
  host pins main between landings 4 and 5 (landing 6). It would leave two shapes of one fact on main, which
  section 1.4 refuses.
- **The tombstones go in the step that moves the wire, not after it.** Keeping them while the list moves to
  change units would keep the settle round that forgets them, whose messages are wire too.
- **The prerequisites stay ADR 0086's steps.** Composed payloads on C11 and Swift and C11's derived slot are
  properties of the toolchain (Owner's answers, 1), so this ADR names them and does not take them. Section 5's
  build-time refusal is ADR 0086 step 5's derived slot. No second assertion is added here.
- **A write's dot is carried once.** In `record_op` a write's `wallTime`, `counter` and `nodeId` are not read: a
  write's dot is its change's stamp (ADR 0046 section 1), carried once in `record_change`, so no copy of it can
  disagree with it. A sender writes 0 there. A union of a write and a write-over would say it in the type, and is
  not used while unions are lowered on Rust alone (ADR 0092).
- **`ops` holds at least one operation** (`[1..shared_parts=64]`, ADR 0086 section 15), so "an empty change is
  never sent" (section 1.1) is a property of the type that every reader refuses (`tooFew`).
- **An event new in this landing begins at revision 1.** `record_list.recall`, first shipped in step 4d, carries
  ADR 0093's `provisional` in its first revision, not as a revision 2 of an event no build ever sent.
- **The ABI number moves when an outcome's events change shape** (4c), by the ABI's own rule, and again when
  landing 5 withholds what a host has not acknowledged. ADR 0083's "version 7" is read as the next number at that
  landing.
- **The world cross product keeps its negative arm** (4e). The check against "today's rule" that section 9 asks
  for cannot be run on a tree that no longer holds that rule. A permanent arm over a binding with no causal layer
  is a check that keeps running.

Decided while landing 4c (2026-11-09), under the same rule and open to the owner's review:

- **A staged command is a record of its own, `record_staged`.** A command is not an operation: a clear and a
  retire name what is to be written over, and the values they write over are the ones the copy holds when the
  change ends, which only then become write-overs. Typing `staged` by `record_op` would give `kind` two meanings,
  and keeping `record_part` for it would keep the parts' fields (`by`, `atWallTime`, `parts`) alive in the list.
  `record_command` numbers the commands as `record_staged`'s `kind` does.
- **The change in hand is one list, taken and sent.** `taking` holds the change's operations in their wire form
  (a write's dot 0, section 1.1), the source takes them in and then sends that same list as `ops`, and a peer's
  change is copied into it whole. The write's dot is read from the change in hand (`dot`, its stamp with its
  author), which every operation of one change is taken under before anything else reaches the copy. One list is
  one shape: nothing builds a second form of a change to send.
- **The clock moves once per change.** A peer's change moves it by `hlc_receive` of the change's stamp, once,
  after every operation of it is queued, so a clock that cannot move ends a block that has queued the change
  already. A change of the copy's own node, which a copy started again from an older save is given back, raises
  it to the stamp without a tick, as a copy's own write did. The list moved it once per part before, which counted
  one receive per operation of one message; the textbook clock (Kulkarni et al. 2014) receives a message once.
- **A write the copy holds already moves nothing.** It is kept though the layer never gives a change twice: it is
  one comparison, and it makes a copy's own change given back to it after a restore harmless. It does not make
  the list idempotent across a write-over: a write given again after the write-over that named it would come back,
  which is why exactly-once delivery is the layer's duty and not the list's (section 2.2).
- **The roster is judged on every copy, a peer's change included.** A change whose author the roster does not let
  write is taken in as no change and counted in `denied` (section 2.4); with no hub left, no copy judges for the
  others.
- **`record_room` keeps its three fields; the list reads `values` alone.** `history` is the layer's room, which
  the layer's verdict refuses past (section 3, landing 4d), and `digest` is read by no copy. A field dropped
  from the schema would refuse nothing (a key a schema does not declare is stepped over, ADR 0086 section 4.1)
  but would break the parent that forwards it; it stays declared and documented as unread.
- **`record_list_hub` is retired.** With no hub, what it held that stays the list's (the roster judged on a peer's
  change) moves into `record_list_person`, and the walk and the settle leave with the list's delivery (section
  8.5). `record_settled`, the hash a settle compared, leaves the standard library with the settle round.
- **The two scenarios of section 9.3 are written where they are observed.** `record_list_concurrent_clears` runs on
  `record_list_parent`, so that "told once" is a count the parent keeps; `record_list_out_of_causal_order_is_not_given`
  runs on the list itself, whose `values` and `adds` are read. The run that turns the first red under the old rule
  is the same schedule given to the list at `7ff8257b04` in parts (Alice's change as two `record_list.supersede`
  of `parts` 2): its write-over of x is `already` and its write-over of y is held for good, so y stays live and the
  parent is never told it empty. The second holds the order the layer gives; its old-rule failure is case (b), an
  order the layer never gives, and is held by the negative arm of 4e.
- **`sce-trust/event/3` is deterministic CBOR, and so is the operation.** Section 6 asks for the ops list "as its
  length and then each element's fields in their declared order and kinds"; ADR 0086 section 9 says that from this
  ADR's one domain bump the bytes a signature covers are the deterministic CBOR of `[domain, list, event,
  payload]`, the operation the CBOR of `[operation domain, message bytes, link]`, and the length prefixes go. The
  bump moved into 4c (amendment of 2026-11-09), so the encoding moves with it: one domain names one encoding, and a
  second bump for CBOR at landing 5 would be the two cuts this ADR refuses. A CBOR array is its length and then its
  elements, so section 6 holds; a record is a map keyed in the order of the keys' encodings, which ADR 0086 section
  9.2 fixes and which is no less deterministic than declared order. The operation domain keeps its number,
  `sce-trust/operation/2`: 4b's form of it (texts with their lengths) was never on main, and 4b and 4c land
  together. The vectors of `a_byte_format_does_not_drift` were made by an encoder written apart from the crate's
  (CBOR by hand, SHA-256, Ed25519 and XChaCha20-Poly1305 of another library), which gave the old vectors back first.
- **The table holds the shape, not the build's bounds.** `message::CHANGE_TYPE` and `message::OP` type each field
  as `record_change` and `record_op` do, and give a text and the list no bound: a deployment moves `shared_parts`
  and `merge_text` (`--limit`), and a write's text travels sealed, longer than the text it seals. The build and the
  list refuse a change past its bounds; the trust layer refuses what the type itself says (an empty change, a
  number outside its integer) and a change that writes one register twice, whose two writes would be one write of
  two contents sealed under one nonce. The world test holds the table to the schemas by name, order and type.
- **A change is named by its dot and kept by its bytes.** `Signing::subject` is the CBOR of `by`, `wallTime` and
  `counter`; what a host keeps a change by is the bytes it is signed as, its content opened. A second content under
  one dot is refused at the source and held as a conflict (`Why::Repeats`) elsewhere: every write of a change is
  sealed under its register and the dot, so two changes at one dot are a nonce used twice. The notes' table and
  their provenance go: no copy sends a write-over again as itself, so no host puts an author back on one.
- **Each write is sealed apart, under new domains.** The nonce and the associated data are made from the write's
  register and its change's dot (`message::write_stamp`), under `sce-trust/nonce/2` and `sce-trust/content/2`.
  The bytes of that stamp are those of a write sent alone under the second event domain with the same register and
  stamp, and one epoch's key may hold both across the cut (section 8.3), so the domains move to keep the nonces
  apart. A write-over carries no content and is not sealed. A change that holds no write waits for the epoch's key
  as one that holds writes does: a change is sealed whole under one epoch.
- **The core's settlement and its floor stay until landing 5.** The list keeps no tombstones and reads no
  `record_list.floor`, so the floor a host may still raise changes nothing; the checkpoints, the settlement made of
  them and `sce_peer_floor_event` are the core's word of stability, which landing 5's stable cut and mark replace,
  with the ABI's next number. Removing them here would move the six lanes' bindings twice for one landing.
- **The ABI is version 7.** What `sce_peer_outbound` takes and the events an outcome holds change shape, which the
  ABI's rule makes a new number; the lanes that pin the number (Python, Kotlin) move with the header.

Decided while landing 4c, the to-do list and the world tests of the Mesh route (2026-11-09), under the same rule and
open to the owner's review:

- **`todo_peer` speaks the standard list's wire.** It imports `record_change` and `record_op` and sends and takes
  `record_list.change` itself, not a change of a schema of its own: one fact has one shape on every wire (section
  1.4). Its effect is the standard list's (section 2), with no hub, digest, walk, settle, floor or tombstone; its
  commands keep the host's names (`todo.join`, `todo.edit`, `todo.room`, `todo.role`) and an edit is a change of
  its own, as before. The second copy of the effect stays until ADR 0042 step 2 has the to-do list invoke the
  standard one; the world replay holds the two to one run, and maps commands only. `todo_join` retires the hub flag
  as `record_join` did, and `todo_room` keeps `values` alone: the rooms of the tombstones and the digest went with
  them, and no parent forwards it.
- **The world is the host of a causal binding.** `World::group` is one name every member sends to and reads,
  received by the group's binding; a link that goes down tells no binding anything (the group is reached over the
  links that are up) and one that comes back tells both ends the group is ready, which a causal binding answers with
  its vector. The world commits each change the layer accepts at once, keeping no journal a crash could lose a
  record of, and wakes for the vector a layer with work is owed (`Router::next_announce_due_ms`: a log that keeps a
  change not yet stable, or a change held). A layer at rest asks for no wake, so a world is quiet exactly when every
  copy delivered every change and knows every other did, which the tests assert.
- **The copies are alice, bob and carol**, each one machine on a device of its own (the view `phone/alice`,
  `laptop/bob`, `tablet/carol`). No copy is a hub, so the third copy is no longer `server`, and its recorded
  scenario is `todo_peer_carol.json`.
- **The Mesh tests hold their properties one layer down.** `a_resync_reaches_every_wall_time_and_every_field_number`
  names a mechanism that is gone and becomes `a_lost_change_is_repaired_at_every_wall_time_and_field_number`: repair
  by vector at every wall time and number, only what a copy lacked sent again, copies that agree exchanging vectors
  and no change, a change given again dropped, and a negative arm on a plain route that ends with the copies apart.
  `a_copy_restored_from_an_old_save_is_repaired_by_resync` becomes
  `a_copy_restored_from_an_old_save_begins_a_new_incarnation`: what holds of a restored copy until landing 7 is
  section 3.3.2, no dot naming two contents, its old incarnation's changes delivered and its column holding the cut;
  it is not repaired, since a second identity for a member is not delivered before view changes land (section
  3.3.4). Its negative arm, a copy that goes on from the number its reachable peer reports, ends with one dot naming
  two contents and the copies apart. `a_shared_calendar_forgets_what_its_copies_agree_on` keeps its name: the cut,
  held back by a copy that lacks a change or is away, and a change given again after the cut taken in once.
- **The forging test moves onto a causal binding**, not the core: what it proves is the hosts in front of and behind
  copies with no core (`Trust` as the endpoint's admission and sealer), and the core's forging relay is held by the
  devices of `common/devices.rs`. A forging host is a member's host that sends a change in another's name; every
  other host refuses it. Every copy on the route is told the roster as a hub's machine was (`hub_role_events`): a
  repair brings a change as late as it may, which its host judges by the grant of its time, and a machine told
  only the present would refuse what its host admitted. The two settle tests leave the file: the list reads no
  floor, and the trust layer's refusal of an unsigned one is held in `sce-rust-trust`. A change a link did not pass
  on is fetched from another member by the vectors and checked as from its author.
- **A copy whose host carries every change itself has no hub machine either.** `record_world` is three copies bound
  to `#people` by a plain binding the host's sealer takes everything from, and links no one; `record_hub`,
  `record_person` and the hub route are gone.
- **A crowd of the list is at most a view.** A view holds 64 members, the bound of the envelope's vector, so the
  list's crowd test runs 64 copies; the sheet's hundred stays on its hub.
- **A WebSocket has no topic**, so the real-socket test realises the group as section 3.2 says, by a relay node that
  forwards every envelope to every other member as it came: the test binary's relay mode, which runs no machine. Its
  copy started again from nothing would be a new incarnation, cut off until landing 7; the test asks instead that
  what a copy made while every link was closed reaches the others when a relay is back.
- **The roles test asserts every copy's judgement** (section 2.4), and the test of a hub's host forbidding a member's
  link leaves: a group's binding carries every member, and members are told apart there by signatures.
- **The room test loses its control**, a list that runs out of room without a settle, which no longer exists: a copy
  holds only what is current. What grows is the layer's log, whose refusal past its room the world reports (landing
  4d tells it to the list).

Decided while landing 4d, the journal per change, recall, restore and the verdict with ADR 0093 step 2 folded in
(2026-11-10), under the same rule and open to the owner's review:

- **One schema per event of the stamp's shape.** ADR 0093 section 5 gives `record_stamp` to five events. A schema
  names one event (`sce:event-name`), and a statechart reads `_event.data` through the schema of the event's name,
  so the shape is written once per event: `record_confirm`, `record_withdraw` and `record_raise`, which a host gives
  a copy, and `record_pending` and `record_confirmed`, which a copy tells its parent, each `wallTime`, `counter` and
  `command`. `record_list_parent` reads none of the last two, and imports both.
- **A field of a first revision has no default.** ADR 0044 refuses `sce:default` on a field of the first revision,
  so the stamp's `command` (ADR 0093 gives it default 0) and `record_recall`'s `provisional` are required: a host
  writes 0 and false where it has nothing to say. `journal` on `record_join` is a second revision and keeps its
  default, `true`.
- **A recall is the report given back.** `record_recall` holds `record_made`'s fields (the change and `command`)
  and `provisional`: what a host recalls is what it journalled, and a provisional change withdrawn after a restart
  names the same command as one withdrawn before it.
- **The verdict carries the layer's reason.** Section 3 and answer Q7 tell a full log as `noRoomForHistory`, and
  ADR 0093's `record_verdict` has no field for it, so `record_verdict` gains `reason`, an `optional<enum:Refusal>`
  read of a refusal only; a refusal that gives none is `peerRefused`. `record_refusal` gains `peerRefused` as its
  second revision (`sce:since="2"`), the way ADR 0044 grows an enum.
- **A refusal by the layer names the change's first operation.** `record_refused` names the command at fault, and
  a change the layer refused or withdrew has none at fault; a change recalled provisionally after a restart carries
  no command record either. Both are told as the register of the change's first operation, `edit` for a write and
  `clear` for a write-over, with `command` naming the change, so a withdrawal reads the same before a restart and
  after it. A refusal by the copy itself keeps its command at fault, as before.
- **A host's word out of turn is counted where it happens.** A command given while an offer is outstanding is
  taken by a transition of its own, before the command's own, that counts it in `refusals` and stages nothing; a
  verdict, a confirmation or a withdrawal that names no change the copy holds, and a verdict of `none`, are counted
  the same way and change nothing. ADR 0093 section 3.2 names `error.execution`, which is the platform's word for
  a statement that failed; the document raises no platform event of its own, and what is observed (a count, and
  nothing staged) is the same.
- **`record_closed` at change units.** Its count of parts is `operations`, the number taken in (0 for a refusal or
  a change that names nothing), its stamp is `wallTime` and `counter`, and a change the layer refused keeps the
  stamp it was closed at, which no change is given again. A change taken in provisionally is reported closed at its
  verdict, as one taken in; its later withdrawal is the host's own journal entry.
- **The room of the provisional changes is judged at the close.** A change closed while the copy holds
  `shared_provisional` (8) provisional changes is refused `noRoomForHistory` before it is stamped, whatever its
  verdict would be, since the copy could not take it in provisionally if the layer answered `waiting`.
- **The undo record is a list of its own.** A record holds no list, so the values a provisional change took out are
  `undo` (`record_undo`: the change's stamp and the value whole), apart from `provisional` (`record_provisional`),
  bounded by `shared_undo` (512, `shared_provisional` times `shared_parts`). A withdrawal gives values back at the
  end of `values` and `adds`, so the copy equals one that never took the change as a set, the values in another
  order; the parent is told each register the withdrawals moved once, after the last of them.
- **One delivery for a peer's change and a recall.** Both make the change the one in hand and raise
  `record_list.deliver`, which queues its takes and moves the clock once by its stamp; the own write-over's clock
  of ADR 0083 section 1.6 is that move, a change of the copy's own node raising the clock to its stamp whatever its
  operations are. A verdict queues the takes itself, the clock moved at the close already.
- **A restore is a state in parts.** `record_restore` keeps `record_change`'s fields: `by` is 0 and not read,
  `wallTime` and `counter` are the state's clock, which the copy's clock is raised to, and each write carries the
  dot of its own value. A stable state may hold more values than one restore carries (`shared_parts`), so a host
  gives it in several, and a value given twice is taken in once.
- **Section 7.4 asks nothing more of the list.** Two changes of one author whose write-overs name one dot are
  admitted, and the second changes nothing: a write-over whose value is gone is taken in as no change (4c).
- **Every throwaway copy joins with `journal` false**: the scenarios before these, the world's copies of
  `record_world` and `record_group_world`, the devices of `common/devices.rs`, the restarted copy of the relay
  test, and the standard list's replay of the to-do afternoon. A world host that gives its layer each offered change
  and its copy the verdict is landing 4e's on the Mesh route and landing 5's on the core.

Decided while landing 5, the core at change units with ADR 0083's landing 3 and ADR 0093's step 3 folded in
(2026-11-10), under the same rule and open to the owner's review:

- **A mark is an operation of a signed event of the trust layer's own, `sce_trust.mark`.** Its event holds its
  author, `by`, alone; what it says is its link's context and number, so the vector is signed once, in the link,
  and not a second time in the event. It is signed under the event domain of 4c, `sce-trust/event/3`, whose
  bytes name the event, so no signature of a change verifies as a mark and no new domain is needed. It is kept by
  its operation's bytes, since one device's marks are one message. It is no event of the list: the list's table of
  signed events (`message::SIGNED`, held to the schemas by the world test) is unchanged, no machine sends one, no
  machine is told one, and a copy on a Mesh route is told none.
- **Every member marks, a reader included, and the relay takes a reader's mark.** A change is stable once every
  member was told it (section 3), and a reader that could not say what it was told would hold the cut at 0 for
  good. A mark is verified with its author a member of any role under the entry it names, and a relay's `submit`
  of a mark needs a reader's session where a change needs a writer's.
- **A mark is owed for a change told, never for a mark told.** Owed for any vector that grew, two members that
  only mark would answer each other's marks for ever.
- **A mark is signed when the host asks (`Peer::mark`), not by every round.** "A device that has not written for
  a while" (section 3.1) is time, and the core reads none; a host marks on its own period, or before it folds.
  Signed by every round, a mark would also be a new operation in every round that read a change, which every
  host and the relay would hold.
- **A mark is no record of the outbox.** It carries nothing a host's journal keeps, and one lost in a crash is
  read back with the device's chain (the wait for its own chain stays on every restore). It goes to the relay
  with the chain, so it waits behind a record not recorded before it.
- **The cut is over the current members' vectors and the host's own.** The members are every node whose latest
  grant gives a role; a member of which the core holds no operation gives a vector of zeros, so the whole cut
  is 0 until it writes or marks (section 9.2's "a member not heard from at 0"). What the host's own machine was
  told bounds the cut as well, so a host never folds past what its own copy holds.
- **The core keeps its chains whole; what is compacted at the cut is what it hands over.** Section 4.2 drops
  the layer's log at the cut. The core's store is also the signed log every host verifies link by link (`prev`
  and the cutoffs of grants), the proof a relay keeps by its own rules, and what a device gives back to a relay
  whose list lapsed (ADR 0080 section 3): dropping links below the cut needs a signed base for a chain, which no
  landing has. So `Peer::history` takes the cut and gives only what lies past it, and the host's journal is
  folded there; the store itself is not pruned.
- **The outbox holds back what a host journals, and only that.** `Peer::made` signs and holds back until
  `Peer::recorded`; `Peer::outbound`, the path of a copy that keeps no journal, releases at once, since its host
  records nothing. A change that waited and is signed by a round is a record too: the round's `taken` tells the
  host, which records it, confirms it to the copy, and the next round gives it the relay. ADR 0083 section 3.1's
  `sce_peer_set_journal`, a function the library's run would call to record in the middle of a round, is not
  added: the write-ahead rule holds without it, and its cost is one round of latency for a change that waited.
- **The history takes the cut.** `sce_peer_history(peer, after, out)`, where ADR 0083 section 2.5 named no cut:
  the journal is folded at the stable cut (section 4.3), so a history from the beginning would recall what the
  snapshot holds already.
- **No wait on `set_identity`.** ADR 0083 section 3.4 made the wait for the device's own chain the rule of every
  start that sets an identity. ADR 0093 section 4.1 settles the same case at its root: an incarnation that holds
  neither a journal nor a sealed state joins as a new node, so no node is used by two incarnations, and the core
  cannot tell a first start from a seed-only one. The wait stays on every restore of a sealed state.
- **A withdrawal is in place, and named by its stamp.** `Outcome::withdrawn` gives each change withdrawn with its
  stamp, as offered, and why, earliest first; `Outcome::rebuild` is raised for an eviction or a restoration alone.
  The trust's `Waited::dropped` keeps its name and now holds the suffix (docs/adr/0093, section 6.2).
- **The own stamp's rise is the round's, measured on the chain.** `Outcome::raised` is the highest stamp of the
  device's own changes when it is above the one the round began at: a chain read back past what the core held,
  or a waiting change the round signed. A raise to a stamp the copy holds already moves nothing.
- **The floor leaves the core, the checkpoints stay.** `Peer::floor_event` and `sce_peer_floor_event` go: the list
  reads no floor, and the stable cut and the mark are the core's word of stability. The checkpoints and the
  relay's protocol for them stay, as what shows an operation withheld (`Trust::divergences`), which an audit reads.
- **The ABI is version 8**, the sealed state the core's version 6 (it holds the outbox), and the recorded scenario
  version 6, with steps a lane replays for each new function.
- **What a core lacks is read from what it holds (a correction of 4b).** 4b read the gap before a device's next
  operation from the delivered vector, which during a round lags what the core holds, since a round tells its
  machine when it ends, after it asked for what it lacks: a gap was asked a round after the operation past it came.
  The repair rule (section 3, "a held operation waits in the core, which asks the relay for what it lacks") is
  about holding, so `Trust::lacking` reads the vector a delivery now would reach from what is held, and a gap is
  asked in the round that first sees it.
- **An eviction is of what the machine was told (a correction of 4b).** 4b reported an operation evicted, and the
  machine to be built again without it, from the chain the core held, so an operation held and never told was
  reported. An eviction and a restoration are notices to the machine, so both are read against the delivered
  vector: an operation never told is never evicted, and one that enters what the core holds past how far the
  machine was told is told by the next delivery and is no restoration. A round that takes in a device's two
  operations at one number tells its machine neither and reports nothing to rebuild.
- **The read-back is told before the device signs past it (a correction of 4b).** Signing raises the device's own
  column to the new number, so the operations a round read back of the device's own chain are told once its chain
  is confirmed, before what waited is signed; told at the round's end they were counted told and never told.
- **The fold of the second domain is not in this step.** Folding a relay's history of `sce-trust/event/2` (section
  8.3) needs that domain's encoder and its link's bytes, which 4c removed, back in the trust layer as a reader
  of what is held, verified as any operation is; it lands as a step of its own, 5b, with section 9.5's test.

Decided while landing 5b, the fold of the second domain (2026-11-10), under the same rule and open to the owner's
review:

- **The reader is a module of its own, `sce_rust_trust::parts`, and writes nothing.** It gives the bytes a part was
  signed as under `sce-trust/event/2` and `sce-trust/operation/1`, and what a part says; a write's content opens
  under `sce-trust/nonce/1` and `sce-trust/content/1` (`secrecy::open_part`). No path signs a part:
  `Trust::seal_sent` and `Trust::keep_sent` take none. The reader is held to the vectors the second domain's own
  encoder pinned before 4c removed it (`a_byte_format_does_not_drift` at the base of landing 4), so it is the old
  encoder's and not one that agrees only with itself. A part that carries a context is refused: its author signed
  none, and one added on the way would be a second wire form of one operation.
- **The fold is a state, not changes.** Section 8.3 states the rule: the live writes are the writes no write-over
  names, a function of the set, given as the list's first stable snapshot (section 4.4). Grouping the parts back
  into changes and delivering them was weighed and not taken: the parts carry no causal context, and the effect
  without tombstones (section 2.2) revives a write given after the write-over that names it, which is case (b) of
  the context. So `Trust::fold` gives the live values, each with its own dot (`record_restore` carries a value's
  dot, which keeps every part's stamp), the clock as the highest stamp of a change any part was of, and the cut as
  each device's highest number among the parts; a host gives it as `record_list.restore` within `shared_parts`
  (`Fold::restores`) before the history. Two hosts that hold the same parts fold the same state whatever the order.
- **The parts are held in their chains, and told to no machine.** The device's next change names its last part as
  `prev`, the relay's heads and a device's own chain read back count them, and a conflict among them is proof as
  any is. `Trust::deliver` passes a part as it passes a mark, so a change is told once the parts before it in its
  chain are held; a part's link has no context, so nothing else waits on it. A part a host takes that it did not
  hold moves the fold, and the round says to build the machine again (`restored`).
- **The cut is the set's, not a time.** Section 8.3 refuses a part met "after the cut", and answer 4 reads the cut
  as the moment of the first start. A moment is not a function of the set: two hosts that met the same operations
  in another order would fold two states, and a device that saved a part it had not given the relay would sign its
  next change after a number no other host could ever hold. So the cut is each device's first operation of the
  third domain: a part is taken while it stands before every change and mark of its author's chain, and one past
  them is the device signing under a domain it left, held as proof as a fork is, its chain frozen from the part's
  own number so the changes before it stay told. A relay takes a part the same way, never choosing a history (ADR
  0083 section 4). What this changes of answer 4 is that a device not yet moved is not cut off: its parts reach
  every host and grow the fold, and a moved copy reads that domain until the device moves. Signing stays one
  domain, and no machine is told two.
- **A state of version 5 is opened and upgraded.** It is bound to `sce-peer/state/5`, so the core tries its own
  version and then 5 under the same key; the text of version 5 is read as it was (no delivered vector, no outbox),
  every part verified as it was signed. The device keeps its keys, its group's device, its log and its chain's
  position, and waits for its own chain as every restore does. What the courier's state kept for the old machine
  is dropped (`CourierState::forget_what_the_machine_is_owed`); the group's messages, the cursor and what is parked
  stay. The next save is of version 6. `SAVE_VERSION`'s note that versions 3 to 5 were written by tests alone is
  corrected: version 5 is a device's.
- **What the old machine sent and its person had not signed is carried as changes.** Consecutive waiting parts of
  one author under one change's stamp are one `record_list.change`, write-overs first as they were sent, journalled
  by the host once signed and recalled meanwhile as provisional. A write-over sent as a change of one never carried
  its change's stamp, so no change can name it: it is withdrawn with every send after it (docs/adr/0093, section
  6.2), and the next signing of what waits says so once.
- **The ABI stays version 8.** The fold is a function added alone (`sce_peer_fold`), and
  `sce_peer_restore_sealed` opens a state it refused as not opened before, which no core of version 8 seals; no
  output of before changes shape. A host that upgrades builds its machine from the fold and then the history.
- **No fixture is recorded.** The tests build a relay's history of parts and a sealed state of version 5 with the
  reader's bytes and the members' keys, and the reader's bytes are held to the old encoder's pinned vectors.
  Corrected after the landing: a host's upgrade needs bytes that do not move, so one such state is
  recorded once, with its data key and the relay's log and parts
  (`backends/rust/peer-capi/tests/fixtures/a_device_saved_at_version_5.json`, docs/SCE_SHARED_LIST_PEER_ABI.md
  section 6), and opened through the ABI by `a_device_saved_at_version_5_opens_from_its_recorded_state`.
  Its parts are signed over the same reader's bytes, since no encoder of the second domain is left.

Decided while landing 4e, the cross product in the world over the causal route (2026-11-10), under the same rule and
open to the owner's review:

- **The world's host stands in front of a copy's sends.** A copy that keeps a journal sends `record_list.made` to
  `#journal`, a route no Mesh binding serves, and the world had no place for a host between a machine and its
  endpoint. `World::set_host` puts a `Host` there: every send to a Mesh route is shown to it, it answers the routes
  that are its own and hands the others on. The journal host offers the change to the layer on `#people`, journals
  it with the dot of the verdict, reports the record committed, which releases the change, and gives the copy the
  verdict back on its external queue, in the one call, as ADR 0093 section 3.1 says the core answers. The host is
  kept across a restart, since it is the host's and not the machine's. Files beyond those named:
  `backends/rust/world/src/lib.rs` and the one line of `common/mod.rs` that names the new module.
- **The history a rebuild reads is what the layer delivered, read as it delivered it.** The Mesh core keeps the
  other copies' changes in its log until the cut and gives no read of it, so the host reads each change the layer
  gives the copy through an admission that admits everything, and drops what it read at its fold, as the log drops
  it at the cut. The journal and that history share one order, the order the copy took its changes in, which is a
  causal order, and a recall gives them in it. Nothing of the other copies' changes is a second original: it is the
  layer's delivery seen by the host, held no longer than the layer holds it.
- **A fold is made where every layer is at rest.** There the stable cut covers every change the copy took in, so
  the state at the cut is the copy's state and the host takes it whole as the snapshot. "A cut before C" is the rest
  after the changes C writes over, "a cut past C" the rest after C and its neighbours. A fold at a cut that lags the
  copy's state is the fold of the snapshot before it and the changes at or below the cut, which the host holds; the
  product needs none, since each cut it names is reached at a rest.
- **The network is held and each change given by hand.** While the changes are made every link loses what it
  carries, and each change is given to each copy in the order the schedule names (`World::deliver_again`); then the
  links carry again and the layers exchange vectors until they rest. That is how one network order is chosen
  exactly, with no draw of a seed deciding it.
- **The later change has three values.** Absent, given to every copy after C, or reaching one copy before C. Without
  it C's write is live at the end: a live value of a change whose write-overs the cut forgot, which a snapshot past
  C then hands over.
- **The rebuild is of every copy in turn**, each ending with the state it had: its values, its adds and its clock's
  wall time and counter. The clock's node is the copy's own and a state handed over does not carry it.
- **"Each register told once per change" is held where a parent observes it.** A copy a host starts tells no parent.
  The world holds the host's side of it: each other copy's change given to a copy once, and each of the copy's own
  changes reported closed once. The telling is the scenario `record_list_concurrent_clears`'s (4c).
- **The negative arm binds `#people` plainly, as the other negative arms do**, with the Mesh duplicate window. On it a
  later change that reaches a copy before C leaves that copy apart: its write-over names a write the copy does not
  hold yet, and C's write, taken after it, stays live there alone. Every other schedule ends alike, since the effect
  of concurrent changes does not depend on their order and the window drops an envelope given again. The arm
  asserts both, so the difference it holds is the one the layer removes. On a plain route nothing answers an offer,
  and the host accepts every change itself, as a host with a layer that accepts everything does (ADR 0093 section
  3); the change has left before it is journalled there, which is the write-ahead a causal layer gives and a plain
  route does not.
- **A refusal by the layer is held in the world too.** A layer with room for one change not yet stable refuses the
  next offer: the host journals nothing of it, the copy reports it closed `noRoomForHistory` at its stamp and takes
  nothing in, and its next change takes the number the refused one did not and reaches every copy.
