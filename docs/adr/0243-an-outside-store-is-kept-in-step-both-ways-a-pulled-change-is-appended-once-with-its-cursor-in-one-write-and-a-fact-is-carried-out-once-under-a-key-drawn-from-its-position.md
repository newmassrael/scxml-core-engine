# ADR 0243 — An outside store is kept in step both ways: a pulled change is appended once with its cursor in one write, and a fact is carried out once under a key drawn from its position

- Status: Accepted (2026-12-21) by the main session under the owner's standing rule (the most long-term correct,
  textbook structure, cost ignored), after review of D1 (a waiting call is a host-run invocation of the saved state, its
  completion an external event the environment may order after any other), D5 (the reader, not the document, holds an
  entry a configuration does not take) and D6 (the fact's identity in place of the invocation's). Proposed the same day.
- Date: 2026-12-21
- Written under the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost
  ignored, decided and not asked) and the owner's scope rule of 2026-11-22: built on the backend a consumer needs, Rust
  first; the contract is general; what is special to one application stays in the application.
- Amended by: ADR 0163 ("Amendment (2026-12-25)", A1 and A6), D2 and D3: a change of a page may hold a JSON object of no
  schema. The body makes it by the type's one reader, and answers `malformed` for a text that reader refuses. The entry
  holds the object's canonical text, so the version D3 draws from the entry is one for every spelling of a value. The
  page is lent from the frame of the call's body, and an object of 16384 bytes held in place would make a page of 64
  changes a frame of a megabyte, so such a change is held on the heap.
- Requested by: a downstream consumer that keeps an outside store, a work tracker, in step with a deployment's facts
  both ways, and asked that the application write no code between the tracker and the deployment but the tracker's
  seam. Its four requests are stated here as general features: a pull observation (D2, D3), the source's valid time on
  an observed entry (D4), facts carried outward (D5, D6), and the position of ADR 0150 ("ADR 0150's position").
- Amends, once accepted (each amended document gains an "Amended by: ADR 0243" line in the landing that moves it):
  - ADR 0114 D4: a follower is handed an entry of a journal only while its configuration takes that journal (D5); a
    call made for an entry keeps the follower on it until the call is answered, so its delivered mark advances only
    in the write that records the answer (D6).
  - ADR 0114 D5: an observed entry holds from the source's time of change, read from the field its schema marks
    `sce:valid-time="from"`, bounded as a session fact's is (D4).
  - ADR 0114 D6: an observed stream may be declared pulled; its adapter is then SCE's, a writer the build generates,
    which appends each change of a page by the write that keeps the observing session's checkpoint and its cursor
    (D2). An observed entry is one per (stream, origin id, source version), the version empty for an entry given
    without one (D3). A pushed adapter that calls `JournalStore::observe` stays possible and keeps its contract.
  - ADR 0114 D7: its model left out the observed stream; D9's model covers it, and the outward call.
  - ADR 0150 D6: a call made for a fact is identified by the fact, not by the invocation's start, and its kept request
    is kept until a start under that identity is answered (D6).
  - ADR 0170, "Amended in order step 6", item 6 ("The call is synchronous"): an operation declared `waits="true"` is
    a call that ends off the engine's thread, kept in the saved state and started again by a restore (D1). Every
    other operation keeps item 6.
  - `docs/SCE_SERVER_DEPLOY.md`: the bullet of "Not built" that reads "An observed stream's adapter is the
    application's (D6): no part of SCE calls `JournalStore::observe`" becomes: a stream declared `pull:` is written
    by the generated writer, and a pushed stream's adapter stays the application's; section 0's table gains the rows
    of the pull, the waiting call and the call made for a fact; section 3's table gains the layout that lands D3 (its
    number assigned in landing order, as ADR 0150 D8 assigns one), with `journal_entries.version`, an entry under a
    sealed store, and the row of layout 8 states where an observed entry's valid time comes from (D4).
  - `SCE_MESH.md`, the deployment grammar: `streams.<name>.pull` (D2); §14.4 for the readiness of a follower (D5).
  - `docs/SCE_SEAMS.md` sections 2.6 and 3.2: `waits` and `pull` on an operation, `sce:observes` and `sce:for` on a
    call (D1, D2, D6).
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15 and its appendix: the cursors a checkpoint holds (D2), `sce:takes` (D5), and
    the cases the existing codes gain (D10).
- Depends on: ADR 0114 (D1, D3 to D6); ADR 0150 order steps 3 to 6 ("ADR 0150's position"); ADR 0170 (D1, D5, D8,
  "Amended in order step 6"); ADR 0045 (a saved state holds its running invocations, and a restore starts them
  again); ADR 0084 (what reaches an engine from outside enters through one door); ADR 0107 D4 (an effect that crosses
  a session's boundary is keyed); ADR 0182 D1 (the store's identity, `store_identity`, layout 16).
- Related: ADR 0151 D9 (the read model of a deployment is a follower of one session); ADR 0152 (a subscriber is owed
  the change since its cursor: the same thought between a server and its client); ADR 0156 D1 and ADR 0169 D11 (a
  decision is a document's and a seam decides nothing); ADR 0239 and ADR 0212 (a standard seam whose world talks to
  a remote service over HTTP).
- Scope: the Rust host core (`sce-rust-runtime`, `sce-rust-mesh`, `sce-rust-host-features`),
  `sce-rust-session-store` and `sce-build`. Every other backend refuses by name (D10).

## Context

A deployment's facts are its journal (ADR 0114). Another system's facts are an observed stream of it (ADR 0114 D6),
written only by `JournalStore::observe`, which an adapter of the application calls; no part of SCE calls it
(`docs/SCE_SERVER_DEPLOY.md`, "Not built"). An outside store kept in step with a deployment needs both directions:
its changes read in, and the deployment's facts carried out, each once, across a crash at any step. Today an
application writes both by hand: a loop that asks the other system for its changes and calls `observe`, keeping a
cursor somewhere of its own; and a loop that reads the journal, calls the other system, and records the answer. The
first can lose a change or repeat one wherever its cursor and its observations are not one write; the second can
send a fact twice or never wherever its position, its call and its answer are not tied together. These are the two
classic failures of a dual write, and SCE's journal was made to remove them inside a deployment (ADR 0114, "a write
to two places is one transaction or is wrong").

### What the tree holds, 2026-12-21

- **The observed stream** keeps one entry per (stream, origin id) (`SqliteStore::observe` looks the pair up before it
  appends), the id bounded by `ORIGIN_BYTES` (256). An entry carries a valid time when the fact given has one
  (`Fact::valid_ms`); nothing says what an observed entry's valid time is, and no adapter of SCE's gives one, so an
  observed entry holds from the moment it was recorded, which for a pulled change is when it was read, not when it
  held. Under a sealed store `valid_ms` is null in every row and the valid time is inside the sealed record
  (`docs/SCE_SERVER_DEPLOY.md`, section 3, layout 8).
- **A follower** (ADR 0114 D4) is handed each entry of a journal it follows as an external event, in order, and keeps
  its position in its checkpoint (`sce-rust-mesh`, `checkpoint.rs`, the member `followed`) with what the entry did.
- **A seam call** (`<invoke type="sce:seam">`, ADR 0170 "Amended in order step 6") is synchronous: the body runs on
  the engine's thread as the invocation starts, a saved state never holds one, and nothing restarts it. Item 6 says a
  world that must wait longer "keeps that wait out of the seam: it is a host-run invocation of a type of its own".
- **An outbound HTTP exchange** with a retry, a kept request and an idempotency key is ADR 0150's D3 and D6, accepted
  and not built ("ADR 0150's position").

### Do the follower, the seam call and ADR 0150's key already compose to an outbox?

The question the request asks. Each part, in the order a fact goes out:

| Step | The part that would do it | Composes? |
|---|---|---|
| The fact is said once, with the state that made it | ADR 0114 D1 | Yes |
| A follower takes it once, its position written with what it did | ADR 0114 D4 | Yes |
| The follower calls the outside system for it | a seam call (ADR 0170) | **No.** A seam call is synchronous: a network call would hold the engine's thread for as long as the network and its retries take, and a saved state never holds a running one, so a crash loses it without a trace. The host-run exchange of ADR 0150 D3 waits and is restarted, but it is the document's own HTTP, not a seam's: the tracker's protocol would be written in the document |
| The call is retried until it is answered, under one key | ADR 0150 D6 | **No.** The key is the invocation's identity, `[session, incarnation, invoke id, start]`. The host's retries end (by `retry_max`, by the deadline, by `idempotency_window_ms`), and the document's next attempt is a new start, so a new key: ADR 0150 itself rejects "a retry made by the statechart as a new start" for that reason. A session made again draws a new incarnation, so a fact it takes again goes out under a new key |
| No later fact is taken while one is out | ADR 0114 D4 | **No.** The next entry is handed as soon as it is read. A configuration with no transition for it discards it, as the algorithm discards every external event that enables no transition, and the position passes it: a fact is never carried out. A document that keeps a list of the facts that came meanwhile is a queue written by hand, with a bound it can overflow |
| The answer is said as a fact of the follower's own stream | ADR 0114 D1, in the transition that takes the completion | Yes |

So three pieces are missing, and each is decided here: **a seam operation that waits** (D1), **the readiness of a
follower** (D5), and **a key drawn from the fact** (D6). With them the parts compose to the transactional outbox, and
D6 shows how on a worked document. The pull needs the first of them too, and two of its own: **a writer the build
generates** from the page to the stream with the cursor (D2), and **the identity of a change** (D3).

## The textbook structure

- **Change data capture commits its offset with its output.** A reader of another system's changes keeps where it
  is in that system's order, its offset, and the offset must be durable exactly when the changes it covers are
  (Kleppmann 2017, chapter 11, "Change Data Capture"; Kafka Connect keeps a source connector's offsets for it, and
  KIP-618 writes a source's records and its offsets in one transaction). The connector reads; the framework writes and
  keeps the offset. A restart reads on from the offset, and nothing is missed or repeated.
- **A source's offset is only as good as its order.** An offset read from a clock (an "updated since" query) misses
  a change committed late with an earlier time, which is the horizon of ADR 0114 D3 seen from the reader's side. The
  remedy is the same: the reader keeps an offset below which nothing can still appear, reads again an overlap above
  it, and drops the repeats the overlap brings (DBLog: Andreakis and Papapanagiotou 2020).
- **An offset no longer served is answered by reading the whole state again** (Kubernetes' list and watch: a watch
  from a resource version the server no longer keeps is answered `410 Gone`, and the client lists anew).
- **A change is identified by its item and its version**, and a receiver that keeps what it has taken drops a repeat
  (the Idempotent Receiver of Hohpe and Woolf 2003). A version is an opaque validator compared for equality (an
  entity tag, RFC 9110 section 8.8.3); its order is the source's.
- **Valid time is the world's, transaction time the store's** (Snodgrass 1999; Jensen and Snodgrass 1999): a fact
  read from another system holds from when that system says it changed; when this store learned it is the entry's
  position and recorded moment.
- **The transactional outbox**: a fact that must leave is written in the transaction that makes it, and a relay
  carries it out afterwards, at least once, advancing its own position only once the receiver answered (C.
  Richardson, *Microservices Patterns*, 2018, chapter 3, "Transactional outbox" and "Polling publisher"). At least once
  is made effectively once by a key the receiver keeps, which names the message and not the attempt (Helland 2012,
  "Idempotence Is Not a Medical Condition"; the Idempotency-Key draft ADR 0150 cites). A message that outlives the
  receiver's memory of its key may be applied again; that is the receiver's window, stated, not hidden.
- **A consumer takes the next message when it is ready.** In an input/output automaton every input is always enabled
  (Lynch and Tuttle 1989), so a component that must not take an input yet needs its environment to hold it: the
  mailbox of Erlang's selective receive keeps a message no clause matches, and Reactive Streams' `request(n)` lets a
  subscriber say how many it takes. The reader of a journal is the follower's environment.
- **A call that waits is split in two**: its start, and its completion, which arrives later as an input (the
  split-phase operation; Lynch and Tuttle 1989). A durable caller records the start, so a restart can complete it.
- **The end decides** (Saltzer, Reed and Clark 1984): whether a change that came back is the deployment's own write
  is a question of the domain, which fields the other system sets itself, how it normalizes a text. The document that
  holds both knows; the store does not.

## Decision

### D1. A seam operation may wait

`<sce:operation name="..." waits="true">` declares an operation whose call ends off the engine's thread. It amends
ADR 0170's "Amended in order step 6", item 6, for such an operation only:

- **The start hands the call to the host's runner.** The start site of `<invoke type="sce:seam">` checks the call's
  precondition clauses as item 5 says and hands the call to a runner the host keeps (in Rust a task of the host's
  executor, never the engine's thread). The body runs there; its completion, `done.invoke.<id>` with the operation's
  result, or a breach of item 5 (`error.seam.contract`), enters the engine through the door of ADR 0084, as a
  host-run invocation's completion does.
- **It is a running invocation of the saved state.** A saved state holds it as it holds every host-run invocation
  that is running (ADR 0045; `docs/SCE_ACCEPTED_SUBSET.md` §2.15, "Running invocations"), and a restore starts it
  again with `restarted` set, under the same identity (ADR 0107 D4; ADR 0150 D6, with the session's incarnation; or
  the fact's, D6 below). A cancel, the exit of its state, tells the runner, and a completion that arrives after it is
  dropped.
- **`<sce:returns within>` is the invocation's deadline.** A call not completed within it ends with
  `error.seam.timeout` and is cancelled; the clock is the engine's, as for a host-run invocation's deadline, and not
  the caller's of item 5.
- **The body is what D5 of ADR 0170 asks of every body**: a terminating function of its state, its world and its
  arguments, its loops bounded. What waits is its world calls, which the world's adapter serves; that one blocks is
  the world's premise, below the seam (ADR 0170 D7).
- **The world is handed the call's identity**, as a handle the body cannot read (ADR 0170 D1, `<sce:handle>`), and
  passes it to the world calls that need it: the exchange of ADR 0150 D3, whose kept request and `Idempotency-Key`
  it names. A body holds no key and draws none, so no body can send two attempts of one call under two keys.
- **The model** reads a waiting call as the Call step of ADR 0170's amendment in order step 8, with one change: its
  completion is put on the external queue by a step of the environment that may come after any other external event,
  not in the start (premise 5 of ADR 0170's amendment of 2026-12-09 holds only of a call that does not wait). A
  restore in the model starts it again.

### D2. A pull: a waiting operation whose page the build's writer appends to an observed stream, with its cursor

**Declared by the seam.** `<sce:operation name="changes" waits="true" pull="true">` declares a pull. Its result is
the library record `sce:std/journal/pulled.scxml`, and no other:

| Field | Type | What it is |
|---|---|---|
| `outcome` | `sce:std/journal/pull_outcome.scxml` | what became of the call (below) |
| `next` | `bytes[journal_cursor=1024]` | the source's cursor after this page |
| `more` | `bool` | the source holds changes past `next` now |
| `changes` | `uint16` | how many changes the page holds |

Its parameter `cursor` (`bytes[journal_cursor]`) is the platform's; every other parameter is the document's (what to
read of the source, a page's size). The body also writes **the page**: at most `journal_page` changes, into a page the
caller lends it, each change a value of the union of the stream's schemas (ADR 0092), as a page of ADR 0114 D5 is,
with two fields beside its record: `origin` (`string[journal_origin]`, the source's id of the item) and `version`
(`bytes[journal_version=128]`, D3).

`pull_outcome` leads with its refusal and ends with its success (the shape of ADR 0212 D5 and ADR 0239 D3):

| Variant | Where it arises | The cursor after it |
|---|---|---|
| `invalid_argument` | a parameter of the document's is past its bound | unchanged |
| `refused` | the source refused the request or its credential | unchanged |
| `unavailable` | no answer, or a transient failure, after the retries the world's exchange made | unchanged |
| `malformed` | a change of the source's answer is no value of a schema of the stream | unchanged |
| `cursor_expired` | the source no longer answers the changes since the cursor | emptied |
| `pulled` | the page holds the changes after `cursor` up to `next` | `next` |

The checked caller checks, at every call: a page is empty unless the outcome is `pulled`, `changes` is the page's
count, and `next` is empty unless the outcome is `pulled`. A change the body cannot read is `malformed` and stops the
stream where it is: a pull never skips a change, since a skipped change is a missed one, and the document decides what
a stopped stream leads to (its metric, its alarm).

**Called by the document.** `<invoke type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="items">`
names the observed stream. The document gives every parameter but `cursor`, and a `<param name="cursor">` is refused.
The document decides when to call (a timer, `more` true, a request) and what each outcome leads to; it sees the
completion's `outcome`, `more` and `changes`, never the page.

**Declared by the deployment.** `streams.<name>.pull: <machine>` names the one machine whose sessions may pull into
the stream:

    streams:
      items:
        schemas: [schemas/item_changed.scxml, schemas/item_removed.scxml]
        pull: tracker_watch

A call that names a stream whose `pull:` is not its machine, a `pull:` that names no machine of the deployment, and a
pull whose page's union is not the stream's schemas are refused where the deployment is read. A stream with `pull:`
may still be observed by an adapter through `observe`: a webhook beside a pull that reconciles is the common pair, and
D3's identity makes the two commute.

**Written by the generated writer.** The macrostep that takes the completion of a pull makes the page's changes the
observations of that macrostep, whatever transitions the completion enables, none included: no line of the document
stands between the seam and the stream. The write that keeps that macrostep's checkpoint (ADR 0114 D1) carries them,
`Write::observed` beside `Write::journal`, and with them the session's cursor for the stream, kept in the checkpoint
beside the positions it follows (a member `pulled`, by stream, beside `followed`): `next` after `pulled`, empty after
`cursor_expired`, unchanged otherwise. In that one transaction the store appends, in the order of the page, each
change whose identity (D3) the stream does not hold, and passes each it holds. A write the store refuses (its fence,
its version, ADR 0107 D6) appends none and keeps no cursor. This is change data capture with the offset committed
with the output.

**The cursor lives in the observing session's state**, written by the write that appends, and nowhere else. The
document neither reads nor writes it, as a source connector never writes its offset; the platform hands it to the
next call's `cursor`. A session that pulls is a session like any: one with `key_from: none` (ADR 0114 D4, amended
2026-11-28) pulls one source; a keyed one pulls one part of a source per key, each with its cursor.

**The source's cursor is its horizon, by contract.** The operation's contract promises, and the body's proof
discharges over its world (ADR 0170 D4): every change the source holds with a place in its order at or below `next`
is in this page or in a page answered before it on the same chain of cursors. A source that orders its changes by a
clock whose commits may become visible out of that order answers a `next` held back by its settling time, a value of
the world's configuration, and the overlap it reads again is dropped by D3. A source that can state no such point is
no source of this contract, as a store that cannot tell its horizon is no store of ADR 0114 D3's: its stream is
pushed.

**A cursor no longer served reads the whole state again.** After `cursor_expired` the next call starts from the empty
cursor, which the contract reads as the beginning of the source's state. The changes it answers whose identity the
stream holds are passed, and the rest are appended. What a source changed and changed back while the cursor was lost
is not recovered: only its current state is. A deletion a full read cannot show (an item that is absent) is seen only
where the source states it as a change, a record of a schema of the stream; a read model that must learn deletions
from a full read compares the read's items with those it holds, which is its document's (D8).

### D3. An observed entry is one per (stream, origin id, source version)

- **The identity gains the source's version.** The store keeps one entry per (stream, origin id, version). A version
  is opaque bytes, at most `journal_version` (128) bytes, compared for equality only, as an entity tag is compared
  strongly (RFC 9110 section 8.8.3.2). The store never orders versions: an older version it does not hold is appended
  at a later position, and a follower that keeps the newest compares the valid times (D4), which is its document's.
- **The empty version is an entry given without one.** Every observed entry the store holds today has it, and
  `observe` given no version keeps today's rule exactly: one entry per (stream, origin id) among the entries of no
  version. A store refuses a version past its bound (`VersionPastBound`, beside `OriginPastBound`), whatever the
  stream holds, and the journal kit holds every store to it.
- **A pulled change always has a version.** A source that states none for a change is versioned by the writer: the
  SHA-256 of the change's record in its deterministic CBOR (ADR 0101), which holds the source's time of change (D4),
  so an item that changes and changes back is two entries, and an item read again unchanged is one.
- **In the store**: `observe` gains its `version`; `Write::observed` gives each change's; `SqliteStore` adds the
  column `journal_entries.version` (empty for every earlier row) and makes (`name`, `origin`, `version`) the identity
  of an observed entry, in the layout assigned when this lands. Under a sealed store the version is an entry, a keyed
  digest, as `origin` is, so equality stays the store's to judge.

### D4. An observed entry's valid time is the source's time of change

ADR 0114 D5 and D6 are amended:

- **Every schema of a pulled stream marks its valid time.** Each of a pulled stream's schemas marks one `int64`
  field `sce:valid-time="from"` (ADR 0114 D5), and the body writes there the time the source says the change was
  made, in milliseconds since the Unix epoch. A pulled stream whose schema marks none is refused where the deployment
  is read: without it the entry would hold from when this store read it, which may be hours after the change and is no
  time of the world.
- **It is read as a session fact's is.** The writer reads the valid time from the field of the change's record, as
  the entry of a session's fact is read (ADR 0114 D1 and its amendment of 2026-12-17): held to the field's range where
  the entry is made, so a time of change the body cannot write as an `int64` is `malformed` (D2) and no entry. It may
  be before or after the recorded moment: the source's clock is the source's, and nothing clamps it. Transaction time
  stays the store's (the position, the recorded moment); a read as of `(R, V)` orders the stream's entries by the
  source's time.
- **A pushed observation** gives its valid time as today (`Fact::valid_ms`); ADR 0114 D6 now says what it is: the
  source's time of change, where the source states one.
- **Under a sealed store** nothing moves: the valid time is inside the sealed record (ADR 0114 D8).

### D5. A follower is handed an entry only where its configuration takes it

`sce:takes="<journal> ..."` on a `<state>` names journals (a machine's or an observed stream's) the machine follows.
A session whose document names a journal J in some `sce:takes` is handed an entry of J only while its configuration
holds a state whose `sce:takes` names J, or a descendant of one. While it does not, the reader holds the entry: it
stays unread for that key, and by ADR 0114 D4's rule no later entry of the key is handed before it. At the macrostep
boundary where the configuration takes J again, the pool hands it. A document that names J in no `sce:takes` takes
every entry of J as today, so no follower that exists changes.

- **Why the reader and not the document holds it.** An external event that enables no transition is discarded, and
  the position would then pass the entry. A document that queued what came meanwhile in a list would write a queue by
  hand, bounded and able to overflow; the reader already holds the journal in order, with no bound but the journal's.
- **What is refused where the document is read** (`mesh/codegen-journal-mismatch`, which names the journals a
  follower's document must agree with): a `sce:takes` of a journal the machine does not follow, and a call made for
  an entry of J (D6) in a state that can be active together with a state that takes J.
- **Liveness is the document's.** A follower whose configuration never takes J again takes no entry of J again; its
  reader's mark stays, and the metric of entries held names it. That a document returns to a taking state is a
  property its model checks (`CaughtUp` of ADR 0114 D7, under the document's fairness).

### D6. A call made for a fact carries a key drawn from the fact's position: the outbox

**Declared by the call.** `<invoke type="sce:seam" id="create" sce:operation="tracker.create" sce:for="orders">`
is a call made for the entry of journal `orders` the session took last, its position for `orders`. It is refused,
as `validation/seam-call`, unless the operation waits (D1), the machine follows `orders`, and no state that takes
`orders` can be active together with the invoking state (D5), so the position cannot move while the call runs. A
start when the session has taken no entry of `orders` raises `error.execution` and starts nothing.

**Its identity is the fact's.** The identity handed to the host is the deterministic CBOR array

    ["fact", store identity, position, follower machine, seam name, operation name]

in place of ADR 0150 D6's `[session id, incarnation, invoke id, start]`, and the key is derived from it as D6 there
derives one: the base64url, without padding, of the HMAC-SHA-256 under the key ring's idempotency key. The two arrays
differ in length and the first member of this one is a text, so no identity of one form is one of the other. Each
member is there for a reason:

| Member | Without it |
|---|---|
| the store's identity (ADR 0182 D1) | a store made anew gives position 1 again, and a new fact is answered with an old fact's result |
| the position | it is the fact; positions are one sequence of the journal and none is given twice (ADR 0114 D3) |
| the follower's machine | two machines that carry one fact out (to two places, or as two kinds of item) would be one operation |
| the seam's name and the operation's | two operations made for one fact (create an item, then post to it) would be one |

No incarnation, no session key and no start: a fact outlives the incarnation of the session that carries it, and a
session made again (a lease taken over, a session restored from an older checkpoint) must send the key the first one
sent. The seam's version is not in it either: a seam revised between two attempts makes the same call.

**One call per fact and operation.** A second call of one operation for one fact is its retry, not another call. A
document that needs several items for one fact says a fact for each and carries those out.

**The request is kept until the fact's call is answered.** ADR 0150 D6 keeps a request under its identity until the
invocation ends. Under a fact's identity it is kept until a start completes with an answer: any outcome but a
transient one (the host's retries spent on `network`, `408`, `429`, `502`, `503`, `504`, and `409` for a keyed
request) and `outcome_unknown`. Until then every start under the identity, a restore's or the document's next, sends
the kept bytes, so "retried until answered" is the document's loop of starts with its own wait between them, under one
key and with one body. The kept request is dropped by the write that takes a later entry of the journal (the follower
has left the fact) or removes the session. ADR 0150 D6's window holds as it is: a start later than
`idempotency_window_ms` after the kept request's time completes `outcome_unknown` and sends nothing, and the document
decides what that leads to (D8).

**The answer is said back as a fact.** The transition that takes the completion says the answer with
`<send type="sce:journal">` into the follower's own journal (ADR 0114 D1), for example the outside key of the item the
call made. That transition leaves the state that holds the call for one that takes `orders`, so the write that keeps
its checkpoint records the answer, ends the call, and lets the reader hand the next fact. The follower's **delivered
mark**, the last position of `orders` whose call is answered, advances only in the write that records the answer.

**A worked document.** The deployment of a consumer of this record, abbreviated (the imports of the outcome
enumerations and the seam's world are left out):

    topology:
      store:
        machines:
          orders:        { source: orders.scxml, sessions: { key_from: data.order }, journal: true }
          order_out:     { source: order_out.scxml, sessions: { key_from: data.order },
                           follows: [orders], journal: true }
          tracker_watch: { source: tracker_watch.scxml, sessions: { key_from: none } }
          board:         { source: board.scxml, sessions: { key_from: none },
                           follows: [orders, order_out, items] }
    streams:
      items: { schemas: [schemas/item_changed.scxml], pull: tracker_watch }

`order_out.scxml`, which carries each placed order out as a tracker item:

    <state id="ready" sce:takes="orders">
      <transition event="order.placed" target="carrying">
        <assign location="title" expr="_event.data.title"/>
      </transition>
    </state>
    <state id="carrying">
      <invoke type="sce:seam" id="create" sce:operation="tracker.create" sce:for="orders">
        <param name="title" expr="title"/>
      </invoke>
      <transition event="done.invoke.create" cond="_event.data.outcome === created.created" target="ready">
        <send type="sce:journal" event="item.created">
          <param name="order" expr="order"/>
          <param name="item" expr="_event.data.item"/>
        </send>
      </transition>
      <transition event="done.invoke.create" cond="_event.data.outcome === created.unavailable" target="waiting"/>
      <transition event="done.invoke.create" target="ready">
        <send type="sce:journal" event="item.not_created">
          <param name="order" expr="order"/>
          <param name="outcome" expr="_event.data.outcome"/>
        </send>
      </transition>
    </state>
    <state id="waiting">
      <onentry><send event="again" delay="30s"/></onentry>
      <transition event="again" target="carrying"/>
    </state>

`tracker_watch.scxml`, which pulls the tracker's changes into `items`:

    <state id="resting">
      <onentry><send event="tick" delay="30s"/></onentry>
      <transition event="tick" target="pulling"/>
    </state>
    <state id="pulling">
      <invoke type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="items"/>
      <transition event="done.invoke.pull" cond="_event.data.more" target="pulling"/>
      <transition event="done.invoke.pull" cond="_event.data.outcome === pulled.cursor_expired" target="pulling"/>
      <transition event="done.invoke.pull" target="resting"/>
    </state>

The seam `tracker` is the consumer's: its document declares `changes` (`waits`, `pull`) and `create` (`waits`,
answering `created` and the item's key), and its body lifts the tracker's answers with a codec and calls the exchange
of ADR 0150 D3 as a world call, handing it the call's identity (D1). Nothing else is written outside documents.

What a crash at each step leaves, for one order placed:

| The process stops | What is durable | What the restore does | Applied at the tracker, in the end |
|---|---|---|---|
| before the write of `orders` commits | nothing | the client's request is answered again (ADR 0107 D4) | once, when it is placed |
| after it, before `order_out` takes the fact | the fact | the reader hands it from its mark (ADR 0114 D4) | once |
| after the write of `order_out` that took it | its position, the call running | the call is started again under the fact's identity | once |
| after the host kept the request, before it was sent | the kept request | the kept bytes are sent under the key | once |
| after the tracker applied it, before its answer came | the kept request | the kept bytes are sent under the key; the tracker answers from its record | once |
| after the answer came, before the write of `order_out` | the kept request | as the row above | once |
| after the write of `order_out` that said `item.created` | the answer; the call ended | the reader hands the next fact | once |
| at any of these, restored past the tracker's window | the kept request and its time | the start completes `outcome_unknown` and sends nothing | once or not at all: D8 |

### D7. What holds, stated once

- **Pulled**: every change of the source at or below the kept cursor is an entry of the stream (no miss), and no
  (origin, version) is two entries (no repeat), whatever the step at which a process stops and whichever process holds
  the session's lease.
- **Carried out**: a follower that takes a fact in a configuration that calls for it calls under one key, the tracker
  applies the call's effect at most once while it keeps the key for the window the deployment states (ADR 0150 D6),
  and at least once under fairness of the network and of the document's retries; the answer is said once in the
  follower's journal; and the delivered mark passes no fact whose call is unanswered.
- **What it rests on**, each a premise the judge lists (ADR 0238 D3): the source's cursor is its horizon (D2); the
  tracker keeps a key for `idempotency_window_ms` and answers a repeat from its record; the seam's body keeps its
  contract (ADR 0170 D4).

### D8. The echo is the document's to compare

A change the deployment's own call made comes back through the pull: the item `order_out` created is a change of the
tracker as any other. SCE does not drop it, for three reasons. It is the acceptance ADR 0114 D6 tells a document to
wait for ("waits for the observed entry that says the system accepted it"), so dropping it would remove the one fact
that says the call took effect. The observed stream is the other system's record and stays whole; a stream that left
out what equals something of this deployment would make the other system's history depend on this deployment's. And
whether the change equals what was sent is the domain's question (the tracker sets fields of its own, normalizes
text, numbers the item), which the end that holds both values decides.

So the read model (ADR 0151 D9), here `board`, follows the deployment's facts, the answers said back and the observed
stream; it matches an observed entry to the item it created by the outside key `order_out` said back, and where the
change equals what it holds it changes nothing. Two rules of the document keep the two directions from feeding each
other: a follower carries out facts its deployment decided, never an observed change it took in as it is; and a fact
said because an observed value differs from the deployment's is the document's rule of conflict, which this record
does not decide. A call that ended `outcome_unknown` is reconciled the same way: a call whose request carries a value
the tracker keeps on the item (the fact's origin, for example) is found in the pull or not, and the document says
which.

### D9. The protocol is a model before it is code

`docs/formal/OutsideStore.tla`, checked by `scripts/formal/check.sh` beside `EventJournal.tla`, whose store, fence and
horizon it takes as they are. It holds: a source whose items change, each change with a version and a place in the
source's order, some made visible out of that order within a settling time; an outside server that applies a request
under a key once and answers a repeat from its record while the key is within its window; the deployment's store with
its journal, its sessions' checkpoints and their fences; an observing session that pulls; a deciding session that
says facts; a follower that takes them, calls and says the answer; two processes that take over each other's
sessions; and a crash between every two of the steps above, including after the server applied a request and before
its answer arrived. It states what it takes as given (the premises of D7).

It checks, as invariants: `PulledOnce` (no (origin, version) is two entries of the stream), `NoChangeMissed` (every
change at or below the kept cursor is an entry), `AppliedOnce` (the server applies each key at most once while it is
within its window), `SameBytes` (every request sent under one key has one body), `AnsweredOnce` (each fact's answer is
said once), `NonePassed` (the delivered mark passes no fact whose call is unanswered); and under fairness,
`EveryChangeObserved` (each item's last version is in the end an entry) and `EveryFactAnswered`. Each part is shown to
be needed by a configuration that takes it out:

| Taken out | What TLC is to find |
|---|---|
| the cursor in the write that appends (a write of its own, before the entries) | a change missed after a crash between the two |
| the version in the identity (one entry per origin id) | a second change of an item never observed |
| the identity altogether (every change appended) | a change appended twice after an overlap or a restart |
| the source's horizon (`next` at the newest change read) | a change made visible late below the cursor, never observed |
| the readiness (D5) | a fact passed and never carried out |
| the key drawn from the fact (ADR 0150 D6's start instead) | a fact applied twice after the document's retry |
| the incarnation left in the key | a fact applied twice after a session is made again |
| the request kept until answered (dropped at a transient end) | two bodies under one key |
| the answer said in the write that ends the call | an answer lost, or said twice |

The bounds of the first configurations: two items of two versions each, one fact, one settling step, two processes
and a crash at every step; the acceptance of this record reads the states each configuration checked and that none
found a violation. The store's identity in the key is argued and not modelled: the model holds one store, which never
gives a position twice.

### D10. Lanes, and the codes

- **Rust first, and alone.** `sce-build` reads `waits`, `pull`, `sce:observes`, `sce:for`, `sce:takes` and
  `streams.<name>.pull`, and generates the writer, the start site of a waiting call and the readiness a pool asks of a
  configuration; `sce-rust-runtime` keeps a waiting call as a running invocation and hands its identity to the host;
  `sce-rust-mesh` hands entries by readiness, carries `Write::observed` and keeps the cursors in the checkpoint;
  `sce-rust-session-store` keeps the version and its bound; `sce-rust-host-features` runs a waiting call and serves
  the identity to the exchange.
- **Every other lane refuses by name**, as the journal already is (ADR 0114, Scope): C11 and C++, which call seams,
  refuse `waits`, `pull`, `sce:observes` and `sce:for` with `generate/unsupported-feature`; Kotlin, Swift, Go, Python
  and the Interpreter refuse the seam import as they do today.
- **No new diagnostic code.** The refusals are cases of `validation/seam-call` (a `sce:for` or `sce:observes` on a
  call that may not carry it, a `<param name="cursor">`), `mesh/codegen-journal-mismatch` (D5's two cases) and
  `mesh/deploy-invalid-journal` (a `pull:` that names no machine, a page whose union is not the stream's, a pulled
  stream whose schema marks no valid time), each a row of the acceptance appendix in the step that lands it.

## ADR 0150's position

Accepted (2026-11-28). Of its order of work only step 1, the record, has landed. A search of the tree on 2026-12-21
finds no `sce-host-http-exchange` and no `http_exchange_request`, no `outcome_unknown`, no named HTTP bound
(`http_url`, `http_response_body`, `http_stream_body`), no `idempotency_window_ms` and no `Idempotency-Key`, no
source of `backends/rust/host-features/src` that reads `restarted`, no incarnation in the identity a host is handed, no
blob operation, and none of the tests its steps name (`a_lost_response_does_not_write_twice`,
`a_build_moves_the_http_bounds_and_the_host_judges_by_them`, `no_saved_state_log_or_snapshot_holds_a_credential`,
`a_response_larger_than_a_record_streams_to_a_blob_within_its_bound`,
`a_form_is_sent_as_rfc_7578_multipart_with_its_blob_streamed`).

A work tracker's seam body calls the exchange of D3 as its world, so this record depends on:

- **step 3**, the incarnation: the identity of a waiting call that is not made for a fact (a pull);
- **step 4**, the named bounds: a page of a tracker's changes and a request's body are read at bounds a build moves;
- **step 5**, D3 with text bodies and D6: the exchange, its retry, the kept request and the key, which D6 here amends
  for a call made for a fact;
- **step 6**, D5: the tracker's credential, which no document holds.

Step 2 (the restart rule of `sce-host-http-fetch`) comes before them in ADR 0150's order and is needed by none of this
record's parts; steps 7 and 8 (blobs and forms) are needed only by a tracker whose items carry files, which this
record does not ask for. Steps 2 to 5 below do not wait on ADR 0150; step 6 waits on its step 5, and step 7 on its
steps 3 to 6.

## Not in scope

- A rule of conflict between changes made on both sides at once: the document's (D8).
- More than one call in flight for one journal in one session. Order between the facts of one session is the
  journal's, and an outside item updated before it is created is the failure it prevents; a deployment gets
  parallelism from `key_from`, one session per key.
- A pushed adapter generated by SCE (a webhook's receiver): an adapter that calls `observe` stays the application's,
  and D3 lets it run beside a pull.
- Deletions a source does not state as changes (D2), retention and erasure of observed entries (ADR 0114 D8), and a
  journal several stores share (ADR 0114, "Not in scope").
- Every lane but Rust (D10), and the files a tracker's items may carry (ADR 0150 steps 7 and 8).

## Consequences

- A deployment kept in step with an outside store is written as documents and one thin seam: the cursor, the identity
  of a change, the key, the kept request, the readiness and the writes that tie them are SCE's, and a crash at any step
  neither loses nor repeats a change, nor applies a call's effect twice within the outside system's window.
- An observed entry holds from when its source says it changed, so a read as of a valid time over a pulled stream
  answers the source's history, and the position still answers this store's.
- A follower that calls out is held on its fact by the reader, not by a queue in its document. A follower that
  declares no `sce:takes` is handed entries as today.
- The store's identity of an observed entry gains a column and a layout; an observation of today is one of the empty
  version, and nothing it answers changes.
- A follower renamed is another deliverer, whose keys are new: a deployment that renames one sends again what it
  carries out, and its runbook says so.
- A waiting seam call is held in the saved state and restarted, and the model reads its completion as arriving after
  any external event.

## Alternatives rejected

- **The application's adapter calls `observe` and keeps its cursor (ADR 0114 D6 as it is).** The cursor and the
  entries are two writes, and the first row of D9's table finds the miss; and it is code an application writes by
  hand for every source.
- **The cursor as a document variable.** A document that assigns it from the wrong value misses changes or repeats a
  page; a source connector never writes its offset, the framework does.
- **The page through the machine's data**, a `<foreach>` of a send into the stream. The page would be bounded by the
  machine's record and the document could leave out or alter a change; the writer of D2 gives the store what the seam
  answered.
- **The identity by origin id alone, or by content alone.** The first keeps one change of each item; the second
  merges an item that changed back with its earlier state. A version, or a digest that holds the time of change, does
  neither.
- **The store ordering versions, refusing an older one.** The version is the source's and opaque; its order is not the
  store's to know, and the valid time orders the stream for a reader that needs it.
- **SCE dropping an echo.** D8.
- **ADR 0150 D6's key for a call made for a fact.** A retry by a new start is a new key, and a session made again is a
  new incarnation; both apply a fact twice.
- **A key drawn at random and kept in the fact.** The fact would carry its delivery's plumbing, and every machine that
  says a fact would have to; its position already names it once.
- **The platform calling out with no document.** What to send and what a failure leads to are decisions, and a
  decision is a document's (ADR 0156 D1).
- **A queue of facts in the follower's document.** A bounded list written by hand, which can overflow, beside a
  journal that already holds the facts in order.
- **Moving ADR 0114 D4's position only at the answer, the entry held in the inbox until then.** The document must take
  the fact to compute its request, so the fact is taken; D5 keeps the order with the one position D4 already keeps.
- **A synchronous call for the network.** It holds the engine's thread for the network's time, and a saved state never
  holds it; ADR 0170's item 6 already puts such a wait out of a synchronous seam.
- **A distributed transaction with the outside system.** No work tracker offers one over HTTP, and the outbox with a
  key is the structure that needs none.

## Order of work

Each step lands with a test that fails without it, and says the day it landed.

1. (2026-12-22) **This record and its model** (D9): `docs/formal/OutsideStore.tla`, its configurations and one configuration for
   each row of D9's table, checked before any code. Test: the formal manifest's entry, which the formal gate runs;
   each row's configuration fails with the violation the table names.
2. (2026-12-22) **The store (D3, and `Write::observed` with its cursor).** Tests, in the journal kit every store runs:
   `an_observed_change_is_kept_once_per_origin_and_version` (a second version of one origin is a second entry, a
   repeat of a version is answered its position, an observation without a version keeps today's rule, a version past
   its bound is refused); `observations_are_appended_by_the_write_that_keeps_the_checkpoint` (a write refused by its
   fence appends none and keeps no cursor; a crash at every write leaves both or neither).
3. (2026-12-22) **A seam operation that waits (D1).** Test: `a_seam_call_that_waits_is_started_again_after_a_restore` (a scripted
   world that holds its answer; the session saved while the call runs and restored; the world sees a second start
   under the same identity; the completion is taken once; a completion after a cancel is dropped).
4. (2026-12-22) **The pull (D2, D4)**: the grammar, `streams.<name>.pull`, the writer, the cursor in the checkpoint, the library
   records `pulled` and `pull_outcome`, the refusals and their appendix rows. Tests:
   `a_pulled_page_is_appended_with_its_cursor_in_one_write` (in the server suite under `tests/server`: a scripted
   source whose changes become visible out of the order of their times, the process killed at every write, and at the
   end every change at or below the cursor is one entry and none is two);
   `a_cursor_the_source_no_longer_serves_reads_the_whole_state_again`;
   `a_pulled_entry_holds_from_the_sources_time_of_change`;
   `a_pulled_stream_whose_schema_marks_no_valid_time_is_refused`.
5. (2026-12-22) **The readiness of a follower (D5).** Tests: `a_follower_is_handed_an_entry_only_where_its_configuration_takes_it`
   (two facts; the document leaves its taking state on the first; the second is not discarded, the position does not
   pass it, and it is handed when the document returns); the two refusals of D5.
6. (2026-12-24) **The fact's key (D6)**, on ADR 0150's step 5. Test: `a_fact_is_carried_out_once_under_its_positions_key` (a
   scripted server that keeps keys and counts its writes; the host's retries spent, and the document's next start
   sends the same key and body; the process killed after the server applied and before its answer, and restored; a
   session made again sends the same key; a start past the window completes `outcome_unknown` with nothing sent; one
   write at the server and one answer in the follower's journal in each case).
7. (2026-12-27) **The worked deployment of D6**, under `tests/server`: the four machines, a seam `tracker` with `changes` and
   `create` and its body over ADR 0150's exchange, against a scripted HTTP server; on ADR 0150's steps 3 to 6. Test:
   `an_outside_store_is_kept_in_step_both_ways` (processes killed at random points; at the end the server holds one
   item per order, the stream holds each change once, and the read model equals the server's state).
8. (2026-12-25) **The documents named in "Amends"**, each with its "Amended by: ADR 0243" line, and the "Not built" bullet of
   `docs/SCE_SERVER_DEPLOY.md` replaced; held by the test of `sce-build`'s `forge::journal::documents`, extended to
   this record's list.

## Decided while building

What building the order of work decided that the decisions above leave open, each with its reason, by step.

**Step 1, the model** (`docs/formal/OutsideStore.tla`, declared in `docs/formal/models.json` and judged by the gate
`formal-models`, its modules read by SANY in `formal-parse`):

1. **The two directions are two holding configurations of one module**, `OutsideStore.cfg` (two items of two versions
   each, no fact) and `OutsideStore_carry.cfg` (two facts, no item), each with two processes and a stop, and
   `OutsideStore_live.cfg` checks both together under `LiveSpec`. The directions share the store, the leases and the
   stops and nothing else, so their product adds states and no behaviour either one lacks; two facts rather than one
   are what lets the run without the readiness find a fact passed.
2. **Each row of D9's table is a part**, a constant `TRUE` in the protocol whose run with it `FALSE` names the
   violation: `CursorInWrite`, `Version`, `Identity`, `SourceHorizon`, `Readiness`, `FactKey`,
   `KeyOutlivesSession` (the incarnation left out of the fact's key), `KeptUntilAnswered` and `AnswerInWrite`. A run
   that takes one out is the smallest that shows it.
3. **`AppliedOnce` counts by fact**, the server applying a key once and the model holding its keys for the whole run:
   the window of ADR 0150 D6 is a premise (D7), and a start past it is not modelled. The settling time of a source is the
   fairness of `Show`, which makes each change visible in the end; safety needs no bound on it.
4. **A process that takes a lease loads the session again**, so a page it read or a call it ran under an earlier lease
   is gone from it, while the runner of a process that lost the lease still sends what it held: the server meets it
   under the same key and the same body.

**Step 2, the store** (`sce-rust-session-store`, the sealing store of `sce-rust-crypto` and the committer of
`sce-rust-mesh`; held by the journal kit's `an_observed_change_is_kept_once_per_origin_and_version` and
`observations_are_appended_by_the_write_that_keeps_the_checkpoint`, which every store runs):

1. **A write's observations are `Write::observed`**, a list of `Observed` (stream, origin id, version, fact) beside
   `Write::journal`, answered one `Observation` each in `Written::observed`. They take their positions before the
   write's facts, in the order given, so what a session says after a pull follows what it read. The cursor is in the
   state the write keeps; the store knows nothing of it, which is what keeps one write the unit of durability.
2. **An observation of a write is judged as `JournalStore::observe` judges one**, and one that `observe` would refuse
   refuses the whole write, its state with it. A write whose facts are appended under the name of a stream it
   observes is refused as one appending to an observed stream is (`ObservedStream`). Two observations of one
   identity in one write keep one entry, the second answered as a repeat of the first. No refusal is new: each is a
   `Failure` of the store, as before.
3. **The version is bounded by `VERSION_BYTES`** (128, the default of `journal_version`), refused past it with
   `VersionPastBound` beside `OriginPastBound`, and the empty version is no version: the entries of an earlier file
   and an observation given none keep one entry per (stream, origin id) among themselves, as before.
4. **SQLite keeps it from layout 18**: a column `version BLOB NOT NULL DEFAULT X''` of `journal_entries` and the unique
   index `journal_by_origin` on (name, origin, version), so an entry of layout 17 is of no version and a file brought
   up keeps answering its repeats.
5. **The sealing store gives the wrapped store the keyed digest of a version** (32 bytes, the empty version left
   empty) and seals the version itself in the record, a tenth payload item written where it is not empty; an entry
   whose record's version does not digest to the wrapped store's is refused when it is opened. The bounds are judged
   before the digests are made, since a digest is within them whatever it digests.
6. **The committer holds an observation's bytes**, as it holds a fact's, and refuses one whose bytes are made at its
   position.

**Step 3, a seam operation that waits** (`sce-build`'s seam reader, the Rust seam unit and the Rust machine;
`sce-rust-runtime`'s `seam_call`, the threads of `sce-rust-host-features`; held by
`a_seam_call_that_waits_is_started_again_after_a_restore` in `sce-rust-tests`, over
`backends/rust/seam-conformance/documents/asker.scxml`, `lookup.scxml` and `relay.scxml`):

1. **The handle of a call is the world's `call`.** A seam of an operation that waits holds a handle `call` before any it
   declares, so a world call takes it as `handle:call` and the name is refused for a handle, a field or a call of the
   world. The world makes it, `fn call(&mut self, identity: &[u8]) -> Self::Call`, and the body of the operation is
   handed it as its first argument after the world; the body cannot read the identity, only move the handle.
2. **The identity is `[session id, incarnation, invoke id, start]`**, the CBOR array `seam_call_identity` writes, the
   same for a start and its start again after a restore, and never the token. It is the identity ADR 0150 D6 gives every
   host-run invocation, byte for byte the array a host tags one by (`sce_rust_crypto::credential::identity_array`),
   which `a_call_is_named_as_the_host_names_an_operation` in `sce-rust-host-features` holds; a session restored from a
   saved state of no incarnation is named by the array without the member. The step landed before ADR 0150's step 3 gave
   a session its incarnation, and took it when that landed, with no change of the saved state.
3. **The checks of a call are split where the call crosses threads.** The preconditions that read only the
   parameters are a free function of the seam's unit, `admit_<operation>`, which the start site asks before it hands
   the call over (a breach is `error.seam.contract` and nothing is started) and the checked caller asks again before
   the body runs. The checked caller of an operation that waits does not time the call: `within` is the deadline
   the engine arms on its clock, and a call past it ends with `error.seam.timeout` whose `took_us` is the bound,
   the engine having stopped waiting there.
4. **The host is handed once, and serves the calls of the whole tree.** A machine that makes a call that waits holds
   the host it is handed as a `SharedHost` (an `Arc<Mutex<_>>`): its acts reach the host through `held()`, and
   `StatePolicy::seam_calls` serves its calls with its generated `<machine>_seam_call_bodies` table over that same
   value, so no second value of the seams can drift from the one the machine acts on; its `<Machine>Seams` asks
   `Send`. The host gives the root one `SeamCallRunner`, `Engine::serve_seam_calls(runner)`, which the tree's
   invokers keep: each session that makes such a call (the root, a child it starts, a child a restore resumed before
   the runner was given) registers an invoker of its own over its own host, which hands the runner each `SeamCall`
   (its session, its identity, `restarted`, its token) and each cancel as a `SeamCallCancel` naming the session, since
   the sessions of a tree number their starts each on its own. A call's completion or breach enters through the root's
   inbox, posted to the session that made it, and the engine's token check drops one that arrives after a cancel or a
   deadline. A restore starts a waiting call again, `restarted` set, where a request SCE sends is told it was
   interrupted. A body holds the host for the time it runs, so an act of the machine that comes then waits for it: the
   price of one value, which a host whose world blocks pays where the machine acts while a call runs.
5. **What a restart cannot repeat is refused.** A parameter the start site hands the operation in its own type is no
   field of the request a saved state holds, so an operation that waits takes none (`validation/seam-call`); an action
   ends where it starts, so it calls no operation that waits (`validation/seam-call`); a seam above another calls the
   seam below on its own thread, so a seam below has no operation that waits (`validation/attribute-rule-violated` on
   the import). C11 and C++ refuse a call of one (`generate/unsupported-feature`), and the C11 interface and harness
   of a seam of one are not written.
6. **The model holds a completion apart from its start.** Appendix D gains the completions held, `awaited`, each the
   events of one outcome with the state that made the call. A call of an operation that waits is made by `Call` and
   answers its outcome (the result, the breach of a postcondition it checks, the timeout) into `awaited` rather than
   onto the external queue; `Complete`, a step of the environment under the new part `CallsComplete`, puts one held
   completion on the external queue at any moment of the loop, before or after any other event from outside, and
   `LiveSpec` owes it the fairness `Due` and `Call` are owed. A precondition the call checks is still answered at
   the start, as the start site refuses before it hands the call over (item 3). A step that exits the state that made a
   call drops its completion (`NotCancelled`), as the runtime's cancel does. The flat module holds a place for each
   call of the document that waits (`WaitingCalls`), the most held at once, since an exit drops a call's completion
   before its state is entered and calls again, and writes `NotCancelled` out to those places, as it writes every
   fold. Two premises: the seam's state moves at the start, which is exact for a seam no other call reaches between
   the start and the completion, and a restore is not modelled, since the model holds no saved state and the start
   again under the same identity is the runtime's (item 2). `docs/formal/Waiter.tla`, of
   `sce-build/tests/fixtures/formal_seam_call/waiter.scxml`, passes with the part, and without it TLC finds a session
   that waits forever (`Waiter_live_without_completion.cfg`). The compositions (properties, children, the
   self-composed module) refuse a chart that calls a seam as before; the trace modules take `Complete` as a step no
   run records.
7. **The reference host's runner is threads of its own.** `sce_rust_host_features::SeamCallThreads` runs the calls on
   a fixed number of threads, each one call at a time in the order the engines handed them; a call cancelled before a
   thread begins it is never run, and one already running runs out, its answer refused by the engine. D1 names a task
   of the host's executor; the reference host keeps none, and a host that does implements `SeamCallRunner` over it.
   `the_reference_hosts_threads_start_a_call_again_after_a_restore` saves a machine while its body waits on the world
   and restores it, and the threads start the call again under the identity it had;
   `a_call_cancelled_before_a_thread_begins_it_is_never_run` holds the cancel to the one session it names.
8. **A pooled session stays in memory while its call runs.** The runner answers the engine that started the call and no
   other, so a pool that let an idle session go would leave the answer to a machine that is gone, and the call to a
   restore that only its deadline, or another input of the key, brings. So a session of a tree with such a call
   running (`EngineState::runs_seam_calls`, counted by the marks its starts hold) is not idle, however long the call
   runs, and `sessions.max_live` does not put it out either; a stop saves it with the call running, which the next
   process starts again. `a_session_stays_in_memory_while_its_call_runs` in `sce-rust-tests` holds it.
   **Amended 2026-12-27:** the next process starts it again at its first look at what is due. The store kept the call's
   deadline as the session's due, or nothing for an operation without `within`, so a session whose process was killed
   or stopped during its call, and of which nobody asked anything, stood still until then, or for good: the one session
   that pulls a source is such a session. A checkpoint that holds a running call of a seam is now due at once
   (`Checkpoint::earliest_due`, `SavedState::runs_seam_calls`), as one that holds an envelope it has not released is;
   `a_call_its_process_left_running_is_made_again_by_the_next_process` holds it, beside the test above.

**Step 4, the pull** (`sce-build`'s seam reader, the call's judge and the Rust unit and machine; `sce-rust-runtime`'s
`seam_call` and engine; `sce-rust-mesh`'s checkpoint and pool; held by
`a_pulled_page_is_held_to_the_outcome_of_its_call` and `a_pulled_page_is_taken_in_with_the_cursor_past_it` in
`sce-rust-tests`, over `backends/rust/seam-conformance/documents/tracker.scxml` and `watcher.scxml`, the cases of
`a_statechart_calls_a_seam` in `sce-build` that name a pull, the module `pulling` of the pool's tests, and the
server suite's `a_pulled_page_is_appended_with_its_cursor_in_one_write`,
`a_cursor_the_source_no_longer_serves_reads_the_whole_state_again` and
`a_pulled_entry_holds_from_the_sources_time_of_change`):

1. **An operation pulls with `pull="true"` and names its page with `page="<alias> ..."`**, each alias an event schema
   the seam imports, a change of the page being one of their records. It waits, answers the library's `pulled`
   (`sce:std/journal/pulled.scxml`, its outcome `pull_outcome`) and takes the cursor, `bytes[journal_cursor]`,
   first. The Rust unit lends its body a page, `<Seam><Operation>Page`, of entries `<Seam><Operation>Entry` (the
   origin id, the version the source stated, empty for none, and the change, `<Seam><Operation>Change`, one variant
   for each alias), and the checked caller holds what the body wrote to the record it answered, each rule a clause
   of the contract: `ensures the page is empty unless the outcome is pulled`, `ensures the page holds result.changes
   changes` and `ensures result.next is empty unless the outcome is pulled`.
2. **A call of an operation that pulls names its stream with `sce:observes="<stream>"`**, and the attribute is refused
   on the call of an operation that does not pull, empty, or missing on one that does (`validation/seam-call`). No
   `<param>` gives the cursor: the start site puts the cursor the session keeps for the stream in the request as the
   operation's first field, so a start again after a restore reads the cursor of the start it repeats, which the same
   checkpoint keeps. A statechart that calls one imports `pull_outcome`, as a call carries any enumeration of the
   record it answers.
3. **The page travels with the completion.** The machine's body of the call turns each change into the entry of the
   observed stream its record makes (the record's deterministic CBOR, the schema's name and revision, the field the
   schema marks `sce:valid-time="from"`), each record a type the machine derives of the alias's schema
   (`SeamPageOf...`), and the completion carries them, `SeamCallOutcome::Pulled`, through the inbox and the token
   check, so the page of a completion the engine refuses (after a cancel or a deadline) is dropped with it. A change
   whose record cannot be written is a breach of the clause `ensures each change of the page is a record an entry of
   the observed stream holds`, and nothing of the page is taken in.
4. **The engine keeps what a completion took in until the host takes it**: the changes, `take_observed`, and the
   cursor of each stream, moved to `next` after `pulled`, to empty after `cursor_expired` and left where it was
   after any other outcome, `cursors`, which the host gives back to a restored machine, `restore_cursors`. The
   saved state holds no cursor: the checkpoint keeps it beside the state (item 5), as it keeps a followed journal's
   position.
5. **The checkpoint's member `pulled`** keeps the cursor of each stream, by its name, as lowercase hexadecimal, and is
   written only for a session a page moved. The pool's write of a checkpoint, and the removal of a finished session,
   appends the changes taken in since the last durable write as `Write::observed`, before the write's facts, and
   lets them go only when the write lands: a write the store refused keeps them for the next, as it keeps facts.
6. **A pulled change with no stated version takes the SHA-256 of its record's deterministic CBOR as its version**, which
   the pool gives the store. So a re-pull of an unchanged record is a repeat of its entry, and a changed one a new
   entry of its origin. Step 2's rule for an empty version, one entry per origin, stays for a caller of
   `JournalStore::observe` and is never reached from a pull. The digest is 32 bytes, within `VERSION_BYTES`.
7. **The pool collects the pulls of the session's root.** A machine's take of its changes and cursors is the root
   engine's, as its take of its facts is; a child session that pulls keeps what it took in to itself.
8. **`streams.<name>.pull` names the one machine whose sessions pull into the stream**, and the deployment refuses a
   name that is no machine of it, or a machine that declares no `sessions:`, since a page is appended by the write of
   a keyed session's checkpoint (`mesh/deploy-invalid-journal`). What needs the documents is judged where the
   machine is generated with its deployment, as `mesh/codegen-journal-mismatch` placed on the call: a call whose
   stream's `pull:` is not that machine, a record of the page that is no schema of the stream, a schema of the
   stream no record of the page is (the pull is the stream's one writer), and a record whose schema marks no field
   `sce:valid-time="from"` (D4). Held by `a_session_pulls_into_an_observed_stream` in `sce-build`.
9. **The server suite pulls with a machine written by hand** (`tests/server/src/pulling.rs`), in the shape a
   generated one has to the pool, as its ledger is, from a scripted source of its own process: the pool's write is
   what the scenarios judge, and the generated machine's take of a page is judged by `sce-rust-tests`. The source
   shows its changes out of the order of their times and states no version for every third, and the one that
   compacts its log does so after a count of pulls; that one is run in a life that is never killed, since a source
   does not take its compaction back and a source of the process would.
10. **The run that takes a page in is saved, though the pool handed it nothing.** A completion reaches the machine
   through its engine's inbox, on the runner's thread, and not through the pool, so the pool is told a run took
   something in by the machine: `ServedMachine` reads how many inputs its tree took from their inboxes
   (`EngineState::inputs_taken`) before and after it drives the engine, and a run that took one is saved as one that
   was handed a call is. The host runs the key when the inbox's waker (`EngineInbox::wake_with`) names it. Without it
   the state, the page and the cursor of a pull waited in memory for a later input, and D2's write was not made. The
   server suite's machine pulls in the run that takes the request (item 9), so it never met this;
   `the_run_that_takes_a_calls_answer_in_is_saved_with_the_page_it_took` in `sce-rust-tests` holds it over the
   generated `watcher` in a pool.

**Step 5, the readiness of a follower** (`sce:takes`, read on `<state>`, `<parallel>` and `<final>`; tests
`a_follower_is_handed_an_entry_only_where_its_configuration_takes_it` in `sce-rust-mesh`,
`a_configuration_takes_a_journal_while_it_holds_a_state_that_names_it` in `sce-rust-tests`, and in `sce-build`
`a_state_that_takes_a_followed_journal_is_listed_under_it`,
`a_state_that_takes_a_journal_its_machine_does_not_follow_is_refused` and
`a_blank_takes_is_refused_where_it_is_written`):

1. **The entry waits in the session's inbox, and the reader keeps it open.** The pool's reader already hands each
   entry to the session of its key in order and keeps it open until the session's checkpoint takes it in (ADR 0114,
   D4), so an entry handed and not taken is one the reader holds: its mark stays below it, and no later entry of the
   journal reaches the session first, since an entry of a journal the configuration does not take holds every later
   one of that journal in the inbox. What changed is where the session's run stops: it takes past the waiting entry
   every other input (an envelope, an entry of another journal), so that the macrostep that returns the configuration
   to a taking state can come, and asks the machine after each macrostep (`SessionMachine::takes`, which a generated
   machine answers by `EngineState::takes` from its policy's `TAKES`). What returns it may be no input of the inbox, a
   delayed send that came due or the answer of a call, so a run asks again once it drove the machine and hands the
   entry then (`an_entry_that_waits_is_handed_in_the_run_that_returns_to_its_taking_state`): no later run is owed to the
   key for it. The inbox's bound holds the reader at the key as before (ADR 0116, D5).
2. **A session that holds a waiting entry stays in memory.** A session is dropped from memory only with an empty
   inbox, so one that holds an entry its configuration does not take keeps its place until it takes it, and the
   moment the host is to wake at (`Pool::next_wake_ms`) names no idle moment of it, since one that passed would wake
   the host without end (`a_session_that_holds_an_entry_names_no_idle_moment`); a stopping
   pool does not run for such an entry, and the reader of the next process hands it again from the mark. Saving such
   a session and dropping it would need its checkpoint to say which journals its configuration takes, so that a
   reader could hold the entry without waking it; that is left for when a follower that waits long is measured.
3. **The second refusal of D5 is step 6's.** A call made for an entry (`sce:for`, D6) in a state that can be active
   together with one that takes the journal is refused where the deployment is read for `sce:for` (step 6, item 1).
   Step 5 refuses a `sce:takes` of a journal the machine does not follow, placed on the state, where the machine is
   generated with its deployment (`mesh::topology::check_takes`), and a blank `sce:takes` where it is written.
4. **The table is the generated policy's.** `StatePolicy::TAKES` lists, for each journal some state names, the
   states that name it, in document order, and the engine answers whether its configuration holds one of them. A
   document whose states name no journal states no table, so every follower that exists is generated as before.
5. **The entries held are a gauge**, `sce_pool_held_entries` of the registry `sce-metrics-1`
   (`docs/SCE_SERVER_DEPLOY.md` section 10): each run of a session counts, once it took what it could, the entries
   of followed journals its inbox still holds, and the count is let go of with the inbox when the session leaves
   memory. It carries no label, as no series of the registry carries a machine's name or a key; the reader's mark,
   kept under the machine's name in the store and below the entry that waits, says which follower holds it. Test:
   `an_entry_that_waits_is_handed_again_by_the_next_process`, beside the test of step 5.

**Step 6, the fact's key** (`sce:for`; `sce-build`'s seam call and topology, `sce-rust-runtime`'s `seam_call` and
engine, `sce-rust-mesh`'s pool, `sce-rust-session-store`'s `exchanges` and its layout 22, `sce-rust-crypto`'s
`idempotency` and its sealing store, `sce-rust-host-features`' `exchange`; held by
`a_fact_is_carried_out_once_under_its_positions_key`, `a_session_made_again_sends_the_key_the_first_one_sent`,
`a_fact_past_the_window_is_asked_no_more` and `a_call_made_for_no_entry_taken_is_not_started` in `sce-rust-tests`, over
`backends/rust/seam-conformance/documents/carrier.scxml` and `outside.scxml`):

1. **The refusals stand where what they read is known.** What reads the call alone is `validation/seam-call`: a
   `sce:for` that names nothing, one on an `<invoke>` of another type (as `sce:observes` is refused there), one on an
   operation that does not wait, and one on an operation that pulls. A pull is refused though it waits: its identity
   would make every pull for one entry one operation, and two pulls read two pages. What reads the journals the machine
   follows is `mesh/codegen-journal-mismatch` placed on the call (`mesh::topology::check_carried`): a journal it does
   not follow, and D5's second refusal, a state that takes the journal and can be active together with the calling
   state (`bound_reading::Tree::coexist`, the reading the queue bounds make). A journal no state takes is handed in
   every configuration (D5), the calling one among them, so a call for one is refused too: a follower that carries
   entries out names the states it takes them in.
2. **The pool tells the machine the entry before the run that takes it.** The host names the store, the machine and the
   entries the checkpoint keeps when it loads the session (`EngineState::follow`), and each entry as it hands it
   (`Engine::took_entry`), so a call the entry's own macrostep starts is made for that entry. The engine puts the
   entry in the request of every start of the call, the document's and a restore's alike
   (`HostInvokeRequest::carried`), and `seam_call_identity` writes D6's array from it. No saved state holds it: the
   entry cannot move while the call runs, and the checkpoint keeps it beside the state. A child session is given none,
   since its root follows the journals, so its call made for an entry starts nothing.
3. **The store's identity is the journal's to answer** (`JournalStore::store_identity`), the one `QueueStore::identity`
   answers (ADR 0182, D1), since the follower's pool holds the journal and a position is an entry of its store alone.
4. **One contract keeps the requests of both** (`ExchangeStore` over `OperationIdentity`, an invocation's or a fact's).
   SQLite keeps a fact's in a table of its own, `fact_requests`, from layout 22, by the members of its identity, since
   an invocation's rows are found by the session a removal deletes and a fact's by the entry a write leaves. The
   sealing store seals the request, bound to the whole identity, and keeps the identity in the clear: its members are
   the names the deployment's documents give, a position and the store's own identity.
5. **The write that leaves an entry names it** (`Write::left`). The pool names the entry before the one a session
   takes, of a journal some call of its document is made for (`StatePolicy::CARRIES`), and the last one of each where
   the session ends; the store deletes what the machine's calls for it kept, in that transaction. An entry left while a
   call for it is still in hand, one whose deadline passed, is named by a later write (ADR 0150, its amendment of
   2026-12-27). "Kept until answered" needs no more: until that write every start is the same operation, and an answer
   that was given and not yet written is asked again and answered from the server's record.
6. **The world hands the host the identity it was handed.** `CallIdentity::read` reads the bytes back and
   `ReferenceHost::exchange_for` makes the exchange of ADR 0150 D3 under it, refused, kept, keyed, retried and answered
   as one a document starts. The key is the tag of those very bytes (`idempotency_message`), so the runtime, which
   writes them, and the host agree with no second spelling; `a_call_is_named_as_the_host_names_an_operation` holds an
   invocation's.
7. **A held entry is handed in the run that returns to its taking state.** Every return of a follower that carries its
   entries out one at a time is by an answer or a delayed send, which no input of the inbox is, so step 5's run, which
   asked the inbox only before it drove the machine, left the next entry waiting for a run nothing owed the key (step
   5, item 1).
8. **The model refuses a call made for an entry by name.** Whether it starts is whether the session took an entry, and
   the model holds no position of a journal; read as a call that always starts it would hide the `error.execution` of a
   start that carries nothing out. The protocol itself is `OutsideStore.tla`'s (`FactKey`, `KeyOutlivesSession`,
   `KeptUntilAnswered`, `AnswerInWrite`). A model of the document that holds whether an entry was taken is a later
   formal round's.

**The formal level and the page, of pull and takes** (`sce-build/src/formal/`, `sce-build/src/forge/pseudo.rs` and
`unpseudo.rs`):

1. **A call that pulls is a call that waits whose cursor is the platform's.** The model of a call
   (`formal::seam_model::CallReader::call`) gives it no argument for the cursor, which no `<param>` gives and the
   model holds no value of, and refuses by name a contract clause that reads it. Its completion is held for a step of the
   environment as step 3 holds every waiting call's (`Complete`), and the rules the checked caller holds the page to
   (D2) are a clause the call checks over what the completion carries: an outcome but `pulled` carries no `next` and
   no change, and `pulled` no more changes than a page's bound (`journal_page`); a body that breaks one breaches the
   contract. The page and the cursor it moves are the stream's, which the document never reads: `OutsideStore.tla`
   (step 1) models the write that appends them, and the document's model holds the record the call answers. Tests:
   `a_call_that_pulls_holds_its_completion_and_the_rules_of_its_page`,
   `a_pull_whose_contract_reads_its_cursor_is_refused_by_name` (fixture `formal_seam_call/puller.scxml`).
2. **Takes is a guard of the environment's step.** `AppendixD.tla` gains the table `Takers`, the tag of each entry of
   a journal a state takes to the states that take the journal, and `Handed(e)`, which `Arrive` asks: such an entry
   comes from outside only while one of those states is active. The inbox is no variable of the model. An entry held
   is one the environment has not given yet, and as it gives entries in any order, holding one with every later entry
   of its journal leaves the document the behaviours the pool leaves it. Which events are entries of a journal only
   the deployment says, so a model read under its deployment carries them (`SCXMLModel::followed_journals`, read by
   `mesh::topology::followed_journal_entries`, of which `followed_entry_events` is now the union). The generator
   refuses by name a journal states take of a machine read with no deployment, one the machine does not follow, and an
   event that is an entry of two journals the machine follows, one of them taken: the model holds an event by its
   name, which names no journal. The second encoding (JANI) holds the same guard. Tests:
   `a_state_that_takes_a_journal_holds_its_entries_from_the_machine`,
   `an_entry_of_a_journal_comes_only_where_a_state_takes_it`, `the_entries_of_an_observed_stream_are_of_no_machine`.
3. **What is left to a later round, by name.** No run of `docs/formal/models.json` takes a journal yet, so no checker
   has run a model with `Handed` taken out; the unit tests hold the text and the second encoding's steps, and a run
   whose deployment follows a taken journal is the next fixture of the formal round. A member of a deployment's
   product read with no deployment is refused for a state that takes a journal, as a machine alone is.
4. **The page writes both and reads both back.** A state's `takes <journal>...`, a seam call's
   `operation <alias>.<operation>` and `observes <stream>`, and an event schema field's `valid-time from` are
   written and read back to the same page; a seam operation's `waits` and `pull page <records>...` are written, as a
   seam's page is, which no reader reads back. Tests: `a_state_that_takes_journals_reads_back_taking_them`,
   `a_call_of_a_seam_that_pulls_reads_back_with_its_stream`, `a_valid_time_field_reads_back_marked`,
   `an_operation_that_waits_and_pulls_says_so_on_its_page`.

**Step 7, the worked deployment** (2026-12-27: `tests/server/deployments/outside`, run by
`an_outside_store_is_kept_in_step_both_ways` of `tests/server`; items 1 to 5 are what a generated server lacked for
it, in `sce-rust-server`'s `exchange`, `seam` and `credentials` and `sce-build`'s `mesh::server_program`, held by
`a_seams_world_is_given_the_exchange_where_its_entry_says_so` in `sce-gen-core` and
`each_call_that_runs_has_a_host_and_the_next_waits_for_one` in `sce-rust-server`):

1. **The deployment says that a seam's world makes exchanges.** D1 has the world call the exchange of ADR 0150 D3, and
   a server the build generates (ADR 0238, D1) opened every world from its configuration alone, so a world had no
   reference host to ask. `servers.<name>.seams.<seam>` takes `exchanges: true`. The generator does not decide it: a
   seam's document says which operations wait, and what the world below them reaches is a Rust type's, which the
   generator does not read. The key asks for what a document's own exchange asks for: `destinations:` and
   `exchanges:` of the server, and the key-encryption key of its configuration, since the idempotency key is drawn by
   the key ring. It is refused where no machine of the server calls an operation of the seam that waits, since an
   exchange is made under the identity such a call has and no other.
2. **A world that makes exchanges is a type of another kind.** It implements `ExchangingWorld`, whose `of_session` is
   given the session's `Exchange`, and any other implements `SeamWorld`, which is given none; the root opens each by
   what the entry says. So a world that calls the exchange where the entry does not say so cannot be written: the
   server does not compile, and the refusal is at the line of the root that names the seam, and names the key. A check
   when the call is made would come after the process had taken the entry the call is for.
3. **The exchange is one session's.** The request is kept under the lease of the session that makes the call (ADR
   0150, the amendment of 2026-12-27), so the world of a session holds the exchange of that session and not of the
   server.
4. **One reference host for each call that runs at once.** An exchange has its host while the other server is waited
   for and between its attempts. With one host for a machine its calls would run one after another, each behind the
   slowest server before it, and so would every operation its documents start. The number is the deployment's:
   `seam_threads` is the most bodies that run at once, so the server makes that many hosts for a machine whose worlds
   make exchanges, all at its start, and a host is always free for a call that runs. **When every thread is taken** the
   next call waits in the order the calls were started. Nothing is refused and nothing is kept for it yet: its
   session's saved state holds the call as running, so a restart starts it again, and its operation's `within` counts
   from its start, so one that waited longer ends with `error.seam.timeout` and is never made. A deployment whose calls
   wait raises `seam_threads`.
5. **A generated server presents the credentials its deployment names** (ADR 0150, D5). An outside store asks who calls
   it, and a generated server had no way to answer. `servers.<name>.credentials.<name>` states the kind, the servers it
   is presented to and what its kind asks beside its secret; the configuration's `credentials.<name>` says where the
   secret is kept, a file or a variable, and neither file has a place for the secret itself. The build refuses a
   credential no request could present: one of a server that makes no exchange, and one presented to a server, or
   obtained at a token endpoint, that no entry of `destinations:` reaches. Tests:
   `a_credential_is_refused_on_the_key_it_breaks`, `a_servers_credentials_ask_where_their_secrets_are_kept`,
   `a_credential_names_where_its_secrets_are_and_never_holds_one`, `a_start_gives_the_store_what_the_files_hold`,
   `a_secret_no_request_carries_is_refused_and_not_repeated`, `a_start_takes_back_nothing_a_refresh_obtained`,
   `a_refresh_that_fails_is_logged_by_the_credentials_name`.
6. **The deployment is four machines and one seam.** `orders` keeps what was ordered, one session an order.
   `order_out` follows it, one session an order: a state that takes the journal takes the order's entry, the call
   `tracker.create` is made for that entry (D6), and what came of it is an entry of its own. `tracker_watch`, one
   session, pulls `tracker.changes` into the stream `items` (D2). `board`, one session, follows the two journals and
   the stream, and is the read model. Each of its variables is written from the entries of one journal alone, so it
   ends the same in whatever order entries of different journals reach it.
7. **The application's code is the seam's body and world and nothing else.** The body reads the tracker's JSON; the
   world writes its requests and hands them to the exchange. Neither keeps a request, draws a key, repeats a call or
   holds a token. The tracker is a server of the scenario's own that speaks HTTP: it does what a key asks once, and
   until the last life it is busy, drops requests and loses answers it owes, while people of its own make items and
   work on them.
8. **What the scenario holds.** The server is killed at points of load, checkpoint and delivery and on the clock. At
   the end the tracker holds one item for each order; each order's session said once what came of it; the stream holds
   the tracker's log, each change once and in its order; the read model equals the tracker's state. A call that ended
   left no request behind but the last of each session that carries an entry out (ADR 0150, the amendment of
   2026-12-27). Every request came with its token, and no other file of the server's directory and no error it
   reported holds that token in the clear.

**Step 8, the documents** (held by `every_document_a_record_amends_says_it_is_amended`,
`each_record_adr_0243_amends_says_what_of_it_moved` and
`the_documents_state_who_writes_an_observed_stream` in `sce-build`'s `forge::journal::documents`):

1. **A document states what the tree does where its reader looks for it, and this record keeps the reason.** Each
   carries one line that names this record and the decisions that moved it; what follows the line is the rule, in the
   section that already held its subject.
2. **A record's line names every place "Amends" names of it**, so a decision that "Amends" lists and a record leaves
   out is found by the test, as a document with no line is.
3. **Two passages beyond the list moved with it.** SCE_MESH.md §10.11 says what the write of a checkpoint carries, so
   it says that the write carries what a pull read, with its cursor (D2), and the entries a session left (D6);
   `docs/SCE_ACCEPTED_SUBSET.md` §2.12 says what an `<invoke type="sce:seam">` may be, so it names `sce:observes` and
   `sce:for`.
4. **"Not built" keeps what is the application's.** The adapter of a stream that is pushed stays there. The worked
   deployment was named there until step 7 landed.

## Open questions

None is left open. Decided here, each with its reason:

1. **Where the cursor lives**: in the observing session's checkpoint, written by the write that appends (D2), since a
   cursor kept elsewhere is the dual write this record removes.
2. **The identity of an observed entry**: (stream, origin id, version), the version opaque and empty for an entry
   given without one (D3), since an item changes more than once and the store cannot know a source's order.
3. **Who drops an echo**: the document (D8), since the echo is the acceptance a document waits for and equality is the
   domain's.
4. **Whether the composition needed new parts**: yes, three (D1, D5, D6), each named in "Do the follower, the seam
   call and ADR 0150's key already compose to an outbox?".
5. **The numbers of the new bounds**: `journal_cursor` 1024 bytes (the opaque continuation token of a source's API
   fits it) and `journal_version` 128 (an entity tag, or a SHA-256 in hexadecimal, fits it); each is named, so a build
   moves it with `--limit`.

## Sources

- M. Kleppmann, *Designing Data-Intensive Applications*, O'Reilly, 2017, chapter 11 ("Change Data Capture",
  "Idempotence").
- Apache Kafka, KIP-618, "Exactly-Once Support for Source Connectors" (Kafka 3.3, 2022): a source's records and its
  offsets in one transaction.
- A. Andreakis and I. Papapanagiotou, "DBLog: A Watermark Based Change-Data-Capture Framework", 2020.
- Kubernetes, "API Concepts": "Efficient detection of changes" and "Resource versions" (`410 Gone`, and a new list).
- C. Richardson, *Microservices Patterns*, Manning, 2018, chapter 3 ("Transactional outbox", "Polling publisher").
- G. Hohpe and B. Woolf, *Enterprise Integration Patterns*, Addison-Wesley, 2003 ("Idempotent Receiver",
  "Guaranteed Delivery").
- P. Helland, "Idempotence Is Not a Medical Condition", ACM Queue 10(4), 2012.
- R. T. Snodgrass, *Developing Time-Oriented Database Applications in SQL*, Morgan Kaufmann, 1999; C. S. Jensen and
  R. T. Snodgrass, "Temporal Data Management", IEEE TKDE 11(1), 1999.
- RFC 9110, HTTP Semantics, sections 8.8.3 and 8.8.3.2 (entity tags and their comparison).
- N. A. Lynch and M. R. Tuttle, "An Introduction to Input/Output Automata", CWI Quarterly 2(3), 1989.
- J. Armstrong, *Programming Erlang*, Pragmatic Bookshelf, 2007 (selective receive); Reactive Streams 1.0, 2015
  (`Subscription.request`).
- J. H. Saltzer, D. P. Reed and D. D. Clark, "End-to-End Arguments in System Design", ACM TOCS 2(4), 1984.
- J. Jena and S. Dalal, "The Idempotency-Key HTTP Header Field", Internet-Draft
  `draft-ietf-httpapi-idempotency-key-header-07`, work in progress, as ADR 0150 cites it.
- L. Lamport, *Specifying Systems*, Addison-Wesley, 2002.
- ADR 0045, ADR 0084, ADR 0092, ADR 0101, ADR 0107, ADR 0114, ADR 0150, ADR 0151, ADR 0152, ADR 0156, ADR 0169,
  ADR 0170, ADR 0182, ADR 0212, ADR 0238 and ADR 0239 in this repository.
