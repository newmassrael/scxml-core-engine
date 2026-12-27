# A checkpoint of format 2 names the tables of its session (ADR 0249, D4)

`Checkpoint::tables` says how many rows each table of a session has whose tables the store keeps by their rows, and
`None` for a session kept whole. The checkpoint of the one is of format 2, that of the other of format 1, byte for byte
as it was. `checkpoint::load` reads the rows with the checkpoint and puts them together into the state. No generated
machine is kept by its rows yet, so no pool writes format 2.

## Who it concerns

- Whoever builds a `Checkpoint` of `sce-rust-mesh` with every field named.
- Whoever reads `sce-mesh-checkpoint` documents outside this core.
- Whoever implements `SessionMachine` or `SessionFactory`: nothing to do, unless the machine is to keep tables by rows.

## What to do

- Give a `Checkpoint` of your own `tables: None`.
- Refuse a `format` you do not read before you read anything else: a checkpoint of format 2 is no whole session without
  the rows its store holds.
- For a machine of your own that keeps tables by their rows, implement `SessionMachine::save_rows` and
  `settle_tables`, and `SessionFactory::restore_rows`, over `map_rows_to_saved`, `set_rows_to_saved` and their readers in
  `sce_rust_runtime::saved_state`. Hand each table the one `MovedRoom` `save_rows` is given: a table that moved more
  than is left of it is given whole.
