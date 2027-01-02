# Formal models

What a protocol of SCE promises, how it keeps it, and what shows that. Decided by ADR 0115
(`docs/adr/0115-a-protocol-is-specified-by-what-it-promises-refined-to-what-it-does-traced-from-the-code-that-does-it-and-a-gate-runs-all-of-it.md`);
this file says what is here and how to read it.

## The levels, and what is built

| Level (ADR 0115) | Here | Built |
|---|---|---|
| 1. Promise | `AtMostOnceService.tla`, `JournalService.tla`, `PrincipalService.tla`, `InboxService.tla`, `OrderService.tla`, `ReceiptService.tla`, `ValueService.tla`, `CausalGroup.tla`, `WholeSession.tla`: what a user may rely on, no mechanism; `CheckpointService.tla`: two of them over one server, and what ties them; `StoreQueueService.tla`: `ReceiptService` and `OrderService` of every stream of a store binding, over one numbering | yes, for eleven protocols and the composition of two |
| 2. Protocol refinement | `Refines` in `OpenInstances.tla`, `EventJournal.tla`, `Principals.tla`, `BrowserNode.tla`, `EngineInbox.tla`, `OrderingBuffer.tla`, `DurableReceipt.tla`, `Subscriptions.tla`, `StoreQueue.tla`, `CausalLayer.tla`, `SessionTables.tla`, `StagedRows.tla` and `CheckpointWrite.tla` | yes, for twelve protocols and the composition of two |
| Bounded exploration | every `.cfg`: one size, one part taken out or none | yes |
| Progress and what stays possible (D9) | `progress` and `possible` of `models.json` | yes |
| 3. Theorem for every size (D3) | `inductive` of `models.json`: an inductive invariant per theorem, judged by Apalache at a configuration's parameters; `theorems` of `models.json`: an invariant proved by TLAPS for every size (ADR 0179) | for every length, at fixed sizes, for three theorems; for every size, one, by TLAPS (below) |
| 4. A model generated from a document (D7, D8) | `AppendixD.tla`: Appendix D once, over a document's tables; `W3CTest388.tla`, `W3CTest570.tla`, `W3CTest403c.tla`: three documents of the W3C corpus, and `Door.tla`, a chart that calls a seam (`sce-build/tests/fixtures/formal_seam_call`), written by `sce-codegen model`, each with its flat module (`W3CTest388Flat.tla`, ...), Appendix D evaluated over its tables, written by `sce-codegen model --flat`, the assumptions module the flat module extends (`W3CTest388Assumptions.tla`, ...), written by `sce-codegen model --assumptions`, and each W3C document's timed module (`W3CTest388Timed.tla`, ...), the module with a clock, written by `sce-codegen model --timed` | the semantics, the generator for the constructs these four use, and their models |
| 5. A run read against a model (D4, D8) | `traces.json`: a run of each of the three W3C documents by the Rust, C11, C++, Go, Kotlin, Python and Swift lanes (`traces/`), each a behaviour of its model, and an altered run per kind of step that must be refused where it was altered; and a run of `documents/observed_calls.scxml` as its host sees it (`observed/`, ADR 0190), the calls it made and the event it was given, which a behaviour of `ObservedCalls` must make, an altered run per kind of observation, and a run in an order no behaviour gives, refused at its first observation; and a run of the scenario of each of three `sce-static` fixtures (`static_overflow`, `static_wrapping_counter`, `static_host_call`) by the same seven lanes, each step's variables and calls of its host with it (ADR 0156, D17), an altered run per kind of step that gives a variable, a call or a row fired a value a lane could have got wrong, and the Rust run of `static_overflow` declared once more without `AdditionChecked`, refused at its second `up`; and two runs of the door of host handles of `tests/forge/conformance/link_events/link_events_subscribers.scxml` by the Rust lane (`doors`, ADR 0111 D3), each step of its tables an action of `HostHandle`: one whose host ends each handle by saying so, a behaviour of `HostHandle.cfg` holding its invariants at every step, `NoRunAfterDeliveryEnded` among them, and one whose host drops a session's handle, a behaviour without the assumption `HostEndsExplicitly` and refused at the drop under it | the Rust, C11, C++, Go, Kotlin, Python and Swift lanes, for three W3C documents and three `sce-static` fixtures |
| 4q. Quantity (ADR 0119) | `quantities.json`: `W3CTest403c.jani`, the second encoding of `W3CTest403c.tla`, a JANI model Storm reads, written by `sce-codegen model --jani` from the same tables; its graph held to TLC's and the recorded runs of the module replayed over it (D4.1, D4.2) | the model and its two checks, for one document; no distribution and no property yet (D3) |
| 6. A function's contract (D10, D13) | `proofs.json`: the numbers of the `https` client, the Rust engine's drain of its inbox refining `EngineInbox` (ADR 0147, D4), the session store's lease and write rules refining the store's actions of `EventJournal` and its journal's positions refining `EventJournal`'s numbering, horizon and follower, a target's outbound side, the edge's rate limits, what a pool decides of a session's slot under its locks (the admit and its bounds, an inbox's count and when it leaves the table, the key's lease), the comparison of every value against the specification it includes (ADR 0165, C0), the arithmetic of decimals against the specification of a decimal and that comparison (ADR 0162, D13: T1, T2, T3), the viewer's rules of a view's reference evaluator with T1 (ADR 0151, D7; below), and the searches of the graph statements against the specification of a graph and of a least fixed point (ADR 0165, C1, C2, C8), by Verus | yes, for twelve modules |

## The models

| Module | What it is of |
|---|---|
| `SharedListConvergence`, `SharedListConflicts` | ADR 0034, the shared list |
| `BroadcastLog`, `BroadcastLogWrapped` | ADR 0062, the broadcast log of one producer and its readers |
| `OpenInstances` | ADR 0113, open instances: joining, the lease, the fence, requests at most once |
| `EventJournal` | ADR 0114, the event journal: the write, the horizon, a follower and a question as of a moment |
| `Principals` | ADR 0116, a person bound to an incarnation: the proof, the end, the write's condition |
| `BrowserNode` | ADR 0117, the pages of one browser as one node: the lock, the store, a cleared store, a change of person |
| `BrowserPerson` | ADR 0117, its amendment of 2026-12-27, the person behind those pages: the trip to an identity provider and back as a row of the store, a return somebody forged, a code redeemed once, whom a page shows what and once the server answered for them, the four ways a person's time ends, a sign-out with its leave, and a fresh authentication; its seventeen runs take TLC about 14 minutes on 2 to 3 cores, most of them the two pages of `BrowserPerson_two_pages` |
| `PersonSends` | ADR 0117, the invariant of its amendment of 2026-12-27, on a native host: what waits at the machine's endpoint or at its client belongs to whoever it was sent for, a person or nobody, and is carried under no other, though the endpoint hears of a change later than the client makes it; and what is not carried is in the end told the machine as undone |
| `PersonAddresses` | ADR 0116, its amendment of 2026-12-28, an address a session kept once another stands at the instance: the address says for whom it was given, a person or nobody, and is judged where the envelope is kept; what is carried reaches only that one, the same person signed in again is reached, and what is not carried is in the end told; what an earlier build kept, and a secret turned, reach nobody |
| `Freshness` | ADR 0117, a request signed ahead by one who was inside a page |
| `InboxService`, `EngineInbox` | ADR 0084 and ADR 0147, the one door of every runtime: an inbox per session, the drain at the boundary and before an event of the owner's own, the address resolved when posted, a post refused when posted (a session the tree does not hold, an ended one, a full inbox) |
| `SessionPool` | ADR 0115 D13 and ADR 0109 D1, a pool of sessions in one process: who holds the table, an inbox and a session's live lock, and when; a post and a removal under the table, an eviction that reads the inbox again, the bounds, a stop set and read under the table, the entries of a followed journal handed out in the order of their positions and counted by an inbox's bound, an envelope that waits until the reader's mark passes its position while what else its inbox holds is taken past it, an entry put past the bound where one waits, counted by the reader's window instead, a stop that drains what can be taken and answers what waits, a tell to the sessions the table holds, counted by none, and a run its store fails (ADR 0248 D2), which ends with inputs left in the inbox once it applied one |
| `OrderService`, `OrderingBuffer` | SCE_MESH.md section 10.6, the receive half's order of one sender's stream (`backends/rust/mesh/src/inbound.rs`): an envelope held ahead of its number, the release of what follows on, a gap told lost once it has waited, and a durable stream, which is anchored at its first number and never told a gap |
| `OrderService`, `OrderingBuffer` | SCE_MESH.md section 10.6, the receive half's order of one sender's stream (`backends/rust/mesh/src/inbound.rs`): a stream expected from its first number whatever arrives first, an envelope held ahead of its number, the release of what follows on, a gap told lost once it has waited (the numbers before what a late listener heard first among them), and a durable stream, which is never told a gap |
| `CausalGroup`, `CausalLayer` | ADR 0085, the causal route's delivery layer (`backends/rust/mesh/src/causal.rs`): a change numbered after its maker's last and carrying its maker's delivered vector as its context, delivered where it is made; a change of another member dropped where its number is one the receiver has delivered, delivered where it is the next of its maker's and its context names nothing of another member the receiver lacks, and held otherwise; every change kept to answer a repair until every member has delivered it. `CausalGroup` is what a member may rely on, each change once and in causal order, and the promise a product of a deployment holds a causal binding's group to (docs/adr/0214, D6) |
| `ReceiptService`, `DurableReceipt` | ADR 0045 and SCE_MESH.md section 10.11, the router's durable receipt (`backends/rust/mesh/src/router.rs`): an envelope held until a durable checkpoint holds it, kept and sent again until acknowledged, a repeat told by its number, an acknowledgement of what a durable checkpoint holds, and either machine stopped and restored |
| `StoreQueueService`, `StoreQueue` | ADR 0182, the store binding between the pools of one store, written before its code (D9): a send appended by the write that keeps its sender's checkpoint, at a position the store gives; a reader that reads up to the horizon and hands a key its rows in position order, again from its mark when a session is dropped or loaded; a receiving session that drops a repeat by the position it keeps with what the row did; a mark kept only below what durable checkpoints took in, and deletion only below it; the leases of two processes taken over and their fence on every write, a process stopped at any moment; and the window of each process, held from the admit until the mark passes the row. Without the store's position a repeat is told by the number a sending session gave it under its machine's name, which loses the second session's row (ADR 0182 step 1). `Drop` with `InOrder` is `Pool::let_go` in `backends/rust/mesh/src/pool.rs`, which every session let go unsaved goes through: `pool/tests/dropping.rs` holds each reason it is called for to it, and `a_dropped_sessions_rows_are_handed_again_in_order_rust.cases` takes it out of the code |
| `OutsideStore` | ADR 0243, an outside store kept in step both ways, written before its code (D9): a source whose changes become visible out of the order of their places, pulled by a session whose read answers the source's horizon as the next cursor and whose write appends each change whose identity, its item and version, the stream does not hold, with the cursor, under the session's fence; a follower handed a fact only where its configuration takes it, calling an outside server under a key drawn from the fact, the request kept until the call is answered, and the answer said by the write that ends the call; a server that applies a key once and answers a repeat from its record; two processes that take over each other's sessions, a process stopped at any step, a session made again under a new incarnation, and a call the network fails. Each of the nine parts D9's table names is taken out by a run of its own |
| `BlobStore` | ADR 0153, a blob stored whole or not at all and kept while something holds it, written before its code (D10): an upload written under an id nobody can ask for, a chunk at a time, and made a blob by one write of the rows once its chunks are durable; an upload of bytes that are kept already, answered with the blob there is, which it mends where it is marked corrupt; a grant for each holder and one for each carrier of a reference on its way, their count moved in the write that moves a grant; a sweep that takes the chunks of what nothing keeps one at a time and then the row, and an upload of the same bytes meanwhile, which makes a blob of its own; the lease of an upload that was cut; a reader given a chunk once it is checked, and told that it has the whole by the chunk marked last; the chunks on a medium of their own, which loses at a stop what it had not synced, and changes or drops a chunk. Each of the nine parts D10's table names is taken out by a run of its own, and so is the one chunk a stream holds |
| `WholeSession`, `SessionTables` | ADR 0249, a session whose table is kept by its rows, written before its code (D9): a machine that keeps what moved since the last write known to be kept, a write of the checkpoint and the rows that moved in one transaction over one version, a write not answered or not made, a process that stops, a second one that restores the session meanwhile, and a build that keeps it whole beside one that keeps it by rows. With the sealed store, a hand that writes the medium: it puts back a record of a row or of the session, takes a row out, moves one to another place or puts back an earlier version whole, against a digest that is the bag of the records it was made of. The promise is that a restore gives a state that was written, whole, and the last one where no hand writes the medium. Each of its eleven parts is taken out by a run of its own |
| `StagedRows` | ADR 0249, D10, how a table too large for one transaction is written: its rows put in pieces under a number no session names, a last write that keeps the session's record and names the number, a second process that takes the session over meanwhile, and numbers let go of at any moment, one still being staged included. The promise is `WholeSession`; each of its five parts is taken out by a run of its own; and a number let go of is in the end gone |
| `ValueService`, `Subscriptions` | ADR 0152, a client's subscription to a session's published values: a changelog of rows and removal markers written with the session's state, dropped by their time and their count, a floor past the markers kept, a generation per changelog started again, the cursors the client holds and every exchange names under its digest, a reset read in pages by a cursor (g, f, k) and caught up from its first page, a session's changes given as one unit, the client's rules for a unit and a page, what it holds and its cursors stored in one write, and the subscription ended with its incarnation |
| `CheckpointService`, `CheckpointWrite` | ADR 0115 D12, the composition: `OpenInstances` and `EventJournal` over the one write in which a session's state, its outbox, its journal and a member's records are made durable together, and the time a lease is judged by |
| `KeyLease` | ADR 0248 D2 and D3, the lease of one key as its holder counts it, beside the lease as the store records it: a renewal that waits its turn at the store and is told later, or kept and not told; a lease given up with a renewal of it out, and granted again. What a holder counts ends no later than what the store records (`NotLonger`), so the key passes to nobody before (`TakenWhenDue`), and only the refusal of the lease held takes it away (`LostWhenOver`) |
| `LogWriteBack` | ADR 0248 D8, the write-ahead log of a store that several processes write, and how it gets back into the database: a commit appends to it, a pass reads how long it is and then how far the last one came, copies, and records how far; a write that begins once all of it is copied starts it again; beside them a reader that stands as long as it will, a write that is refused, and a process stopped in the middle of a pass. No read is given anything but the last commit (`ReadsLast`), which a pass made without the write lock breaks, as SQLite did before 3.51.3; a reader is given what was committed when it began (`ReaderKeeps`), which a pass that goes past where it reads breaks; the log gets no longer than its mark past where a reader kept it (`Bounded`), and no pass is made before the log grew by as much again (`NotEarly`) |
| `LinkChannel`, `HostHandle` | ADR 0111 D3 and D4, the connectors of ADR 0115 D7 a machine meets at its boundary, written by hand as promises. `LinkChannel`: a link instance's stages, each holding at most one open batch in a slot lent from a pool the instances share, the batches the driver takes in strict priority of their stage and in arming order within one, a frame limit that only falls, `tx-room` posted once a slot returns after a `pool-exhausted`, a close the machine asks (after what it armed is taken, or at once with it discarded) and the host's explicit end (`HostClose`) posting the instance's `closed` record as its last event; an instance entering the machine's link table by the host's own open, by its accept on a listener the link names (`HostAccept`, the listener part of the instance from then on) or by the one accepted completion of a dial the machine started (one that fails, passes its deadline or is cancelled adds none, and a completion after its dial ended adds nothing: `DialAddsOnce`; its instance came in on no listener: `DialHasNoListener`), its handle event its first event, a handle event no transition takes closing its instance as `unclaimed` (`OpenIsHeld`), and a restore closing every instance open at the save as `restored` (`RestoreLeavesNoneOpen`). `HostHandle`: the door's table of host handles, a session and the subscribers taken in it, ended by the host's release or the machine's `<sce:handle-end>`, a session's end ending its subscribers in one step, an entry free only when both holders let it go, an end held in its entry while the inbox is full, and no run of an output begun after its handle's delivery ended (`NoRunAfterDeliveryEnded`, the check and the latch one word). In both, a host value dropped without its end ends it marked `dropped`; under the assumption `HostEndsExplicitly` no behaviour has one, which is what refuses a run of the code that reports one |
| `LentSlot` | ADR 0111 D7, a pool's slots lent on from the wire to a second machine without a byte copied: each slot free or lent at a generation, a book that counts its holds, a free slot lent to the delivery at its next generation, a hold taken of a handle another holds or once held, which the book takes only where the slot is lent at the handle's generation (`HoldAtGen`), and a release that frees the slot only where it leaves no hold (`FreeAtLast`). No handle held names a slot not lent at its generation (`Reused`), no holder reads a slot it does not hold (`ReadHeld`) and the book counts exactly the holders of each slot (`BookCounts`); a release that frees a slot another holds breaks the last two, and a hold of a stale handle the first |
| `Compare` | ADR 0151 D2 and ADR 0165 D9, the one comparison of every value: an integer by its number, a text by its code points with a prefix first, and every value of parts by one combinator, the first part that differs deciding; its laws (a total order, equal exactly when one value) checked over small domains of six kinds. The same comparison is proved by Verus of every value (`proofs.json`, `backends/rust/portable-bytes/src/compare/scalar.rs`) |
| `AppendixD`, `W3CTest388`, `W3CTest570`, `W3CTest403c`, `Door`, `Waiter` | ADR 0115 D7, the SCXML recommendation's Appendix D over a document's tables, and three documents of the W3C corpus over it: history recorded and restored, the done events of a parallel state's regions and of the state, the removal of conflicting transitions. A call of the host (an `<sce:action>`) is an output with no answer (ADR 0156 D17): the fifth sequence of a block's `Effect`, appended in the order the blocks ran to what the step told (`told.called`), which a run trace states as `called`. A delayed send is made under its id or none, and a `<cancel>` removes every send pending of its id, in the order a block sets them (ADR 0156 D17, `Effects.tla`'s `Timed`); each send pending carries a mark no other send pending holds, which the fairness of each send reads. A delayed send out of the session (ADR 0214 D2, `CalledLater`) is pending in the same list and carries the output it tells (`out`): `Due` tells it among the step's calls and puts nothing on a queue. A delayed send to `#_internal` is pending as one to the external queue is (`RaisedLater`) and tagged `internal`: `Due` puts its event on the internal queue, and only between macrosteps, once the calls the macrostep left to make are made (`DueReady`). An `<invoke type="sce:seam">` is a call of a seam (ADR 0170, the amendment of order step 8): the states a macrostep entered invoke once it is done, in one step of their own (`Call`) that takes any answer the seam's contract allows (`Invoke`), and `CallsKeepPreconditions` holds the chart to each precondition it must keep. `Door` calls the seam `gate` twice: under the part `SeamsKeepContracts`, the seam's guarantee, it passes and keeps every precondition, and without it TLC finds a session that fails and a call made while the gate is shut. A call of an operation that waits (ADR 0243 D1) is made in the same step, and each outcome of it is held with the state that made the call (`awaited`) until a step of the environment, `Complete` under the part `CallsComplete`, puts it on the external queue, before or after any other event from outside; the exit of that state drops it (`NotCancelled`). `Waiter` calls the seam `teller`, whose operation waits: with the part in it passes, and without it TLC finds a session that waits forever |
| `SingleRegionDeepHistory`, `HistoryBelowDomain`, `HistoryChainBelowDomain` | ADR 0191 D5, the three charts of `documents/` whose steps the recommendation's computeEntrySet makes enter an active state, written by `sce-codegen model`, each given its events from outside only when it is settled: Appendix D as ADR 0191 amends it enters the ancestors of a transition's targets that are not active, up to the `<scxml>` element (`EntryUpToActive`), and what a history stands for with its ancestors that are not active (`HistoryEntryInactive`). With both in, `LegalConfiguration` holds, and `EnterOnlyInactive`, a property of the steps, holds too: a state a step enters was inactive or exited by the same step. Taken out, `EntryUpToActive` breaks `LegalConfiguration` in `SingleRegionDeepHistory` (a region entered below its parallel state, which stays inactive), and `HistoryEntryInactive` breaks `EnterOnlyInactive` in the other two and `LegalConfiguration` in `HistoryBelowDomain` (a region filled again beside the state active in it) |
| `StepsWithinSteps` | ADR 0115 D15 ("Labelled by the alias"), the chart of `documents/` whose entry calls its host, then computes a sum that can fail, and walks a list under an `<if>`, written by `sce-codegen model`: each of those is a step inside the step before it, each an operator of its own name, which Apalache reads where it refuses a `LAMBDA` inside another as recursive |
| `DocumentTables`, `Values`, `Checked`, `Decimal`, `Map`, `Effects` | ADR 0156 D17, what a document's tables and blocks are written in: the words of the tables (no parameter), a value (an integer, a boolean, a text bounded in its bytes and whether it is a time, a record, a list, an absent value), the checked integer operations (addition, subtraction and product refused past the bounds of a 64-bit integer, a quotient truncated toward zero, a text stored within its bound, an element read by its index and a list appended within its bound), a decimal as its coefficient and each operation of one in integers, rounded once by the mode it names (ADR 0162 D13), a map that keeps the order its keys were put in, and a block of statements as an `Effect` that carries the datamodel and ends at its first failure. Each extends the one before; `Values` extends `Iteration`, the folds the judge writes, and Apalache's `Variants` |
| `ValuesLaws`, `CheckedLaws`, `MapLaws`, `EffectsLaws` | ADR 0156 D17, the laws of each value module over small domains, one invariant per part, each run with its part taken out refused |
| `DecimalLaws` | ADR 0162 D13, the laws of `Decimal` over small coefficients, scales and the five modes: an exact operation answers the number the two write or that its digits do not hold it, a rounding the integer next to the exact quotient that its mode says, an order the order of the numbers, a text the one canonical spelling, and an operation past TLC's integers the cut and never a wrapped value. Refused when a tie goes toward zero, when a coefficient is held past its digits, when two coefficients of two scales are compared as they stand, when a text is the coefficient's and when TLC's range is not read |
| `IterationLaws` | ADR 0179 (amended 2026-12-06), the two texts of `Iteration`, the folds of the semantics, held to one fold: the folds TLC and Apalache read (Apalache's `ApaFoldSeqLeft` and `Repeat`) and those tlapm reads, each defined by a function defined by recursion over the naturals (`IterationDefined`), equal on every sequence of at most three of three values, every count from -1 to 4 and every start, under operators that tell one order of their arguments from another, and their `SeqOf` (Apalache's `FunAsSeq`, and the function of the values) one sequence of every such sequence's values; refused when the defined fold is given the sequence backwards (`InOrder` taken out) or applies its operator at each count less one (`FromOne` taken out) |
| `DurationLaws` | ADR 0156 D17, `Values.tla`'s reading of a time held to every case of `tests/durations/css2_time.json`, the table every lane's reader of a delay is held to; refused when a bare number is read as a time (`UnitNamed` taken out) |
| `IntegerTextLaws`, `TextOrderLaws`, `RegexpLaws` | ADR 0156 D17 as amended 2026-12-09, `Values.tla`'s text of an integer, order of two texts and test of a text by an automaton, each over a small domain and held to what the lanes answer: an integer's text a minus sign below zero and its decimal digits, read back as the integer, one text to one integer, and the joins the lanes run (refused without the sign, and with a zero before the one digit of an integer from -9 to -1); a total order of texts with a text before every text it begins and the first code point that differs deciding, the order of their UTF-8 bytes (refused when the length is not read where one text begins the other, when such a text is ordered after, and when texts are ordered by their UTF-16 code units); and three automata the build compiles, two of them a consumer's, whose `matches` is the language the expression writes and whose `search` finds a part in it, held to texts the build answers (refused when a printed closure leaves the splits out, when `matches` asks of a part at the start, and when `search` does). Each part is a constant of the laws module, which puts a defect in the operator's place |
| `JsonObjectLaws` | ADR 0163 (amendment of 2026-12-27, V5), what `Values.tla` reads of a JSON object of no schema, one of its members (`JsonMember`, a document's `member()`) and whether it holds the members of another (`JsonContains`), held to every case of `tests/json_text/json_object_members.json`, the table a lane's runtime answers, whose rows the module holds as the generator writes them from it; over every three objects of the table, holding the members is a partial order with the object of no member below every other, and one object holds another's members exactly where `member()` reads each alike of the two. Refused when a member that is JSON null is read as none (`NullPresent` taken out), when a member is held by any of its name (`TextsCompared`) and when one member of several is enough (`EveryMember`) |
| `ExitMoment`, `ExitMomentFlat` | ADR 0156 D17 and amendment 9, written by hand, the flat module in the generator's form: a parent's `onexit` that reads the configuration and the event, run after its child has left the configuration; refused when `ExitOneByOne` is taken out (the parent then reads its child as still in) |
| `StaticOverflow`, `StaticWrappingCounter`, `StaticHostCall` | ADR 0156 D17, three fixtures of `sce-build/tests/fixtures/static_datamodel` that every lane replays a scenario of, written by `sce-codegen model` with their flat and assumptions modules: an addition past a `uint8` refused, the statement skipped and `error.execution` raised, and a guard over one false; `wrappingAdd` and `saturatingSub`, which never fail; and the calls of a host with arguments that may be absent. Each waits on events from outside, which nothing owes it, so its runs are the lanes' runs of its scenario, judged with their data by `traces.json`; the Rust run of `static_overflow` is refused under the configuration without `AdditionChecked`, where 253 + 3 wraps, and each model overflows its queues one slot below their cutoff |
| `View`, `ViewDeskSelfComposed`, `ViewLeakSelfComposed` | ADR 0151 D7 and D10, step 4 of its order: `View` is the reference evaluator's plan as TLA+ operators (a value, a comparison, each operator of a plan, the relations' fixpoint), its two parts the plan's rule, a table's filter before its join (`FilterFirst`) and a lifted join on the viewers' partitions (`JoinOnViewers`). A view read by pages (ADR 0194 D9) is its query with the values of its parameters in place and a page of it, read with every value its rows tell apart: each value of a parameter's column and one that is none of them, the seek key of each row, and the limits 0, 1, the bound and one past it. One searched by the members of a JSON object (the amendment of 2026-12-31) is read with each object the members of its rows make, and its page is the one a read of the shortest member's list gives (`VwSearchPage`), told by the rows it looks at and not by those it shows alone. A viewer is a number: the identity itself, or, of a view whose viewers are of several kinds or are named by a text (ADR 0194 A2), a kind and an identity, a text by its place in `ViewerTexts`, the texts the machine may hold, and by no place where the machine never meets it. Each self-composition is written by `sce-codegen model --self-composed` from a fixture of `sce-build/tests/fixtures/formal_properties` (`view_desk`, `view_leak`), beside its module, flat and assumptions modules: two copies of the machine take the same events from outside, and where both are settled one copy's data loses what the viewer may not read. The desk's value for a viewer holds and breaks with either part taken out; the leak publishes how many projects it holds, which breaks `MachineNoninterference`; each overflows its queues one slot below their cutoff |
| `ViewDecimalLaws` | ADR 0162 D11 and D13, the laws of a decimal in a view's plan as `View` computes one, over pairs of small decimals of scales 0 to 2: two are ordered by their numbers, and a bound is drawn on each side of one; a sum, a difference, a product, the sum of a group and a conversion answer the number, at the scale of the result; and a rounding is made once, by the mode whose number the plan gives. Refused when two scales are read as one, when a conversion keeps the coefficient, and when every mode is read as a tie to the even digit |
| `TimerFairness` | ADR 0156 D17 and ADR 0115's amendment of 2026-12-11, the sends pending of a keep-alive armed again each time it comes due, beside a deadline whose taking cancels it, run by `Effects.tla`'s `Timed`, with events from outside that come only to the settled machine and sends that come due only on it: a mark is the least one free, so the space is finite and TLC explores it whole; the deadline is taken where the environment is strongly fair to each send pending by its mark (`LiveSpec`), and is passed over for ever where it is only weakly fair to each (`WeakSpec`: an event that comes each time the machine settles takes the deadline's turn away each time it comes) and where it is fair only to some send coming due (`AnySendSpec`) |
| `Clock`, `AppendixDTimed`, `TimedLease` | ADR 0115 D15, Appendix D with a digital clock (Henzinger, Manna and Pnueli 1992), once, as a module of the semantics; the clock itself is `Clock`, once too, which `AppendixDTimed` and the timed module of each document put beside their steps by an instance: each send pending keeps the whole ticks left before it is due, by its mark, given by its delay as the step that made it tells it (`made`, `Effects.tla`'s `TimedMade`, read by `Values.tla`'s `DelayIn` in a tick of `DelayUnit` milliseconds and at most `Horizon` of them). A tick comes only to a settled machine (`TickSettled`), a send comes due only at 0 (`DueAtZero`), and no tick passes a send that is due (`TickBounded`). `TimedLease`, written by hand, is a lease each heartbeat cancels and arms again: never lost with every part in, lost with each taken out and in the untimed module; with every part in, the timed module refines Appendix D, its fairness to the interpreter and to each send earned from the clock's and not assumed (`Refines`). The clock is owed its ticks and each send its coming due strongly, by its mark (`TickFair`, `DueFair`, ADR 0115's amendment of 2026-12-11): the steps of the machine and the events from outside may take their turn away each time it comes, and a run in which time stops so is no host's |
| `W3CTest388Timed`, `W3CTest570Timed`, `W3CTest403cTimed` | ADR 0115 D15, the three W3C documents with a clock, written by `sce-codegen model --timed`: each extends the document's module, puts `Clock` beside its flat module's steps by an instance, a tick a second, and promises that with the clock the module still refines Appendix D, with the fairness the interpreter and each send are owed earned from the clock's and not assumed (`TimedRefines`). Each test sets a timeout in case it hangs and reaches its verdict by internal events, so with every part in no tick comes, the timeout never comes due and the session passes. Time passing within a macrostep (`TickSettled` taken out) breaks `TimeWaitsForSettling`, and a send due with ticks left (`DueAtZero` taken out) breaks `DueOnTime`; the promise is kept without either, since the verdict waits for no event from outside. `TickBounded` is no part of these: one send is pending at a time, so a tick never passes a send that is due while another waits |
| `AlarmClockTimed` | ADR 0172 D3 and D6, the timed module of `documents/alarm_clock.scxml`, a chart that reads the turn's instant, written by `sce-codegen model --timed --exploration` with the moments its exploration names (0 and 1000; the module, the flat module and the assumptions module it extends are written with the same exploration). The instant is the clock's: the turn its ring comes due in opens at the instant on the clock, a tick past its start, so the session never fails (`NeverFails`); a start at the last moment leaves the ring waiting where the clock ends, excused the coming due each send is owed (`LeftAtClockEnd`), and with the clock the module still refines Appendix D (`TimedRefines`). Taken out, `ClockOpensTurns` lets that turn open at the start's own instant, which fails the session; the promise is kept without it, since the untimed module chooses each turn's instant among the moments named |
`AppendixD` is declared `abstract`: it is the semantics a document's model instantiates, and is run only by those. A
document's module instantiates it over its tables and promises Appendix D with every part in (`Refines`). Its holding
runs keep that promise by construction; what shows a part is the run that takes it out, which must break an invariant of
the document and the promise both. The parts of the value modules the promise leaves to the run, as the reference does:
Appendix D reads none of them, the document's operators it is given read them, and a value the promise gave one would
bind the declaration those operators read too, since TLC evaluates them within Appendix D's instance of `Effects`.

The three W3C modules are generated: `sce-codegen model <document> --module <name> --w3c-verdict` writes each from the
tables the generated code is printed from, row `r` of `DocTransitions` being the transition the code numbers `r - 1`,
with the corpus's verdict (`NeverFails`, `Passes`) as properties. Their configurations and their entries in
`models.json` are written by hand. Regenerate them with `scripts/regen_all_committed_trees.sh document-models`, never
edit them; `regen-reproduces` holds them to their documents. A document carrying a construct the generator has no
translation for (an `<invoke>` of a child session or of a peer, a `<log>`, a string, `In()`, ...: `Construct` in
`sce-build/crates/formal/src/formal/document_model.rs` is the list) is refused by name with `formal/no-translation`
and has no model, never a model of part of it.

A model is of one machine, and a document carrying feature conditions (ADR 0057) is a machine only once the features
it is built with are named: `sce-codegen model <document> --features <list>` writes the model of the variant they
select, read through the projection `generate --features` reads, which holds the selection to the document's feature
model. Without a selection such a document is refused by name (`formal/no-translation`), with the features its
conditions name. An exploration names the variant as the `features` of its `<sce:machine>`, and a model of
`quantities.json` as its `features`; neither commits a projected copy of the document, so the model is still written
from the source. The Event I/O Processors a build declares its host serves are named the same way, `--host-processor
<type>` and the `host-processors` of an exploration's `<sce:machine>` (docs/adr/0214, D2); `formal quantities` and
`formal obligations` have no document that names them, and take the flag as every command that reads a statechart
does.

`CheckpointWrite` instantiates `OpenInstances` and `EventJournal` and copies neither: every step of each but the
run that takes an effect and the transaction, and in place of both the one write, which the store refuses whole by the
lease's fence or by the incarnation the run was made under. Each protocol's properties are checked there where the other
moves too, and a part of one is seen to carry a property of the other: without the lease's fence of `EventJournal`, a
request of `OpenInstances` takes effect twice. Its promise, `CheckpointService`, is the two promises and what ties
them: a request takes effect in the step that makes its entry, and an effect's entry is never passed over. Time is a
variable there, and each process's clock lags it: no property of either protocol is one of a clock (the run that lets a
clock run ahead keeps the promise), and the one property of a deadline, `TakenWhenDue`, is one of time.
A renewal, a lease given up and an owner that takes its own key again are steps of it, each guarded
as the session store guards it (the store's `rules/lease.rs`, proved by Verus to refine
`EventJournal`), and a run without each guard finds `TakenWhenDue` broken. A renewal is one step there, and by the
holder it moves no end: the clocks count two moments and a lease lasts one. What lies between the asking and the answer
is `KeyLease`'s, where a lease lasts two of four.

`Subscriptions` is ADR 0152's protocol, written before its code (D10), and `ValueService` its promise: what a
client holds of a value at a version is that value as published then (`Exact`); it never goes back within a
generation (`Monotone`); the values of one session it holds are of one version (`OneState`); they move only to
complete one or over versions at which the session changed (`Silent`); nothing is given under a subscription its
incarnation did not make (`Authorized`); and, under the fairness of that client alone, the session publishes what it
is asked and the client comes to hold every version at which the values changed (`Converges`). Each row of D10's
table is a part with a run that takes it out, but the markers' time: dropping a marker by its time only raises the
floor sooner, so taking it out leaves the floor lower and breaks nothing, and under the condition D10 states
`Converges` under (each reset completes within `tombstone_retention_ms`, and the removals of that time are at
most `tombstones`) a reset sees no floor pass its first page with the count alone either. What breaks a reset is
removals past `tombstones` within it, with or without the time, and only a session that writes for ever shows it,
which a model bounded in its versions does not have. The time is in the model as a step (`Lapse`) that drops any
marker at any moment.

Each holding run is small by its bounds, and none reaches all of them at once:

| Run | Clients, values, keys | Versions, generations | Exchanges, repeats | Faults |
|---|---|---|---|---|
| `Subscriptions.cfg` | one client, one value of two keys (two pages) | 0..2, one generation | two in flight, no repeat | markers dropped by count (one kept) and by time |
| `Subscriptions_faults.cfg` | one client, one value of one key | 0..2, started again once | one in flight, one answer delivered twice | every marker dropped at once; the client ends its incarnation, stops and loses its store once each |
| `Subscriptions_two_values.cfg` | one client, two values of one key | 0..2, one generation | two in flight, no repeat | one marker kept per value |
| `Subscriptions_live.cfg` | one client, one value of two keys | 0..1, one generation | two in flight, no repeat | every marker dropped at once; the client loses its store once |

Not covered, as D10 says: the cost of what is owed and the pages' sizes (a page is one key here), the cryptography of
the signature, and the grants of the blobs a row names (ADR 0153); and beside them a row whose bytes change while it
stays (a row here is present or not), a change of one value alone of a session (the session is removed and started
again whole), the numbers of subscriptions within an incarnation and a `ValueEnd` of a number used before, the
mailbox that shares an exchange, the bounds `max_subscriptions` and `max_viewers`, and a view's value per viewer,
of which one value stands for each. The holding live run has one client: what another client does reaches `Fair`
only through a queue, which the run without `FromChangelog` shows with two.

Each module opens with what it takes as given ("Taken as given"). The code must be shown to have it, by the test or the
tool that judges that level; the model shows nothing of it.

## A machine's properties (D15)

A document's author states what a machine promises in a document of its own, `sce:kind="properties"`, and the values a
search of it is made over in another, `sce:kind="exploration"`; neither is part of the machine's document, which a build
reads and an author edits. `sce-codegen formal properties --properties <document> --exploration <document>` writes the
machine's model as `sce-codegen model` does, and beside it a module of the properties
(`sce-build/crates/formal/src/formal/properties.rs`): an observation at the end of each macrostep (the event it took, the states the
machine is in, the data it publishes and the sends out of its session the macrostep told), each observer a statechart of its own over Appendix D that takes every
observation's event as its event, and each guarantee as the formula of its form. Appendix D is compiled into the
generator (`document_model::SEMANTICS_MODULES`), so the judge stages the semantics the model was written against. An
observer calls no host: an `<sce:action>` of one is refused.

- `<sce:always>` and `<sce:step>` are invariants of the machine with its observations; `<sce:recurs>` and
  `<sce:leads-to>` temporal properties under the interpreter's fairness and time's (a delayed send that is due comes,
  however often the steps between take its turn away: the environment is strongly fair to each send pending,
  `TimeGoesOn`, docs/adr/0115, the amendment of 2026-12-11, written as strong fairness to the first send pending of
  each kind, those to the internal queue and the rest, and, where the machine reads the instant, those whose instant
  the turn's has reached and those a moment named reaches: one conjunct by kind and none by send, so TLC's normal
  form of a progress property is as large at every capacity, the amendment of 2026-12-14; a machine that makes no
  send with a delay is owed nothing, its `TimeGoesOn` `TRUE`, the same amendment);
  `<sce:possible>` is `AG EF` over the whole graph, as in `models.json`, and with `from` `AG (from => EF cond)`: only
  the states where `from` holds are asked to reach one where `cond` does (docs/adr/0115, D9, the amendment of
  2026-12-11; `beacon_properties.scxml`).
- A condition reads a value a `sce-static` machine publishes, and a value its deployment supplies
  (`sce:from="deployment"`), a constant of the run the machine never writes (docs/adr/0115, D15, the amendment of
  2026-12-12; `deployed_reads_properties.scxml`), as the machine's model holds it, through the
  comparison the model compares its own values by (`static_terms::compare_read`), never a second encoding
  (docs/adr/0156, D17): a text is its code points (`holder === 'ann'` is `obs.data.holder = <<97, 110, 110>>`),
  compared by equality alone, and `len(holder)` is the length the model computes of it; a value of an enumeration
  is its variant's name, compared with `Alias.variant` or a number of the enumeration by equality alone; `null` is
  the absent value of an optional value alone (`since === null` is `~IsPresent(obs.data.since)`), and a value it
  is compared with is present and equal; a field of a record is read by a name its schema declares
  (`slot.number`). A string compared with a text is read as a text, and elsewhere as an event's name; a map of a
  refinement (`<sce:map>`) writes a text it gives by `value` as a text, its code points, as the promise holds one
  (`value=""` is `<<>>`, never the TLA+ string `""`; docs/adr/0214, the amendment of 2026-12-11). The fixture's
  `published_values.scxml` is judged so, one properties document of each kind.
- `<sce:invariant id cond>` (ADR 0115, D16) is an invariant of the machine's own state: its condition is read by the
  same translation, of the states and of every `<data>` the machine holds, published or not, and of nothing else
  (`_event`, `sent()`, `called()`, `previous()` and an observer are refused by name). It is judged as an
  `<sce:always>` is, each part made stronger and each alteration of `--coverage` held to it, and its verdict is reported and recorded by its
  id apart from the guarantees' (`invariants` of the record). It is no guarantee: no discharge rests on one, and the
  properties of a deployment state none. The fixture's `published_values_invariant_properties.scxml` holds two of the
  count the locker keeps to itself.
- An assumption reads only the event that comes (`_event.name`): an `<sce:always>` of it is a condition each event that
  comes meets, an `<sce:recurs>` one that keeps coming. One that reads the machine is refused by name
  (`formal/property-refused`), as is a guarantee that reads nothing of it. An `<sce:always>` assumption may also tie
  what comes to what the machine sent by counts of what crossed its interface (docs/adr/0214, D12):
  `cameCount('<event>')`, the events of that name that came before the one now coming, and
  `sentCount('<destination>', '<event>')`, the sends of that event to that destination so far, each compared with
  another count alone. An `<sce:always>` guarantee may read them too, what came being what had come when the
  macrostep it observes began. Three history variables hold them (`sentSoFar`, `cameSoFar`, `cameBefore`), and a
  count of what was sent is held one past the most events that come, which no comparison with what came can tell
  apart from the count itself. An assumption may compare two counts of what came, the order the machine is given
  events in, and a guarantee two counts of what was sent, the order it sends in (docs/adr/0214, D16): such a
  guarantee reads nothing else and is read at each send out of the session, after the counts as the step that told
  it began (`sentBefore`) and the sends of that step up to it, where no count it compares is held; a run of
  `SentCountsUnheld` says whether the search reached the hold, which a verdict that holds then names (*the most
  sends of an event an order of sends counts*).
- Each guarantee that holds is judged again with each part of it made stronger, false under an even count of negations
  and true elsewhere; one that still holds is vacuous, and refused.
- A verdict says no more than was judged: *holds of the whole space*, *holds within* the bounds the search reached (the
  most events from outside, and `integer-range` where a step of a `sce-static` machine was withheld because what it
  would compute leaves TLC's integers), *violated*, *vacuous* or *not judged*. A `<sce:possible>` that fails where a
  bound was reached is not judged, since the bound may be what cut the way. Every macrostep must end, under every
  document. A machine whose model writes a literal past TLC's integers is run by no TLC, each such literal named
  (`formal/tool-unavailable`): Apalache is the route to a verdict on it (docs/adr/0156, D17).
- **A machine written against a feature model** (ADR 0057) is judged as one variant: the exploration names the
  features the machine is built with as the `features` of its `<sce:machine>` (empty for the variant with no feature
  on), and the judge reads the machine through the projection `generate --features` reads. An exploration that names
  no variant of such a machine is refused (`formal/declaration`) with the features its conditions name, and a feature
  its feature model does not declare is refused by the projection, as `generate` refuses it. The machine's digest is
  of its document and the features it is built with, so a verdict is of one variant.
- `--record` writes the judgement with the digests of the machine, the properties and their observers, the exploration
  and the judge (`schemas/sce-formal-verdicts.v1.schema.json`); `--recorded` reports a recorded one instead of judging,
  and refuses it when a digest moved: a verdict of another digest is none. The digests are of the documents, and name no
  deployment: beside `--deploy` both are refused (`formal/declaration`).
- **An environment that waits** (D15, amended 2026-11-29). `<sce:arrival when="settled"/>` in a properties document's
  `<sce:assume>` states that the host gives the machine its next event from outside only when it is settled: running,
  its macrostep ended, its external queue empty (Appendix D's `Settled`). The model is judged with `ArriveSettled` TRUE,
  under which `Arrive` and `Due` wait for `Settled` and `arrived` stays 0, so the exploration of such a document names
  its events and no `most`, and one that names a `most` is refused (`formal/declaration`), as is an exploration of any
  other document that names events and no `most`. The capacities of the queues bound the search instead: the document's
  `sce:scheduler-capacity` the delayed sends waiting, its `sce:capacity` the external queue. Every step of the
  interpreter is held within them; a step that would pass a declared one is *violated* (`the queues stay within their
  declared capacities`), since the runtime refuses it, and where the document declares none the search bounds the queue
  at 2, named as a bound reached. A judge given the deployment that places the machine (`--deploy`, as `generate`
  takes it) reads the machine `generate --deploy` renders, so a document that declares no `sce:capacity` has the
  capacity its deployment's scheduler gives its event queue (`scheduler.default_event_queue_capacity`): a declared
  one, which the module names the deployment's. The fixture's `volley.scxml` sends itself two events at once and
  declares none: as written nothing is said of a capacity, placed by `volley_deploy.yaml` (two) its queue stays
  within its capacity, and placed by `volley_tight_deploy.yaml` (one) the step that sends the volley is violated.
  Every such document also guarantees that the machine settles again (`SettlesAgain`,
  `[]<>(Settled \/ phase = "end")`, reported as `the machine settles again`), judged with the interpreter's weak
  fairness: a machine that keeps its external queue from emptying is violated with the run to the cycle. A delayed send
  still comes under it: events that come each time the machine settles take a pending send's turn away each time it
  comes, and the environment is strongly fair to each send pending, by its mark, so a send held for ever is from some
  point never one that may come due. The fixture's `supply.scxml` judges a guard whose deadline an event from outside
  never cancels, and `supply_rearmed.scxml` the same guard armed again by each such event: the deadline comes in the
  one, and in the other each event may cancel it before it is due, a run time passes in, so the guarantee is violated.
  The element is
  listed with every verdict as not discharged, as `<sce:arrival when="settled"/>`. A model whose configuration takes
  `RunToCompletion` out is judged with `ArriveSettled` FALSE (`models.json` refuses it otherwise). A run of a model
  judged with `ArriveSettled` TRUE that the model refuses, and that is a behaviour past that step where events arrive at
  any moment, is reported by `sce-codegen formal traces` as the assumption broken at that step and is judged no further.

- **A violation is a scenario** (D15, and D8's converse). The properties module names each kind of step by an action of
  its own (`PStart`, `PEventless`, `PInternal`, `PExternal`, `PStop`, `PArrive`, `PDueAny`), so the behaviour TLC
  reports says which step of Appendix D each state was reached by; `sce-build/crates/formal/src/formal/behaviour.rs` reads it back as
  a run in the run trace format, with the events the environment put on the external queue as its `inputs` (each an
  `arrive` or a delayed send come `due`, after the count of steps over when it came; one that came to a child names it
  by the ids of its invokes, `invoke`, docs/adr/0261, D5) and, for a run that ends in a cycle, the step the `cycle` starts at. The record holds it with the verdict; a violation whose behaviour is not read
  as a scenario is *not judged*, since no lane could show it is the code's. A `<sce:possible>` that holds has a
  witness, the run TLC finds to a state where its condition holds, held the same way. A `<sce:possible>` that fails
  has no run, and its scenario of the state from which it was lost is a step after this one. `--scenarios <dir>`
  writes each as `<req>.scenario.json` (`macrosteps.scenario.json` for a macrostep that does not end,
  `settles.scenario.json` for a machine that does not settle again, `capacities.scenario.json` for a step that
  passes a declared capacity).
- **Every lane replays it.** A lane's harness gives the machine a scenario's inputs, on a manual clock, with its trace
  port on, and records the run the port is told as `<req>.<lane>.json` beside it; `sce-build/crates/formal/src/formal/replay.rs`
  judges each such run to be the scenario's, step for step, the configurations as sets. Every lane replays the
  fixture's scenarios, each with the fixture's machine generated in its test tree and its trace port on (D8), and
  `sce-build/tests/a_scenario_is_the_run_of_every_lane.rs` holds each lane's runs to them without TLC:
  Rust (`backends/rust/generator-judged/tests/judged/a_scenario_of_the_turnstile_is_its_run.rs`), C11
  (`backends/c/tests/integration/test_a_scenario_of_the_turnstile_is_its_run.c`), C++
  (`tests/w3c/run_traces/AScenarioOfTheTurnstileIsItsRunTest.cpp`), Go
  (`backends/go/tests/run_trace/a_scenario_of_the_turnstile_is_its_run_test.go`), Kotlin
  (`backends/kotlin/tests/src/test/kotlin/com/sce/formal/AScenarioOfTheTurnstileIsItsRunTest.kt`), Python
  (`backends/python/tests/trace_port/test_a_scenario_of_the_turnstile_is_its_run.py`) and Swift
  (`backends/swift/tests/Tests/EcmaScriptMachinesTests/AScenarioOfTheTurnstileIsItsRunTests.swift`). An input whose
  event came to a child (docs/adr/0261, D5) a harness hands to the router the child was given, and every lane replays
  the placard's scenarios so (`child_scenarios/`). Each harness
  reads a scenario's `inputs`, gives each event by name and moves a clock it owns to the next deadline. A move makes
  every send of that deadline due at once, where the model's time (any pending send, at any moment) may make them due
  one at a time with steps between, so a `due` input that finds no send pending was given by the move before it, and
  gives nothing: the steps compared say whether it was. It gives an input once the machine has taken every step it
  can, so a scenario whose environment put an event on the queue in the middle of a macrostep that also sends to its
  own external queue, whose model made a later delayed send due before an earlier one, or made sends of one deadline
  due around another event, is one no harness replays as the model ran it, and the judge finds the runs part.
- **Coverage.** `--coverage` alters the machine in each way of a closed list (`sce-build/crates/formal/src/formal/coverage.rs`: a
  transition's condition made false, which takes it out, or made true; an action taken out; the event an action sends
  or raises changed to one no transition names; the value an `<assign>` writes changed, an integer by one more and a
  boolean to its negation) and judges every guarantee that held over each altered machine. A guarantee no alteration
  breaks is refused by name (`formal/property-refused`); an alteration no guarantee notices is listed, and the document
  has as yet no way to say why it may go unnoticed.

An observer reads the name of the event an observation took and its own data, and no more of the observation; a
property of a deployment (D12) and the watch beside a lane are the steps after this one. The formal-models gate judges
the fixture under `sce-build/tests/fixtures/formal_properties`: every form held, every form broken on purpose, a
vacuous guarantee, an assumption about the machine itself, the scenario of each violation and witness held to the one
committed under `scenarios/` (written with one worker, whose first violation of a level is one run), a guarantee
no alteration breaks, a wait for an event that keeps coming that is vacuous where arrivals are counted and holds of
the whole space where the environment waits, a deadline that comes there however often events come and one that
those events arm again and keep from coming, a machine that never settles again under that assumption, and a
machine whose queue is within the capacity one deployment gives it and passes the one another does.

An exploration names the values the environment gives a `sce-static` machine (docs/adr/0115, D15, its amendment of
2026-12-07): the data an event from outside carries (`<sce:value>` under its `<sce:event>`, a byte string written
`{"hex": "..."}`), the values a `<data>` the deployment supplies may hold (`<sce:deployed>`, chosen once at the start)
and those an input of the host may hold (`<sce:sampled>`, chosen anew as each turn opens), the moments a turn may
open at (`<sce:sampled data="_x.now_ms">`, never below the last turn's, docs/adr/0172, D6), and the records a payload a
host verifies may read as (`<sce:decoded schema>`, by the schema its `sce:payload` names; docs/adr/0170, the amendment
of 2026-12-09, item 9). A machine that reads the
instant and makes a send with a delay is judged with one clock (D3): its properties module keeps, by the mark of each
send pending, the instant the send may come due from (`dueAt`, the instant of the turn that made it and its delay in
whole milliseconds), and the send comes due only in a turn that has reached it, at any moment named from there on. A
send no moment named reaches waits for ever, where the model's time ends (`TimeEnded`), and a progress guarantee is
excused by it as by the most events. The fixture's `watch.scxml` is judged so: its timer never comes before its time,
never once cancelled, and at once only where its delay was computed as nothing. Each set that is not every
value of its kind is a bound a verdict that holds names. A list is written as the array of its elements, a map as the
array of its `[key, value]` pairs and a set as the array of its keys, in order (docs/adr/0108, D8), and a bound a
name carries is cut by the build's limit (`sce-codegen --limit NAME=N model ...`), which a verdict that holds names
too (docs/adr/0156, "Amended: D17's lists, maps and sets, a limit as a cutoff and an algorithm's records and lists as
built"). A deployment that generates under a limit gives `model` and each formal judge the same one, and writes its
limits once to do so: a limits file (`{"v": 1, "limits": {"NAME": N}}`) given to every command of the build as
`--limits FILE`, the ones that generate and the ones that judge alike, with a `--limit` of one command line laid over
the file's number for its name (docs/adr/0050, "Amended: a build writes its limits once"; "Moving a build to the
file" there says what a repository that gives `--limit` today changes). The document is
read by one judge whichever command reads it, so a document `generate` takes under `--limit NAME=N` is refused by a
`model` given no limit exactly as a `generate` given none refuses it, and the refusal of a value whose bound a name
carries names the limit (`sce-build/tests/a_document_is_judged_alike_by_generate_and_by_model.rs`). The same holds
of every input that moves what a statechart is: `model`, `formal properties`, `formal paths`, `formal quantities`
and `formal obligations` take `-I/--include-dir`, `--host-processor` and `--host-invoker` as `generate` and `check`
do, beside the limits and the features, and `--deploy`, the deployment that places the machine, as `generate` does:
its mutations of the model are applied by the function the build applies them with, and a document it places no
machine on is refused as `generate --deploy` refuses it (docs/adr/0156, "Amended: a lift is a choice made as a turn
opens", the table of inputs).

What a `<sce:lift>` reads is the environment's too (docs/adr/0163, D15, "As built, 2026-12-08"): the model reads no
text, and chooses as each turn opens whether the text is read and as what. `<sce:sampled data="V">` of the variable
`V` a lift writes names the values a text may read as, each in the saved form, and a lift into a variable with none
named is refused by name; `<sce:sampled data="W">` of the variable `W` its refusal is kept in names the refusals,
and with none named a lift is refused once by each code, with no path, no bound and no offset. Every lift into `V`
through one turn reads the one choice. Each choice multiplies the states a turn opens to by the values and the
refusals it ranges over, so an exploration of a machine with several such variables names few of each.

A lift by `schema` takes no choice on a text the build knows the reading of (docs/adr/0163, D15, "A violation
through a lift"): the text printed of each value named for `V` (one compact JSON object, its members ascending by
name, a 64-bit integer the quoted text of its digits, a byte string its quoted Latin-1 text), which reads as that
value, and the two texts written to be refused, the empty text (`notJson`) and `[1]` (`notObject`), each where the
refusals hold one of that code with no path, no bound and no offset. A run that breaks a property through such a
text is a scenario every lane replays, and it is judged as any other violation is. So an exploration that wants a
violation through a lift judged names, as the text the event carries, the text printed of a value it names for the
lift. A run in which a lift read any other text took the model's choice and is *not judged*: its verdict names the
variable, what was taken (a value, or the refusal of which code), the texts the build knows the reading of, and what
it writes no text of and why (a value that holds a text with U+0000, a refusal of a code no text is written for, a
refusal that names a place).

A lift through a text codec (`codec="Alias"`) takes no choice on a text the build reads by the codec's plan, which it
walks itself (`sce-build/src/forge/grammar_walk.rs`): the text the grammar prints of each value named for `V`, kept
where it reads back as that value; a text written to be refused, the first of each code (the empty text, and a named
value's text with a number one past its range, a text one byte past its bound, or a list one element past its bound
or one short of its least count), read as the record a lane writes of it, its place, bound and offset with its code;
and every text the exploration itself names, in the data of an event (`<sce:outside>`) or in a value the deployment
supplies (`<sce:deployed data>`), read as it stands. So an exploration that wants a violation through such a lift
judged names the text as its source writes it (`1.4.0-beta.2`) in the event's data, and one value for `V` so that
the lift has a choice for every other text. The verdict that is not judged names, through the codec, a value whose
text does not read back as it (one the codec's encode refuses), each code no text is refused with, and a codec whose
plan the build read none of.

An algorithm a condition or a block calls is written into the machine's flat module as the operator its body is
(docs/adr/0156, "Amended: D17's byte strings, values given and algorithms as built"). The fixture's `cantp.scxml`, a
connection of ISO 15765-2 transport, is judged both ways: its four guarantees hold within its exploration, and the
variant built with `relay-every-request` breaks CANTP-1.

**A machine that sends out of its session** (docs/adr/0214). A machine's model is an open system: an event from outside
is its input, and a `sce-static` machine's `<send>` to another machine (`target="#_parent"`, `"#_<invokeid>"`,
`"#<peer>"`) is its output. The step that makes the send tells it among its calls (`told.called`) as the variant
`Send`, a record of where it goes (`to`, the target as written), the processor it goes by (`via`) and its event with
the data it carries; a `<content expr>` that names a record a place holds (the payload a transition is on,
`_event.data`, among them) carries each field of that record, so a relayed value is in the model. The properties
module gathers the sends the steps of a macrostep tell (`sending`) and the observation at its end holds them (`sent`):
a condition reads one as `sent('<destination>', '<event>')`, with the fields its data must have after them where it
names any (`sent('#ledger', 'ledger.reserve', {seat: seat})`), a field of any kind the model holds, compared with what
is written for it as a condition compares a value of that kind: a string as a text or a variant's name, `null` as the
absent value of an optional field, a `<data>` of the machine as it holds it (`{answer: 'reserved', holder_id: holder}`;
the amendment of 2026-12-11, judged by the fixture's `keeper_refines_properties.scxml`). A `sent()` of a send
the machine never makes is refused by name, since it would pass for nothing. Whoever the machine sends to is its
environment, and the weakest one: nothing is assumed of what it answers or when, an answer is an event from outside
like any other, and each event the machine takes that the exploration gives none of is named as a bound of every
verdict that holds (`the events the machine takes that the exploration gives none of`). A `targetexpr` is a choice
among the values its `sce:targets` declare, by the text it computes: each value is the destination it would be as a
written `target`, and a text that is none of them raises `error.communication` and sends nothing. An `eventexpr`
that is a text or a choice among texts (`ok ? 'granted' : 'denied'`) is the send of each name under the condition
that chooses it; a name the session sends itself that no transition of the document could take is put on no queue,
as every lane drops it. One that reads a text `<data>` the document writes only with texts it writes (its `expr` and
each `<assign>` to it, nothing else writing it) is the send of each name the place can hold, chosen by the name it
holds. A send out of the session that waits (`delay`, `delayexpr`) is pending among the session's
delayed sends, in the one list a send to its own queues waits in (`Effects.tla`'s `CalledLater`), under its id,
which a `<cancel>` reaches as it reaches any; when it comes due the step tells the output (`Due`, the send's `out`)
and gives the machine nothing. Where the machine is at rest then, the properties module makes an observation of
that step, the states and the data as they were, no event taken (`ObserveDue`); inside a macrostep the send joins
those the observation at its end holds. Refused by name, each as a part of the `<send>`: an `eventexpr` that reads
its name from any other place, a `targetexpr` that may name a peer of a deployment, a
session's location (`sce://scxml/<id>`) that decodes to no text, and a `<content>` that is an XML document. A target
that names a session by its id (`#_scxml_<id>`, `sce://scxml/<id>`), written or among the `sce:targets`, is the
session itself or nothing (docs/adr/0214, S9 to S12): the model chooses the session's id once as it starts, among the
ids its targets name and one none of them names (`_x_sessionid`, a field of the model's own), and a send to the empty
id or to the id chosen is the session's own external queue, a send to any other `error.communication`. There is no
route by a session's id between the members of a deployment, and a product makes none. Where the document reads
`_event.origin`, and in every member of a product that holds an open machine, an event carries its origin
(docs/adr/0214, S13 to S19): the variant's value is `[data |-> D, origin |-> O]`, `O` the code points of the origin,
empty for an event raised or given by the platform, `sce://scxml/` and the session's id for one the session sends
itself, and for one from outside each origin the exploration names under its `<sce:event>` (`<sce:origin>`), refused
by name where the document reads it and none is named. A `targetexpr` over `mesh://<machine>/{instance}` is the
output `SendInstance` to the instance whose id the text it computes names. A `<content>` that is no record a place holds is the one value the event
carries, what its expression computes or the text a body spells, of one kind in every send of the event, refused
where the event is also given in another form (a schema of fields, a raise or a send of no value, the environment,
the platform, a seam call's answers among them), where an `eventexpr` computes its name, and where the value may be
absent or is of a kind other than an integer, a boolean, an enumeration, a text and a byte string. A `<send>` of a
type the
build declares its host serves (`generate --host-processor T`) is an output too, by that processor (`via` the type)
and to the target as written or to none; the model's reader is given the declaration where it is given the
features, `sce-codegen model <document> --host-processor T` and the `host-processors` of an exploration's
`<sce:machine>`, and a condition reads such a send by its target, or by the type where it names none
(`sent('x-desk-console', 'console.answer')`). Read without the declaration the send is refused as the type it is
(``a <send> of type `T` ``), the site a build reports as one no processor serves. The fixture's `console_desk.scxml`
hands a policy's answer on to a console so: CONSOLE-1 to CONSOLE-3 read what it sent, and the variant built with
`silent-refusal` breaks CONSOLE-1. A fact said into the
session's journal (`<send type="sce:journal" event="E">`, docs/adr/0114 D1) is both things it does in the macrostep
that says it: `E` with the entry's data on the internal queue, as a `<raise>` puts it, and one output, to no target
by the processor `sce:journal`, which a condition reads as `sent('sce:journal', 'E')`; the entry's valid time and
revision are no part of the event and are not modelled. A machine that follows a journal takes each entry as an
event from outside like any other, under the names its exploration gives. A scenario leaves the sends
out (it says the calls of the host a lane's run makes). A recorded run of a model that tells sends is held to the
calls of the host among what each step told, in the order told (`TraceHostCalls`), and an observed run's `send` to
the next output of the step, as a call is (ADR 0214 D11). The fixture's `sends_desk.scxml` asks a ledger
to reserve a seat, says the answer into its journal and hands it on to a clerk: SENDS-1 and SENDS-2 read what it
sent, SENDS-3 the fact it said against the value it then publishes, the variant built with `silent-request` breaks
SENDS-1, and judged with no answer explored its verdict names the answer as a bound, beside the fact itself, which
no run gives from outside.

**A call of the host the macrostep made** (docs/adr/0214, the amendment of 2026-12-14). A call of the host's
operation (`<sce:action name>`, docs/adr/0156, D17) is an output the step tells among its calls too, of either effect,
a duty and a notice alike, with nothing in the model for the host to answer. Where a condition reads one, the module
gathers the calls of that operation the steps of a macrostep tell (`calling`), as it gathers sends, and the
observation at its end holds them (`called`): a condition reads one as `called('<operation>')`, with the arguments
the call must carry after it where it names any (`called('announce', {name: flavour})`), each compared with what is
written for it as a field of a send's data is. A machine whose conditions read no call keeps no such variable. It is
what reads an action done in a state the machine passes inside a macrostep and never rests in, which `In()` of that
state cannot read, since an observation is made only where the machine is at rest: `In()` of a state the machine
leaves in the macrostep that enters it, by a transition of its own or of an ancestor's that waits for no event, no
condition and no guard of the host's, is refused by name wherever a condition reads it (`formal/no-translation`,
D25), rather than read as a state never reached. The fixture's
`common_cause.scxml` takes a fault, publishes the cause and, in the same macrostep, passes reinit, whose entry calls
`reinit_deserializer`, and CAUSE-1 asks that from wherever the cause is published an observation whose macrostep
made that call can be reached (`common_cause_properties.scxml`, no count of the calls kept in a `<data>`). It is
read wherever `sent()` is and refused where `sent()` is: of an operation the machine never calls, by name, in an
invariant and in an assumption. A count of calls (`calledCount()`) has no translation: what a count reads is what
crossed the machine's interface to and from its peers, which an assumption ties together (D12), and a call of the
host goes to no peer and is answered by no event.

**A deployment of machines** (docs/adr/0214, D6 to D8). A property no one machine states of itself, that two holders
are never one seat's at once, that what one machine sent another has acted on, is a property of the machines together.
A properties document and an exploration may be of a deployment (`<sce:deployment src>`, the deployment's YAML, where
`<sce:machine>` would stand), and `sce-codegen formal properties` then judges each guarantee over the product
of the machines the exploration names (`<sce:member machine exploration>`: a machine's name in the deployment and the
exploration it is judged alone with). The product's module instantiates each member's properties module, the one it
is judged alone as, over variables of its own (`M<k> == INSTANCE <document>Member<k>Properties WITH ...`), so a
member takes exactly the steps it takes alone. What a step of one tells as a `Send` to `#<member>` by the SCXML Event
I/O Processor is put on the wire between the two, and a delivery is the receiver's `Arrive` of the event the send
carries. A wire promises what the sender's binding declares and no more: it delivers in the order sent where the
binding declares `ordering: required` and in any order where it does not, and it may drop any event it holds unless
the binding declares `receipt: durable`; a transport that happens to keep order is not read, so a verdict that holds
is of every deployment with those bindings. A member's exploration names what its environment gives it, and an event
another member sends it is left out of what that exploration names, since in the product the sender gives it; the
exploration's `most` is then the most events that arrive at the member, from its environment and off its wires
alike, and `<sce:wire most>` the most a wire holds at once. A fact a member says into its journal
(`<send type="sce:journal">`) comes to each member whose deployment entry follows that member (`follows:`), off an
instance of `JournalService.tla`, what a reader of a journal may rely on (docs/adr/0214, D5): the step that says the
fact is the journal's `Extend` and the follower taking the next entry its `Take`, the follower's `Arrive` of the
event the fact was said with, so in the order said, each once, none passed and none lost, whatever the bindings
declare. `<sce:journal most>` is the most entries such a journal holds. The journal of a machine that is no member
and an observed stream stay the follower's environment's; a follower whose pool keys its sessions by a field of an
entry's data is refused by name, since the one session the product holds of it would take every entry, unless the
exploration holds it as a family. A link a member imports whose host opens its instances (`<sce:opened>`) is an instance of `LinkChannel.tla`, what its host may
post (docs/adr/0214, the amendment of 2026-12-09): the host's open, each frame handed on as its row's event or as a
refusal, and the close are each a step of the link's model and the member's `Arrive` of the event it posts, with a
value the member's exploration names, and a frame of an instance that is closed arrives nowhere; the engine's
promises of a link's frames (`DiscardStale`, and `LostStops`: a stream that lost where its frames start hands on
nothing more) are constants of the product's module, which every run gives TRUE. Whether a refusal can close its
instance (`RefusalKeepsOpen`) is the link's own and no promise: `FALSE` for a link that frames a stream by its
framer's header where a header can be refused, as its generated link writes the refusal's `closes` and stops
reading, and `TRUE` for every other link, each read as the link's own generation reads it
(`LinkKind::refusal_closes`). What a member
sends by a binding of `delivery: causal` is a change in the binding's group, whatever its route names, and comes to
each other member of the group's view off an instance of `CausalGroup.tla`, what a member of one may rely on
(docs/adr/0214, D6): the step that sends is the group's `Make`, and a member taking a change its `Deliver`, the
reader's `Arrive` of the event, so each change comes to each other member once and after each change its maker had
delivered. `<sce:group most>` is the most changes such a group holds; a machine of the view that is no member stays
the reader's environment's. A violation of a guarantee of a deployment is placed in the documents before TLC's account of it:
each step of a member at the lines of the transitions it took, each step of a link at the line of its import. A verdict that holds names each of those counts the search reached (the most events to
a member, by its name, `the most events a wire holds (1)`, `the most entries a journal holds (2)` and `the most
changes a causal group holds (2)`), each set of values a
member's exploration names, with the member's name before it, and `one session of the pool` or `one instance of the
open machine` for a member the deployment runs many of, of which the product holds one. An exploration that names a
member's `sessions` holds it as a family of that many (docs/adr/0214, the amendment of 2026-12-09): each session a
copy of the member's module, `m<n>` named `<member>[<index>]`, dormant until an event of a key no session serves
opens the least dormant one (a pool keyed by `data.<field>` reads the key from that field, one keyed by `client`
from the machine that sent the event) or the environment opens it (an open machine); each session sends on a wire
of its own; a condition that reads the member is stated of each session, and a possibility of one of them; an
event no dormant session is left for ends the search, which a verdict names as `the most sessions a pool holds`.
An instance of an open machine stands under the text of its index (`mesh://phone/1`), and a send to the route of its
origin is taken by the instance that stands under the id it names, with the sender's origin; to an instance that
ended, or to an id no opened instance stands under, the router holds it and the product drops it, and where every
one of `max_instances` instances is open the sender is given `error.communication` (docs/adr/0214, S16 to S18).
A send to `#<open machine>`, a journal kept by more than one session, a follower held as a family that reads no
key from an entry, and a follower that reads `_event.origin` are refused by name. A condition reads each
machine by its name, at that machine's last observation and once each machine it reads has made one:
`first.In('holding')`, `ledger.held`, `first.sent('#ledger', 'ledger.reserve')`, `cause.called('reinit_deserializer')`
(whose member's module gathers each call the product's conditions read of it), and the values a member publishes
as a condition of that member alone reads them (`left.holder === 'ann'`, `len(left.holder)`,
`right.mode === Mode.busy`, `left.since !== null`, `left.slot.number`), `Mode` naming the enumeration every member
that imports one under it imports, where no member is named `Mode`. A guarantee is written in any
form one of a machine is and judged as that form is: `<sce:always>` and `<sce:step>` as invariants of the product,
`<sce:recurs>` and `<sce:leads-to>` as properties of it, and `<sce:possible>` as `AG EF` over its graph, with no
witness written, a witness being a scenario of one machine. In an `<sce:step>`, `previous(e)` reads each machine
`e` reads at the observation before that machine's own last, the members taking their steps one at a time, and the
condition says nothing until each machine it reads has made two. A guarantee that holds is judged again with each
part made stronger, as one machine's is. A guarantee of progress is judged with what each binding promises and no
more, and the report says with what before the verdicts (`progress is judged with: ...`): no member's interpreter
is starved and each delayed send of a member comes due, as where a member is judged alone; a wire whose binding
declares `receipt: durable` delivers what it holds (`ProductLiveSpec` states weak fairness of the delivery of the
event it has held longest), and one whose binding declares none is owed nothing, so it may hold or drop an event
for ever; a member that follows a journal goes on taking its entries; a member of a causal group goes on taking the
changes the others make; and the environment is owed no arrival. A behaviour that ends at a bound of the search
satisfies a progress guarantee as written (`ProductBoundReached`: a member's own bound, the count of a member that
withholds what a wire, a journal or a causal group holds for it, a wire, a journal or a causal group at its most),
and a verdict that holds names the bounds reached. Refused by name: an `<sce:assume>`, an
observer and a refinement on the properties of a deployment, `_event` in a condition and a `previous()` outside an
`<sce:step>`, and `--record`, `--recorded`, `--scenarios` and `--coverage`, which are of one machine's judgement; a
member that sends another with no binding for it, an exploration that names no `<sce:wire>` where members send one
another, no `<sce:journal>` where one follows the journal of another or no `<sce:group>` where one reads a change
another makes in a causal group, and a member another sends that names no `most` are problems of the declaration.
That every macrostep of a member ends is that member's own judgement and
is not judged again over the product. This is the product at a named cutoff; what one machine assumes of its peers
is discharged by composition, below. The fixture's
`holders_deploy.yaml` runs two desks and the ledger they ask: HOLDERS-1, that the two desks are never both holding,
holds of the product within the most events to each machine, and the ledger built with `double-grant` breaks it.
Its `shelf_deploy.yaml` runs a stock that keeps a journal and the tally that follows it: SHELF-ORDER-1, that the
tally reads no removal before the addition it removes, holds of the product because the entries come in the order
said, where the tally judged alone, given them in any order, breaks; the stock built with `phantom` says a removal
first and breaks it. Its `talk_deploy.yaml` runs an asker, an answerer and a reader in one causal group:
TALK-ORDER-1, that the reader delivers no answer before the question it answers, holds of the product because the
answer is made after the answerer delivered the question, where the reader judged alone, given the two in any
order, breaks; the answerer built with `eager` answers a prompt before any question and breaks it. Its yard
(`guard_deploy.yaml`, below) is judged for what comes of a revocation, the post built
with `hasty`, each guarantee in a form of its own (`guard_revocation_properties.scxml`): that the post comes to be
shut once the gate is closed (GUARD-REVOKE-1, an `<sce:leads-to>`) is violated there, where no binding promises a
receipt and the wire the gate revokes the post over may drop the revocation, and holds of
`guard_durable_deploy.yaml`, the same yard whose gate declares `receipt: durable` for the post; that the post
stands again and again unless the gate stays closed, that a gate closed at its observation before is closed
still, and that it stays possible that the post stands or the gate is closed hold of both.

**A machine that starts a child** (docs/adr/0214, the amendment of 2026-12-09, S20 to S28). The properties module of a
machine whose document invokes another holds each `<invoke>` of a SCXML document beside it, or of the standard library
by its name there (docs/adr/0261, D2), as a copy of that document's flat module, `C<n> == INSTANCE ... WITH` over the
variables `c<n>_...`, numbered in pre-order over the tree of invocations (`sce-build/crates/formal/src/formal/properties/children.rs`). Whether a child runs is a field of its parent's model,
`_x_invoked_<k>`, set as its start is handed to it (the copy starting at each literal its `<invoke>` hands it by a
`<param>`), cleared as its session ends and as its state exits; a send to
`#_<id>` with no delay is the output where the child runs and `error.communication` where it does not. A step that
starts a child or sends one an event puts the hand-off on `handing`, a hand-off is made only where no session below
its maker works, and a session steps only where nothing below it works or waits for a hand-off, so a child runs until
it is settled before its parent goes on, as the runtime's drive does. So the machine rests, for `MacrostepsEnd` and
`SettlesAgain`, only where `Clear` also holds, and a child whose macrostep never ends breaks `MacrostepsEnd` as the
machine's own would (S28). What a child sends `#_parent` joins its parent's external queue, its end puts
`done.invoke.<id>` after it, and the exit of the invoking state resets the copy and every copy below it. The machine's
step is owed only where nothing below it works (`PStepEnabled`), the steps inside it are fair (`ChildrenFair`), and a
behaviour that ends at a send with no delay to a child that a send of the same step before it ended judges nothing,
which a verdict names as `hand-off-withheld`. Every run holds the copies' queues to their slots (`CopiesNoOverflow`).
In a product a member's steps inside it are one action, `Inside<k>`. A scenario says the machine's steps and leaves
the children's to the lane; a behaviour in which a child's delayed send came due is refused as a scenario. Refused by
name: a document that invokes itself at any depth, each part of an `<invoke>` the copy does not hold (`srcexpr`, a
child in `<content>`, a value handed that is no literal, `autoforward`, `<finalize>`, `idlocation`, an id written
twice), a
child that chooses a value the environment gives, calls a seam or the host, sends out of its session to any target
but `#_parent`, its own children and, where the machine is judged alone, a peer (each target a `targetexpr` declares in
`sce:targets` read as one written) or to `#_parent` an event `eventexpr` computes, or is written against a
feature model, an event's origin read by either, a send with no delay to a child from an `<onexit>`, and a document that
sends to a child and, with no delay, to its own external queue. A child that sends to a peer (`#<name>`) may be sent any
event it takes by one. The exploration names those that come, in an `<sce:outside invoke="<id>" most>` of the child's own,
a child of a child by the ids joined by `/` (docs/adr/0261, D4): each comes at any moment the child runs, or, where the
environment waits, once the whole family has settled, onto the child's external queue by a step of its own,
`PChildArrive<n>`, and `most` counts those of one session of the child. Each event the child takes that neither its
parent sends nor the exploration names is a bound of a verdict that holds, "the events the child `<id>` takes that
nothing gives it" (D3). A scenario says each that came, with the child it came to (D5). Every other model of one document, the one
`sce-codegen model` writes among them, holds no child and refuses an `<invoke>` as before.

**A deployment by composition** (docs/adr/0214, D9). The product proves nothing past its cutoff and does not scale.
The other route judges each machine alone and composes what each keeps: the properties of the deployment name each
machine's own properties, its contract (`<sce:contract machine properties>`), and each discharge
(`<sce:discharge assume of by from>`: the assumption `assume` of the machine `of` is discharged by the guarantee
`by` of the machine `from`), and an exploration of the deployment that writes `<sce:composed/>` where
`<sce:wire most>` and `<sce:journal most>` would stand asks for it. Nothing is discharged that the document does
not name. Each member is
then judged by the judge of one machine, over the exploration named for it: its contract, and after it each
guarantee of the deployment that reads it, which reads one machine by its name and may be of any form but
`<sce:possible>`. An assumption that is discharged is an `<sce:always>` of the event that comes, and a guarantee
that discharges it an `<sce:always>` over `sent('<destination>', '<event>')` alone; the module
`<properties>Discharge` states, for each machine that sends the receiver events, that every set of sends the
guarantee admits holds no event the assumption excludes, or, for a sender no discharge names a guarantee of, that
its document makes no such send. An assumption over counts (D12) is discharged by a guarantee that bounds what its
machine sent by what had come to it, each part a `sentCount()` at most or below a `cameCount()`, joined by `&&` and
`||`: the module states, as `Counted<n>x<k>`, that at every value of the counts where what came of each event is at
most what its one sender sent (no wire forges or repeats) and the guarantee holds of the sender's counts, the event
that comes is one the assumption lets come. The counts range from 0 to their number, among which every order of them
is found, and a comparison of two counts reads their order alone; an event two members send the receiver is
refused. An event is read by its name, so the implication holds whatever data it carries
and over any wire that forges nothing: the bindings' promises of order and receipt are not read. An assumption of the
order events come in (D16) is discharged by the sender's guarantee of the order it sends in, over the way its sends
go where that way keeps the order sent and loses nothing, a wire whose binding declares `ordering: required` and
`receipt: durable` or a journal the receiver follows where its pool takes every entry: `Counted<n>x<k>` states
the assumption at the sender's counts where it sent the event that comes, what came of each event the sender sends
by that way being what it had sent of it (`OrderKept<n>x<k>` the guarantee read there). Over a way that keeps no
order the discharge does not stand, the keys the binding lacks named, and a receiver that lets more events come than
its sender is a problem of the declaration (`order_properties.scxml` over `order_deploy.yaml`, and
`order_loose_properties.scxml` over `order_loose_deploy.yaml`, which promises neither). A change a member makes in
a causal group whose view names another member comes to it as an event of the group (D17), which forges and repeats
nothing, so it is discharged as an event off a wire is; a route of the group keeps the order of one maker and loses
nothing, so an order of sends is discharged over it as over a wire that keeps the order sent; and over counts
`Counted<n>x<k>` states the assumption at the maker's counts where it made the change, what came of its changes by
that route being what it had made, and what came of another member's changes in the group at least what had come of
them to the maker as the macrostep that made the change began, the change's past. The fixture's `talk_properties.scxml`
is judged so too (`talk_composed_exploration.scxml`): the reader's assumption that an answer comes only after more
questions than answers came is discharged by the answerer's guarantee that it answers no more than the questions
that came to it, by the order of the answerer's answers and their past, and the asker, with no contract, by its
document; the answerer built with `eager` breaks its own guarantee alone (`talk_composed_eager_exploration.scxml`),
and TALK-ORDER-1 is not judged. A machine whose
journal the receiver follows is a sender of it as well, by each fact it says, and a guarantee over
`sent('sce:journal', '<event>')` discharges an assumption of the follower (`shelf_properties.scxml`). A discharge
stands where the implication holds, the guarantee holds as its machine was judged alone and every macrostep of that
machine ends; a circle of discharges is sound because each side is a safety property and a guarantee holds one
step longer than the assumption it stands under (Abadi and Lamport 1995). The report says each machine's own lines
with its name before them, then `discharged: ...` or `not discharged: ...: <why>` for each, what each machine
still assumes, and for each guarantee of the deployment its verdict and what it rests on: `holds of the deployment
at every size of it, by composition: ...`, within the bounds each machine it rests on was judged alone within, each
named with its machine, and with no count of sessions and no most of a wire among them. A guarantee that rests on a
discharge that does not stand is not judged, and so is one its machine breaks alone, since alone a machine is given
every event its exploration names and its peers may give it fewer: the product is what finds a violation. A
guarantee of the deployment that reads several machines (D13) is an `<sce:always>` over each machine's states, its
sends by where they go and their event, its calls of the host by their operation (the amendment of 2026-12-14; one
held to the arguments it carries is refused by name), and the boolean `<data>` it publishes: the module states, as
`Joined<n>`, that wherever every `<sce:always>` guarantee of those machines that reads no more than that and the counts of what
crossed its interface holds, and what came of each event to a machine is at most what its one sender sent, the
guarantee holds; it holds within the bounds those machines were judged alone within, and is not judged where one of
their guarantees does not hold alone, where a discharge it rests on does not stand, or where the statement does not
hold. An `<sce:recurs>` or an `<sce:leads-to>` of the deployment that reads several machines (D18) is stated, as
`Joined<n>Through<j>`, through each guarantee of progress of a machine it reads that reads no more than a statement
ranges over: wherever the premises hold, the member's condition (or its `unless`) implies the guarantee's, and of an
`<sce:leads-to>` through one of the member, `from` implies the member's `from` and the member's `to` implies `to`;
it holds through the first that holds and whose guarantee holds alone, which the second line names, and is not judged
where none does. An `<sce:step>` of the deployment that reads several machines (D19) is stated as an `<sce:always>`
is, over each machine's observation before its last too: there each `<sce:always>` guarantee of the machine that
reads no count holds, and each `<sce:step>` guarantee of the machine holds of the two. An assumption that an event
keeps coming (`<sce:recurs>`, D14) is discharged by the guarantee of each sender a
discharge names that an observation whose sends meet a condition keeps coming (an `<sce:recurs>` with no `unless`
over `sent()` alone) and by the channel between them, the third part of the argument: the module states, as
`Progress<n>x<k>`, that every set of sends the condition admits holds an event to the receiver the assumption says
keeps coming, and the channel is owed the delivery of what it holds, a wire whose binding declares `receipt: durable`,
a journal the receiver follows where its pool takes every entry or a route of a causal group whose view names the
receiver (D17); over one that is not, the discharge does not
stand, the key the binding lacks named. Progress is discharged in no circle of discharges of progress (Abadi and
Lamport 1995): a discharge on one is refused, each discharge of the circle named, and the product judges it; a circle
through a discharge of safety is none, since a guarantee of safety rests on no progress.
`guard_rung_durable_properties.scxml` discharges the gate's assumption that a check keeps coming by the bell's
guarantee over the durable wire of `guard_rung_deploy.yaml` (`guard_rung_composed_exploration.scxml`), and
`guard_rung_properties.scxml`, over `guard_deploy.yaml`, where the wire may drop every check, does not. Refused by
name: a guarantee of the deployment that reads several machines as an `<sce:step>` or reads an integer `<data>` or the
data a send carries, an `<sce:possible>`, a discharge of an event that keeps coming on a circle of such discharges, a
discharging guarantee of another form or one that reads more than what was sent,
and an event a member sends that its receiver takes by no transition; an event
a member sends that its receiver's exploration gives none of is a problem of the declaration. The fixture's
`guard_deploy.yaml` runs a post and the gate it guards, each of which keeps silent as long as the other does, and
a bell with no contract that tells the gate it was checked: `guard_properties.scxml` is judged over the product
(`guard_exploration.scxml`) and by composition (`guard_composed_exploration.scxml`) and holds both ways; the post
built with `hasty` breaks GUARD-1 in the product, and by composition breaks its own POST-1 alone, so the gate's
assumption is discharged by nothing and neither guarantee of the deployment is judged; and with the bell left out
of the members (`guard_composed_pair_exploration.scxml`) what it sends the gate is read by nothing, and neither is
judged. The fixture's `lend_deploy.yaml` runs a keeper that lends one thing and the holder it lends it to, and
`lend_properties.scxml` promises that the keeper is never free while the holder holds it, a guarantee of the two
that neither states of itself: it holds over the product (`lend_exploration.scxml`) and by composition
(`lend_composed_exploration.scxml`), from the keeper's guarantee that while free it has lent no more often than the
thing came back and the holder's that while holding it has handed it back fewer times than it was lent it; the
holder built with `hasty` breaks it in the product, and by composition breaks its own guarantee alone, so the
guarantee of the two is not judged.

## A machine's paths as its tests (D16)

`sce-codegen formal paths --properties <document> --exploration <document> --suite <dir>` chooses the paths of a
machine's model that every lane replays as its tests (`sce-build/crates/formal/src/formal/paths.rs`, docs/adr/0156, D16 and its
amendment). The method is the trap property's (Gargantini and Heitmeyer, 1999): each row of the machine's transition
table, a written transition by its source state and its place among that state's transitions, is a goal, and its trap
says that the goal is never met where the machine is quiet. TLC's counterexample to a trap, searched breadth first with
one worker, is a shortest path to the goal and the same on every machine.

- **The properties module records what a path meets.** Written for paths alone (`properties::write_meeting`), it
  carries a history variable `met`, the rows the steps since the machine was last quiet fired; quiet is
  `Settled \/ phase = "end"`, so a path ends where its last macrostep has ended and the run a lane replays ends there
  too. The judged module (`properties::write`) has no such variable, so a verdict is not moved by the paths.
- **Greedy selection.** The goals are taken in the table's order; a goal a path already chosen meets is not searched
  again and is reported as taken by that path. A path's length is its steps and its inputs.
- **A row no path reaches is named with what cut it**: *not reached within* the bounds the exploration's search
  reached, or *not reached: no path takes it in the whole space*. A trap TLC did not answer is `formal/verdict`, and no
  suite is written; a selection that comes back empty (a machine with no row, or none a path within the exploration
  takes) is `formal/no-paths`.
- **The suite** is `suite.json` (`schemas/sce-formal-paths.v1.schema.json`, pre-release): the digests of the machine,
  the properties and the exploration, each goal's outcome and each path's name, length and the goals it meets. Each path
  is `<name>.scenario.json` in the run trace form, written as a property's scenario is, and each lane's harness
  replays the directory as it replays `scenarios/`, recording `<name>.<lane>.json` beside it.
  `sce-build/tests/a_scenario_is_the_run_of_every_lane.rs` judges the committed suite by
  `paths::judge_replays`: of the documents as they are, every path the run of every lane, and a lane that replayed
  none of it refused by name (`formal/no-paths`). A machine that holds a decimal is generated on Rust alone
  (docs/adr/0162, D12 and D13), so what its model finds is replayed there and on no other lane.
- **The paths find a fault.** The Rust lane replays every path on the turnstile with one transition taken out as the
  coverage judge takes it out (`turnstile_altered.scxml`), and the paths whose runs part are exactly those through it.

The formal-models gate chooses the fixture turnstile's paths and holds them to the suite committed under `paths/`,
and asserts each row's outcome and the length of its shortest path for the turnstile, the turnstile searched with one
event from outside (two rows cut by that bound), and the door built as each of its two variants.

## Theorems, bounded and for every size (D3)

An inductive invariant `Inv` of a theorem `P` is three obligations, each checked by Apalache symbolically over every
state the predicate it starts from allows, not only the reachable ones: **base**, `Init` implies `Inv`; **step**, a step
of `Next` from a state that satisfies `Inv` ends in one that does; **implies**, `Inv` implies `P`. Then `P` holds after
executions of every length, at the parameters of the configuration the run names. Each invariant has runs that take a
part out, in which the obligation they name fails, so it shows what it stands on as every property does (D5).

| Theorem | Record | Invariant | Holds at | Fails without |
|---|---|---|---|---|
| a request takes effect at most once (`AtMostOnce`) | ADR 0113, D4 and D5 | `AtMostOnceInductive`, `OpenInstances.tla` | `OpenInstances.cfg` | `Records`, `GcDurable` (step) |
| a follower misses nothing (`NonePassed`, `FollowedOnce`) | ADR 0114, D3 and D4 | `FollowerInductive`, `EventJournal.tla` | `EventJournal.cfg` | `Horizon`, `CursorAtomic` (step) |
| each queue in order, once, nothing lost (`InOrder`, `AtMostOnce`, `NoLoss`) | ADR 0147, D2 | `QueueInductive`, `EngineInbox.tla` | `EngineInbox.cfg`, `EngineInbox_never_closes.cfg`, `EngineInbox_bounded.cfg` | `TakeOut`, `AddressAtPost`, `Lookup` (step) |

What each says, and what is **bounded**:

- **Every other property is bounded**: TLC explores every reachable state of a configuration, so it holds at that size
  after executions of every length, and says nothing of a larger size.
- **The three theorems above hold for every length at the sizes named**, which TLC's whole exploration of the same
  configurations also gives. What the invariant adds is the reason, checked over every state it allows: a hole in the
  argument is found even where no reachable state shows it, and a change to the protocol that keeps the theorem but
  breaks its reason is seen. The step's cost follows the size of one state and not the count of reachable ones, so a
  size TLC cannot explore is checked by naming a larger configuration in the invariant's runs.
- **One is proved for every size, the follower's.** That is TLAPS's (D3), which the owner approves per theorem
  (ADR 0115, Questions decided at acceptance, 1). Decided per theorem, with the reason:
  - *At most once*: **not worth its upkeep.** The model has seventeen actions over sets of records, with a cardinality
    bound and a choice of the least number waited on, and it moves with ADR 0113's steps 4 and 5; each move would prove
    again obligations whose number grows with the actions. The argument is per request of one instance (one name, and
    what ran is kept), so a larger size costs Apalache time and no upkeep.
  - *A follower misses nothing*: **worth its upkeep, and owed.** It is what every follower of every deployment
    relies on, its argument is linear arithmetic over positions and one holder of a fence per session, which TLAPS's
    SMT back ends discharge, and the protocol of ADR 0114 has landed. The theorem `EventJournalProof` of `models.json`
    (ADR 0179) states `FollowerInductive` for every size, and no run has proved it whole, so the manifest owes it (ADR
    0179, "Amended 2026-12-14: a theorem written and never proved is owed"); its parts are named in `EventJournal.tla`: the type invariant
    `JournalTypeOK` by a fact of each variable and the lease by three facts of a session, each a cell of its own (ADR
    0221, D1 and D2), with every part of the protocol in (`EventJournalAssumptions.tla`, the one module that assumes
    anything) and the lemmas of `EventJournalLemmas.tla`, each of which assumes the facts of type it reads by their
    names; its run without `CursorBelowOpen` must leave the commit's step unproved.
  - *The inbox's order, once and no loss*: **not worth its upkeep.** The tree is two sessions by construction, and the
    sizes are the inputs and own events, which the argument treats one at a time (what a session linearized is its
    queue, then its inbox); a proof over sequences for every count costs more upkeep than Apalache at a larger count.

A model is written in the fragment both tools read. Apalache types every definition, so a model extends the standard
module `Apalache` where a sequence is built from a set (`MkSeq`), a sequence variable is given a value (`Gen`) or a
recursion is written as a fold (`ApaFoldSeqLeft`, `ApaFoldSet`: Apalache reads no `RECURSIVE`), and the standard
module `Variants` where a value is one of several shapes (an event: `Variant`, `VariantTag`, `VariantGetOrElse`); TLC
reads both from the pinned Apalache, and `sce-codegen formal install` refuses a place that holds the release without
them. The semantics reads its two folds through the module `Iteration` the judge writes (`FoldSeqLeft`, `FoldUpTo`):
TLC and Apalache read Apalache's own, and tlapm each defined by a function defined by recursion over the naturals, since
it reads neither `Apalache.tla` nor an operator declared `RECURSIVE` (ADR 0179, "Amended 2026-12-06: the proof side
reads core TLA+"). tlapm proves the equations Apalache's definitions state of each fold with every theorem that reads
them, and `IterationLaws` holds the two texts to one fold under TLC. `Iteration` gives the sequence of a function's
values at `1..n` too (`SeqOf`: `FunAsSeq` in the checkers' text, the function itself in tlapm's, held to one sequence
by `SeqOfAgree`), which a module a theorem reads builds a sequence by in place of `MkSeq` (`ByPos` of
`EventJournal`). So no module a theorem reads extends `Apalache` or
declares an operator `RECURSIVE`, which the judge of theorems refuses by name. Two rules of the fragment hold every module a document's model is flattened with: no
numeral past TLC's range, which TLC refuses as it reads the module even where it is never evaluated (a larger value is
a product of numerals TLC reads, formed only where it is evaluated), and no two definitions, a `LET`'s among them,
of one name, which Apalache refuses once it flattens the modules into one specification
(`the_semantics_is_read_whole_by_both_checkers`). What an `EXCEPT` that reads `@` is applied to is a name, a `LET` with
no parameter where it would be a record or a call: TLC binds `@` to the value, and Apalache writes it out once for each
`@`, so a record written there is a copy of what it holds at each, and a chain of such steps a power of them
(`an_except_that_reads_its_old_value_is_applied_to_a_name`; docs/adr/0115, D15, "Labelled by the alias"). Each constant
and variable carries Apalache's type in a comment (`@type:`), which TLC reads as a comment.

What is derived from constants alone is defined where TLC evaluates it once. TLC evaluates a constant definition
before it explores only in a module that is not instantiated with parameters, and a definition of `AppendixD`, which
is, again wherever it is read. So `AppendixD` folds over no table: it is given the structure of a document's tables
(`Structure`: each state's ancestors, the rows it writes, its initial and default row), which the document's module
defines as `StructureOf` its own tables (`DocumentTables.tla`) and `TablesHold` holds to be so. A fold there ran at
every test of ancestry, at the bottom of a step, and `W3CTest388`'s step to its deep history ran TLC out of stack.

A document is three modules (ADR 0156, step 2a, item 12, and D4 as built). `<Doc>Assumptions.tla`, written by
`sce-codegen model --assumptions`, declares the constants a run gives but `Root` and `Outside` and assumes their
types and the capacities' range; the flat module extends it and assumes nothing itself, so a theorem of the flat
module rests on it alone (ADR 0179, "Amended 2026-12-04"). The flat module holds D4's `TypeOK` and one bound
invariant per bounded structure, and writes `Next` one disjunct a named action. `<Doc>Flat.tla`, written by `sce-codegen model --flat`, holds
the document's tables as definitions and Appendix D evaluated over them ahead of the checker, a partial evaluation
(Jones, Gomard and Sestoft 1993): the configuration is the characteristic function `active`, each history's value is one
too (`recorded`), and each step is a fixed chain of definitions with no fold, no set built under a condition and no row
read through a symbolic index. Apalache reads it alone: over tables it cannot see as literals every fold of `AppendixD`
unrolls to the capacity of its sequence and every set built under a condition merges both branches, and one step of a
document of three states did not finish its translation. `<Doc>.tla` extends it, defines `Structure`, and instantiates
`AppendixD` over the same tables by substitution (`Kind <- DocKind`, `Guard <- RefGuard`), as the reference `Ref` and as
the promise; `AppendixD`'s `configuration` and `historyValue` are the flat module's definitions of the same names, the
sets its functions are, which is the refinement mapping. TLC checks `Refines`: the promise's `Spec`, and at every state
each step of the flat module is the reference's (`Agrees`; translation validation, Pnueli, Siegel and Singerman 1998),
so a fault of the generator is a red run of the document (`every_instance_of_appendix_d_substitutes_every_table`). A
configuration gives no table.

A model may name **candidate invariants** instead of writing the inductive one (ADR 0156, D9): its `houdini` entry in
the manifest names them, the actions of `Next`, and what a step starts from: a bound (`gen`) within which the module the
judge writes gives every variable any value of its type by Apalache's `Gen`, so the model reads no `Apalache` for it, an
operator of the model that types the variables (`types`), or both. The judge finds their largest inductive subset by
Houdini (Flanagan and Leino 2001): it drops each candidate an initial state violates, then, round by round, each
candidate a step of one action breaks from a state that satisfies every candidate left, until a round drops none, and
checks what is left against `Next` itself once more. Apalache decides each obligation at the configuration's constants.
Every action of a round is asked of the whole set the round starts from, so the checks of a round are made at once,
`--jobs` of them (`auto`: as many as `--workers` gives processors, and memory for each), with `--memory` divided among
them; what is reached, and what dropped each candidate, is the same however they are scheduled. The manifest records the
subset (`formal models --record` writes it), and a recorded subset that is no longer the fixed point is refused. A
candidate a holding run checks holds for every length at that size where it is in the subset, and is reported as not
judged, with its counterexample to induction, where it is not; a person adds the candidate that keeps it. Each entry
names a run with one candidate of its subset taken out, which must take another with it, as every part shows what it
stands on (D5). A generated flat module carries its candidates (each part of `VariablesTyped`, the bounds, `NoOverflow`,
that no state is active before the start or after the stop (`InactiveBeforeAndAfter`), the parts of
`LegalConfiguration`, the orders and the verdict) and `sce-codegen model --houdini` prints its entry, whose bound is the
longest text the document holds. The fixture `sce-build/tests/fixtures/formal_houdini` is a counter whose bound on `y`
is inductive only beside `x = y`.

A statechart that calls a seam (ADR 0170, the amendment of order step 8) is composed with the seam's contract as its
environment: each call is a step of the semantics, `Call`, that takes any answer `Invoke` allows from the state the
seam is in (`services`), the contract read by the one translation the contract module writes it in
(`sce-build/crates/formal/src/formal/seam_model.rs`). The precondition is the chart's obligation, `CallsKeepPreconditions`, checked at
every call; the chart's own properties are judged under the seam's guarantee, the part `SeamsKeepContracts` of the
document's flat module, whose run without it shows what they rest on. The fixture
`sce-build/tests/fixtures/formal_seam_call` is such a chart, judged by its own manifest. A host-run `<invoke>` of a
feature a standard seam states (ADR 0170, the amendment of 2026-12-09) is the call of the seam's operation, read the
same way with its contract as the host's promise and no clause checked at the call: its completion carries the host's
result, its outcome `invalid_argument` is the refusal (`error.execution`, no completion), and the completion is put on
the queue at the call, as a host that answers in the start puts it. A host-run `<invoke>` of any other feature, or one
that names `sce:payload`, stays refused by name. A call of a seam operation that waits (ADR 0243 D1) is made at its
start, and its completion is held until the environment's step `Complete` puts it on the queue; `waiter.scxml` of the
same fixture is such a chart.

## Running them

`sce-codegen formal models --manifest docs/formal/models.json` (`--only <module>` for one, `--shard k/N` for a part,
`--units runs` or `--units symbolic` for one kind of unit, `--units parse` for no run) checks every model as `models.json` declares it, with the
TLC the judge pins by digest (`tools/formal/toolchain.json`, printed by `sce-codegen formal toolchain`), run on
the Java runtime pinned with it (Eclipse Temurin's JRE 21, run by its path and never a `java` a search path finds).
`sce-codegen formal install` fetches
the pinned tools and admits each by its digest, the runtime with TLC or Apalache; a judge never fetches. `--tool` names
one; TLAPS, Kani and CBMC are pinned for the judges ADR 0156 plans (D13): the formal-seams gate runs Kani and CBMC,
and the formal-theorems gate builds TLAPS in the host image and proves the theorems of `models.json` and the fixture of theorems with it. Exit 1 (`formal/declaration`,
`formal/verdict`) is a verdict about the models; exit 15 (`formal/tool-unavailable`: a pinned
tool or its runtime is missing), 16 (`formal/tool-out-of-memory`: a tool ran out of the memory the judge gave it, which
`--memory` raises) and 17 (`formal/tool-undecided`: a clock ended tlapm before it decided) are "judged nothing", each
for its own reason. Every virtual machine the
judge runs, TLC's and Apalache's, is sized from that one memory (`auto` by default: the cgroup's limit, else the
memory available), never by the tool's launcher or the machine. The judge is
one command of the code generator (docs/adr/0146), which another repository runs on its own manifest at the revision it
pins, as this one does; `sce-build/tests/fixtures/formal_consumer` is a manifest shaped like a consumer's, judged by the
same gate, and what such a repository writes is "A repository's own models and runs" below. The judge's own checks are
the unit tests of `sce-build/crates/formal/src/formal` and `sce-build/crates/facade/formal`.

A judgement is made of units (docs/adr/0226): the declaration of the manifest, judged every time over every file beside it
and every file its imports read, and each run of TLC, inductive run, Houdini entry and symbolic run, each judged over
the files it reads alone. Before the judge judges a unit it stages, in a directory of its own, the modules its modules
read by `EXTENDS` and `INSTANCE` (beside the manifest or brought by an import) and its configurations, and nothing
else; the modules of the semantics come with every run. `--list` judges nothing and admits no tool: it prints one JSON
line per unit (`schemas/sce-formal-unit-list.v1.schema.json`), the declaration first, with the unit's name, its kind,
its weight, every file it reads by path and sha256 and its key, a digest of those files, of the unit's entry in the
manifest, of the judge (the pinned tools, the generator's sources and the semantics) and of the word `scheme` names,
which changes whenever the definition of the key does. The account it prints is the one the judge stages with, so a
list cannot name less than a judgement reads. It is no `--plan`: the global `--plan` answers what files a generation
writes, for a build to declare, and `formal models` refuses it. `--unit <module>/<unit>`, given once per unit, judges those units and
the declaration and no other unit; it takes no `--shard` or `--only`. A lane that keeps a verdict per key judges
again only the units whose key moved, and a name no unit of the judgement has is refused as `formal/declaration`.

`--kept <DIR>` judges the runs from the answers a lane keeps (docs/adr/0250). A run is kept by a key of what its tool was
given: the pinned tools, the arguments and every file, by name and digest, the modules the judge writes among them, and
never the generator that wrote them. A run `<DIR>/store` answers is not made: its whole output is read again and judged
as if it had just been written, and the report says of each at which run of the lane, commit and day it was made. A unit
that asks for a run nothing answers is not judged; it is named in `<DIR>/plan/missing`, and the judgement goes on with
the next. With `--kept-at <run>,<commit>,<day>` such a run is made instead, and one that ended in an answer the key
decides is left as `<DIR>/made/<key>.json`: one that held, or one of a single worker that found a violation, since more
workers find whichever of several comes first. So with `--kept` a run that is to find a violation is given one worker.
A run `<DIR>/plan/again` holds a record of is made again though the store answers it, and one that answers otherwise
fails the judgement. `scripts/lib/kept_runs.py` fetches, shares out and joins what the directory holds, as
`formal-models.yml` does. `--kept` takes no `--record` or `--list`, and no `--units parse`.

`--units parse` makes no run: every module beside the manifest and every module of the semantics the judge carries is
read by SANY alone, the parser TLC reads a model with, in a process of its own, as many at once as `--workers` says,
but a lemma module of a theorem: no run of TLC reads one, it extends the library of the TLAPS that proves it
(`TLAPS`, `NaturalsInduction`), which TLC's SANY does not hold, and `formal theorems` reads it with that library. A
module SANY refuses is one every run that reads it answers 150 for, "SANY refused a module, so TLC checked nothing";
SANY ends 0 after a semantic error, so its report, not its status, says so. Reading all of `docs/formal` takes seconds
where the runs take minutes, so the gate `formal-parse` judges it on every push that changes a module or the judge,
while the gate `formal-models` is audited after landing by `formal-models.yml` on a push to `main`. Until the gate `formal-parse`, a module TLC could not parse reached `main` twice, on 2026-12-04 and on
2026-12-08, and was found only by that audit.

`sce-codegen formal properties --parse` does the same for the modules the properties judge writes of two documents
(D15 below): it writes them as a judgement would, stages them as each of its runs does, and reads with SANY alone each
root a run names (the properties module, the module that carries the condition of each `<sce:possible>` and of each
of its parts made stronger, a deployment's product module, the module of a composition's discharges), each judged from
SANY's report. It takes no `--record`, `--recorded`, `--scenarios` or `--coverage`. The gate `formal-parse` reads
so every pair of documents of `sce-build/tests/fixtures/formal_properties` that `formal-models` judges, and fails
where that gate judges a pair it does not read. It also runs by name, with `--ignored`, the test of `formal_judge` that
imitates a generation defining `Refines` twice, which must be refused though SANY ends 0: the test needs the pinned
tools, which no Rust lane has, and `ignored_tests` in the gate's registry entry binds it there.

A judgement of properties is made of units too (docs/adr/0230, D6): the declaration of the documents, the machine's
own unit (the bounds its search reaches, every macrostep ending, settling again, each capacity declared) and each
guarantee and invariant, `<module>/<sce:req>`. `formal properties --list` prints a line of the same schema per unit,
by the same writer of a line and of a key, and admits no tool; `--unit` judges the units it names, the machine's own
with any other. Each run of the judgement is staged with the definitions of the properties module it reads and no
other, so a guarantee written otherwise moves the keys of the runs that read it alone. `--stored` keys each run of TLC
by everything its answer is a function of (the judge's digest, the module and the configuration's name, the graph it
asks for and how it is read, and every file it is staged with) and reads it from this machine's discharge store where
the store holds it, under the discharger `tlc`; it keeps a run that holds, and a violation found with one worker, and
nothing that is no verdict. The report says of each run whether it was judged or read from the store, and under which
key. No gate passes `--stored`: the store is this machine's memory of its own runs, never evidence (docs/adr/0169, D6).

A model's `symbolic` names runs that hold whose every reachable state Apalache checks again, at the run's parameters,
for the invariants a configuration names (docs/adr/0156, D17): a run's configuration, whose module Apalache checks
under it, or `{"run", "module", "config"}`, the run and the module and the configuration Apalache reads in its place,
a document's flat module at the run's constants, checking no invariant the run does not. Apalache searches every
behaviour of at most `depth - 1` steps, `depth` being the depth of the run's complete search that TLC reported and
the run records (`--record`, beside its count of `states`): TLC numbers an initial state 1 and a state first reached
from one of depth n with n + 1, so no reachable state is farther from the initial ones than that, and the bounded search
checks every invariant of every reachable state (a completeness threshold, for invariants the eccentricity of the
initial states; Biere, Cimatti, Clarke and Zhu, TACAS 1999; Kroening and Strichman, VMCAI 2003). Only a search by one
worker is breadth first exactly: with more, a state may be reached first along a longer path, and the depth reported is
only an upper bound that moves from run to run. So TLC searches a run a symbolic run names by one worker, whatever the
judge was given; that run records its depth beside its count and is judged on both, and a depth on any other run is
refused as a measurement nothing reads. The count of states less one bounds the same search and was the bound before;
it is loose by as many steps as the graph is wide, and at 16, 18 and 12 steps Apalache ran about 40 minutes or more on
each W3C flat module. A symbolic run is a unit of its own in
`--shard`, named `<configuration> [symbolic]`, and a run with no recorded depth is a failure, never a search of a
guessed length. Its cost is the SMT solver's at its bound, not its run's count of states (about 95 minutes for
`W3CTest388Flat` at 8 steps, measured 2026-12-04 on one core), so the symbolic runs are judged apart: the gate
`formal-models` judges `models.json` with `--units runs`, the TLC search that records each depth among them, and the
gate `formal-symbolic` with `--units symbolic`, one job of `formal-symbolic.yml` per symbolic run, each reading the
depth its run records (docs/adr/0156, D17, item 15 of step 2a). Apalache leaves out of each step of a symbolic run
every transition it cannot take there, which it would otherwise ask every invariant, and is given a third of what the
overhead leaves as its heap, the rest left to its solver; a run it did not judge is told with the signal that ended it
and the memory it was given (D17, item 18). Apalache types the value a configuration gives a
constant by the value alone, and an empty set or sequence types no element: such a constant (`Outside = {}`) is
given to it as the predicate it starts from (`--cinit`), written by the judge in a module that extends the one
checked, where the constant's own type types it. A constant the configuration gives by a definition
(`Kind <- DocKind`) is given in that
predicate too (`Kind = DocKind`), and since a definition may read any constant and the predicate reads only what it
assigns, a configuration that gives one gives there every constant whose value holds no model value. A model value is
named by no module, so a constant that holds one stays in the configuration, and one beside a definition is refused by
name (`formal/declaration`). The three W3C models are run so: what TLC enumerates, Apalache solves, and the two must
agree.

The semantics is the judge's: every judge that runs TLC or Apalache (models, traces, quantities, properties) stages its
own copy of each module of it (`AppendixD.tla` and the modules its tables and values are written in, `DocumentTables`,
`Values`, `Checked`, `Decimal`, `Map` and `Effects`, `AppendixDTimed.tla`, Appendix D with a clock, and `Clock.tla`, the
clock it and every document's timed module read, compiled in as `document_model::SEMANTICS_MODULES`)
into every run, so a manifest's directory needs no copy, and a module of a manifest may refine `AppendixD` with none
beside it. A copy that is there must be the judge's byte for byte, as this directory's are: one that differs is refused
by name (`formal/declaration`), since a run would read the judge's and a reader of the directory the other.

A configuration of its own is not enough: `models.json` must declare it, and the judge refuses

- a configuration or a module that is not declared (a module of the semantics need not be), and a part of a model that
  no run takes out;
- a module of the semantics beside the manifest that is not the copy the judge carries;
- a property a holding run checks and no run shows to fail: one nothing can break says nothing, however true it is;
- a run that holds with another number of states than is recorded (a model that shrank still reports "no error");
- a run that takes a part out and fails for another reason than it names;
- a model that states no progress and gives no reason, and a progress no run shows to fail without what it stands on;
- a temporal property beside a constraint, a symmetry or a view, under which it may hold for nothing;
- what must stay possible (`AG EF`, decided over the whole graph) and no run that loses it;
- a key it does not know, a tool named in the manifest (the judge pins its tools), and a manifest of another `v`;
- an inductive invariant that implies no property a holding run checks, that no run holds or no run shows to fail, a
  run that holds with a part out, and a violation that does not name the obligation it fails (base, step or implies),
  or fails an earlier one;
- a Houdini entry whose candidates, actions or types its module does not define, whose configuration takes a part out,
  that records no subset or one that is not the fixed point (`formal/verdict`), whose obligation Apalache judged
  nothing of, or that names no run with a candidate taken out, or one whose candidate the others do not need.

The theorems a model's entry declares (`theorems`, docs/adr/0179) are judged by `sce-codegen formal theorems
--manifest docs/formal/models.json` (`--only <module>` for one model's or one theorem's, `--jobs`, `--memory`,
`--record` to write the counts, `--emit-skeleton <dir>` to write the skeletons, each in a directory staged as the
judge stages a run of tlapm, and prove nothing). The judge prints
each theorem's skeleton, one module per action, from the declaration, refuses a module that takes a formula on trust
(`formal/proof-unsound`: an `OMITTED`, an `AXIOM`, an `ASSUME` outside the assumptions module) and a declaration not as
the tree is before any tool, runs one tlapm per module under a bound of memory, and refuses any obligation not proved
(`formal/proof-incomplete`, by module, theorem and step), a count other than the recorded one, and a run with the
declared part taken out of the invariant that proves everything (`formal/verdict`). No clock decides an obligation
(docs/adr/0217): z3 is bounded by a count of its work, `rlimit`, declared in tlapm's own syntax, `SMTT("rN")` (N units of
3,000,000 of z3's resource count; `USE SMTT("rN")` for every obligation of a module, `BY SMTT("rN")` for one step), and
an obligation that declares none is given 10 units by the judge; each line reports the most work z3 spent on an
obligation against its bound. A theorem may declare its bound once, `"budget": {"smt": "rN"}`, which the skeleton
prints as `USE SMTT("rN"), Zenon` in every module it writes, so it is a part of each module's key (docs/adr/0221,
D3). The default methods are `smt,zenon`, each ended by a bound of its own; Isabelle is tried where a proof names it. A wall-clock guard
(`--guard <seconds>`, 4 hours by default) ends a run that never ends, and a run it ends, like an obligation a clock of
tlapm's own ended, is undecided (`formal/tool-undecided`, exit 17), never a failure of a proof. An obligation not proved, failed or
undecided, is named with every back end tlapm tried, why each gave up, and the time each was given and used; a record
keeps none of it. A module whose every obligation was
proved is kept in the discharge cache (`$SCE_DISCHARGE_CACHE`, else `~/.cache/sce-formal/discharge`) under the digest of
everything it reads and is not run again.

A part of a theorem's invariant may range over a set, `{"name": "P", "over": {"name": "j", "set": "S"}}`, its
conjunct `\A j \in S : P(j)`: each such part is proved at a new element of the set (`ASSUME NEW j \in S PROVE
P(j)'`), from the parts over that set before the step, and their quantifier assembled from those cells. The type
invariant may be declared by its parts, `{"name": "TypeOK", "parts": ["TV1", ..]}`, a cell for each, every leaf
keeping each definition. The invariant is defined as its entry reads it, `TypeOK /\ C1 /\ .. /\ \A x \in S : P1(x) /\
..`, the parts of no argument first and the parts over one set together, and a type invariant by its parts as their
conjunction; the judge compares the words of each definition with the entry and refuses any other shape before tlapm
runs (`formal/declaration`, docs/adr/0221).

`sce-build/tests/fixtures/formal_theorems` is a manifest of two models with a theorem each (`Mutex`, and `Links`,
whose theorem has parts over a set, a type invariant by its parts and a budget), whose runs the formal-models gate
judges; the formal-theorems gate (`scripts/gates/formal-theorems.sh`) proves the theorems with the pinned TLAPS and
reads every printed skeleton with SANY, the tests of `sce-build/tests/formal_judge.rs` that need TLAPS, run by name.
`docs/formal/models.json` declares two theorems, the follower's (`EventJournalProof`, above) and `DoorFlatProof`
(below), which the same gate judges after them with `sce-codegen formal theorems --manifest docs/formal/models.json`; it refuses a manifest that
declares none, since the judge passes one, and `formal-theorems.yml` runs it on a change to a module, the manifest
or the judge, and once a week. Neither has been proved whole, and each is owed (ADR 0179, "Amended 2026-12-14: a
theorem written and never proved is owed"): its `"owed"` names what proving it waits on, it records no count of
obligations, and the judge reads every module of its skeletons with SANY and proves it only where `--only` names it.
The judge's last line says how many theorems it proved and how many it owes, and `--record`, once a run proves an
owed theorem whole, writes its count and takes its `"owed"` out. Declaring a theorem owed says less of a check, so it
is made apart and for a reason, as the formal-isolation gate holds. Each run of tlapm is told on the standard error as
it starts and as it ends: the module, its place among those run, the obligations it proved and failed, how long it
ran, and the most memory it held. The self-test of the gate registry holds the module of each theorem, its assumptions
and its lemmas to the gate's triggers, read from the manifest.

A theorem may rest on a Houdini record in place of stating its parts (ADR 0179, "Amended 2026-12-06"): its `invariant`
names the configuration of one of its model's Houdini entries (`"houdini"`), and its `type_invariant` is declared by its
parts (ADR 0221, D2), the candidates that give the variables their types. The judge reads the invariant from the record
each time, never a copy: the parts of the type invariant the recorded subset holds are its parts, and the rest of the
subset are the invariant's; the skeleton defines both. The theorem is
of the module the entry's candidates are of, splits its proof by the entry's actions, takes out a candidate a run of the
entry shows to be needed, and is stated at the constants of the entry's configuration, which a module of the skeleton
(`<T>Constants`) assumes as one fact every proof cites; a commit that changes those constants changes what the theorem
assumes. A theorem on a subset the manifest does not record, or that implies a candidate the record dropped, is refused
before any tool, and a record no longer the fixed point is refused by `formal models`. `DoorFlatProof` is the
first, and the Houdini fixture's `CounterProof` the small one.

A flat module writes each stage of a chain its operators build (the machine after one state is exited or entered, or
one row's content has run) as an operator of its own, which the operator's `LET` applies to the stage before it once:
tlapm writes out every `LET` of every definition before a back end runs, and a stage the `LET` held itself would be
written out as often as it is read (ADR 0179, "What tlapm does with a chain of stages").

A proof of the skeleton opens what its step names and no other definition: the action or `Init`, the part, the type
invariant and the definitions the entry's hints name for it, as TLAPS keeps hidden every definition a proof does not
name (ADR 0179, "Amended 2026-12-14: a proof opens what its entry names"). What an obligation holds is the entry's to
say, so a definition no hint names never moves an obligation past z3's budget. An entry that declares
`"opens": "reached"`, as `DoorFlatProof` does for a flat module whose steps no hint names, has each proof open besides
what those definitions reach in the model's module and the modules it extends, but only small definitions (ADR 0179, "a
proof opens small definitions and cites a table by its lemmas"): it leaves closed each stage, each table written out in
the module (a set, a tuple, a record, a set of records, a function or an operator by `CASE` on a key) and each
definition written out in more than 1,000 words, and cites each by the lemmas the skeleton's base states of it, each
proved by that definition alone: a stage and a long definition by its definition, a table by its shape and by each row
whose key the proof reads. `--emit-skeleton <dir>` and tlapm run in `<dir>` on one module
(`DoorFlatProofStepStart.tla`) judge one step alone.

The proofs are `proofs.json`'s, judged by `sce-codegen formal proofs --manifest docs/formal/proofs.json` (the gate is
`formal-proofs`): each file verified whole, nothing taken on trust, and each change that breaks what it promises refused.
A file proved against a specification of its own (ADR 0165, D8) names the files it includes by `#[path]`, and its
entry lists them (`includes`): Verus reads them with it, laid out as the work tree holds them, nothing in them is taken
on trust either, and a commit that changes one is judged as a commit that changes a contract is. A change a proof must
refuse may be made in one of those files, which the mutant names (`in`): a lemma of a specification shows it says
something by a change of the specification it refuses, as a contract does by a change of the code.

The bodies of a seam are `seams.json`'s, judged by `sce-codegen formal seams --manifest docs/formal/seams.json`
(docs/adr/0170, the amendment of order step 3) with the pinned Kani, and the body of a pure seam with the pinned Verus
beside it (the amendment in order step 7). An implementation names its seam document and its lane: a `rust` body names
its crate, its type, the file of its body and the module of the seam's generated interface; a `c11` body names the
prefix of the seam's C names, the file of its body, the seam's generated header and the include directories it
compiles with, and is judged by the pinned CBMC from the same contracts written in C11 (the amendment of order step 4).
The judge judges each in a directory of its own that holds the files its unit names and no other
(docs/adr/0238, D3; `--list-units` prints them with their key), whose copy of the body's file holds the harness written
from the seam's contracts as its child module (for a C11 body, one translation unit that includes the seam's header
and the copy of the body): it reads the body against the condition that makes the bounded proof a proof of the body
(D5) as the pinned toolchain expands it (for a C11 body, the goto program `goto-cc` compiles), refusing a body it does not
admit (`formal/seam-harness-incomplete`), then proves the init and each operation and requires every cover of an
enumerated result to be reached (`formal/verdict`). Each mutant, a change of the body that breaks what a user relies
on, must be refused by the condition, a harness or a cover. A pure seam, one with no abstract state and no world, is a
function of its arguments: from its contracts the generator also writes a Verus specification, each operation a
function of its parameters whose body is the body's block as its file writes it, and Verus must verify it with nothing
taken on trust (`specified`); each mutant the condition admits must be refused by Verus too. A body whose every
verdict held is kept in the discharge cache under `kani` (a C11 body under `cbmc`), and a specification that verified under `verus`, and
neither is run again while what it reads is the same; a mutant is judged on every run. `--list` names every seam
document of the tree and each implementation of it with the checkers that judge it, `kani`, `kani,verus` or `cbmc`.
The first seam is `stdlib/link/link_tx.scxml`, whose bodies `PassThroughLinkTx`, `CopyingLinkTx` and `BlockingLinkTx`
the Link runtime gives (`backends/rust/link-runtime/src/link_tx_bodies.rs`), and the C11 runtime a copying body
(`backends/c/runtime/seams/link_tx_copying.c`). The C11 runtime reads the clock through the seam
`stdlib/clock/monotonic_clock.scxml`, whose body `backends/c/runtime/seams/monotonic_clock.c` is proved by CBMC with
the POSIX clock as its world (the amendment of order step 4). The second is `backends/rust/seam-conformance/documents/stock.scxml`,
whose body `ShelfStock` (`backends/rust/seam-conformance/src/stock_bodies.rs`) the statechart `shop.scxml` beside it
calls (docs/adr/0170, the amendment of order step 6). The third is
`backends/rust/seam-conformance/documents/sender.scxml`, written above `link_tx` (the amendment for the first seam
written above another): its body `RelaySender` (`backends/rust/seam-conformance/src/sender_bodies.rs`) hands the link
the frame it is given, proved over a stub of `link_tx` that answers within its contract, and the seam promises that
`frames`, the count of the frames the link has sent, which `link_tx`'s world keeps as a history variable, moves by
exactly one on each frame sent. A body that hands the link its frame twice sends the right bytes, and the count alone
refuses it. The fourth is `backends/rust/seam-conformance/documents/label.scxml`, which takes and answers a text and a
byte string (the amendment for a call that carries a byte string and a text): its body `PrintedLabel`
(`backends/rust/seam-conformance/src/label_bodies.rs`) hands the world each value as it was lent, the statechart
`desk.scxml` beside it passes each to it and takes each back, and a body that answers an empty title is refused by the
postcondition that a title is at least as long as the name it titles. The fifth is the pure seam
`backends/rust/seam-conformance/documents/measure.scxml`, whose body `Ruler`
(`backends/rust/seam-conformance/src/measure_bodies.rs`) Kani proves and Verus verifies. The manifest's `statecharts`
names the statecharts the repository runs, and the judge lists each premise of one that no seam covers: an
`<sce:action>` of a statechart that imports no seam, a host-run `<invoke>` of another type than `sce:seam`, and a seam
imported with no implementation declared. A premise is reported, not refused. A statechart that splices a fragment by
name is read with the directories `formal seams --include-dir` names, as its build searches them. The gate
`formal-seams` runs the judge, in the lane `formal-seams.yml`.

What a check says (a promise, a property, a contract, what a run must answer, a seam document an implementation is held
to, an implementation of `seams.json` and a change of its body it must refuse) is changed by a commit of its own with its
reason; `sce-codegen formal isolation <base>..<head>` refuses another (ADR 0115 D11), in the gate `formal-isolation`,
which a push's plan and the lane `formal-isolation.yml` hand the ranges they judge. The same command holds what the seams
manifest takes on trust to a list that only shrinks: an entry of its `assumed` at the head of a range that its base's
does not have is refused naming it, `formal/assumption-grew` (docs/adr/0238, D3).

A change of the semantics the generated modules extend brings those modules with it, in a commit of the ones whose
checks stay as they were and a commit of the ones whose checks change, since the landing queue can give no reason for
the second (ADR 0097, "Amendment (2026-12-25)"). `pre-push` refuses the tip of a branch or of a landing item whose
generated modules name another semantics than the commit's own, by a digest and with no build
(`tools/git-hooks/formal-modules-gate.sh`).

The obligations the generator derives of a set of documents are listed by `sce-codegen formal obligations <document>...`
(docs/adr/0169, D5, and its amendment of 2026-12-07), at the limits `sce-codegen model` takes (`--outside`,
`--features`, `--queue-slots`, `--delayed-slots`). Of a statechart it lists each candidate invariant of its flat
module that `model --houdini` writes, in the initial states and in each action of its `Next`: an obligation by its
name, `inductive:<document>:/scxml:<candidate>:<case>`, stable while the document keeps the candidate, its statement,
its dischargers (Apalache's one-step check, then TLC's exploration within the bounds), the digests of what it reads,
and its key, the digest of everything its discharge is a function of, the pinned tools' among them, by which the
discharge cache finds its record. Of a properties document it lists each `<sce:invariant>` (ADR 0115, D16) under each
exploration of its machine the set holds, named `invariant:<document>:/scxml:<id>:<exploration>`, stated as the
properties module defines it, discharged by TLC as `formal properties` judges it, and keyed by all its runs read: each
module they are staged with (the properties module, the machine's modules, each module of the promise it refines, of a
self-composition and of a child), the configurations they are given, the exploration, the semantics, the limits and
the pinned TLC and Java, and Apalache's where a module they read extends one of its own; one that states an invariant
in a set with no exploration of its machine is refused (`formal/declaration`). Of a tensor graph it lists
the `well-formed` obligation of each operator and the
`total` one of each whose operation function states a `REQUIRE` (docs/adr/0177, order step 6), named
`<kind>:<document>:/scxml/sce:op[@output='<value>']`, each discharged as the document is read by the operator's check
or by the interval analysis, which refuse a graph one of them fails. A document of another
kind is listed with its source hash, and the kinds of obligation the generator does not derive yet are listed apart,
each with the step that derives it. Every exemption the documents write (`<sce:exempt obligation reason answers>`,
docs/adr/0169, D4) is listed in `exemptions`, with the obligation it waives, the element it stands on and its reason,
and the listing counts them. A person reads one
line per obligation; under `--error-format=json` the manifest is one line of JSON on stdout
(`schemas/sce-obligations.v1.schema.json`), a build output that is never committed. No tool is run. A statechart
with no model is `formal/no-translation` (exit 7).

The hand-written manifests are held to that manifest in both directions by `sce-codegen formal discharges
<document>... --models <models.json> --proofs <proofs.json> --traces <traces.json>` (docs/adr/0169, D5), at the same
limits. An entry that concludes (a run of `models.json` that is to hold, a proof of `proofs.json`, a run of
`traces.json` that is to be accepted) names the obligations it discharges, `"discharges": ["<name>", ...]`. Every
obligation of a kind a person's proof or model discharges, a property a construct requires (docs/adr/0169, D3), is
named by such an entry, and every name an entry gives is one: an obligation no entry names is refused with the line to
write, and an entry that names what the generator does not derive, an obligation the generator's own dischargers take
(a statechart's inductive obligations), or that is a run to be refused is refused too, each as
`formal/discharge-mismatch` (exit 1). Whether the proof or the run holds is its own judge's; no tool is run.

The obligations that failed where the derivation of their kind was introduced are kept in `grandfathered.json`
(`schemas/sce-formal-grandfathered.v1.schema.json`, docs/adr/0169, D9), each by its name and kind with the verdict it
had, in the order of the names. The list only shrinks: `sce-codegen formal grandfather <document>... --list
grandfathered.json` refuses an entry whose obligation the generator derives no more, or of another kind than it names,
as `formal/grandfather-stale`, and with `--base <the base's list> --base-obligations <the manifest the base's
generator writes>` an entry the base's list does not have as `formal/grandfather-grew`, but of a kind the base derives
no obligation of: the commit that introduces a kind's derivation may grandfather what fails of it, and no other. An
entry whose obligation passes now is stale too; that is read from its discharge, by the judge, and by `formal
grandfather` given `--store <cache> --executors executors.json`. The list is never written by hand: `--write` with the
store writes it from the attested discharges, every entry that still fails as it was grandfathered and, of each kind
`--base-obligations` shows introduced, every obligation that fails with what refutes it; an obligation of such a kind
that no discharge judged is `formal/obligation-undischarged`, and nothing is written.

A discharge is evidence only in the integrator's namespace of the discharge cache (docs/adr/0169, D6): the judgment of
one obligation (`schemas/sce-discharge-judgment.v1.schema.json`), kept under the obligation's key, as an in-toto
statement in a DSSE envelope signed with Ed25519 by an executor whose public key `executors.json` names
(`schemas/sce-formal-executors.v1.schema.json`). A record signed by any other key, a developer's machine's included,
is refused as `formal/discharge-unattested`; one made by a tool whose digest `executors.json` revokes, or signed by an
executor from the record its key is revoked from, is void. A timeout, a tool out of memory and a tool that could not
run are never a record, and TLC's, Kani's and CBMC's verdicts name the bounds they hold within (D15). The judgment of a
candidate is `sce-codegen formal judge <document>... --store <cache> --executors executors.json` (D7): every obligation
the generator derives has a passing record there, or is refused as `formal/obligation-undischarged` naming each, but
for one `--list grandfathered.json` holds, which is reported; with `--base-obligations <the manifest the base's generator
writes>`, an obligation the base derives and the candidate does not is `formal/derivation-narrowed`, unless every commit
of `--range <base>..<head>` that changes the deriver (`--deriver`) changes nothing else and says why in a bullet
`- Spec: <why>`; `--models`, `--proofs` and `--traces` are held as `formal discharges` holds them, and `--base-list`
as `formal grandfather` does. Every refusal is a diagnostic of its own. A judgment is written by `sce-codegen formal
discharge <document>... --executor <keyid> --store <cache> --signing-key <seed file> --sequence <n>`, which runs the
pinned Apalache on each inductive obligation (`--obligation <name>` chooses some) at the constants its key reads and
keeps the judgment of each that reaches a verdict, signed, under the obligation's key; under `--error-format=json` each
judgment is a line on stdout. Which host runs it, with which key, recomputing one record in 32, is the integrator's.
The recomputation is `sce-codegen formal recompute <document>... --seed <the judgment's seed> --store <cache>
--executors executors.json` (D6 and its settlement 4): of the attested records of the documents' inductive obligations,
every one made by a tool whose digest no `--judged-tool` names and one in `--rate` (32) of the others, each drawn by the
seed and the record's key, is discharged again by the pinned Apalache, and its verdict held to the record's. The same
records and seed recompute the same records, in the order of the obligation manifest, one line each (one line of JSON
under `--error-format=json`). A recomputation that reaches another verdict voids its record, `formal/discharge-unattested`
naming each; a record this build's Apalache did not make, or a run with no verdict, is `formal/tool-unavailable`. What
a disagreement revokes beyond the record, the executor's other records and its key, is the integrator's to write.

What a call of each algorithm and a macrostep of each statechart costs at most is listed by `sce-codegen formal costs
<document>...` (docs/adr/0169, D2 item 5), at the build's limits and the variant `--features` selects, read as
`generate` reads it (`-I/--include-dir`, `--host-processor`, `--host-invoker`, `--deploy`). Each cost is a term
in ticks over the bounds its document states, with its value at the build's limits and each budget it is held to: the
one its document declares (`<sce:budget ticks="N"/>` in an algorithm's signature or under a statechart's root), or the
default of its kind (2^24 ticks for a call, 2^26 for a macrostep), and under `--deploy` the deployment's
`reaction_budget_ticks`. A macrostep is listed with the most microsteps the bound of its internal queue admits, or why
it has no bound, what the microstep that starts it and each one after it cost (a macrostep costs the first and each
later one once, docs/adr/0169, the amendment of 2026-12-11), and each transition with what it costs when it is tested
and taken, by its state and its event: the term a deployment sizes a reaction by. A person reads one line per cost and a count of what is past a budget; under
`--error-format=json` the listing is one line of JSON on stdout (`schemas/sce-costs.v1.schema.json`), a build output
that is never committed. The listing refuses nothing: `generate` and `check` refuse a cost past its budget as
`obligation/cost-over-budget`.

A repository downstream of this one is held to what it may hold by `sce-codegen formal allowlist --manifest
<allowlist.json>` (docs/adr/0169, D13 and D14, and its amendment of 2026-12-07), run at the revision of SCE it pins,
at its own gate. The manifest (`schemas/sce-formal-allowlist.v1.schema.json`) names the repository's seams manifest
and its exemptions, each a pattern of files and its reason:

```json
{
  "v": 1,
  "seams": "formal/seams.json",
  "exemptions": [
    {"files": "bodies/src/lib.rs", "reason": "declares the crate's modules, and nothing else"}
  ]
}
```

Every file Git tracks in the work tree that holds the manifest, and that is code (by its extension, a build
description's name, or a first line `#!`), must be one of three. **Generated**: a file of a committed tree of the
repository's `tools/codegen/trees`, whose bytes are what the generator running writes (ADR 0097's materialize and
compare). **A seam's body**: the file of a Rust implementation the seams manifest declares, which may use the
generated units and `core::mem`, declare constants and the types it implements, and implement the seam's operations
and abstraction traits with no function they do not declare; every path it names starts at a name it binds, `Self`, a
primitive or the generated module, and it holds no `static` (a hidden channel, D13), no `unsafe` and no macro but a
panic, an assertion and `matches!`. A C11 body is refused whole, a lane the checker does not read. **Exempted**: a
file matched by an exemption, `*` within a component and `**` across components. Anything else is refused as
`formal/allowlist` (exit 1), each file by its path and why, as is an exemption with no reason or that waives no file,
and, with `--base <rev>`, an exemption the manifest at that revision does not have: the list only shrinks. A
manifest that is not one, or a base that is no commit, is `formal/declaration` (exit 1); a generator or an action
cache it cannot use is `formal/tool-unavailable` (exit 15). A repository whose generated code a script of its own
writes declares those files as a tree, or exempts them with its reason.

After a change that moves a count on purpose, `--record` writes the counts TLC found, and the depth of the search of
each run a symbolic run names, and the diff is read. A judgement that records refuses every other problem of the
declaration before any run, as one that reads the records does: only a count, a depth, a Houdini subset or an import's
digest it writes may be absent or stale.

The JANI models are `quantities.json`'s, judged by `sce-codegen formal quantities --manifest docs/formal/quantities.json`
(ADR 0119, D4), with the pinned TLC and the pinned Storm. A JANI model is the same document's model as its TLA+ module, in
a second encoding: JANI has no sets, sequences or recursion, so the generator evaluates Appendix D's control (the
configuration, the history, the queues, the phase, what a step told) over the document's tables and leaves the data to
the model, each step an edge under the conditions that select it. The judge refuses a model that is not what the
generator writes of its document now, and holds the rest to the module: the state graph Storm builds of it must be the
graph TLC writes (`-dump dot`) under the configuration's constants, state by state over the module's variables, and
every recorded run `traces.json` declares of the module must be a path of it, each altered run refused where it was
altered. Storm is published as a Debian package and no static build: `sce-codegen formal install --tool storm` unpacks
the pinned package and runs its program with the libraries it holds, and the system libraries it asks for (GMP, CLN,
GiNaC, GLPK, Z3, libarchive) are the host image's.

The recorded runs are `traces.json`'s, judged by `sce-codegen formal traces --manifest docs/formal/traces.json`
(ADR 0115, D4 and D8). A run is a file of the run trace format (`tests/forge/conformance/run_trace.schema.json`) a
lane's trace port wrote: each step the interpreter took (`start`, `eventless`, `internal`, `external`, `stop`) with
the event, the rows fired, the states exited and entered in order, and the configuration, and from version 2 of the
format the variables once the step was over (`datamodel`, in the saved form), the data of the event it took
(`data`) and the calls of its host it made (`called`), each of which the judge holds the step to (ADR 0156, D17).
The datamodel is held over the fields the saved form has: a field of the model's own, the session's id, the turn's
instant or what a lift reads, is no variable a run says, and is left to the model (ADR 0214, S12). An event a step
took is held over its name and its data, and its origin, which no run says, is left to the model (S19).
The judge writes a module that holds the run as a sequence and constrains to it the next-state relation of the module
`traces.json` names (trace validation), and TLC accepts the run or names the first step no behaviour explains. A
run TLC accepts is accepted again by Apalache, over the module and the configuration the run's `symbolic` names
where it names them, as a
run of `models.json` does: a document's flat module, which the document's module extends, at the run's constants (ADR
0156, D17), so that Apalache reads the semantics evaluated over the document's tables and not Appendix D's folds. The
judge refuses a `symbolic` module with no `.tla` and a configuration that gives other constants than the run's. The
trace module is written again over the module Apalache reads and searched to the length of the behaviour TLC printed,
the run accepted only where Apalache finds a behaviour that reaches its end (the invariant that the run is not finished
is violated), so the trace module is held to the fragment both tools read. The environment's steps, an event from outside and a
delayed send that comes due, are not in a run and may come between any two steps. Every kind of step a run holds has an
altered run, one field given another value, which must be refused at that step: a trace that says too little is
accepted though the run was wrong. A run is declared once more for each part taken out of its model (ADR 0156, D17),
with `without`, the constant that is the part, and `refused_at`, the step it must be refused at, under a configuration
that gives that constant another value than the holding run's and every other constant the same; such a run takes no
altered run and no `symbolic`, and one with no holding run beside it is refused as `formal/declaration`, since its
refusal would show nothing the part does.

`--shard k/N` judges the k-th of N parts of the runs (ADR 0120, D3, by the plan of `formal models --shard`), after the
declaration of the whole manifest. A unit of the parts is every run, recorded, observed or of a door, of one model
under one of its configurations. A unit of a document weighs one: the seven lanes' runs of a document ask the
checkers the same runs, which one judgement makes once, so a part holds every lane's run of its document and Apalache
validates it once there (ADR 0156, "Decided in order step 2a (D17)", item 17). A unit of a door's runs alone, or of
event runs alone, weighs none, since TLC alone judges them in a second or two, and rides in a part beside a
document's. Apalache's validation
is the judgement's time, up to about 1300 s for `W3CTest570`, so the gate `formal-traces` runs in one job of
`formal-traces.yml` per unit of a document, eight today, and gives the judge 14000 megabytes, an Apalache heap of
8400.

A run seen from outside is `traces.json`'s `observed` (ADR 0190): a file of the observed run format
(`schemas/sce-observed-run.v1.schema.json`, `sce-build/crates/emit/src/observed_run.rs`) that states only what was seen at the
chart's boundary, the events it received, the calls of its host it made (an `<sce:action>`) and the events it sent
out, each perhaps at a time. The judge writes a module (`sce-build/crates/formal/src/formal/observed.rs`) whose cursor moves only on
what can be seen: a step of the interpreter is hidden but for its calls (`told.called`), which are shown one at a time
before anything else happens, each the observation at the cursor; an event from outside is the receive at the cursor;
a delayed send that comes due is hidden but for an output it tells. TLC chooses the hidden steps, which the model's finite state space bounds, and
accepts the run where a behaviour reaches past its last observation, or names the first observation none makes; a run
TLC accepts is asked of Apalache as a recorded one is. An observation is compared with the model's value, written from
it by the types the model's flat module gives its calls and events (`@typeAlias: call`, `@typeAlias: event`); a call
or an event the model does not have is refused at its observation. A send seen is the next of the outputs the step
told among its calls (`Send`), read by the event it carries with its data, the observed run naming no destination,
where the model tells its sends out of the session (ADR 0214 D11); of a model that tells none it is refused, since
that model sends nothing out of its session. The judge gives `MaxOutside` the number of the run's receives. A call's `result`, which no
behaviour says, and a time under a configuration that gives the model no clock (`DelayUnit`) are refused as
`formal/declaration`; under one that does, the module is the document's timed module, and an observation's time is
taken at the tick it falls in. Every kind of observation a run holds has an altered run, refused at the observation
altered, and a run declared with `refused_at` must be refused at that observation and takes none.

A run of a door's tables of host handles is `traces.json`'s `doors` (ADR 0111, D3, as amended 2026-12-06): a file of
the run trace format whose `handles` say each step the door's tables took, which a lane's contract observer told its
run's trace (the Rust lane's `Tracing`). The judge (`sce-build/crates/formal/src/formal/traces/door.rs`) writes each as the action of
`HostHandle` its op names, at the entry of its handle: the declaration names which of the run's kinds is the model's
sessions and which its subscribers, a handle's slot is its entry among them, and the configuration's `Cs` and `Cb`
bound both. A `take` is held to the session it names, a `take-end` and a `flush` to the end at the head of the inbox
or of the entry, a `run-refused` to a state where `StartRun` is not enabled, and `run-end` is `RunEnd`. The model has
no generations, so the judge holds each step to the generation its entry was last taken at itself, and a step it cannot
write as the model's refuses the run there with no checker. TLC alone judges the trace module, each of its states held
to the invariants the declaration names (`NoRunAfterDeliveryEnded` among them for `HostHandle.cfg`), so a run that
breaks one is refused at the step that broke it. Every op of a run that says a field has an altered run, a field given
another value or the op another that says the same fields (an output started where the run says it was refused), each
refused at the step altered. A door's run may be declared with `refused_at`, no behaviour of the model past that step:
the run whose host dropped a handle is a behaviour under `HostHandle_with_drops.cfg` and refused at its drop under
`HostHandle.cfg`, whose assumption `HostEndsExplicitly` lets no behaviour drop one. A step's `after`, its place
among the machine's steps, is no state of the door's model, and the judge reads none.

A run of code that is no document's is `traces.json`'s `events` (ADR 0211, D8 to D12): a file of the event run format
(`schemas/sce-event-run.v1.schema.json`, `sce-build/crates/formal/src/formal/event_run.rs`), read as a behaviour of a model a person
wrote through a map module its repository writes. The judge (`sce-build/crates/formal/src/formal/traces/events.rs`) knows nothing of
the model: it writes the cursor every trace module has (`traces/cursor.rs`, which writes a door's and a link table's
too), applies the map's step to the event at the cursor, and holds every step to the model's next-state relation, so
no map makes it accept a run the model has not. This repository declares none in `docs/formal/traces.json`; the
fixture `sce-build/tests/fixtures/formal_events` is judged by the first part of the gate, and "A repository's own
models and runs" below is how one is written.

The events that may come from outside a generated document's model are its `Outside`, a set of event values, each
the variant tagged by its name (`Variant("Ev_session_2eopen", UNIT)`, the name's bytes kept where they are a letter or
a digit and written in hex after `_` where not), which a configuration cannot write. A run of `traces.json` (and of
`models.json`, and a model of `quantities.json`) states them instead as `outside`, each as the document spells its
name (`"outside": ["session.open", "go"]`); the judge writes beside the staged sources a module
`<configuration>_Outside` that extends the model and defines `OutsideEvents` as the model writes event values
(`sce-build/crates/formal/src/formal/outside.rs`, with the generator's own printer), checks the run over it, and stages the
configuration with `Outside <- OutsideEvents` in its `CONSTANTS`. `MaxOutside` stays as the configuration gives it,
but for a recorded run, which the judge gives as many events from outside as it has external steps, as it gives an
observed run its receives, so a run of any length is judged under the configuration of its model's own runs.
Appendix D reads an event's name from the model's table of names (`DocEventTags`, `DocEventName`), which holds every
event the document raises or sends and every event the model was written to take from outside: such a model is
written with `sce-codegen model <document> --outside <name>`, once per name. A name no transition of the model is
selected by, a name the model's table does not hold, a module that is no document's generated model (it has no
`DocTransitions`, or no `DocEventTags`), and a configuration that gives `Outside` as well are refused
(`formal/declaration`).

Each lane records its runs with the command below, and the same tests hold each run to its recorded file:

- Rust: `UPDATE_EXPECT=1 cargo test -p sce-rust-tests --test a_run_is_a_behaviour_of_its_model` (the runtime's
  `trace-port` feature, `trace_port::RunTrace`).
- C11: `UPDATE_EXPECT=1 ctest -R c11_a_run_of_test_` (the machine's trace port, `sce/trace_port.h`, on by
  `SCE_TRACE_PORT=1`).
- C++: `UPDATE_EXPECT=1 ctest -R cpp_a_run_of_test_` (the engine's trace port, `core/TracePort.h`, on by
  `SCE_TRACE_PORT=1`).
- Go: `UPDATE_EXPECT=1 go test -tags sce_trace_port ./run_trace/` in `backends/go/tests` (the engine's trace port,
  compiled only with the build tag `sce_trace_port`).
- Kotlin: `UPDATE_EXPECT=1 ./gradlew :sce-kotlin-w3c:test --tests 'com.sce.formal.*'` (the engine's `tracePort`,
  written by `RunTrace`).
- Python: `UPDATE_EXPECT=1 python -m pytest backends/python/tests/trace_port/` (`Engine.set_trace_port`, written by
  `sce_runtime.trace_port`).
- Swift: `UPDATE_EXPECT=1 swift test --filter W3cMachinesTests.ARunIsABehaviourOfItsModel` in `backends/swift/tests`
  once `scripts/regen_swift_w3c.sh` has written the W3C machines (the runtime package's `TracePort` trait, which the
  tests package asks for).

A lane's run of a document is judged against the one model of that document, and these documents leave a run's steps
no choice, so the lanes' runs of one document differ only in their lane.

## A repository's own models and runs (ADR 0211)

Everything above is judged of this repository by commands another repository runs on its own files (ADR 0146). This
section is what such a repository writes. It pins one thing, the revision of this repository whose `sce-codegen` it
builds or installs; the tools are that revision's (`sce-codegen formal install` fetches them, and a manifest that
names a tool is refused), and so are the modules of the semantics, which the judge stages into every run. A judge
reads the manifest it is given, every `.tla` and `.cfg` of the manifest's directory, the manifests it imports and the
modules it takes from them (`imports`, below), and nothing of this repository's tree.

### One manifest is one judgement

`--manifest` names one file. A repository that keeps its models in several directories keeps a manifest in each and
runs the judge once for each; a directory is a universe of modules, and a manifest in a directory under another's
reads nothing of the one above.

```sh
sce-codegen formal install
for manifest in formal/models.json formal/*/models.json; do
    sce-codegen formal models --manifest "$manifest" || exit $?
done
sce-codegen formal traces --manifest formal/trace/traces.json || exit $?
```

The judge's exit is its own, and a gate reads it and nothing TLC printed:

| Exit | Record | It means |
|---|---|---|
| 0 | none | every run answered as the manifest declares |
| 1 | `formal/declaration` | the manifest is not as its directory is; no tool was run |
| 1 | `formal/verdict` | a tool ran, and a run answered otherwise than declared |
| 1 | `formal/import-unresolved`, `formal/import-undeclared`, `formal/import-clash`, `formal/import-cycle`, `formal/import-changed` | an import is refused before anything is judged (`imports`, below) |
| 15 | `formal/tool-unavailable` | a tool is missing or is not the one pinned: nothing was judged, no pass |
| 16 | `formal/tool-out-of-memory` | a tool ran out of the memory the judge gave it: nothing was judged, no pass |
| 17 | `formal/tool-undecided` | a clock ended a tool before it decided: nothing was judged, no pass |

TLC's status is what the judge reads of each run, never what it leaves with: 0 for a run declared to hold, at the
count of distinct states the run records; 12 naming the invariant for a run that names one; 13 for a run that names a
property; 150, SANY refusing a module, reported with what SANY said of it and where. `--record` writes into the
manifest the count each holding run's search measured, and the judgements after it hold the run to that count. With
`--error-format=json` the standard error carries one record, whose lines are the runs that failed.

### A models manifest, as it stands

The keys are those of `schemas/sce-formal-models.v1.schema.json`, and the rules those listed under "Running them":
every module and configuration of the directory declared, a holding run recording its states, each part taken out by a
run. Three things are worth knowing before the first run.

- **A violating run may share its configuration's properties with the holding run.** A run that names `property: P`
  may check other properties beside it. The judge runs the configuration as written, which must answer that a
  property is violated, and then `P` alone, which must be violated too; a `P` that holds alone is refused, since the
  violation is another property's (D4). TLC names a violated action property by the place of its formula and a
  temporal property by nothing, so no reading of its output says which it was.
- **A generated model is regenerated when the pin moves.** Each module `sce-codegen model` writes names the modules
  of the semantics it was written against (`\* sce-semantics-sha256: ...`). The judge refuses one written against
  others than it carries before any tool runs, by name: `Transport.tla was written by sce-codegen model against
  other semantics modules than this judge carries (...): regenerate it at this revision`. Run `sce-codegen model` on
  the document again, with the options it was written with, and commit what it writes (D6).
- **What a model refines may have runs of its own.** `refines` names any module the manifest declares, and that
  module may refine a third; `abstract` says only that a module has no run. A holding run of the refining model
  gives no part of a model it refines another value than the one that keeps the part in (D14).

```json
{
  "v": 1,
  "models": [
    {
      "module": "Service",
      "decision": "docs/decisions/0007",
      "parts": {"Gate": "TRUE"},
      "no_progress": "a promise of what may not happen",
      "runs": [
        {"config": "Service.cfg", "expect": "holds", "states": 1280},
        {"config": "Service_without_gate.cfg", "expect": "violates", "property": "OnceOnly", "without": "Gate"}
      ]
    },
    {
      "module": "Preset",
      "decision": "docs/decisions/0009",
      "refines": "Service",
      "promise": "Refines",
      "no_progress": "as Service",
      "runs": [
        {"config": "Preset.cfg", "expect": "holds", "states": 5412}
      ]
    }
  ]
}
```

Here `Service_without_gate.cfg` is `Service.cfg` with `Gate = FALSE`, its `PROPERTIES` unchanged: of the properties it
checks, the run names the one the missing part breaks.

### Modules another manifest declares: `imports` (ADR 0220)

A model may extend, instantiate or refine a module another repository's manifest declares, a service it is a client
of, without copying the module. The manifest imports it, naming the other manifest by a path relative to its own
directory, the modules it takes from it, and the digest of what it takes:

```json
{
  "v": 1,
  "imports": [
    {
      "manifest": "../../service/formal/models.json",
      "sha256": "8112528bcb1d06848c4d476178205fd8cc1f3fbd6282bb3cd8ea9c38db176051",
      "modules": ["Service"]
    }
  ],
  "models": [
    {
      "module": "Client",
      "parts": {"Guarded": "TRUE"},
      "promise": "RefinesService",
      "refines": "Service",
      "no_progress": "a client that stops at the service's limit",
      "runs": [
        {"config": "Client.cfg", "expect": "holds", "states": 7},
        {"config": "Client_without_guard.cfg", "expect": "violates", "invariant": "CountWithin",
         "without": "Guarded", "promise": "broken"}
      ]
    }
  ]
}
```

- **A module taken is one that manifest declares as a model**, so one its own judgement judges; every module it reads,
  beside that manifest or brought by that manifest's own imports, comes with it, and every run of this manifest is
  given them beside its own modules. They are not judged here: SANY reads them only as a module of this manifest reads
  them, no run of theirs is made and no proof of theirs is asked. The report says what the judgement assumes, one line
  for each: `assume Service of ../../service/formal/models.json, sha256 ...: judged by that manifest, not here`. A
  refinement judged here establishes that this manifest's model refines the service at this manifest's
  configurations, and nothing of the service's own properties, which its manifest's judgement establishes.
- **The digest is of content**: each module's declaration by its own manifest and the text of every module that comes
  with it, never a path. `--record` writes it, beside the counts; a judgement over modules that give another digest
  is refused before any tool runs (`formal/import-changed`), since the counts it records were measured over other
  modules. Run `--record` again and read the diff. `formal theorems` refuses a changed import as well.
- **An import is refused by name**: one whose manifest is not there or cannot be read (`formal/import-unresolved`),
  one that takes a module that manifest does not declare (`formal/import-undeclared`), a module name an import brings
  that a module of this manifest, a module it declares or another import's module holds too
  (`formal/import-clash`), and an import that leads back to a manifest on the way to it (`formal/import-cycle`): an
  assumption that rests on itself proves nothing. A malformed import, one no module reads or refines, or one that
  records no digest where the judgement does not write it (`--record`) is a problem of the declaration
  (`formal/declaration`).
- **A caller that confines the judge confines its imports.** Every import is read through the folder `SCE_FILE_ROOT`
  names, where a caller names one; an import outside it is answered as a file that is not there. A repository that
  confines the judge and imports another repository's models names a folder that holds both checkouts.

`sce-build/tests/fixtures/formal_imports` is two manifests shaped so: a service, and a client of another manifest
that imports it, instantiates it and refines it.

### A run of code that is no document's: `events`

A repository whose code is written by hand, a C interface say, reads its runs against a model it wrote by hand with
the same command. It writes three things, and no cursor, no acceptance invariant, no program that runs TLC and no
reader of TLC's output: those are the judge's, the same for every model (D7).

**The run** is a file of JSON Lines (`schemas/sce-event-run.v1.schema.json`), which the repository's recorder writes.
The first line is the header, `{"v": 1, "lost": 0}`, perhaps with `"constants"`, what the recorder knows of the
model's constants before the run starts; a run whose recorder lost an event judges nothing and is refused. Every other
line is one event: an object with `"event"`, its kind, and whatever fields the kind has, each a string of printable
ASCII, a 32-bit integer, a boolean, a list or an object of them. Places count the events from 0.

```jsonl
{"v": 1, "lost": 0, "constants": {"Quota": 2}}
{"event": "open", "who": "p1"}
{"event": "want", "who": "p1", "token": "t1"}
{"event": "take", "who": "p1"}
{"event": "leave", "who": "p1"}
```

**The map module** is a module of TLA+ beside the manifest that extends the model and says what step of it each event
is. The judge gives it one event at a time, as a record with the event's fields, and it answers with an action (the
fixture's, in part):

```tla
---- MODULE DeskTrace ----
EXTENDS Desk                      \* the model: Init, Next, vars, and its actions
CONSTANT Events                   \* the run's events, given by the judge (map.events)
VARIABLE wanted                   \* what the map remembers between two events

Stocked == {Events[i].token : i \in {j \in DOMAIN Events : Events[j].event = "stock"}}

MapInit == Init /\ wanted = [p \in Parties |-> "nothing"]

Recorded(e) ==                    \* map.step: the step an event is
    \/ /\ e.event = "open"
       /\ OpenSession(e.who)
       /\ UNCHANGED wanted
    \/ /\ e.event = "want"         \* no step of the model: the map remembers it
       /\ wanted' = [wanted EXCEPT ![e.who] = e.token]
       /\ UNCHANGED vars
    \/ /\ e.event = "take"         \* the model's step, with what was asked for
       /\ TakeToken(e.who, wanted[e.who])
       /\ wanted' = [wanted EXCEPT ![e.who] = "nothing"]
    \/ /\ e.event = "leave"
       /\ CloseSession(e.who)
       /\ UNCHANGED wanted
    \/ /\ e.event \in {"stock", "note"}   \* no step of the model, and nothing to remember
       /\ UNCHANGED <<vars, wanted>>

Unrecorded(e) ==                  \* map.hidden: steps the run does not record,
    /\ e.event = "leave"           \* taken before the event that needs them
    /\ AskToClose(e.who)
    /\ UNCHANGED wanted
====
```

An event that is no step of the model leaves the model's variables as they were. An event that is two steps of the
model is a hidden step and a recorded one. What must be remembered from one event to a later one (a call's begin, read
at its return) is a variable of the map, started in the map's `init`. What depends on the whole run (the tokens it
stocked, the parties it names) is a definition over `Events`, which the map's configuration substitutes for a constant
of the model (`Tokens <- Stocked`); the judge writes the rest of the configuration.

Every step TLC takes is held to the model's next-state relation, or leaves the model's variables as they were (D10).
So a mistake in a map makes the judge refuse a run the model has, and never accept one it has not: a map that names an
action with an argument the model never quantifies over is refused where it does so.

**The manifest** names the run, the map module, its configuration, the directories the model is read from where it is
not beside the manifest (`library`, relative to the manifest's directory), and the map's operators:

```json
{
  "v": 1,
  "events": [
    {
      "trace": "runs/accept_two_parties.jsonl",
      "module": "DeskTrace",
      "config": "DeskTrace.cfg",
      "library": [".."],
      "map": {
        "init": "MapInit", "step": "Recorded", "hidden": "Unrecorded",
        "next": "Next", "vars": "vars", "events": "Events"
      },
      "altered": [
        {"at": 3, "event": "open", "field": "who", "value": "p1"},
        {"at": 7, "event": "want", "field": "token", "value": "t1", "refused_at": 8,
         "why": "a want is the asking of a take: the desk takes its token at the take"}
      ],
      "unaltered": {"note": "a note is no step of the desk, and the map reads nothing of it"}
    },
    {
      "trace": "runs/refuse_take_past_quota.jsonl",
      "module": "DeskTrace",
      "config": "DeskTrace.cfg",
      "library": [".."],
      "map": {
        "init": "MapInit", "step": "Recorded", "hidden": "Unrecorded",
        "next": "Next", "vars": "vars", "events": "Events"
      },
      "refused_at": 6
    }
  ]
}
```

- A run with no `refused_at` must be accepted: some behaviour of the model takes every event in order. Every kind of
  event it holds has an altered run, one field of one event given another value, which must be refused at that
  event; or a line of `unaltered` that says why no change of the kind is refused. An event that says too little to
  be checked is seen so (ADR 0115, D4).
- An altered field that the model reads only at a later event names that event (`refused_at`, after `at`) and says
  where it is read (`why`); it must be refused exactly there.
- A run with `refused_at` is the run of a defect: it must be refused at that event, and takes no altered run.
- Every `.jsonl` of the directory of a declared run is declared. A name of `map` no module defines, or defines of
  another number of arguments, a constant given twice or declared by no module, and a module in two places are
  refused as `formal/declaration`, before a tool runs.

**A run of several sessions against a model of one** names `"project": {"field": "who", "constant": "Self"}`: the run
is judged once for each value its events give the field, in the order they first appear, with the map's constant given
that value. Every event is in every reading, and the map says what an event of another session is to this one (often
nothing: `UNCHANGED`). The run is accepted when every reading accepts it, and refused at the earliest event any
reading refuses (D11).

The line of a run is `ok   <run> under <configuration>: a behaviour of <module> (<n> events), to TLC`, or `FAIL` with
the event no behaviour explains, `events[n] (<kind>)`. TLC alone judges an event run; the traces judge admits the
pinned Apalache as well before it reads a manifest's runs, so both are installed. The whole of this is
`sce-build/tests/fixtures/formal_events`, a model composed of two services, two maps, an accepted run of each with its
altered runs and three runs of defects, which the gate `formal-traces` judges and
`the_events_fixture_is_judged_as_declared_and_within_its_model` judges from a copy outside this tree.

## The theorem of a view (ADR 0151, D7)

**T1, the plans are noninterfering**: over two contents a viewer may read alike (each table's rows the viewer may
read, `Vis`), every operator but a scan of a plan lifted over its viewers gives that viewer the same rows, for every
plan the build can make and every size. It is `lemma_t1` of `backends/rust/formal-spec/view.rs`, proved by induction
on the operator's position over the specification of a plan of four shapes (a scan, a filter, a join, and an operator
that maps one viewer's rows), and it is of the plans the reference evaluator evaluates: its rule
(`backends/rust/view-reference/src/lifted.rs`, `refusal_at` and the checked caller of its walk) is proved to admit
only plans the specification's rule admits, and the partitions a join meets (`partners`) are proved to be the
specification's. `ViewPlan::verify` holds every plan the build makes to the same rule. Taken as given, and held by the
tests of the evaluator (`sce-build/tests/a_view_is_answered_by_its_plan.rs`,
`sce-build/tests/a_change_outside_a_viewers_relations_leaves_its_value_byte_identical.rs`): that each operator that
maps a viewer's rows is a function of that viewer's partition, which the evaluator maps alone; that a filter keeps the
rows of the relations' perfect model and of the position they were followed to; and that one value has one form of
bytes (ADR 0101). T2, that maintenance is exact, is the Rust operators' (ADR 0151, step 5).

**T3, a parameter keys the arrangement** (ADR 0194, D3): for a plan whose every operator after a lookup's selection
carries the lookup's column, a group holding it in its `by`, the part of the plan's rows whose column holds a value is
the plan of the rows with that value in place. It is `lemma_t3` of the same specification, proved by induction on the
operator's position, and it is of the plans the reference evaluator evaluates: the rule the build's check holds each
operator to (`backends/rust/view-reference/src/page.rs`, `passes`) is proved to be the specification's.
**T4, a walk reads each unmoved row once** (ADR 0194, D4): in an order total over a binding's rows, a page begins at
the first row whose seek key is after the key read, and a walk, each read after the `next` of the one before, reads
every row the walk's changes do not move exactly once, in the order. It is `lemma_t4`, and the seek key
(`seek_terms`, every key of the order after those a binding fixes) and the descent that finds where a page begins
(`first_after`) are proved to be the specification's. It holds as well of a walk of a view searched by the members of a
JSON value (the amendment of 2026-12-31, B2), whose reads look each at the rows of a list of their own and show some of
them: a row that has every member asked for is in each list, and is shown by one read and no other
(`lemma_t4_of_members`), since each read of a list with a row looks at one at least (`lemma_looked`); the step of
`looked_at` that counts them is proved to be the specification's. Taken as given, and held by
`sce-build/tests/a_page_is_a_seek_in_the_total_order.rs`: that the evaluator compares a row's seek key with the key
read by the one comparison of ADR 0151 D2, and that it reads the rows of a binding from the plan with no selection as
from the query with the values in place, which the test holds over generated changes.

**T2 of the arrangement a view read by pages keeps** (ADR 0194, D5 and D9): the ordered, counted index of the Rust
runtime (`backends/rust/forge-runtime/src/view_maintenance/ranked.rs`) is proved to be a sequence: a put is the
sequence with one item more at its place, a take the sequence without one, a run its items from one place up to
another, and the place a descent finds is where the items a condition holds of end. Every node is proved to keep the
count of its subtree and the balance of its two sides after every change, with the integers (3, 2), and a tree so
balanced is proved no deeper than the logarithm of its count to the base four thirds, and so is no recursion of the
file. Taken as given, and held by the tests of the arrangement written over it (`arrangement.rs` beside it): that a
place is compared by the one comparison of ADR 0151 D2; that a read asks for the ends of its own binding; and that an
index holds fewer rows than a `usize` counts, each row being an allocation of its own.

## What all of this stands on

- **TLC**, the release the judge pins, and the pinned Java runtime that runs it.
- **Apalache**, the pinned release, its Z3 and the pinned Java runtime that runs it; and the types a model names for it, read by a
  person: that they give each variable a value of its type and narrow nothing the invariant does not.
- **Verus**, the pinned release, its Z3 and the Rust release it runs on; that its reading of Rust is the compiler's.
- **A binary number's sign, significand and exponent** (ADR 0162, D13). The proof of `toDecimal` is stated over
  them, and `sce_decimal::Binary::parts` reads them out of the number's bits, which Verus does not hold. That reading
  is held by a test of every one of the 2^32 binary32 values
  (`backends/rust/decimal/tests/every_binary32_is_its_sign_significand_and_exponent.rs`) and by generated binary64
  cases (`backends/rust/decimal/tests/a_decimal_changes_radix_as_the_cases_say.rs`). The binary number nearest a
  decimal (`toFloat64`, `toFloat32`) is the platform's correctly rounded reader of decimal text, given the canonical
  text, and is held by the same generated cases, not proved.
- **Storm**, the pinned package, its libraries and the system's it is run with; that its reading of JANI is the
  format's. What it builds is held to TLC's graph, so a quantity it computes (ADR 0119, D3, when built) is of a model
  whose behaviour TLC judged.
- **The bounds** of a configuration: an error past them is not found. A theorem for every size (level 3, TLAPS) is what
  would say so; an inductive invariant says it for every length at the size named, and no more.
- **That the model is of the code.** No model reads the code. A generated model (level 4) is read from the tables the
  code is printed from, and that the code runs them as the model does is level 5's to show (D8). A proof (level 6) is of
  the code it is written on, and the model its preconditions name is read by a person.
- **That the promise is what was meant.** It is read by a person.
- **That `AppendixD.tla` is the recommendation's algorithm.** It is read by a person against the text, until the W3C
  corpus run by the Interpreter is accepted by it (ADR 0115, D8).
- What is judged elsewhere and not here: the memory order (GenMC), the bytes of a wire (the conformance kits), and
  cryptography (assumed).