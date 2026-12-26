# A kept request is deleted with the end of its call, ADR 0150 amendment of 2026-12-27

A host keeps the request of an outbound exchange before it sends it, so a call made again after a restart sends the same
bytes. It kept every one until the session was removed, so a session that does not end kept the request of every call it
ever made. The write that keeps the end of a call now deletes what the call kept, and a process that lost its session to
another keeps nothing for it and sends nothing it had not begun to send. ADR 0150 says why no start can miss a request
deleted this way.

## Who it concerns

- A program that implements `sce_rust_mesh::served::SessionHost` or `sce_rust_mesh::pool::SessionFactory`, or calls
  `sce_rust_host_features::serve` for a session of a pool.
- A seam's world that makes its exchange with `ReferenceHost::exchange_for`.
- A program with a store of its own: an implementation of `sce_rust_session_store::ExchangeStore`, or of
  `SessionStore` beside it.
- A server the build generates (`servers:` in deploy.yaml) needs no change: it does all of this.

## What to do

- `SessionHost::build_policy` and `register`, and `SessionFactory::start` and `restore`, are given
  `tenure: &Arc<Tenure>` (`sce_rust_session_store::Tenure`) in place of `key: &str`. The key is `tenure.key()`.
- In `register`, write `serve_under(engine, host, tenure)` for `serve(engine, host)`, and
  `engine.serve_seam_calls(threads.runner().under(tenure))` for `threads.runner()`. What still calls the old forms
  compiles, and keeps each request until the session is removed, as before.
- `ReferenceHost::exchange_for` takes the tenure as its second argument, `Some(&tenure)`; a world keeps the one its
  machine was built with in `build_policy`. `None` is for a machine no pool serves.
- Give the reference host the pool's own handle of the store (`set_exchange_store`, with
  `SqliteStore::of_machine(<the machine>)` where the pool was given that one). Through another handle no lease is held,
  and every exchange completes `unavailable`.
- An exchange may complete `unavailable` where the session was taken over by another process while the call ran. The
  machine it answers to is gone by then, so a document reads it no differently.
- `ExchangeStore::keep_request` takes `under: Option<HeldLease<'_>>` and may answer `Keeping::Superseded`: with a lease
  that is not the one held on its key, keep nothing. `Write::over` names the requests a write deletes, in its
  transaction. `sce_rust_session_store::exchange_conformance` holds a store to both.
- Requests an earlier build kept stay until their sessions are removed.
