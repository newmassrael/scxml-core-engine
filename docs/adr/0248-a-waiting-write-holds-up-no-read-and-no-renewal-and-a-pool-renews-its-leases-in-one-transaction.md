# ADR 0248 — A waiting write holds up no read and no renewal, and a pool renews its leases in one transaction

- Status: Proposed (2026-12-25). D1, D2 and D3 are built, each with the tests that were red without it. It is accepted
  once those have been seen red for the reasons given below and the number of D3 is measured.
- Date: 2026-12-25
- Would amend, once accepted: ADR 0107 D6 (the store contract gains a renewal of many leases, D3); ADR 0109 D16 (what
  the readiness check reads is held to a time, and the liveness check asks no part, D1); `docs/SCE_SERVER_DEPLOY.md`
  ("Waiting for a lock" in section 3, "Choosing the lease" in section 6, what the clock loop's tick is for, and section
  10.4)
- Related: ADR 0109 D15 (the group commit, whose shape D3 takes); ADR 0112 (the kit a store is held to); ADR 0115 (the
  models and the proofs of the lease)
- Scope: `sce-rust-session-store`, its sealed wrapper in `sce-rust-crypto`, and the keyed pool and the `https` server of
  `sce-rust-mesh`. `MemoryStore` waits for nothing and gains only the method of D3. No other backend keeps a session
  store.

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

## Decision (proposed)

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
| A stop (`Pool::stop`) | A stop is given no tick and needs none: it runs what the inboxes hold, then saves every session itself. One whose save fails there is dropped and named in `not_saved`, as before, after one attempt fewer. |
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
3. **A checkpoint answers what became of it** in one of five ways (`Checkpointed`): it was saved; none was made, and the
   store was asked for nothing; the store failed; it was refused for an ended incarnation; or the key is no longer this
   process's. That a session had nothing to write is one more, which item 18 adds, and each place that asks for a
   checkpoint says what it does with it.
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
  100,000 (SQLite of a developer machine, not measured in the product). A thousand then hold the lock for some 8 ms and
  a commit, and 100,000 sessions are 100 commits, 2.3 s at 14.5 ms, against 24 minutes. The number is an estimate until
  it is measured, as said below.
- **The clock is read for each transaction**, not once for the pass, and the leases that run out first go first.
- **The pool lets go of the leases' locks while the store works.** It takes the fences due, asks the store, and gives
  each answer back to the session that still holds the fence it was asked for. A session whose lease was released or
  granted again in between keeps what it has now: the answer was about a lease it no longer holds, and a refusal of one
  it gave up is told as no loss.
- **One pass at a time.** The lock of a lease kept two calls of `renew_leases` from having two renewals of it out at
  once. The store sets a lease's end from the moment it is given, so the earlier of two that comes to it last brings the
  end back to before what the holder was told. With the locks let go, a second call waits for the first and then finds
  nothing due.
- **A failure is told once** for the transaction, not once for each session, and ends the pass: the transaction after it
  would wait for the store as long again. What was not renewed is still due, and the next pass asks for it.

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
| `SessionPool.tla` | Added for D2: a run that ends with inputs left in its inbox, after it applied one. `Wait` was the only end of a run with its session in memory, and asks that nothing is left it may take. The model reaches no state it did not reach before. `Settled` and `StopEnds` hold, since each run takes an input first (the part `TakeFirst`); a run that may end before it did breaks both. |
| `EventJournal.tla` | Nothing. A renewal is no step of it, and D1 makes a page of the journal one read of one commit, which its reader's step already is. |
| Verus, `rules/lease.rs` | Nothing: `renewal` judges each item, and its contract stands. |
| Verus, `pool/slot.rs` | `KeyLease::renewed` and `KeyLease::refused` take the fence the answer is about and change nothing under another. Their contracts say so, a checked caller hands an answer about an earlier lease to a later one, and `docs/formal/proofs.json` holds two changes that must break it. |
| Loom, `pool::tests::loom_models` | Added: a renewal racing the eviction of its session, and racing a run that gives the lease up and is granted the next one in the same slot. The lock held across the store's call ruled both out. A lease lost to another process is dropped with its slot, and the next one is another slot's, so no answer about the first can reach it. |
| The kit, `conformance` | Added: many renewals decided lease by lease, the refused among others renewed. A failure that moves none is the SQLite store's own test, since no kit can make a store's medium fail. |

D1 moves no model, and neither does the bound of D2: each is about when a call of the store begins, and the models take
a call as one step at any time.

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

Beside them, in the crates themselves:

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
  (`a_renewal_that_failed_moves_no_clock`, the fifth point above); and a lease given up while its renewal is asked for is
  no key lost (`a_lease_given_up_while_its_renewal_is_asked_for_is_not_lost`).
- D3, the stores: `many_leases_are_renewed_lease_by_lease` of the kit, and in `sqlite/tests.rs` a transaction that fails
  at its second lease and has renewed neither (`a_transaction_of_renewals_that_fails_moves_none`).

## What is measured before this is accepted

The number of leases a transaction renews, by a measurement over a store on a disk, once D3 stands. It is a program of
its own in `tests/server`, `measure_lease_renewals`, so that no run of the suite pays for it; a test runs it small, for
what holds on any machine. Its procedure is in `docs/SCE_SERVER_DEPLOY.md` beside that of the group commit (ADR 0109,
D15), and its table goes there. It says first what a pass of a pool takes that holds 1, 100 and 1,000 sessions, in
memory and on a disk, with a transaction for each lease and with one for all. Then it renews 100,000 leases again and
again while sessions are saved through the same store, and while another process saves sessions into the same file. For
1, 100, 300, 1,000, 3,000 and 10,000 leases a transaction it reports:

- what a transaction takes with nothing beside it;
- what a checkpoint takes, against the same with no renewal beside it, in the pool's process and in the other: the
  median, the 99th of a hundred, and the longest;
- the leases renewed in a second.

How the number is chosen is said before it is measured. It is the largest whose transaction lasts no more than twice as
long as one that renews a single lease, so that a checkpoint waits for about one commit more than it would have; and
with it 100,000 leases are renewed within 7.5 s, what a lease of 15 s renewed every 5 s leaves. By the estimate above
that is some 400 on the disk whose commit takes 3.4 ms and some 1,800 at 14.5 ms. A number below a thousand does no
harm: at 400, 100,000 sessions are 250 commits, 1.7 s on the first of the two disks. If no number meets both, D3 is not
accepted as it stands.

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

## Open questions

- **What goes through many sessions waits for a locked store once for each.** `Pool::evict_idle` and the making of room
  for a new session (`Pool::make_room`) save one session after another, and `Pool::expire` asks for one client after
  another, so with a store that stays locked a pass over `N` of them takes `N` waits; the making of room does so in the
  exchange of the client that brought the new key. A pass that ended at its first failure would be no answer as it
  stands: one session whose own save always fails would keep every session behind it in memory. Found by reading while
  D2 was built, with no test, and left as it was.
- **`Pool::stop` reads its deadline before its saves and not between them.** It saves every session one after another
  and releases each lease in a transaction of its own, so `N` sessions take `2 * N * c`: 3,000 of them take 20 s at 3.4
  ms, the whole deadline of the example in section 4.1 of the document, and a locked store costs one whole wait for each
  session. Its documentation says that what is not done by the deadline is not done. It was found by reading while D2
  was settled, and no test shows it yet. It is decided apart from this record: it loses nothing that was answered for,
  and the obvious means is the group commit (`SessionStore::write_many`), which this record does not touch. A batch
  holds saves and no releases today, so it takes away one of the two commits a session costs.
