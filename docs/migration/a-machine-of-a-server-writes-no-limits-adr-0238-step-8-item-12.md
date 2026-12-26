# A machine of a server writes no `limits:` (ADR 0238, step 8, item 12)

A machine's `limits:` in `deploy.yaml` gives a size to a bounded collection, a queue or a broadcast log whose document
asks the deployment for one (`source="deploy"`). A statechart holds none of them, so a name written there for a machine
a server serves was read by nothing, and its author was told nothing. It is refused now, each name named
(`mesh/deploy-invalid-server`).

## Who it concerns

A deployment that writes `limits:` on a machine named under a device's `servers:`. A machine no server serves is read as
before.

## What to do

- **A named bound of the machine's documents** (`scim_accounts`, `shared_typed_text`) is moved by the build: write it in
  the limits file, `{"v": 1, "limits": {"scim_accounts": 16384}}`, and give the generator the file with
  `--limits FILE`. The machine was generated with the library's size until then, whatever `deploy.yaml` said.
- **A collection of a hand-written part of the server** takes its size from a machine entry of its own, one that no
  `servers:` lists; its document names that entry in its key, `machines.<name>.limits.<limit>`.
