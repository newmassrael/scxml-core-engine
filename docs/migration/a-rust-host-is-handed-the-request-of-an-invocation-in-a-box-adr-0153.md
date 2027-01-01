# A Rust host is handed the request of an invocation in a box (ADR 0153)

`sce_rust_runtime::HostInvokeEvent::Start` holds a `Box<HostInvokeRequest>`. The request now carries what a host may ask
of the session's blobs, which made the event far larger for a start than for a cancel.

## Who it concerns

A consumer whose host serves an `<invoke>` in Rust by a handler of `HostInvokeEvent`: `register_invoker`,
`register_invoker_for`, or the `fallback` of a generated registration. A handler that only reads the request's fields, or
moves them out one by one, compiles as it is.

Nobody else: the typed interfaces a build generates, and the hosts of every other language, are as they were.

## What to do

- Where the request is moved whole, as into a list of requests, write `*request` for `request`.
- Where a test or a wrapper makes the event itself, write `HostInvokeEvent::Start(Box::new(request))`.
