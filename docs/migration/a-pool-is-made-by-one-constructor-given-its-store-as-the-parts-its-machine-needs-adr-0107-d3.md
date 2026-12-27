# A pool is made by one constructor, given its store as the parts its machine needs, ADR 0107 D3

`sce_rust_mesh::pool::Pool` had seven constructors and `follow_from`, one for each part of its store that a machine may
need, and none for a machine that needs its members, its values and its queues together. `Pool::new` is the one left. It
takes the store as `PoolStores::of(store)`, on which `members()`, `values()`, `queues(queues)` and `journal()` name what
the store keeps beside the sessions, and it takes the metrics it reports to. Every combination of the parts is served,
over a store in memory, on a file and sealed; a sealed store keeps no published values yet.

## Who it concerns

- A server written by hand that makes a `Pool`. A generated server is generated anew and needs nothing.
- A program that matches `PoolConfigError`: `NoMembers`, `NoValues` and `NoQueues` are gone. `Missing` holds the machine and
  every part that is missing (`StorePart`).
- A pool of a machine that follows a journal, or is asked at a position of one (`sessions.position_from`), made without
  `journal()` is refused as it is made. It was made without `follow_from` before, read no journal, and refused each
  position it was asked at (`internalError`), which no pool answers any more.

## What to do

- Give the store as the `Arc` of its own type, not as one of a trait object, and name every part it keeps. A part the
  machine does not need is left alone, so one line may serve every machine of a server. The last argument is the metrics
  port, `sce_rust_metrics::none()` for a program that reports nothing. What stood in place of `stores` and `metrics`:
  - `Pool::new(.., store, ..)` is `PoolStores::of(store)`, with `none()`.
  - `Pool::observed(.., store, .., metrics)` is `PoolStores::of(store)`, with `metrics`.
  - `Pool::with_members(.., store, ..)` is `PoolStores::of(store).members()`, with `none()`.
  - `Pool::observed_with_members(.., store, .., metrics)` is `PoolStores::of(store).members()`, with `metrics`.
  - `Pool::publishing(.., store, ..)` is `PoolStores::of(store).members().values()`, with `none()`.
  - `Pool::observed_publishing(.., store, .., metrics)` is `PoolStores::of(store).members().values()`, with `metrics`.
  - `Pool::over_store(.., store, queues, .., metrics)` is `PoolStores::of(store).queues(queues)`, with `metrics`.
  - `pool.follow_from(journal)` is `.journal()` on the store the pool is made with: the journal is of that one store, and
    a handle of another cannot be given.
- Where the store's type is not known to the caller, take it as a parameter:
  `store: Arc<impl JournalStore + QueueStore + MembershipStore + 'static>`.
- A store of your own is held to the pool's contract with every combination of its parts by
  `sce_rust_mesh::pool_conformance`, under the feature `conformance`.
