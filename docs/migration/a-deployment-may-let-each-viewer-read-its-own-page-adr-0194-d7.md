# A deployment may let each viewer read its own page (ADR 0194, D7)

An entry of `readable:` may name a view with a viewer (`<sce:viewer of="person"/>` or `of="instance"`), whose page is of
the rows the one who asks may read.

## Who it concerns

An author of a Rust keyed pool that holds a view with a page and a viewer, and a host that asks a generated machine for a
page without the pool or writes a `SessionMachine` or a peer table by hand.

## What to do

- Write `audience: viewer` and beside it `viewer: principal`, `max_viewers` (how many viewers are kept at once) and
  `read_hold_ms` (how long one is kept past its last read). None has a default, and an entry whose audience is a list of
  machines takes none of the three. `max_viewers` bounds the generated machine, so the build needs no
  `--limit max_viewers` for that view; where `subscribable:` lists the same value, write the same number in both.
- For a view of persons, prove one to the machine: a binding of an open machine under `authenticator: key` with `sign:`,
  `verify:` and `receipt: durable`. For a view of instances, join one open machine to it.
- Name the viewers of the view's relations by a `string[B]` or an unsigned integer: who asks is told the host as a text.
- A client reads the answer `NotFound` with the reason `no-viewer` as "I am no viewer", and `Unavailable` with the reason
  `viewers-full` as "ask again after `read_hold_ms`".
- `PersistentPolicy::answer_read` takes who asks (`saved_state::Reader`) before the data, and answers
  `saved_state::ReadRefused` where it answered a `PayloadRefusal`: its `Payload` is that refusal. A host that asks a view
  with a viewer calls `hold_reader` before it, and `let_readers_go` as time passes; for a view without one it hands
  `Reader::default()`. `pool::SessionMachine` has the same three functions, and one written by hand changes the same way.
- `peers::Readable` has the field `viewers`: `None` in a table written by hand for a view everyone reads alike.
