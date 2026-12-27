# An entry behind one a session was let go with is taken in after it, ADR 0114 D4 and ADR 0182 D3

A pool that follows a journal, or is bound to another over the store, hands a session the rows of its key in their
order, and a session keeps one position of each journal and each queue. When a session was let go before the store kept
what it took in, a row already waiting behind the lost one was taken in first by the session loaded next. The lost row
was then dropped as a repeat, and the reader passed it: it never took effect. The rows behind are now given back with
the lost one, and all of them are handed again in order.

## Who it concerns

- A server, generated or written by hand over `sce_rust_mesh::pool::Pool`, of a machine that follows a journal
  (`follows:`) or is bound over the store. No other machine lost anything.
- A row was lost where two rows of one key waited for one session, and the first of them was lost in one of these ways:
  - it ended the session, its machine reaching a top-level final state, and the removal of the session was not made: the
    store failed it (a database that stayed locked past its timeout, a full disk) or refused it, or the lease of the key
    had run out;
  - it waited unsaved, a save having failed, in a session that had also taken in what an instance of an open machine
    sent, and the incarnation of that instance ended before the next save, which was refused for it. This is a machine
    that follows a journal and binds an open machine; no machine is bound over the store beside an open one yet.

## What to do

- Nothing in a program or a deployment.
- A row lost before is not handed again, since the session's position is past it. The pool told its host of the cases
  above: `PoolError::Store` or `PoolError::LeaseLost` with the key of the session, or `PoolError::Fenced`. None of
  them says that a row was lost, since the pool did not know it.
- A view that may have missed a row can be built again from its journal, whose entries are kept.
