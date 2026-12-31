# ADR 0248 — A waiting write holds up no read and no renewal, and a pool renews its leases in one transaction

- Status: Accepted (2026-12-26) by the main session, D7 with it, and D8 on 2026-12-27. Proposed on 2026-12-25.
  D1 to D8 are built, with the amendments of 2026-12-28 to D5. The two tests that show the causes were seen red without them on 2026-12-26 ("The tests that show
  it"). The number of D3 was measured on that day, and showed what D7 repairs; both were measured again with D7 ("What
  was measured").
- Date: 2026-12-25
- Amends: ADR 0107 D6 (the store contract gains a renewal of many leases, D3, the two kinds of a
  failure, D4, and the giving back of many leases, D6); ADR 0107 D5 and D6 (a request for a key another process holds,
  D5); ADR 0109 D1 (what a client is answered when the store is away as room is made for it, D4), D10 (when a stop
  reads its deadline, and how many sessions it saves at once, D6) and D16 (what the readiness check reads is held to a
  time, and the liveness check asks no part, D1); ADR 0113 D4 (an outbox may be ended by a later call than the
  membership it is of, D4, which ADR 0113 took back on 2026-12-27); `docs/SCE_SERVER_DEPLOY.md` ("Waiting for a lock" in section 3, "Choosing the lease" in
  section 6, `max_live` in section 2.2, what the clock loop's tick is for, section 4.1, D6, section 10.4, and the file
  beside the store with what two processes on one file may count on, D7, and which SQLite a program beside the store
  needs, D8);
  `SCE_MESH.md` section 14.4 (what an envelope the store was away for is told, D4; what a request no session takes in
  is told, D5; an orderly stop, D6) and section 22.8 (when an exchange is acknowledged, D5)
- Related: ADR 0109 D15 (the group commit, whose shape D3 takes); ADR 0112 (the kit a store is held to); ADR 0115 (the
  models and the proofs of the lease)
- Scope: `sce-rust-session-store`, its sealed wrapper in `sce-rust-crypto`, the keyed pool and the `https` server of
  `sce-rust-mesh`, what `sce-rust-server` takes in of an exchange (D4), and how each host asks for its acknowledgement
  (D5). `MemoryStore` waits for nothing and gains only the methods of D3 and D6. No other backend keeps a session store.

## Context

A keyed pool keeps its sessions in a store under leases (ADR 0107, D6). A suite run on a machine whose store took
seconds to commit showed servers that were well losing their leases. What failed was availability: the fence, which
keeps two processes from writing one session, is not in question here. Two causes were found by reading the code, and
neither is the disk's; the tests below are to show them before anything here is built.

**A waiting write holds up the whole process.** A `SqliteStore` is one connection behind one mutex
(`SqliteStore::connection`), shared by the machines of a process and by every contract the store serves. A call that
finds the database locked by another process waits up to `BUSY_TIMEOUT`, 5 s, *with the mutex held*. Every other call of
the process waits behind it, then waits for the database itself:

- A read waits for a writer, which WAL mode exists to avoid. The readiness check is a read (`Committer::store_answers`),
  so a server that is well answers its prober late, and is taken out of service for another process's write. Liveness is
  that the check answered at all (`docs/SCE_SERVER_DEPLOY.md` section 10.4), so it may be restarted for one too.
- The `https` server proves a client's name on a thread of its runtime, and the proof reads the pins or the tokens in
  the store (`admit`); a first exchange's pin is written there too. `Outboxes::open` keeps the table of outboxes locked
  while the store works, and an exchange looks into it on such a thread (`Outboxes::holds`, `response`). As many
  exchanges as the runtime has threads, held at the store, leave none for anything else, and a liveness route that asks
  the store nothing is not answered either.
- The document says a call waits 5 s before it fails. It waits 5 s for each call ahead of it, and then its own 5 s.
- A renewal has `lease_ttl_ms - renew_every_ms` left when it comes due: 10 s for a lease of 15 s renewed every 5 s. In
  its own 5 s it leaves the time of a second try. Behind one waiting write it leaves none.

**Each lease is renewed in a transaction of its own.** `Pool::renew_leases` calls `SessionStore::renew` for one session
after another, and each call is a commit with a sync of its own. With `N` sessions in memory and a commit of `c`, a pass
takes `P = N * c`:

- The first pass renews the last lease in time only if `N * c < lease_ttl_ms - renew_every_ms`.
- Once a pass takes longer than the period, passes follow one another. The pool reads the clock once, as a pass begins,
  so a lease is renewed to that moment plus its length and written up to `P` later, and is renewed again up to `2 * P`
  after the moment it was counted from. No lease runs out only if `2 * N * c < lease_ttl_ms`.

For a lease of 15 s renewed every 5 s the second bound is the tighter, `N * c < 7.5 s`:

| A commit takes | Sessions whose leases hold |
|---|---|
| 3.4 ms (a developer machine's disk, measured 2026-12-25) | 2,200 |
| 14.5 ms (the same disk ten minutes earlier) | 510 |
| some 4 s (14 writes in 60 s, the run above) | 1 |

`sessions.max_live` is 100,000 where a deployment says nothing.

The pool also holds the lock of a session's lease while the store renews it, so the session's own run, which reads its
fence there before it writes, waits for the store too.

## Decision

### D1. The store reads on a connection of its own

A `SqliteStore` opens a second connection to its file, which only reads (`query_only`), behind a mutex of its own. Every
call that reads and decides nothing goes to it. What a write reads to decide by stays inside that write's transaction,
on the writing connection.

- **The order the contract gives stays.** A write answers after its commit, and a read begun after that sees the commit:
  a WAL reader sees the last commit made before its first statement.
- **A read of several statements becomes one read transaction.** `membership`, the pages of the journal and of a queue,
  and `outbox` read twice or more under the mutex today, which keeps this process's writes out from between their
  statements and never kept out another process's. One deferred transaction gives each a single commit's state, which is
  stronger than what they have.
- **What it costs.** A reader keeps the log from being reset while its transaction is open. Each read is a page with a
  limit, or one row, so none is open long.
- **What it does not promise.** SQLite may still answer a reader that the database is busy while a log is recovered or
  the last connection closes. The reading connection has the busy timeout too.
- **Liveness asks the store nothing.** The two probes ask two things: whether to send the process work, which its store
  is part of, and whether to restart it, for which a locked store is never a reason. `Health` answers the first alone.
  Its documentation and section 10.4 say today that liveness is `health` having answered at all, which is a read of the
  store. Both are to say that it is a route that calls no part of the server. The program ADR 0238 D1 generates has the
  two routes: `GET /ready` asks `health`, and `GET /live` asks nothing.
- **No thread of the runtime waits for the store**, since `/live` is answered on the same threads. The proof of a name
  and its first pin move to where the server already makes its deliveries and its acknowledgements wait, the runtime's
  blocking pool, and a program's own check of a token or a certificate with them.
- **Names are proved sixteen at a time.** A failure counts against its rate once the proof was judged (ADR 0109, D2). Up
  to now a guess held a thread of the runtime while it was judged, so no more were judged past the rate than it has
  threads. The blocking pool has hundreds, so a bound of its own takes that one's place.
- **The table of outboxes is not locked while the store works**, so an outbox being opened for one client holds up no
  other client's exchange either. An append, an acknowledgement or an expiry told meanwhile is applied to what was read.
  The outbox is read again only when what was told says that the one read has ended.

### D2. A call waits once, and a run waits once

The bound a store is opened with becomes the bound of the whole wait: for the turn at the writing connection, and then,
with what is left of it, for the database's lock. A renewal takes the next turn, ahead of the checkpoints that wait,
since a checkpoint that comes late is made later and a renewal that comes late loses the session. It takes no two turns
in a row while a checkpoint waits: the transactions of D3 follow one another, and the checkpoint next in line waits for
one of them at most.

A connection of its own for renewals was considered and is not proposed: it would meet this process's own checkpoints at
the database's lock instead, where SQLite retries by polling and gives nobody a turn.

**A run ends at its first save that failed.** It went on: it took the next input of its inbox and saved after it, and
saved once more as it ended (`Pool::serve`), so a locked store cost it one wait for each input and one beside. It ends
at the first instead. What it did stays in memory unsaved, and what its inbox still holds stays there, until the
next run. `Pool::tick` names every session the pool holds, so the host's tick brings that run if nothing brings it
sooner. A run takes an input its inbox has for it before it saves, so a store that stays locked does not keep an inbox
from draining. The first save of a new session, made as its first run ends, follows no failed one and is made as it is
now.

**A tick is one input however many are due.** The host puts one into every inbox, every 100 ms in the generated server,
and no bound counts it. A run took them all. One that ends at a failed save takes one input, so with a store that
makes each run wait 5 s some 50 would come for each one taken, for as long as the store is locked. A tick is therefore
put into an inbox that holds none: `Endpoint::tick` reads the clock when it is run, and a second one that waits beside
the first says nothing more.

No session is dropped with work unsaved for it. The ways out of memory, each read in `pool.rs`:

| Out of memory by | With a save that failed before |
|---|---|
| Idling, or making room for another (`evict`) | It makes a clean checkpoint whatever was saved before, and lets the session go only once that is durable; or once it is refused for an ended incarnation, as a run lets it go. |
| A stop (`Pool::stop`) | A stop is given no tick and needs none: it runs what the inboxes hold, then saves every session itself (D6). One whose save fails there is dropped and named in `not_saved`, as before, after one attempt fewer. |
| The machine's end (`finish`) | Its one write is the removal, which holds what the unsaved runs did as well. If it fails the session is dropped, as before, and the run ends there too: it neither gives up the lease, which is left to run out and keeps the key from no run of this process, nor loads a session for what waits, each another wait for the store. |
| A lost lease, an ended incarnation (ADR 0113, D5), a killed process | Dropped, as before. What is unsaved may have been so for a tick longer. |

In none of them had the receipt of an envelope of that work been settled, which only a durable checkpoint does, so a
host that reads the receipts acknowledged none of it and its sender carries it again.

**What it asks of a host.** The tick becomes how such a session is saved. A host that never calls it leaves one unsaved
until its next input or the stop: `next_wake_ms` names no moment for it, and one that holds a reply for its checkpoint
is not idle. The tick was among the calls the pool's documentation and `docs/SCE_SERVER_DEPLOY.md` ask of a host, and
both now say that this hangs on it. The generated server ticks every 100 ms.

### Where D2 meets an answer that needs no write

Item 18 of ADR 0238 has a pool answer a request that changed nothing without a write, while it judges its lease good by
two clocks. When it may is that item's to say. What a store that fails leaves true for it is said here, and the item
points to it.

1. **A save that failed may have been kept.** Its commit may have failed as it was made durable, so the store holds the
   state before it or the one it was to keep. The session is unsaved until a later save is answered, whatever its state
   is by then, the last one saved included, and its next run writes. Had the store kept the failed save, that write is
   refused as made over a version that is gone, and the session is restored from what the store holds. No answer leaves
   meanwhile, so none is told that a restart would contradict: a room of one member that a second joined and left again,
   with the join kept and not said so, answers neither of the two until the store has said which room there is.
2. **What keeps a run from doing without a write is counted from the last save that was kept**, and not from the last
   run: the facts said, the changes of other systems taken in, the envelopes that wait for a client or a queue, and the
   incarnations a run was made under. A run that ended unsaved leaves its own to the next.
3. **A checkpoint answers what became of it** in one of six ways (`Checkpointed`): it was saved; none was made, and the
   store was asked for nothing; the store was away; the store refused what the session holds (D4); it was refused for an
   ended incarnation; or the key is no longer this process's. That a session had nothing to write is one more, which
   item 18 adds, and each place that asks for a checkpoint says what it does with it.
4. **A lease counts from before the store was asked.** A renewal's moment is read before the call that makes it, and so
   before its wait for a turn. An answer moves the clocks of the lease it was asked for and of no other (D3).
5. **A renewal that failed moves no clock.** One due 5 s into a lease of 15 s may wait the store's whole 5 s and fail at
   10 s. The next is asked for at once and may be kept in time. If it waits its whole bound as well, it fails at 15 s;
   the pool stopped answering from the lease before that, at nine tenths of it, 13.5 s after the renewal that was last
   kept. That is right, and no bound is to be stretched for it: another process may take the key from 15 s on, a pool
   that cannot reach its store does not learn that one did, and a request it can no longer answer without a write is
   held by the write, which the fence judges.

### D3. The leases due are renewed in one transaction, a thousand at a time

`SessionStore` gains a renewal of many: keys with the fences they are held by, one length and one moment, answered with
a `Result<Lease, LeaseError>` for each, in the order given, or a `Failure` for all. It is to `renew` what `write_many`
is to `write` (ADR 0109, D15): each item judged as `renew` judges it alone, one that is refused leaving the others kept.
As it stands in the trait it renews one by one, so a store that shares no transaction stays correct and no faster; both
stores of the crate and the sealed wrapper implement it, held to the kit.

- **A bound on a transaction.** Reading and renewing one lease in an open transaction took 8 microseconds in a table of
  100,000 (SQLite of a developer machine). A thousand would then hold the lock for some 8 ms and a commit, and 100,000
  sessions be 100 commits, 2.3 s at 14.5 ms, against 24 minutes. Measured in the product, a transaction of a thousand
  takes 8 to 15 ms on a disk, its commit counted, and "What was measured" says how many sessions a pool holds with it.
- **The clock is read for each transaction**, not once for the pass, and the leases that run out first go first.
- **The pool lets go of the leases' locks while the store works.** It takes the fences due, asks the store, and gives
  each answer back to the session that still holds the fence it was asked for. A session whose lease was released or
  granted again in between keeps what it has now: the answer was about a lease it no longer holds, and a refusal of one
  it gave up is told as no loss.
- **One pass at a time.** The lock of a lease kept two calls of `renew_leases` from having two renewals of it out at
  once. The store sets a lease's end from the moment it is given, so the earlier of two that comes to it last brings the
  end back to before what the holder was told. With the locks let go, a second call waits for the first and then finds
  nothing due.
- **A failure is told once** for the transaction, not once for each session, and ends the pass when the store was away
  (D4): the transaction after it would wait for the store as long again. What was not renewed is still due, and the next
  pass asks for it.

### D4. What asks for one session after another ends at a store that is away, and goes on past what the store refuses

`Pool::evict_idle` and the making of room for a new session (`Pool::make_room`) save one session after another, and
`Pool::expire` asks for one client after another. With a store that stayed locked a pass over `N` of them took `N`
waits, and the making of room took them in the exchange of the client that brought the new key. To end a pass at its
first failure, whatever it is, was no answer: one session whose own save always fails would keep every session behind it
in memory.

**A failure is of one of two kinds, and says which** (`Failure::kind`). The store was *away*: it did not answer within
its bound, being locked, or without its disk or its connection. That is true of whatever is asked next, so it ends the
pass, after one wait. Or the store *refused* what it was asked: a value it cannot hold, a row it cannot read. That is
true of the one session, and the pass goes on to the next. What is refused for its version, its fence or its incarnation
had an answer of its own before and has it still.

- SQLite's codes are named in one place, `kind_of` in `sqlite.rs`: too big, a constraint, a mismatch of types, a
  parameter out of range, and what the binding cannot convert are refusals. Every other code, one that is not known
  today among them, says that the store was away. The two mistakes do not cost the same. A refusal taken for an absence
  ends a pass that the next goes on with; an absence taken for a refusal costs a wait for each session again.
- `Failure::new` says away, so a store written elsewhere that tells no kinds has its passes end after one wait.
- Within a transaction of many an item the store refuses is answered alone and the rest are kept, in D3's `renew_many`
  as in `write_many`; a renewal that finds the store away fails its transaction. The sealed wrapper answers alone the
  item it cannot seal, which failed the whole batch before, and the group commit tells each write of a batch that
  failed of which kind the failure was. As the trait gives `write_many`, for a store that shares no transaction, an
  item the store was away for fails those after it unasked.

**The next pass goes on after the last one tried**, and comes round to it, so that a store that comes and goes is not
asked for the same sessions each time. Two passes keep an order of their own. The leases that run out first go first
(D3), since to begin elsewhere would let one run out. The reader of a journal or a queue hands its rows in the order of
their positions, so it begins at the first one not taken in.

**A client waits for the store once.** An envelope that needs room while the store is away, and one whose own session
the store does not load, are answered alike. Over the `https` binding the exchange is `503` and the client carries it
again; on a binding that acknowledges nothing a request is answered `Unavailable` with the store's reason. Neither is
told that there is no room, and neither counts as a shed: the pool may have had some.

- A session that was saved and whose lease the store then did not take back has made room. The envelope is answered as
  above all the same, since its session's load would be a second wait. The one that comes next finds the room.
- A request whose session was not loaded had a reply `Unavailable` over `https` as well, and was settled by it. The
  exchange that carried it could still be refused for another of its envelopes, and the client then sent again a request
  it had been told had failed. It now has no reply there, as a shed one has none (D5 decides the rest of these).
- An exchange carries many envelopes, and the generated server takes them in one after another. It takes in none after
  the first the store was away for: nothing of an exchange is acknowledged unless all of it is, so its client carries it
  whole again, and what was taken in is known for a repeat. The sessions such an exchange has yet to run are left to the
  threads that run what the clock hands out. `Pool::run` answers whether the store was away (`Ran`), and so does the
  receipt of an envelope that named no session (`Receipt::store_away`), for a server written by hand to do the same.

**The same question elsewhere.** What else asked the store for one after another was read for it:

| Where | What it does with a store that is away |
|---|---|
| `Pool::due`, which has the store name each session it holds under a digest | Ends the naming. The rest are still due at the next call. |
| `Pool::renew_leases` | Ends, as D3 had it end for any failure. It now goes on to the next transaction after one that was refused. |
| `Pool::end_members`, which ended the outbox of each member that left | Left the outboxes still to end to a later call, each with the moment, so that what was appended since, which a later membership of the instance is owed, stayed. (Amended 2026-12-27.) It has none to leave: the store ends each in the write that removes the member (ADR 0113 D4), so the pool asks once, and an instance confirmed again is handed nothing the membership before it was owed. |
| The readers (`Pool::follow`, `Pool::read_queues`): room for a row's session, the stored checkpoint of a session another process serves, the horizon a row's position is judged by, the depth of the queue back | Ends the reading of that stream, and does not ask to keep the mark, which repeats rows that their sessions drop. |
| A run (`Pool::run`) | Waits once, as D2 says, wherever it waited: a session that could not be read is dropped with its lease left to run out, and not asked to give it up; a lease the store did not take back, of a session that ended or was fenced, ends the run, and what waits for the key is loaded by the next; and a changelog the store could not say it holds is a save that failed, where it was a checkpoint not made, after which the run went on. |

`Pool::stop` asked for one session after another too, and is D6. Left as it is: `Pool::read_queues` between its queues.
It asks once for each machine the pool is bound to over the store, a number the deployment's document gives.

### D5. An exchange has one answer, and no request is told that it failed that comes again

A `200` acknowledges all an exchange carried and a `503` none of it: its client then carries all of it again. The pool
answered a request itself where no session could, at the moment it found so, and counted it as settled. One whose key
another process holds was told `Unavailable`. When the same exchange was `503` for another envelope the request came
again, and by then it might be served. Its client had been told that it failed, may have made it anew under another id,
and it took effect twice. D4 took that away for a store that is away. What is told, and when, now follows from one
question: does what refused the request pass by itself?

- **What passes is not told.** Another process holds the key, or took it over while the request waited; the pool is at a
  bound, or stops; the store is away. The request is lost, its exchange is `503`, and the binding makes it again. No
  session saw it, so nothing is done twice. It is what gRPC calls a transparent retry, one the layer below makes because
  no application saw the call. On a binding that acknowledges nothing it is answered `Unavailable` as before.
- **What does not pass is told with the exchange.** The key cannot be read, the position is one no answer told, or the
  session cannot be built. Lost, such a request would come again for ever. Its answer waits in its receipt and leaves as
  the exchange is acknowledged, ahead of the `200`. If the exchange is not acknowledged the answer is dropped, and the
  request is judged anew when it comes.

The pool decides both, by the receipts of all an exchange carried (`Pool::acknowledge`). Each host of this repository
had read them in a loop of its own. An envelope the host did not hand the pool has a receipt too (`Receipt::untaken`),
so that an exchange is never acknowledged for the part that was. A session run after its exchange was answered may
refuse what waits for it as well; nobody asks for that acknowledgement any more, and the answer goes with the receipt.

**What may be repeated, and why that is safe.** Every envelope of an exchange that was not answered `200`:

| The envelope | What its copy meets |
|---|---|
| A session took it in, and its checkpoint is durable | The duplicate window that checkpoint holds, or the completion records of an instance: the copy is dropped, and a request is answered with its first reply. |
| A session took it in, and its checkpoint is not written | The same window, in memory. If the session is dropped first nothing of the envelope was kept, and nothing it produced had left: that waits for the checkpoint. |
| No session took it in, for what passes | Nothing. No session saw it and its client was told nothing. |
| A request refused for good | The same judgement, and again no answer before its exchange is acknowledged. |

One case is left, and it is not new. The `200` itself may be lost after the answers left with it. A request a session
answered is then known for a copy. The pool keeps no such record of what it answered itself, so one refused for good is
judged again. The judgement is the same unless its reason has gone in between: the journals came to the position it
carried, or a server that can build the session took the place of one that could not (Open questions).

**What it costs.** A request for a key another process holds keeps its exchange from being acknowledged until the key is
free, as an event for one did already.

- That is `lease_ttl_ms` at most after its holder died, and no time after one that stopped in order. The client is not
  told at once and asks nothing itself: its binding makes the request again after each `Retry-After`, and it is served
  once the key is free, or ended at the client by its own deadline. (Amended 2026-12-28.) The deadline ended the request
  at the client's machine alone: its link went on carrying it with every exchange until the key was free, for an answer
  nobody waited for. The link withdraws it now (`SCE_MESH.md` section 22.4). It reads its clock before an exchange that
  would carry a request with a deadline, carries what is past it no more, and says so (`LinkEvent::Expired`), and the
  request is ended with the deadline's error once, by the link or by the endpoint's clock, whichever comes first. The
  store of a page lets the request go as it does what its server refused for good.
- What the client carries beside it is served by its first copy, and the replies leave by the client's other exchange.
  Each copy is carried until the exchange is acknowledged, and what the client sends since is carried with it as far as
  `max_body_bytes` has room.
- Two processes that serve at once, each holding some of one client's keys, would keep that client's exchanges from
  being acknowledged for as long. Such a deployment was not served before: routing a key to the process that holds it is
  not built (ADR 0107, Open question 2). (Amended 2026-12-28.) The amendment below ends it for the client's other keys.
  A request for the key another process holds waits as it did.

**Amended 2026-12-28: an exchange may be taken in part.** The cost above was worse than it says. Where the holder is
alive the key is not free after a lease: its exchange is never acknowledged. All that the client sends is carried with
it, served by its first copy and never let go of, so each exchange is longer than the one before until
`max_body_bytes` leaves out what is new, and the client is at a stand for one key. A test of two processes over one
store showed it (`a_request_for_a_key_another_process_holds_keeps_no_other_from_its_session`).

- **The client says that it goes on without some of what it carried**, by `Sce-Mesh-Partial: 1` on an exchange that
  carries envelopes. **The `200` names those that were not taken in**, by their places in the request
  (`Sce-Mesh-Untaken: 0-2,5;after=1000`), and acknowledges the others (`SCE_MESH.md` section 22.3). So what is told,
  and when, is as above. It is now asked of each envelope and not of the exchange.
- **What is named is what no session took in for what passes by itself**: another process holds the key, a bound of the
  pool turned it away, or its instance could not be bound. A store that was away, a session that lost what it had taken
  in and a run that is not done withhold the `200` as before, since each may be so for more than one envelope
  (`Pool::acknowledge_in_part`). An exchange that is fenced is fenced whole.
- **A client that does not say it is answered as before**, and never sees the new field. A server from before this
  reads no such header and answers `503` as before. Under `authenticator: key` a request's signature covers the header,
  and a server that does not know it would refuse the signature: servers move before their clients.
- **Both fields are signed** where the profile of ADR 0109 D9 signs the message. An answer that lost the field on its
  way would have the client let go of what was not taken in. One whose field cannot be read, or names a place the
  request did not have, takes nothing in: what was carried goes back as not sent.
- **What was named goes again after `after`**, which is the server's `retry_after`, before what is new and in the order
  it was transmitted. Meanwhile what is new goes without it. The client's core has no clock, so it reads the moment
  before an exchange while something is left out, as it does for a deadline, and a request that is past its deadline is
  withdrawn there too.
- **The bound.** A client keeps at most 1,024 envelopes so, and an exchange that may be taken in part carries no more
  than 1,024, so that the field has at most as many places. An instance also carries nothing numbered 1,024 or more
  past the lowest that is left out: its low-water mark stands there (ADR 0113, D5), and the server keeps a completion
  record of each request past the mark. At the bound the client carries nothing new until its server takes one in or
  one's deadline passes. What is new waits in the outbox, which has its own bound, and nothing is lost or told.
- **The order.** What a client sent after an envelope that is left out may be served before it. That is so already of a
  send that failed and was sent again, and an envelope that needs its place among others is sent over a binding with
  `ordering:`, whose receiver puts it there.

The key itself is still served by one process, and a request that reaches the other one waits until the lease is given
up or its deadline. To send it on to the holder is ADR 0107's Open question 2.

When an answer cannot leave: the outbox of a durable client takes those of an exchange in one transaction, and when the
store does not, none was told and the exchange is not acknowledged. A mailbox takes them one by one. When it refuses the
first the exchange is not acknowledged either; one it refuses after another has left is told to the program
(`PoolError::NotAnswered`), and its request ends at its client's deadline, as one whose reply a full mailbox dropped
does.

### D6. A stop saves its sessions together, and asks the store for no more once its deadline passed

`Pool::stop` read its deadline while it ran what the inboxes held and not after it. It then saved one session after
another and gave each lease back in a transaction of its own: `2 * N * c` for `N` sessions, so 3,000 of them took 20 s
at 3.4 ms, the whole deadline of the example in section 4.1 of `docs/SCE_SERVER_DEPLOY.md`. A store that was away cost
one whole wait a session, and a session another thread ran held up every one behind it. Its documentation said that
what is not done by the deadline is not done. A process that is killed for having stopped too long loses nothing it
answered for, and it leaves its clients to wait for its leases.

- **Sessions are saved up to 250 in one transaction** (`SessionStore::write_many`, through the group commit, ADR 0109
  D15), and the leases of those are given back in the next, by `SessionStore::release_many`. That is to `release` what
  `renew_many` is to `renew` (D3): decided lease by lease, one by one as the trait gives it, and one transaction in
  both stores of the crate and through the sealed wrapper. 3,000 sessions are 24 commits.
- **The deadline is read before each run and before each transaction of saves.** What the store was asked for by then
  is waited for, and after it the stop asks only to give back the leases of the sessions saved last. So a stop outlasts
  its deadline by the run it is in or by two transactions, each held to the store's own bound. The sessions left are
  let go of unsaved and named, all for one reason, and their leases run out by themselves: to give those back as well
  would be a transaction for each 250, after the time was up. The generated server says how many were left, one line
  for each reason, where it wrote a line for each session.
- **A store that is away ends the runs after one wait, and the saves after one more** (D4). The saves are tried after a
  run the store was away for, since to save is what the stop is for and a lock may be gone by then. Nothing more is
  asked of the store after that, the leases included.
- **A session another thread runs is waited for, and holds up no other.** It is saved with the first transaction made
  after its run has ended. One whose run lasts past the deadline is named, as before.
- **A session that could not be saved while the store answers gives its lease back too**: its checkpoint refused, or
  its run made for a member that has gone. This process serves its key no more, so the next need not wait for the lease
  to restore it.
- **The number** is about the least at which the two commits of a batch cost no more than its saves do. A save writes
  its session's row and its entry in the index of dues, taken to be some 0.1 ms, and a commit takes 14.5 ms on the
  slower of the two disks above, so `2 * 14.5 / 0.1` is some 290. A greater number could not halve a stop again, and
  would hold more sealed checkpoints in memory, and the database's lock for longer, while another process may be taking
  over. At 250 a transaction lasts some 25 ms beside its commit, and 100,000 sessions are 800 commits, some 13 s on the
  one disk and 22 s on the other. The 0.1 ms is an estimate; the commits are measured (Context).

Each session is held from before it is sealed until its inbox is closed, over its save and over its lease given back,
so that a run that waited for it finds it gone and does not load it again under a lease the process no longer has.

### D7. The processes of one file take turns at it

The measurement of D3 has another process save sessions into the file while leases are renewed without a pause. With a
thousand in a transaction, on a disk (2026-12-26), a save of the renewing process took 8.9 ms in the median and 59 ms at
the 99th of a hundred. One of the other process took 19 ms in the median, 3,049 ms at the 99th, and 5,006 ms, the whole
bound, once: it failed. With no renewal beside it that was 6.9 ms, 62 ms and 151 ms. The number hardly bears on it: it
is much the same with one lease in a transaction, and with ten thousand.

SQLite gives nobody a turn. A connection that finds the database locked looks again after a while, at last every 100 ms,
and a process that writes one transaction after another lets go of it for some microseconds between two, in which nobody
looks. D2 gives the calls of a process their turns and says nothing between processes. A pass of renewals is one that
writes so. A stop is another (D6), while another process may be taking over, and so is the group commit under load. What
starves may be a renewal as well: a process that is well then loses its leases to the load of another, which is what
this ADR is to end.

So the processes take turns by a second lock, on an empty file beside the database, `<file>-turns`. A call takes the
turn, waits for the database while it has it, and lets it go once it has the database.

- **Whoever has just written does not pass the one that waits.** To ask for the database again it needs the turn. The
  one that waits has the turn until it has the database. So a call that has the turn waits for one write, the one that
  is being made.
- **For the turn itself nobody has a turn**, which matters from three processes on. Every call that waits looks once a
  millisecond, however long it has waited, so each has the next turn with about the same chance. Where `n` processes all
  write without a pause, a call has it after `n - 1` writes in the mean, which for two processes is the write being
  made, and after more than `k * (n - 1)` with a probability below `e^-k`. No number bounds it. SQLite's own waiting is
  not used for either lock, since its sleeps grow: the one that had waited longest would look the least often.
- **The two are taken in one order in one place.** `SharedFile::begin` takes the turn and then the database, and lets
  the turn go whether it had the database or not. Every write is made in a transaction it begins: the store has no
  other way to the connection that writes, and three calls that wrote one statement without a transaction now make one.
- **A turn fails no write.** Both locks are the operating system's, which lets go of what a killed process held. One
  that was stopped and not killed has the turn still. A call therefore waits half of what is left of its bound for the
  turn, 2.5 s of the 5 s of `BUSY_TIMEOUT`, and then asks for the database without it.
- **A store whose processes could not take turns is not opened**, and says which file is the reason: a directory where
  it cannot be made, or a file of another account. A process that went on without it would pass the others each time and
  be told nothing. The file is made for whoever may write the database, with its permissions, its group and, where the
  process may give a file away, its owner, as SQLite makes the two files of its own.
- **What it costs.** Some ten calls of the operating system for a transaction, none of which waits for the disk, since
  nothing is written to the file: about 17 microseconds. A store in memory shows them, since a transaction of one lease
  is little else there. On a disk the write hides them, and a pass pays them once for a thousand leases ("What was
  measured"). Where nobody waits nothing else is given up.
- **What it does not reach.** A process of a build before this one takes no turn, and neither does another program that
  writes the file. Beside either it is as it was.

### D8. The log is written back under the write lock

SQLite writes the log back into the database by itself. A commit that leaves it a thousand pages long is followed by a
pass that copies them. It comes after the commit, when the write lock is free: the pass of one process is made beside
the writes of another, and D7 changes nothing of that, since a call lets the turn go as it has the database.

SQLite before 3.51.3 (and 3.50.7 and 3.44.6 of the earlier ones) loses a commit there, in rare cases
(<https://sqlite.org/wal.html>, section 11, "The WAL-Reset Bug"). A pass reads how long the log is and then how far the
last pass came. If all of it had been copied, a write of another connection may start the log again between the two; the
pass then records the length of the log that was, and what is written since counts as copied. Two processes that write
one store can come to it: the pass of one takes in the last commit of the other, the other begins the pass of that
commit, and the first writes again. The store links the system's SQLite (ADR 0107, D2), and a version does not show
whether its maker put the repair into it, so no version is refused.

Nobody starts the log again without the write lock. So a pass is made while the process holds it.

- **In one place.** `SharedFile::begin` has the turn and the database. If the log is a thousand pages long, a third
  connection writes it back while the transaction stands, and the function that does so takes that transaction as its
  argument, so there is no calling it without. No connection of the store has a pass of its own.
- **Then the transaction ends, and the write is made in a new one**, both within the turn. A transaction begun before
  the pass reads the log, and SQLite starts a log again only by one that does not: a write made in the first would add
  to a log that then never starts again.
- **Why not the turn itself.** A pass kept inside the turn would have done as well between processes that all wait for
  it. But a turn is passed over: a process that was stopped while it had it costs the others half their bound and no
  more (D7), and one that went on without the turn would write beside a pass again. The write lock is passed over by
  nobody, a build before this one and another program included.
- **A reader that stands.** A pass copies no further than the oldest commit a reader still reads, and while one reads
  the log it does not start again. It then grows by all that is written, for as long as the reader stands, and nothing
  of the store bounds that but its own readers: they read a page, a row, or a session as it is restored. A pass that
  was kept from the end is made again once the log has grown by another thousand pages, and not by each write, which
  would find as little to copy. Once the reader is gone the log starts again within a thousand pages.
- **What it costs.** The pass is paid by the write after the one that made the log long, before it, and not by that
  one, after it. The bound of a call does not count it. A write of another process waits for it at the lock, as one of
  this process always did, and fails if it takes longer than its bound; until now it could write beside the copying.
  As nobody adds to the log meanwhile, each pass is whole but for a reader.
- **What else could write the log back.** The connection that reads commits nothing, and SQLite makes a pass only after
  a commit. The last connection to a file writes it back as it closes, once it has the file to itself, which it does not
  get while another connection has it open. A log that is recovered, after every process stopped, is so under the write
  lock and those of the readers. The store sets `journal_mode=WAL` as it opens, outside any turn: on a file in WAL mode
  that changes nothing, since the layout was read just before and SQLite knows the mode by then, and the first change to
  it is a transaction in the mode before, which needs the file to itself and has no log.
- **What it does not reach.** A process of a build before this one, and another program that writes to the file or makes
  a pass, a backup tool or a person's `sqlite3` among them. For those the repaired SQLite is the answer, and the guide
  says so.

## What the fence still guarantees when a transaction of renewals fails as a whole

- **Who may write does not change.** A renewal gives no fence and takes none. A write is judged by its fence and never
  by the lease's expiry, so the holders go on writing until another process takes a key, and are refused from then on.
- **A transaction that was not made moved nothing.** Every lease runs out when it would have, and the host's next pass
  asks again.
- **One whose outcome is unknown, since the commit failed as it was being made durable, costs waiting and nothing
  else.** A lease may then last longer in the store than its holder knows; another process waits longer than it need.
- **What it does not guarantee** is that the sessions stay served. A thousand renewals now fail together where one did,
  so a store that fails until the leases run out loses that many keys at once. Each session is dropped and restored from
  its last durable checkpoint; no `200` was answered for anything after it.

## What of the formal checks moves

| Check | What moves |
|---|---|
| `CheckpointWrite.tla`, `Renew(p, j)` | Nothing for D3 itself: a transaction of renewals is `Renew(p, j)` for each of its keys with no other step between, and one that failed is no step, so each state it leaves is one the model reaches. |
| `KeyLease.tla`, a renewal between its asking and its answer | Added, a module of its own. `CheckpointWrite` renews in one step, and by the holder it moves no end there: its clocks count two moments and its lease lasts one. Here a renewal waits, is kept and told later, or kept and not told, and the lease may be given up and granted again meanwhile. What a holder counts ends no later than what the store records, for as long as a renewal counts from the moment read before it was asked, one that failed moves nothing, an answer is of the fence asked for, and one is out at a time. A run without each of the four breaks it. It is what an answer without a write rests on as well (ADR 0238, item 18). |
| `LogWriteBack.tla`, a pass beside the writes of other processes | Added for D8, a module of its own: the other models take a commit as one step on a medium that keeps it. Taken out in turn: the pass under the write lock (a commit is lost), the transaction begun after it (the log never starts again), the thousand pages to the next pass (one a write while a reader stands), and SQLite's own part, that a pass stops where a reader reads (the reader is given a later commit). |
| `SessionPool.tla` | Added for D2: a run that ends with inputs left in its inbox, after it applied one. `Wait` was the only end of a run with its session in memory, and asks that nothing is left it may take. The model reaches no state it did not reach before. `Settled` and `StopEnds` hold, since each run takes an input first (the part `TakeFirst`); a run that may end before it did breaks both. Nothing for D6: `Save` saves a session and takes it out of the table in one step, and a transaction of many is that step for each of them, no other step on any between, since each is held until its inbox is closed. The model's stop has no deadline and no store that is away; what the code leaves unsaved for either is held by the tests. |
| `EventJournal.tla` | Nothing. A renewal is no step of it, and D1 makes a page of the journal one read of one commit, which its reader's step already is. |
| Verus, `rules/lease.rs` | Nothing: `renewal` judges each item of a transaction of renewals, and `admit_release` each of one that gives leases back, and their contracts stand. |
| Verus, `pool/slot.rs` | `KeyLease::renewed` and `KeyLease::refused` take the fence the answer is about and change nothing under another. Their contracts say so, a checked caller hands an answer about an earlier lease to a later one, and `docs/formal/proofs.json` holds two changes that must break it. |
| Loom, `pool::tests::loom_models` | Added: a renewal racing the eviction of its session, and racing a run that gives the lease up and is granted the next one in the same slot. The lock held across the store's call ruled both out. A lease lost to another process is dropped with its slot, and the next one is another slot's, so no answer about the first can reach it. The models of a stop run the one of D6 as they stand. |
| The kit, `conformance` | Added: many renewals decided lease by lease, the refused among others renewed. A failure that moves none is the SQLite store's own test, since no kit can make a store's medium fail. |

D1 moves no model, and neither do the bound of D2 and the turns of D7: each is about when a call of the store begins,
and the models take a call as one step at any time. Nor does D4: a pass that ends early takes fewer of the steps the
models have, and one that goes on after the last session it tried takes them in another order, which the models leave
open. An outbox whose end was put off is one that expires later. Nor D5: `SessionPool` says of an envelope its slot
left the table with that it is answered, and means that the pool is done with it, by a reply or by its receipt.

## The tests that show it

- `a_write_that_waits_holds_up_no_read_and_no_renewal` (`tests/server`) is D1's for the reads and D2's for the renewal.
  Another process holds the write lock, inside a write of its own, until the test lets it go; no clock decides how long.
  A checkpoint of a pool waits for it, and the test then asks for a read, the pool's health and a renewal.
  The read and the health answer within 1 s, all a Kubernetes probe is given by default; the renewal says it failed
  within its own wait of 3 s and a second for the machine.
- `every_lease_is_renewed_before_the_first_runs_out` (`backends/rust/mesh/src/pool/tests/renewing.rs`) is D3's. The
  store moves the pool's clock by 100 ms for each transaction, so nothing waits and no disk is asked. With a transaction
  for each, 200 sessions are 20 s of commits, and 7 s are left of each lease: by the arithmetic 69 are renewed in time,
  and a second process may take all 200 once the pass is over.

Both were run on 2026-12-26 on the code as it was, and were red for these reasons: the read and the health took 2.8 s
and the renewal 5.8 s, and 69 of the 200 leases were renewed in time while a second process took all 200. So were four
of those below, run on the same code: the runtime ran nothing while an exchange waited for its pin; an exchange outlived
its hold behind another client's outbox; a run asked a store that fails for three writes and left no input; and two
inputs and three ticks were five inputs. What turns each of the others red is said in its documentation, but for the
kit's, which judge a store. It was worked out from the code and not run: most of them ask for what a decision adds, and
do not compile without it.

Beside the two, in the crates themselves:

- D1, `backends/rust/mesh/src/https/server/tests/waiting.rs`: on a runtime of one thread, an exchange waits for the read
  of its client's pin, or for the keeping of the first one, and the runtime runs what else it is handed
  (`an_exchange_that_waits_for_its_pin_leaves_the_runtime_to_others`); a client's held exchange is answered as its hold
  ends while another client's outbox is being opened (`an_outbox_being_opened_holds_up_no_other_clients_exchange`); of
  24 guesses made at once 16 are judged and the rest refused
  (`guesses_made_at_once_are_judged_no_further_past_their_rate`).
- D1, `backends/rust/mesh/src/outbox.rs`: an append and an acknowledgement told while an outbox is read are held with it
  (`what_is_told_of_an_outbox_while_it_is_read_is_held_with_it`), and one that ends meanwhile is opened again.
- D1, `backends/rust/session-store/src/sqlite/tests.rs`: a read is answered while a write waits for another
  connection's, is of one commit however many statements it makes, and writes nothing.
- D2, `backends/rust/mesh/src/pool/tests/unsaved.rs`: a run with two inputs over a store that fails asks for one write,
  where it asked for three, leaves the second input in the inbox, and is saved whole by the run of the next tick
  (`a_run_ends_at_its_first_save_that_failed`); a removal that failed ends the run as well
  (`a_run_ends_at_a_removal_that_failed`); three ticks that no run took are one input
  (`ticks_that_no_run_took_are_one`). A stop saves what a failed save left, with no tick between
  (`a_stop_saves_what_a_failed_save_left`): that held before and goes on holding. The room of the first point above is
  `a_state_saved_before_a_save_that_failed_is_not_taken_for_the_one_stored`.
- D2, `backends/rust/mesh/src/pool.rs`: a session that idles with a run unsaved, made under an incarnation that then
  ended, is let go of without it (`an_idle_session_whose_unsaved_run_is_fenced_is_let_go_without_it`).
- D2, `backends/rust/session-store/src/sqlite/tests.rs`: three writes at once over a locked database each fail in their
  one bound (`a_write_waits_once_however_many_wait_before_it`); and beside the turns themselves, in `sqlite/turns.rs`,
  a renewal goes before the writes that wait and not twice in a row, a call that gives up leaves the line, and what a
  call waited for its turn is off its bound.
- D3, `renewing.rs`: one lease more than a transaction takes is two transactions, the first with the lease that runs out
  first, and each counted from its own moment
  (`the_leases_that_run_out_first_are_renewed_first_each_from_its_own_transaction`); a store that fails is told once,
  asked again at the next pass and moves no clock, so what a holder does past its lease is answered to nobody
  (`a_renewal_that_failed_moves_no_clock`, the fifth point above); and a lease given up while its renewal is asked for
  is no key lost (`a_lease_given_up_while_its_renewal_is_asked_for_is_not_lost`).
- D3, the stores: `many_leases_are_renewed_lease_by_lease` of the kit, and in `sqlite/tests.rs` a transaction that fails
  at its second lease and has renewed neither (`a_transaction_of_renewals_that_fails_moves_none`).
- D4, the passes, `backends/rust/mesh/src/pool/tests/away.rs`, over a store that takes 100 ms of the pool's clock for
  each call it fails, so that a wait is counted and none is made: a pass over four idle sessions waits once, not four
  times, and the next begins after the session it tried
  (`a_pass_over_idle_sessions_waits_once_and_the_next_goes_on_after_it`); two sessions whose saves are refused keep the
  third from nothing, and cost no wait (`a_session_the_store_refuses_holds_up_no_other`); the same two for the clients
  of an expiry, and the one wait for what `Pool::due` has named
  (`an_expiry_waits_once_and_the_next_goes_on_after_the_client_it_asked_for`, `the_naming_of_what_came_due_waits_once`).
- D4, a client that needs room, in the same file: it waits once where three sessions could be saved, is told what the
  store said and not that the pool is full, and the next client's envelope asks for the next session
  (`a_client_that_needs_room_waits_for_a_store_once_and_is_told_it_is_away`); it does not wait a second time for the
  load of its own session (`a_client_does_not_wait_again_once_the_lease_of_who_made_room_was_waited_for`); and a session
  the store refuses does not keep another from making room
  (`a_session_the_store_refuses_does_not_keep_another_from_making_room`).
- D4, an exchange, `backends/rust/server/src/pools.rs`: one with an envelope for each of three sessions waits once,
  whether the sessions are to be loaded or saved, takes in nothing behind the one it waited for, and has each envelope
  taken in once when it is made again (`an_exchange_waits_once_for_a_store_that_is_away`). What it reads of the pool is
  held in `away.rs` (`a_run_says_whether_the_store_was_away_and_waited_for_it_once`,
  `a_run_ends_at_a_lease_the_store_did_not_take_back`).
- D4, the same question elsewhere: `a_reader_that_needs_room_waits_for_a_store_once` (`following.rs`),
  `a_journal_that_is_away_is_asked_for_its_horizon_once_a_reading` (`asking.rs`),
  `a_transaction_of_renewals_that_is_refused_ends_no_pass` (`renewing.rs`), and in `pool.rs`
  `a_run_that_was_fenced_ends_at_a_store_that_is_away`, `a_run_ends_at_a_changelog_the_store_was_away_for` and, since
  2026-12-27, `a_sweep_takes_nothing_from_an_instance_confirmed_since_its_write`.
- D4, the kinds: a lock another process holds, a turn that did not come and a connection that may not write are a store
  that is away, and a statement SQLite refuses and a row that cannot be read are refusals
  (`a_failure_says_whether_the_store_was_away_or_refused_the_call`); a refused renewal that leaves the others of its
  transaction renewed (`a_renewal_that_is_refused_leaves_the_others_renewed`); the item of a batch that cannot be
  sealed, refused alone (`a_write_the_sealing_store_refuses_leaves_the_others_of_its_batch`, `sce-rust-crypto`); and the
  kind of a batch that failed, told to each of its writes (`a_batch_that_failed_tells_each_write_of_which_kind`,
  `commit.rs`).
- D5, a deadline that passed, `backends/rust/mesh/src/https/client_core.rs`: a request its server keeps shedding is
  carried until its deadline and by no exchange after
  (`a_request_past_its_deadline_is_withdrawn_and_carried_no_more`), and an instance's mark passes it
  (`an_instances_mark_passes_a_request_withdrawn_past_its_deadline`); `endpoint.rs`: it is answered once, whether the
  link or the endpoint's clock comes first (`a_request_withdrawn_past_its_deadline_is_answered_once`); `router.rs`:
  durable receipt holds it no more (`a_request_withdrawn_past_its_deadline_ends_once_and_is_held_no_more`). The C++ core
  replays the first two from the trace corpus.
- D5, `backends/rust/mesh/src/pool/tests/exchanges.rs`: a request for a key another process holds is answered by nothing
  while its exchange comes again and once when the key is free, and the request beside it is taken in once
  (`a_request_for_a_key_another_process_holds_is_answered_once_it_is_served`); one refused for good, by the pool or by
  its session's load, is told by the exchange that acknowledges it and by none before
  (`a_request_refused_for_good_is_answered_with_the_exchange_that_acknowledges_it`); an exchange with an envelope left
  out is not acknowledged, and an answer is sent once (`an_exchange_is_acknowledged_whole_and_answered_once`); a store
  that does not keep the answers withholds the acknowledgement
  (`answers_the_store_does_not_keep_withhold_the_acknowledgement`); and a fenced exchange tells of nothing
  (`a_fenced_exchange_tells_of_no_request_it_carried`).
- D5, over the wire (`tests/server`): a client asks for two keys, one of which another process holds; it hears of no
  failure, has the other's answer meanwhile, and has both once the lease is given up. Each answer before that names the
  request as not taken in (`a_request_for_a_key_another_process_holds_is_answered_once_it_is_free`), and to a client
  that does not offer to be taken in part each is a `503` for the whole exchange
  (`a_client_that_takes_no_part_answer_is_shed_whole_until_the_key_is_free`).
- D5, taken in part. The pool names a request for a key held elsewhere and acknowledges what was carried beside it, the
  refused for good among it (`what_no_session_took_in_is_named_and_the_rest_is_acknowledged`), and names nothing where
  the store was away (`an_exchange_the_store_was_away_for_is_named_nothing_of`). The server names it to the client
  that asked, signs the field, and holds the exchange to its bound (`https/server/tests/partly.rs`). The client
  (`https/client_core.rs`): `what_a_server_left_out_goes_again_after_its_wait_and_holds_up_nothing`,
  `the_wait_for_what_was_left_out_is_no_longer_than_asked`, `what_was_left_out_ends_at_its_deadline_and_at_a_stop`,
  `an_answer_that_names_what_was_not_carried_takes_nothing_in`, `an_instances_mark_stands_at_what_its_server_left_out`,
  `a_durable_client_is_told_carried_only_what_was_taken_in` and `no_more_is_left_out_than_the_bound`; the C++ core
  replays those it serves. The signatures are held by two cases of `tests/mesh/https_signature_cross_language.json`.
  Over the wire, with two processes on one store:
  `a_request_for_a_key_another_process_holds_keeps_no_other_from_its_session` (`tests/server`).
- D6, `backends/rust/mesh/src/pool/tests/stopping.rs`, over a store that notes its transactions: 550 sessions are three
  transactions of saves and three that give their leases back, and each key is another process's to take at once
  (`a_stop_saves_its_sessions_together_and_gives_their_leases_back_together`; before it, 1,100); a deadline that
  passes while the first is made leaves 300 named for one reason and asks for nothing but the leases of the 250
  (`a_stop_saves_nothing_after_its_deadline`; before it, every session was saved); a deadline that has passed runs no
  inbox and asks the store for nothing, and what waited is lost to its sender
  (`a_stop_runs_nothing_after_its_deadline`); a session another thread runs is saved last, once its run ended
  (`a_stop_saves_the_others_while_a_session_runs`); and a run that waited for the stop loads nothing
  (`a_run_that_waited_for_a_stop_loads_nothing`).
- D6, `away.rs`: with the store away a stop waits once for its saves, and once more when it had something to run,
  whatever the number of its sessions (`a_stop_waits_once_for_its_runs_and_once_for_its_saves`; before it, three waits
  for three sessions); the leases of what was saved are asked for once (`the_leases_of_a_stop_are_asked_for_once`); and
  a session the store refuses is named, gives its lease back and holds up no other
  (`a_stop_gives_back_the_lease_of_a_session_the_store_refuses`).
- D6, the rest: `many_leases_are_given_up_lease_by_lease` of the kit; in `sqlite/tests.rs` a release the database
  refuses, answered alone (`a_release_that_is_refused_leaves_the_others_given_up`); in `commit.rs` writes handed
  together that are one commit (`writes_handed_together_are_one_commit`); and in `sce-rust-server` the one line for
  each reason (`what_a_stop_left_unsaved_is_counted_by_its_reason`).
- D7, `backends/rust/session-store/src/sqlite/tests.rs`: of two stores on one file, the one that waited for the database
  has it before the one that asks as it becomes free (`a_process_does_not_pass_the_one_that_waits`); the turn is let go
  with the database had and without it (`the_turn_is_let_go_with_the_database_and_without_it`); one that is not let go
  costs a write half its bound and does not fail it
  (`a_turn_that_is_not_let_go_is_not_waited_for_beyond_half_the_bound`); and a store without its file of turns is
  refused by the file's name (`a_store_without_its_file_of_turns_is_refused_by_name`).
- D7, `backends/rust/session-store/tests/a_sqlite_session_store_survives_its_process.rs`: a process killed while it has
  the turn leaves it free (`a_process_killed_while_it_has_the_turn_leaves_it_free`). What three processes leave each
  other is measured and not tested, since no clock may decide a test.
- D8, `backends/rust/session-store/src/sqlite/tests.rs`: no connection of a store writes the log back by itself, no
  commit does and no write that waits for the database, and the write that has it does
  (`the_log_is_written_back_by_a_write_that_has_the_database_and_by_nothing_else`); while a reader stands a pass is made
  once a thousand pages, and once it is gone the log starts again
  (`a_log_a_reader_stands_in_is_tried_again_once_it_grew_as_much`).

## What was measured

The number of leases a transaction renews (D3), and what the processes of one file leave each other (D7), over a store
on a disk and one in memory. The program is `measure_lease_renewals` of `tests/server`, on its own so that no run of the
suite pays for it; a test runs it small, for what holds on any machine. `docs/SCE_SERVER_DEPLOY.md` section 3.1 has its
procedure, beside that of the group commit (ADR 0109, D15), and its whole table. It says first what a pass of a pool
takes that holds 1, 100 and 1,000 sessions, with a transaction for each lease and with one for all. Then it renews
100,000 leases again and again while sessions are saved through the same store, and while other processes save sessions
into the same file without a pause. For 1, 100, 300, 1,000, 3,000 and 10,000 leases a transaction it reports what a
transaction takes with nothing beside it, what a save waits in the pool's process and in the others, and the leases
renewed in a second.

**How the number is chosen** was said before it was measured. It is the largest whose transaction lasts no more than
twice as long as one that renews a single lease, so that a checkpoint waits for about one commit more than it would
have; and with it 100,000 leases are renewed within 7.5 s, what a lease of 15 s renewed every 5 s leaves.

**A thousand is that number.** In four runs of 2026-12-26 a transaction of one lease took 5 to 10 ms on the disk and one
of a thousand 8 to 15 ms, less than twice as long each time. One of three thousand, which two of the runs asked for,
lasted 2.1 and 2.3 times as long.

**100,000 leases within 7.5 s** hang on who else writes the file:

- In the first run, before D7, they took 2.46 s, one other process beside it. That process paid for it: its saves
  waited for 3 s at the 99th of a hundred, and one failed. The number is not to be counted on.
- With two others that write without a pause, and the pool's own saves, they took 8.1 s and 13.2 s with D7 and 11 s
  without it. That is past the 7.5 s. Three thousand a transaction would have come to 3.1 s there and fails the first
  half; a thousand stands, since the first half is what a checkpoint waits for whatever the load.

So a pool renews 7,600 to 12,300 leases a second beside two such processes, and **holds 50,000 sessions** within the
7.5 s. With the file to itself a transaction of a thousand takes some 10 ms, which is 700,000 in that time, and
`sessions.max_live` comes first. A pool that is to hold more than 50,000 beside such a load has a longer lease:
`docs/SCE_SERVER_DEPLOY.md` section 6 says how to choose it. With a transaction for each lease the same load leaves 16
to 34 leases a second, some 120 to 250 sessions.

**What two processes that write without a pause leave a third** is what D7 was measured by, before it and with it, in
two runs of the same arguments. A save in either of the two, in milliseconds, and the saves of theirs that failed. The
first row of each place renews nothing while the third saves without a pause as well; the others renew that many leases
a transaction:

| Place | Beside it | Median, before | with D7 | 99th of a hundred, before | with D7 | Longest, before | with D7 | Failed, before | with D7 |
|---|---|---|---|---|---|---|---|---|---|
| memory | saves | 3.2 | 1.2 | 2,841 | 8.1 | 3,343 | 28.6 | 0 | 0 |
| memory | 1 | 3.2 | 0.1 | 1,942 | 7.0 | 2,458 | 16.6 | 0 | 0 |
| memory | 1,000 | 2,042 | 2.3 | 3,359 | 10.8 | 4,182 | 38.7 | 0 | 0 |
| disk | saves | 5,011 | 23.2 | 5,028 | 78.7 | 5,029 | 2,668 | 3 | 0 |
| disk | 1 | 92.7 | 24.1 | 5,035 | 119.9 | 5,054 | 173.6 | 4 | 0 |
| disk | 1,000 | 31.8 | 24.7 | 3,282 | 229.8 | 4,889 | 1,747 | 0 | 0 |

No save failed with D7, in these or in the 16 rows of the whole table. The longest ones left on the disk are the disk's:
with nothing renewed at all one of 1,306 ms was seen, and a transaction with nothing beside it once took 8.7 s.

**What a turn costs** shows in memory, where a transaction is little else:

| In memory | Before | With D7 |
|---|---|---|
| A transaction of one lease with nothing beside it | 0.011 ms | 0.021 ms |
| A pass over 1,000 leases, each renewed by itself | 11.7 ms | 28.3 ms |
| The same pass in one transaction | 2.23 ms | 2.23 ms |
| Leases renewed in a second, one a transaction | 77,789 | 28,678 |
| Leases renewed in a second, 1,000 a transaction | 334,693 | 235,685 |

That is about 17 microseconds a transaction. The machine was loaded in both runs, and not alike, so a difference of less
than a half says little. On a disk the write hides it. A pass pays it once for a thousand leases, and the group commit
once for a batch.

## Alternatives rejected

1. **A longer lease, a longer busy timeout, a shorter one.** Each moves the number of sessions at which the leases fail
   and none removes it; a longer lease also keeps the keys of a process that died unserved for longer.
2. **One lease for a process**, which every key it holds hangs on, as the sessions of Chubby and the leases of etcd are.
   A renewal is then one row however many sessions there are, and the arithmetic of D3 is gone. It changes more than a
   renewal: a key's grant would name the process's lease, a takeover would judge that lease, and `CheckpointWrite`'s
   deadline of a key would become a process's. D3 keeps the contract of a lease as it is and is enough by a factor of
   some hundreds. It is the next step if a deployment is measured to need more.
3. **Renewals as items of the group commit** (`Batched`), so that they share a checkpoint's sync. A renewal would then
   wait for the batch before it, which is the wait D2 takes away, and a pool with no checkpoint to make would still
   commit for them.
4. **A readiness check that asks nothing of the store.** It would say ready of a server whose store is gone, which ADR
   0109 D16 has it find out.
5. **A thread or a runtime of its own for the liveness route.** It would go on answering while the runtime that serves
   the clients stands still, which is the state a liveness check is there to find.
6. **A pool that remembers that its store is away** and answers the next clients without asking, a circuit breaker. It
   would save each exchange the one wait D4 leaves it. It needs a time after which the store is asked again, which a
   client then waits for in place of the store, and until it passes it refuses clients a store that is back would serve.
   The wait is bounded and the threads that make it are the blocking pool's (D1).
7. **To hold `Unavailable` for the acknowledgement too**, as D5 holds what is refused for good. The client would hear at
   once that its key is served elsewhere. But a `200` that is lost brings the request back after it was told, and what
   refused it is gone within a lease, so the copy would be served: the mixture D5 takes away, at the very moment one
   server takes over from another.
8. **A save that gives its lease up in the same write** (D6), which would take the second commit of a stop away. A
   write is judged by the lease's fence and leaves the lease alone, in every store, in the kit and in the models, whose
   holder gives a lease up in a step of its own. It would change all of them to halve what is already 24 commits for
   3,000 sessions.
9. **To save on several threads** (D6), as many sessions at once as the group commit finds waiting. It shares the
   commits as well, and holds as many threads as a batch is to be long, for what one thread can hand over at once.
10. **A pause after each transaction of a pass** (D7), as long as the transaction was, or a bound on the share of the
    time a process holds the file. Either gives up its time where no other process waits, up to as much again for a pass
    and for a stop. And it leaves the group commit as it is, and so a renewal that starves behind another process's
    load.
11. **A queue of the processes in the order they came** (D7), which would bound how many pass one that waits. Each would
    write down that it waits, which one that dies leaves behind, and the others would wait for a dead process until a
    clock says that it is one. Between two processes, which is what section 6 of `docs/SCE_SERVER_DEPLOY.md` deploys,
    the turn is such a queue already.
12. **A lock of the standard library on the file of turns** (D7), in place of SQLite's. It needs Rust 1.89, and the
    crate is held to 1.87. SQLite locks a file on each system it runs on, and is there. That SQLite itself waits by a
    lock the system queues for is an option of its build, and the store links the system's (ADR 0107, D2).

13. **A refusal of a SQLite before 3.51.3, or a warning** (D8). Systems keep an older version and put the repairs into
    it, and its number does not say so: a refusal would stop servers that are well.
14. **A copy of SQLite of the store's own** (D8), with the repair in it. ADR 0107 D2 decided against one for a reason
    that holds here too: the next repair reaches the system's library and not a copy.
15. **A thread that writes the log back beside the writes** (D8), so that none waits for the copying. It is what loses a
    commit, unless a pass begins only while there is something to copy, which one process cannot know of another's. A
    log that is written to without a pause would then never start again either.
16. **Each envelope in an exchange of its own once its exchange was `503`** (D5, the amendment of 2026-12-28), as a
    `413` is answered. No header is needed, and one that is held up holds up none. But every other envelope then costs a
    round trip and a commit of its own for as long as a key is held elsewhere, and an exchange that is shed for load
    would come back as many.
17. **To acknowledge the request and keep it at the server** (the same amendment) until its key is free. The process
    that keeps it does not hold the key, so what it would keep is an inbox beside the sessions, durable under
    `receipt: durable`, with a bound and an end of its own. It would be half of what routes a key to its holder (ADR
    0107, Open question 2), without the other half.
18. **An envelope of its own that says which were not taken in** (the same amendment), in the response's body. The body
    is the mailbox's and numbered by it, and a client of an earlier build would hand what it does not know to its core.

## Open questions

- **A refusal for good whose `200` is lost** (D5). To close it the pool would keep a record of what it answered itself
  until the client has acknowledged the answer, as a session's checkpoint keeps its replies (Lee et al., "Implementing
  Linearizability at Large Scale and Low Latency", SOSP 2015: a completion record is kept until the client says it has
  the result). The client's outbox holds the answer for exactly that long, so the record is there for a durable client
  and is only not looked for. For a mailbox in memory it would have to be made, and it goes with the process. It is left
  until a case is known in which the reason goes in between and the client acts on the first answer.
- **A stop renews no lease** (D6). The generated server ends the threads that keep its machines' time before it stops
  its pools. A stop that lasts longer than what is left of a lease, 10 s of one of 15 s renewed every 5 s, therefore
  saves its last sessions under leases that have run out. Such a save is kept when no other process has taken the key,
  and refused by its fence when one has, which has restored the session from its last durable checkpoint: nothing that
  was answered for is lost, and its peers are told `restored` as after a crash. By the numbers of D6 a pool comes to
  that at some 45,000 sessions on the slower disk. To renew between two transactions of saves would take from the stop
  the time it is short of, so it is left until a deployment is measured to need it.
