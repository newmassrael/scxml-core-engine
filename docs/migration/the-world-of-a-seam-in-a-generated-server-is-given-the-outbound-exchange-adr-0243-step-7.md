# The world of a seam in a generated server is given the outbound exchange, ADR 0243 step 7

A server the build generates opened the world of each seam from its configuration and gave it nothing else, so a world
that reaches another system by the reference host's exchange, with its kept request and its idempotency key, could be
served only by a program written by hand. The seam's entry in deploy.yaml now gives it one.

## Who it concerns

- A deployment whose seam calls another server over HTTP, served by a program of its own for want of this.
- Nobody else has anything to do: the key is new, and an entry without it is read as before.

## What to do

- Write `exchanges: true` in `servers.<name>.seams.<seam>`, beside `body` and `world`. The server then writes
  `destinations:` and `exchanges:` too, and its configuration names `key_encryption_key`, as for a machine that starts
  `sce-host-http-exchange`.
- Implement `sce_rust_server::ExchangingWorld` for the type `world` names, in place of `SeamWorld`. `OfSession` is the
  type the seam's generated `World` trait is implemented for, with `type Call = sce_rust_server::CallIdentity`, and
  `of_session` puts the `Exchange` it is given into it. The world call that reaches the server hands
  `Exchange::make` its `CallIdentity`, the request by the field names of docs/SCE_HOST_FEATURES.md section 5, and the
  milliseconds it may wait within.
- `Exchanged` holds `error`, empty when a server answered, `status`, `headers`, `body` and `attempts`. A program
  written by hand reads the same from `ReferenceHost::exchange_for` with `Exchanged::of`.
