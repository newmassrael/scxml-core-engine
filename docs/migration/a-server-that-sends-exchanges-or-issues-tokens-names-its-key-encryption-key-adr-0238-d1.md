# A server that sends exchanges or issues tokens names its key-encryption key, ADR 0238 D1

Whoever runs a generated server whose store is `clear`, and whose machines start `sce-host-http-exchange` or
`sce-host-credential-issue`, adds `key_encryption_key` to its configuration. The host makes the idempotency key of an
exchange and the text of a token by keys of its key ring, and such a server kept the ring in memory: each start drew new
keys. An exchange that was kept and not yet answered when the process ended was sent again under another key, and the
server it reached, which knows a repeat by its key, applied it a second time. The ring is now kept in the server's
store, so the keys are the same at every start.

## Who it concerns

- A server program written by `sce-codegen orchestrate --server` with `store: clear` whose machines start one of the two
  operations. One that names a `key_encryption_key` already, for another operation or a binding's `sign`, changes
  nothing.
- A program written by hand is not changed. One that serves either operation gives its host a key ring over its store
  (`ReferenceHost::set_keyring`), as docs/SCE_SERVER_DEPLOY.md section 3.2 says.

## What to do

- Generate the program again, and add the member it now asks for to its configuration, beside `store`:
  `"key_encryption_key": { "file": "wrapping.key" }` or `{ "variable": "<name>" }`, 32 bytes or their 64 hexadecimal
  digits, made once and kept apart from the store. A configuration without it is refused at the start (exit 78).
- The first start draws the ring's keys. An exchange kept by the version before and not answered yet goes out once more
  under a key the other server has not seen, as it did after every restart until now: let the exchanges in flight end
  before the stop, or look on the other server for what they made.
- A token issued before stays valid: the store knows it by its digest.
