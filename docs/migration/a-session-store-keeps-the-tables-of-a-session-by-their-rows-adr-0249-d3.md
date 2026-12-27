# A session store keeps the tables of a session by their rows (ADR 0249, D3)

A write of a session may say what it does to the session's tables beside its state (`Write::tables`): the rows it
removed and the rows it put, or a table whole. The store keeps them in the transaction that keeps the state, and
`SessionStore::load` answers both, read at one version. No machine gives a table yet, so no session is written by rows.

## Who it concerns

- Whoever builds a `Write` or a `Written` of `sce-rust-session-store` with every field named.
- Whoever implements `SessionStore`, or wraps another store in one.
- Whoever keeps sessions in a `SqliteStore`: its layout is 24.

A program that keeps its sessions through a pool is written as before.

## What to do

- Give a `Write` the fields `tables` and `bound`, `&[]` each for a session kept whole; `Write::put` and `Write::delete`
  give them, so a literal that ends with `..Write::put(...)` is as it was. Give a `Written` the field `bound`, empty from
  a store that binds nothing.
- A store of your own compiles without a change where it answers `Written` with the new field. Have it refuse a write
  whose `tables` is not empty with `NoTables` before it writes anything, as a store that keeps no rows does, or keep them
  and hold it to `table_conformance`. A store that wraps another passes `load`, `rows_of`, `rows_after`, `stage`,
  `arrange` and `let_go` on to it.
- Give a store of your own that keeps rows `stage` and `let_go`, by which a table too large for one transaction is
  written in pieces (D10); without them it refuses a session that moves more than `tables::IN_ONE_WRITE`.
- A store of your own that finds rows by an index may give `arrange`, by which a pool puts the rows of such a table in
  the order the index grows in, and one that wraps another passes it on. Without it the rows are staged in the order of
  the map: the table is the same, and more is written.
- A host of your own that serves a pool over such a store calls `Pool::let_rows_go` on its schedule, as it calls
  `Pool::evict_idle`. A generated server does.
- A file of an earlier layout is brought to 24 when it is opened, and no session of it is written. An earlier build
  refuses the file from then on, as it does after every change of the layout.
