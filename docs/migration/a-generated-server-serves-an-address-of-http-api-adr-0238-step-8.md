# A generated server serves an address of `http_api` (ADR 0238, step 8)

## Who it concerns

A deployment whose `servers:` name a machine bound over `http_api`, whoever writes the root of a server by hand, and a
program that reads a server's configuration itself. Every generated server changes in one statement of its root, and
its configuration only where the deployment has such a binding.

## What to do

- **`servers:` takes a machine bound over `http_api`**, which it refused before. The configuration states the tokens
  of the address (`listeners.<listen>.tokens`, docs/SCE_SERVER_DEPLOY.md, section 2.7), and a start without one is
  refused.
- **A root written by hand** over `sce-rust-server` states what an address accepts:
  `Listener { listen, accepts: Accepts::Https { authenticator, key_pins } }` where it was
  `Listener { listen, authenticator, key_pins }`. A generated one is written again by its build.
- **A program that reads `sce_rust_server::configuration`** finds `tokens` on `ListenerConfiguration` and
  `max_requests` on `ListenerBounds`, both empty for an address of `https`.
- **A server a program puts together itself** tells its pool once that the client is ready (`Pool::peer_ready`), before
  the door serves (`Door::transport`).
