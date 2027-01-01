# ADR 0249 — A table of a session is kept by its rows, and a write carries the rows its runs moved

- Status: Accepted (2026-12-26) by the main session under the owner's standing rule, after review of the whole record,
  with one change: the digest of a table's rows, which the proposal left to a later record, is part of this step for the
  sealed store (D7), since a session whose rows need not be of one version can be made into a state that never was.
  Proposed the same day.
- Date: 2026-12-26
- Written under the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost
  ignored, decided and not asked) and the owner's scope rule of 2026-11-22: built on the backend a consumer needs, Rust
  first; the contract is general; what is special to one application stays in the application.
- Amended by: ADR 0153 (D4, its step 4: a `map` or a `set` whose entries hold a reference to a blob is no table of D1,
  and stays in the checkpoint).
- Requested by: ADR 0238, "Decided while building step 8", item 15 and landing 8d of item 16: a directory of 16384
  accounts, 4096 groups and 262144 memberships is one session, and each request that changes something writes it whole.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0249" line in the landing that moves it):
  - ADR 0238, item 15: the deployment says that the tables of a machine are kept by their rows, and names none (D1).
  - `SCE_MESH.md` section 10.11: a checkpoint holds the machine's state, or the state without its tables, whose rows the
    same write moved (D3, D4). Section 14: `sessions.tables` (D1).
  - `schemas/sce-mesh-checkpoint.v1.schema.json` and its row in `SCE_WIRE_CONTRACTS.md`: format 2 (D4).
  - `docs/SCE_SERVER_DEPLOY.md` section 3 (the store's next layout, whose number is given in landing order) and the
    table of what a crash leaves; `docs/SCE_SEALED_RECORD.md`: the name rows are sealed for, the digests in a session's
    record, the keys that make them, and what a medium shows (D7).
- Depends on: ADR 0107 D5 and D6 (one write under a lease, a fence and a version); ADR 0108 D2 (a map's order is a fact
  of its history); ADR 0207 (or the comparison its type names); ADR 0109 D8 (the sealed store) and D11 (a document's
  migration); ADR 0101 (one deterministic CBOR form of a value); ADR 0248 D2 (what a write that was not answered leaves
  behind). It is built over ADR 0248 and lands after it.
- Related: ADR 0151 D4 (a view is maintained by the change of a table); ADR 0152 D2 (a published value's changelog,
  whose rows by key are what a subscriber is owed, and not a state); ADR 0114 (a fact and the state that says it in one
  write).
- Scope: `portable-bytes` (the map's storage), `sce-rust-session-store`, `sce-rust-crypto` (the sealed store),
  `sce-rust-mesh` (the pool and the checkpoint), `sce-build` (the generated save and restore, `deploy.yaml`). A keyed
  pool is Rust's alone, so no other backend has a part in it, and one that is asked refuses by name (D8).

## Context

A session is durable by one write: the machine's whole saved state, under the key's lease, fence and version, with what
the run said beside it (facts, observations, envelopes, revocations). For a session that is a doorkeeper, a cart or a
game's turn that is right: the state is small, and a write of it whole is the simplest thing that is atomic.

It is wrong for a session that holds a table. The state is the table, a request changes one entry of it, and the write
is of all of it. ADR 0238 item 15 gives the figures by arithmetic: some 40 MB for each change of a directory at the
bounds a consumer set. Three costs are in it: the machine writes every variable into its saved state (`save`), the core
writes and digests the text, and the store writes it. All three are of the size of the table, and none of the change.

A second kind of session has the same shape, by reading: one that follows a journal and holds what it folds of it in
tables. It writes its whole state for each entry it takes in.

## The textbook structure

- **A table is a relation, and a change of it is a set of rows removed and a set of rows put** (Codd 1970; the same
  delta a view is maintained by, ADR 0151 D4). How a relation is stored is not part of what a program over it means:
  that is Codd's data independence, and it is why the document does not say it (D1).
- **What is durable is one version of the whole, whatever parts it is stored in** (Gray and Reuter 1993, atomicity and
  durability). The store's transaction already gives that to a session's state and its facts. Rows join the same
  transaction, so nothing new has to agree with anything.
- **Changes since the last state known to be durable are what is left to write** (a dirty page table; Mohan et al. 1992,
  ARIES). A write that was not answered may have been made, so its changes stay unwritten until one is known to be (ADR
  0248 D2).
- **A stored form is changed by reading both and writing one** (expand and contract), one session at a time and at its
  own next write, with no pass over the store.

## Decision

### D1. The deployment says it, for every table of a machine

```yaml
machines:
  provisioning:
    source: sce:std/scim/provider.scxml
    sessions: { key_from: none, idle_ms: 600000, tables: rows }
```

`tables: rows` keeps each **table** of the pool's machine by its rows. A table is a `map` or a `set` variable of the
session the pool runs, in the `sce-static` data model. Its row is an entry: the key, the value, and its place in the
order of the map. A map inside a record, a list, the value of a view, and the variables of a session the machine invoked
are part of what holds them, and stay in the checkpoint. Without the key a session is kept whole, as today, in the bytes
of today.

No table is named. A name would be one of a document the deployment may not have written: a deployment of
`sce:std/scim/provider.scxml` would list six variables of a library and follow each release of it. Nothing is lost by
taking all: a table worked in and cleared within a run was never kept, so it costs no row, and a table of four entries
costs a write of the entries that moved.

### D2. A map records its own changes, in the storage that holds it

A generated machine whose deployment says D1 declares its tables in a storage of their own, one more beside `Inline`,
`Heap` and `Linear` (ADR 0108 D4). For each slot it keeps the entry's **place**, a number above that of every entry put
before it, kept when the value is replaced, so the rows in the order of their places are the map in its order (ADR 0108
D2); for a map whose type names a comparison the place is not used, since its order is found again from its keys. And it
keeps what moved since it was last **settled**: the slots put or lent for writing, and the keys of entries the store
holds that were removed. Every operation that changes a map marks what it changes: `put`, `remove`, `clear` and a
value lent by `get_mut`. A map assigned whole is another map, a new one or a copy, which no store has seen: it was never
settled, it says so, and its rows are written whole (D3). (Amended 2026-12-27, when it was built: this record had the
old map hand its keys to the new one, which an assignment has no part to do in, and which writes the same rows.)

It is the container that records and not the statement. A view is fed by the statements that put and remove, and is
built again from the whole table after any other write of it (an `<assign>`, a call that writes its argument in place, a
`<script>`). Here that would write the whole table for a call that moved one entry. A generated algorithm is generic
over the storage of a map it is lent, so the storage meets each write wherever it is made, and there is no list of
statements to keep complete.

What it holds is bounded by the table's bound N, with no bound of its own: at most N slots moved, and at most N keys
removed, since a removed key is kept only when the store holds its row, and the store holds at most N. Settling costs
what moved. Reading what moved does not walk the table.

### D3. A write carries what moved, in the transaction of the state

`Write` gains `tables`, one entry for each table that moved, with the count of the table's rows after it and one of:

- **moved**: the keys whose rows are removed, then the rows put, each its key, its place and its value. A key removed
  and put again is one row put, at its new place;
- **whole**: every row of the table, in place of whatever the store holds of it: the first write of a session by rows,
  the write after a migration (D5), and that of a table assigned another map whole (D2);
- **dropped**: no row of it is held any more (D5).

It also carries what the store last said the tables are **bound** by, and is answered with what they are bound by now:
bytes that only the store reads, which a store that binds nothing leaves empty. The sealed store does (D7).

It is one transaction with the state, the facts, the envelopes and the revocations, under the same fence, version and
incarnations, and refused whole with them. A write that removes a session removes its rows. In a commit of several
sessions (ADR 0109 D15) it is the item's, and leaves nothing when the item is refused.

**Which changes a write carries is ADR 0248's rule**: all since the last write known to be kept. The pool settles a
machine's tables when a write is answered as kept, and at no other moment; it holds the session from the save to that
answer, so no run stands between them. After a write that failed, or was not answered, the next one carries the rows of
both runs over the version the first was made over. If the store had kept the first after all, it refuses the second for
its version, and the session is let go and restored from the store.

A run that moved a row is a run that changed something: it is never answered without a write (ADR 0238 item 18), though
the state beside the rows be equal to the last one kept.

A row's key and value are the JSON texts of what a saved state holds the entry's key and value as, and a set's row has an
empty value. The store reads neither. **Amended 2026-12-27, when it was built**: the record as accepted wrote them as the
deterministic CBOR (ADR 0101) of the entry under the description the build writes. That description has no form for
every type a table may hold (a number with a fraction, an open enum, a map inside a value), and a row outlives the build
that wrote it: a later version reads it through the document's migration (D5), which is written for the saved form and
has no description of the version before. So a value has one saved form, in a checkpoint and in a row, and a table read
from its rows is the variable a session kept whole holds, by the same reader.

**A key is one text for ever** (added 2026-12-27, a condition of that amendment). The store finds a row by the bytes of
its key, and those outlive the build that wrote them, so a build that wrote a key another way would put a second row
beside the first for one entry. One function of the runtime writes it (`key_text`), over the saved form of the key's
type, never over bytes it read:

- a key is a whole number, a `bool`, a text, a byte string, a variant of an enum or a record of those (ADR 0108 D1), so no
  number with a fraction is ever one, and 1, 1.0 and 1e0 are not three keys. A whole number is its decimal digits, with a
  sign only below zero; one of 64 bits is the text of them, exact past 2^53;
- a text is escaped in the one form of every JSON text here, and written as its code points are: nothing is normalised,
  so two texts that look alike and are of other code points are two keys, as they are to the map;
- a record has its members in the order of their names, not in the one its schema declares them in. A saved state is read
  by the names, and the shape of a document does not say in which order a record inside a record declares its own, so the
  order declared is no part of what outlives a build.

`tests/json_text/table_row_key.json` states the bytes of each, and a change of the writer that moves one is red there. The
canonical writer of a JSON object of no schema (ADR 0163) is not the one used: it writes an object, and most keys are
none.

**A migration that gives an entry another key moves its row**, and needs no rule of its own: the rows of another version
are never taken for settled, so the first write gives the table whole, and the row under the old key goes in the
transaction that puts the one under the new (D5). Two old keys that a migration makes one are no table: the session is
refused, by the name of the table and the entry that holds the key again, and what the store holds stays.

### D4. What a checkpoint holds

For a session kept by rows, `sce-mesh-checkpoint` **format 2**. It is format 1 with two differences:

| Part | Format 1, a session kept whole | Format 2, a session kept by rows |
|---|---|---|
| `checkpoint`, `clean` | as it is | the same |
| `state.variables` | every variable | every variable that is no table of the session the pool runs |
| `state`: the configuration, histories, waiting sends, invocations with the whole states of invoked sessions | as it is | the same |
| `endpoints`, `followed`, `queues`, `pulled` | as they are | the same |
| `tables` | absent | each table by name with the count of its rows, a table that holds none included |

The count is there so that a table that lost a row is told from one that never had it. A restore reads the checkpoint
and the rows in **one read transaction**, so a write of another process between the two cannot give it the rows of one
version and the state of another. It puts each table's rows in the order of their places, and refuses the session, as it
refuses a state it cannot read today, where a count differs, a key comes twice, a table is past its bound, or a row is
no entry of the table's type. A sealed store refuses it before that, where the rows are not the ones the session's
record was sealed with (D7). After it, the tables are settled with the places the rows had.

Format 1 is written for every other session, byte for byte what it was. A core that knows format 1 alone refuses format
2 by its number, which it judges before anything else, and does not start a session with its tables empty.

### D5. A kept session, when its form changes

Nothing is moved when a server starts. A session changes its form at its own next write, whole and at once, and a
session nobody wakes stays as it is and is read as it is.

| The store holds | The build says | The restore reads | The next write |
|---|---|---|---|
| the session whole (format 1) | `tables: rows` | the state, as today | each table whole, and a checkpoint of format 2 |
| the session by rows (format 2) | no `tables` | the checkpoint and the rows, put together into the state | the state whole in format 1, and each table dropped |
| by rows, of another version of the document | `tables: rows`, with the document's migration (ADR 0109 D11) | the checkpoint and the rows, put together into the state the migration is written for | each table whole, those the new version no longer has dropped |
| by rows, of another version, no migration declared | either | refused, as today | none; what is held stays |
| by rows | an earlier build | the store refuses it for its layout, before a session is read; a checkpoint copied elsewhere is refused by its format | none |

The shape of a document does not say how its tables are kept, so turning D1 on or off needs no migration of the
document. The layout of the store gains the table of rows, empty: no session is written by the upgrade of the file.

The one write that costs the size of the table is the first, once for each session: at most the bytes each request
writes today, and an index entry for each row. Its time at the bounds of item 15 is measured before D1 is documented for
them. (Amended 2026-12-27: it no longer holds the store's one writer while it runs, D10.)

### D6. What a crash leaves

There is one transaction, so there are two states a crash can leave and not three. The columns are what a restore finds.

| The process ends | The rows | The checkpoint | What was said and answered |
|---|---|---|---|
| after the run, before the write | those of the last version | the last version | nothing of the run: it is asked again, and runs again |
| in the write, before the transaction commits | those of the last version: the medium undoes the transaction when it is opened next | the last version | nothing of the run |
| after the commit, before the pool is told, or before it releases what it held | those of the new version | the new version | the facts of the run, once; what the outbox holds is sent; a request asked again is answered as a repeat by its document, or by its key, as today |
| in the first write by rows, or the write that drops them | the old form whole, or the new form whole; and rows no session names, which are let go of (D10) | the same | as above |
| while a restore reads | unmoved | unmoved | nothing: a restore writes nothing |

Two that are no end of a process:

- **A write that was not answered and was made.** The machine's tables are not settled, and what binds them is still
  what the last known write answered. Its next write is refused for the version, and the session is restored: the rows
  of its first run are held, once, and those of the second are not.
- **A process that lost its lease while it restored.** It read one version, whole. Its first write is refused by the
  fence.

The stages the suite kills a server at are around the store's call and its read (`CheckpointBefore`, `CheckpointAfter`,
`Load`), and are enough: inside the call there is no state a restore could find. That a transaction is whole after a
loss of power is the medium's contract, as it is for the checkpoint today.

### D7. The sealed store: what it binds, and what a medium shows

A row is a sealed record of its own (ADR 0109 D8), sealed for the name `session_rows` and for its **entry**: the keyed
digest, under the store's index key, of what the session's own record is bound to, the table's name and the row's key,
each under its length. The record holds the key and the value, each a byte string that says its length too. So no key and
no value is told from what stands beside it by a separator it could hold. The place is beside it in the clear, as a session's
version is, since a restore reads by it.

**The rows are bound to the checkpoint they are of.** A record says which row it is, and not when that was true. With
nothing more, an earlier sealing of one row opens beside everything newer: one membership that was ended, or one account
that was made inactive, comes back. That is no smaller grain of what a sealed session allows today. Today a session
opens as one version or not at all; this would be a state that never was, and in a directory it gives back a right that
was taken away. The count does not see it. So the session's sealed record holds, beside the checkpoint, a **set digest**
of each table, and its payload is `[key, state, digests]`, where a session kept whole has `[key, state]` as today:

```text
item(row)     = HMAC-SHA-256(K, entry || place || record)      read as a number of 256 bits
digest(table) = the count of its rows, and the sum of their items modulo 2^256
```

It is the additive multiset hash of Clarke et al. (2003, MSet-Add-Hash), a sum under a secret key that does not depend
on an order. A write moves it at the cost of what moved: the item of each record put is added, and the item of each
record that one replaces, or that is removed, is taken away. So a write reads as many records, by their entries, as it
replaces or removes, and opens none. It reads them before the transaction, and may: a write of the session gives it
another version, so a row that moved since makes the store refuse this one. A restore adds up the rows it reads and
refuses the session where the count or the sum is not the record's, before any of it reaches a machine.

*What it rests on.* HMAC-SHA-256 under a key the medium does not hold is a pseudorandom function. Then for any rows but
the ones the digest was made of, the two sums differ by a number that is uniform but for the times one item was counted,
and are equal with a chance of at most 2^-192 for each restore: 256 bits, less the 64 that count could take. The sum
itself is inside a sealed record, so the medium never sees one: the random value the construction adds to hide it is not
needed, and there are no known items to add up into a given sum (Wagner 2002).

| What a hand puts in the medium | Why the session is refused |
|---|---|
| a row's record of an earlier version | it opens, and its item is not in the sum |
| a row of another session, or of another table, or two exchanged | it does not open under this entry, and its item takes the entry in |
| a row at another place, or two whose places are exchanged | the place is in the item |
| a row a second time | the store holds one row under an entry; under another it does not open |
| a removed row put back, or a row taken out | the count, and the sum |

Three rules make this hold against a hand that writes the medium **while the session runs**, and each is there because
of what it can do without it:

1. **The item is of the sealed record, not of the value.** A record has a random nonce, so no two are equal and an item
   is added once and never again. Were it of the value, an account made inactive and then active would add its first
   item a second time, and a hand that shows the store the older row at each of the two writes would leave the digest of
   the inactive one.
2. **The digest is read from the medium once**, with the checkpoint it is sealed with, when the session is restored.
   From then on the process holds it (D3). Were it read again at a write, an earlier record of the session would give
   its digest to the present checkpoint, and the rows of then would be taken for the rows of now.
3. **The machine counts.** The digest counts by the rows the medium showed at each write; the count D3 carries is the
   machine's. A row that was hidden while it was replaced leaves two items for one row, so the counts differ, and the
   store refuses the write and says so.

With these a sum that a restore accepts is of the rows the machine held: for each entry, what is left is one item too
many while any was hidden, and with none hidden it is the last one put.

**The key.** K is a MAC key of the key ring, `digest:` and the hexadecimal of the sealing key it goes with, drawn with
that key, retired with it and destroyed with it. It is a key of its own because a key has one use (NIST SP 800-57 part
1). A store whose sealing keys are older draws theirs the first time it is opened. A row counts under the key of the
ring that sealed it, which its record names, so a table has one digest for each sealing key that has rows of it, which
is one but while the store is sealed again. The pass that seals again takes a session's rows a page at a time, and each
write of it carries the page sealed again and the session's record with the items of that page moved from the digest of
the retired key to that of the active one. A pass that ends between two pages leaves two digests that say which rows are
whose, and the next one goes on. When the digest of the retired key counts no row its sum is zero, or the session is
refused; it is left out, and the key may be destroyed as it may today.

**What stays open, as today.** All the rows and the record of one earlier version, put back together, open: a state that
was once true, whole. That a session is the latest one is freshness, which no record of the store gives, and which is a
record of its own, for every contract of the store and not for tables.

**What is given up.** A medium that is watched shows how many rows a session holds, their sizes, their order, and which
row a write moved, under a digest that is the same each time. Today it shows that the session was written.

**A store that is not sealed binds nothing.** It would cost a read of each row a write replaces or removes, in a store
that writes without reading, a hash or two for each row that moved, and one for each row of a restore. It claims nothing
against a hand that writes it, since the same hand would write the digest. It would find a row the medium damaged, and
not the checkpoint beside it, nor a fact or an envelope, none of which carries a check there. Whether a store finds a
damaged medium is a question about the whole file, and is not answered for one of its tables.

### D8. What the build refuses

- `tables:` with any word but `rows`; on a machine that has no table, or whose document is of another data model than
  `sce-static`; on a machine that is no keyed pool, where it is a key of `sessions:` and so cannot be written.
- A machine generated for a backend that has no keyed pool, as every other key of `sessions:` is.

### D9. The model

`docs/formal/SessionTables.tla`: a session with a table in memory, its places, what moved and what was removed; a store
with a checkpoint, a version and rows; a run, a write, a write whose answer is lost made or not made, a crash, a
restore, a second process that restores the session while the first still runs it, and the change of form of D5. The
lease is not in it: the version alone refuses the first process's write, and what the lease's fence refuses beyond that
is `EventJournal.tla`'s. Its theorem is a **refinement** of `docs/formal/WholeSession.tla`: with the store's checkpoint
and rows read together as one state, every behaviour is one of a session whose state is written whole, in the order of
its entries too. `CheckpointWrite.tla` and the models under it take a session's state as one value written at once, so
what they prove holds of a session kept by rows by that refinement, and none of them changes.

The sealed store is the same protocol with a hand in it, which at any moment puts back a record the medium once held, of
a row or of the session, takes a row out, moves one to another place, or puts back an earlier version whole. The
refinement is then of what is accepted: a session that a restore takes is one that was written, whole, and only one put
back whole is not the last. A digest is modelled as the bag of the records it was made of, so the model takes the
assumption of D7 as given and checks the three rules.

Each part is taken out by a run that must find what it breaks: the rows in another transaction than the checkpoint; the
tables settled by a write that failed; removals left out; a key removed and put again at its old place; the checkpoint
and the rows read in two transactions; a write kept whatever version it was made over; and, with the hand, the digest
left out, so that a row of an earlier version is taken; the item of the value and not of the record; the place left out
of the item; the digest read again at a write; the machine's count not compared.

Two things it says that this record did not. Where no row moved between two versions, the session's record of the
earlier one is that version whole, so one act of a hand is enough to put it back. And a write that leaves a removed row
behind is found by the count alone, sealed or not: the session is refused, and nothing false is given.

TLC judged the sixteen runs: the five that hold each explored every state within their bounds, 122 111 to 955 431 of
them, and the eleven with a part taken out each found what they say. That is a check at small bounds, two keys, two
values and three writes at the most, and no proof beyond them.

`docs/formal/StagedRows.tla` is the same promise for the write of D10, in pieces: any number of processes that take the
session over from each other, numbers let go of at any moment, a staging still under way included, and a last write whose
answer is lost made or not made. Its parts are taken out as the others are: a number every staging shares; a piece put,
or a number named, whatever became of the number; the number named by another transaction than the record's; and a number
let go of that a session names. That a number let go of is in the end gone is its progress.

The new storage carries the contracts the map's other storages carry (ADR 0169), and one of its own: what it says moved,
applied to the map as it was last settled, is the map as it is, in its order.

### D10. A write too large for one transaction is made in pieces

Added 2026-12-27, when the first write was measured. At the bounds of item 15 (319 488 rows, 47.7 MB, a store on a disk of
a build machine under other builds) one transaction held the file for some 7 s, and 17 s sealed, and a write waits 5 s
(ADR 0248, D2): saves of other sessions failed beside it. One session that changes its form would fail others.

A table is found by a **number**, and a session names the number of each of its tables. So a write of a whole table puts
its rows under a number of its own, which no session names, a piece to a transaction. The last write, the one that keeps
the session's record under its fence, its version and its incarnations, names the number in place of the one before. It
is a shadow page and its root (Lorie 1977): until the root is written, a restore finds what it found.

- **Nothing moves meanwhile.** The pool holds the machine from its save to the answer, as for every write (D3), so there
  is nothing to catch up with, and no second hand on the session. Its callers wait that long, once, as they would for
  one transaction; the callers of every other session wait for one piece.
- **A piece is judged.** The store refuses one whose session is held under another fence, and one whose number was let
  go of. The code asks both; the model has the number alone, and so shows which of the two the promise needs: a piece of
  a process that lost the session goes where nobody reads, and the fence only stops it sooner. The session's lease is
  renewed between two pieces like any other. A process that lost it stops at its next piece.
- **A piece is no promise, so it need not be synced.** What the last write names is durable with it, because the medium
  syncs what stands in its log before it. That is so of a log alone (WAL), so a store that finds another journal mode
  syncs each piece. No other write is ever made without its sync.
- **The rows go in by what the store finds them by.** A map gives its rows in its own order, and a store finds a row by
  an index of the keys, which is another: each piece then writes most pages of the index again, and the table is written
  many times over, whatever the size of a piece. So the pool has the store put a table's rows in the order it finds them
  by before it cuts them in pieces (`SessionStore::arrange`), the sealed store by its entries, whose order is not the
  keys'. The index grows at its end alone, as in every bulk load. The order of the table is in the places of the rows
  and is not touched.
- **What no session names is let go of**, in pieces too: the number a session named before, a staging given up, by a
  stop, a failed write or a lost lease, and the tables of a session that was removed or is kept whole again. The rows
  are marked in the transaction that takes the name from them. A staging is given up when its medium has no room for its
  next piece, when its table is staged anew, or when the lease it was put under is no longer held. Every process that
  serves the file deletes a piece now and then until none are left, so a stop needs no start of its own to be cleaned up
  after. Until then the file holds them beside the new ones. A number a session names is never let go of.
- **When a write is made so** is decided by the time it would hold the file, and not by its form: one transaction as
  long as that stays about a fifth of what a save waits, counted in rows and in bytes (`IN_ONE_WRITE`, whose figures
  `docs/SCE_SERVER_DEPLOY.md` section 3.1 gives with the measure they are from). Above it the write is of the whole
  table under a new number, a change that moves so many rows among them (a group's end with all its memberships), since
  a whole write is right wherever the rows that moved are. A commit of several sessions together (ADR 0109, D15) moves
  no more.
- **A piece is 4,096 rows and 1 MiB** (`PIECE`). The first measure chose it over 1,024 rows, with the rows in the order
  of the map. It was looked at again with the rows in the order the store finds them by, and stayed: between 256, 1,024
  and 4,096 rows no difference stands out from that of the disk's load, and a server deletes a piece in each tenth of a
  second, so a piece of 4,096 has the second copy of a table gone in a quarter of the time one of 1,024 takes, some 8 s
  and not 31 at the bounds above.
- **The sealed store** seals each piece as it is put and counts it into the digests the process holds; the last write
  seals them into the session's record, so a hand on a staged row is found as one on any other is (D7). A pass that
  looks for the rows of a key to be destroyed finds none that are staged, since they are of no session. So the write
  that names them takes only rows under the key that seals now, as a write that seals them itself does, and a table
  staged across a rotation is staged again.

## The write of one entry, at two sizes

By arithmetic from the figures of ADR 0238 item 15 (an account of 1.5 KB, a membership of 70 bytes), not measured.
**Small** is 100 accounts and 1000 memberships, **large** 10 000 accounts and 100 000 memberships.

| One request | Kept whole, small | Kept whole, large | By rows, either size |
|---|---|---|---|
| a patch that adds one member to a group | 0.2 MB | 22 MB | 2 rows put (the group, the membership), none removed |
| a create of an account | 0.2 MB | 22 MB | 3 rows put (the account, its name, its subject) |
| a change of an account's `userName` | 0.2 MB | 22 MB | 2 rows put, 1 removed |
| a delete of an account that is in three groups | 0.2 MB | 22 MB | 3 rows put (the groups), 6 removed (the account, its name, its subject, three memberships) |
| one entry `member_added` taken in by a session that follows the stream and holds the memberships | the size of its tables | the same | 1 row put |

Beside the rows, each write carries its facts and a checkpoint of the variables that are no table, some kilobytes that
do not grow with the directory.

What is equal at both sizes, and is counted and compared by the acceptance test: the rows put, the rows removed, the
bytes of those rows, and the entries the save walks. Two checkpoints of a machine that stands the same but for its
tables differ by the digits of their counts alone. What is not equal, and is said: the pages an index of the medium
touches for one row grow with its depth, which is the logarithm of the size. What this record does not change: a restore
reads the whole table; a table's change in memory costs what ADR 0108 D8 and ADR 0207 say it does.

## Accepted when

1. The storage: a random run of every operation of a map, with settles between, gives moves that turn a copy of the last
   settled map into the map, its order included; for `map` and `set`, in put order and under a comparison.
2. The store: the kit of the contract holds each of D3, D4 and D6 for the store in memory, the store on SQLite, and both
   sealed: a refused write leaves no row, a removal takes them, whole replaces, a read is of one version. The sealed
   store refuses, each by its own test and with the count unchanged, a session with one row of an earlier version put
   back, one row taken from another session, and two rows of two tables exchanged; and one for each rule of D7: a row
   put back before the write that replaces it, where the value returns to what it was; an earlier record of the session
   put back while it runs; a row hidden from the write that replaces it. A pass that seals again and ends between two
   pages leaves a session that opens, and after the next one the retired key opens nothing.
3. The pool: a write that failed and was not made, and one that failed and was made, end as D3 says; a run that moved
   only a row is written; a run that moved nothing is still answered with no write.
4. The five rows of D5's table, each a test, and a checkpoint of format 1 with the bytes it had.
5. The scenarios of step 8 over `tables: rows`, killed at the three stages of D6; and the counts of the section above at
   the two sizes for a patch and for a followed entry, equal.
6. The first write at the bounds of item 15, its time measured and written into `docs/SCE_SERVER_DEPLOY.md`.
7. The model checked, with each run that leaves a part out finding what it breaks.

## Alternatives rejected

- **The deployment lists its tables.** A library's variables would be a deployment's interface (D1).
- **Every keyed pool by rows, with no key.** It is the likely end: a session's form is then no choice. It would change
  the form of every session of every deployment at its next write, before a small session's cost by rows is measured.
  Decided on acceptance, item 4.
- **The state compared with the last one written, and the difference written.** Nothing new in the machine, but the
  save, the comparison and a copy of the last state are each of the size of the table, for each request.
- **A log of the changes beside a whole state now and then.** The write is small, a restore reads the state and the log,
  and the state is still written whole at times. The store's own journal does the same one level below, for every table
  it holds, and gives the rows back in order.
- **A table read from the store when a run asks for a key.** Then a step of a machine waits for a medium and can fail in
  its middle; a macrostep reads its variables and nothing else. It would also be what makes a restore cheap, and it is a
  different decision from this one.
- **The rows of ADR 0152's changelog as the state.** A changelog is started again at will, drops what is old, and exists
  while someone subscribes. A state's row may do none of these. A published table that is kept by rows is written in
  both, as its value is today.

- **The digest under one key that is never retired**, as the index key is. The pass that seals again would then leave it
  alone. The index key cannot be retired because every entry is found by it; nothing is found by a digest, so its key
  has no such reason, and a retired key would open rows and still leave a digest to forge.
- **A tree of hashes over the rows** (Merkle 1987). It proves one row without reading the others, which nobody here
  asks: a restore reads them all. It costs the logarithm of the size for each row, in nodes that are rows of their own.
- **Each row stamped with the version that wrote it.** The session's record would not know which stamp is the last one,
  so an earlier row with its earlier stamp is as good as the present one.

- **The log written back outside the turn**, by a connection beside the one that writes, so that no save waits for a
  commit that finds the log due. The measure of the first write says that it is not needed. With the rows in the order
  the store finds them by, no save failed beside it, and what is left of the longest wait is mostly the disk's own: a
  save with nothing beside it took up to 3.6 s. The longest of each on the disk, in milliseconds, with the longest piece
  (`docs/SCE_SERVER_DEPLOY.md` section 3.1 has the whole table and what it was measured on):

  | Store | Rows a piece | First write | A piece | A save beside | A save alone |
  |---|---|---|---|---|---|
  | clear | 256 | 4,335 | 1,753 | 1,797 | 459 |
  | clear | 1,024 | 3,725 | 3,835 | 3,894 | 609 |
  | clear | 4,096 | 4,055 | 2,563 | 2,559 | 2,185 |
  | sealed | 256 | 9,991 | 494 | 506 | 3,623 |
  | sealed | 1,024 | 6,243 | 136 | 756 | 1,627 |
  | sealed | 4,096 | 4,467 | 1,267 | 1,097 | 264 |

  Where the store is in the clear the save beside is as long as a piece, so what it waited for is one commit, by the
  code one that wrote the log back. That is under the 5 s a save waits, and it would be asked again if a save failed for
  it.

## Decided on acceptance

1. **An earlier row put back into a sealed store** is refused, in this step (D7). Left for later it would be another
   format of the checkpoint's record and a second migration of every kept session.
2. **The first write at the largest size is one transaction**, and is measured. Writing the rows ahead in parts, under a
   generation the checkpoint then names, is possible later without a change of the form. (Amended 2026-12-27: measured,
   it failed saves of other sessions, and D10 writes it in parts.)
3. **It lands after ADR 0248**, whose rule D3 uses and whose answer of a checkpoint says when a machine is settled.
4. **`tables: rows` as the only form** is decided by a measurement of the suite's small sessions after this lands, and
   then as an amendment, with the key refused by name.

## Sources

- E. F. Codd, *A Relational Model of Data for Large Shared Data Banks*, CACM 13(6), 1970.
- J. Gray and A. Reuter, *Transaction Processing: Concepts and Techniques*, 1993.
- C. Mohan, D. Haderle, B. Lindsay, H. Pirahesh and P. Schwarz, *ARIES*, ACM TODS 17(1), 1992.
- D. Clarke, S. Devadas, M. van Dijk, B. Gassend and G. E. Suh, *Incremental Multiset Hash Functions and Their
  Application to Memory Integrity Checking*, ASIACRYPT 2003.
- D. Wagner, *A Generalized Birthday Problem*, CRYPTO 2002.
- R. A. Lorie, *Physical Integrity in a Large Segmented Database*, ACM TODS 2(1), 1977.
- R. Merkle, *A Digital Signature Based on a Conventional Encryption Function*, CRYPTO 1987.
- NIST SP 800-57 part 1, *Recommendation for Key Management*, on one use for a key.

## Order of work

1. The model, with the runs that leave a part out.
2. The storage of D2, its contracts and test 1.
3. The store's facet: `Write.tables`, the read of one version, the layout, the kit; then the sealed form, its digests,
   their keys and the pass that seals again.
4. The generated save and restore, the checkpoint's format 2, and the pool, with tests 3 and 4.
5. `sessions.tables`, its refusals, the schema of `deploy.yaml` and the documents.
6. The scenarios and the counts of test 5, and the measurement of test 6.
