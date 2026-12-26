# A session store has a file beside it that its processes take turns by (ADR 0248, D7)

A process that wrote one transaction after another into a `SqliteStore` kept every other process of the file from
writing until its bound of 5 s had passed, and the other's saves and lease renewals failed. The processes now take turns
by a lock on an empty file beside the database, `<file>-turns`, which the store makes when it is opened.

## Who it concerns

- Whoever keeps sessions in a `SqliteStore`, a generated server's program included: the file is there from the first
  start of this build.
- Whoever has two processes on one store, the active one and its standby: while one of them is of an earlier build,
  that one takes no turns.

No type and no call of the crate changes, and the database's layout does not either.

## What to do

- Let the account the server runs under make files in the directory of the store, which SQLite's own two files ask for
  already. A store that cannot make or lock the file does not open, and its failure names the file.
- Where a list says which files a server may write, or which are of the store, add `<file>-turns`. It holds nothing, so
  a backup leaves it out.
- Do not remove it while a process has the store open.
- Bring the processes of one store to this build together where you can. An earlier build beside this one works as
  before, and may still keep the other from writing while it is under load.
