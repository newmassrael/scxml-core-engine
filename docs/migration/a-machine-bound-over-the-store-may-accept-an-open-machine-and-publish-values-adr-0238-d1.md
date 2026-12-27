# A machine bound over the store may accept an open machine and publish values, ADR 0238 D1

A server of `servers:` was refused (`mesh/deploy-invalid-server`) for a machine that is bound to another over the store
and also accepts an open machine or publishes values (`subscribable:`). Both are taken now, and with them a journal the
machine keeps or follows: one machine may be all of these at once. A sealed store still refuses a machine that publishes
values, since it does not keep them yet; a machine that publishes none is served from it with all the rest.

## Who it concerns

- A deployment that split one machine in two, or left its server written by hand, to pass the refusal.
- Nothing a deployment had accepted before changes.

## What to do

- Join what was split, or name the machine in its server's `machines:`, and generate the server anew. A machine bound over
  the store makes its server write `read_every_ms:`, as before.
