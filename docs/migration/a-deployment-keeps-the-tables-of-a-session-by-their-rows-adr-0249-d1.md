# A deployment keeps the tables of a session by their rows, ADR 0249 D1

`sessions: { ..., tables: rows }` has the store of a keyed pool keep every `map` and `set` variable of its machine by its
entries: a write carries the entries put and removed, and not the tables. Without the key nothing changes, and a
checkpoint is the bytes it was.

## Who it concerns

Whoever operates a generated or a hand-written server whose session holds a table that grows: a directory a provisioning
client writes, a read model that follows a stream.

## What to do

- Add `tables: rows` to the machine's `sessions:` and generate it again. The document does not change.
- Nothing else is moved: each session takes the new form at its next write, which writes its tables whole once.
- An earlier build of the same document that has the key reads such a session, and one that has it not writes it whole
  again; a build before the store's layout that holds rows refuses the file.
- A program that reads checkpoints itself meets format 2 for such a session, whose state holds no table.
