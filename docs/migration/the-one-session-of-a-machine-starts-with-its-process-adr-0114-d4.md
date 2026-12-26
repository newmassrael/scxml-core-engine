# The one session of a machine starts with its process, ADR 0114 D4

A machine declared with `sessions: { key_from: none }` is one session, and it began at its first input. A machine that
acts before it is asked anything, one that pulls an outside source or sends after a delay, never began. `Pool::due` now
names that session while nobody started it: the store holds none, the process has had none in memory, and no other
process leases its key.

## Who it concerns

- A server, generated or written by hand over `sce_rust_mesh::pool::Pool`, with a machine of `key_from: none`. A
  machine keyed by a field or by the client is served as it was.

## What to do

- Nothing, where the machine waits in its initial configuration: it is started, saved and let go as idle.
- Where its initial configuration sends, calls or arms a delay, that now happens at the process's first look at what is
  due, over a store that holds no session of the machine, and not at the first request.
- Where the machine reaches a top-level final state, the next process starts it again at once, and not at the next
  input.
