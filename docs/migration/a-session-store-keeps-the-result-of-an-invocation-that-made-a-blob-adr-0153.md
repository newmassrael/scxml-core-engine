# A session store keeps the result of an invocation that made a blob, ADR 0153

An invocation that made a blob keeps what it completed with beside the request of an outbound exchange, so that a repeat
of it after a restart is answered with the blob the first start made. What an invocation keeps, its request and its
result, holds the blobs it names by grants of its own, given by the transaction that keeps it and ended by the one that
deletes it. The file of `SqliteStore` is of layout 31.

## Who it concerns

- A host that implements `ExchangeStore` itself.
- A host that gave grants to a holder of `HolderKind::Invocation` or `HolderKind::Upload` itself. None that used only
  what SCE generates did.
- A server that is rolled back: a build from before this one refuses a file this one opened.

A host that uses `SqliteStore` or `MemoryStore`, sealed or not, changes nothing: a file of an earlier layout is brought
to the new one when it is opened.

## What to do

- An `ExchangeStore` of your own implements `keep_request_holding`, `keep_result`, `kept_result`, `results_after` and
  `reseal_result`; the functions `a_result_is_kept_once_under_its_invocation` and
  `what_an_invocation_keeps_holds_the_blobs_it_names` of `exchange_conformance` check them. A store that keeps the
  sessions deletes the results where it deletes the requests (`Write::over`, `Write::sessions`).
- `HolderKind::Invocation` is a kind the store names itself: `BlobStore::change_grants` refuses a change of it. Name the
  blobs to `keep_request_holding` or `keep_result` in its place.
- The grant of an `Upload` ends by itself after `Leases::upload_ms`, as a client's does after `grant_ms`. Pass the blob to
  the holder that is to keep it before then.
- Run `Sealed::reseal_results` beside `Sealed::reseal_requests` when a sealing key is retired.
