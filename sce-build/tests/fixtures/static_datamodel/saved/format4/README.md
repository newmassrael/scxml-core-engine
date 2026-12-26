# Format-4 reading fixtures

These are saved states in format 4 (`schemas/sce-saved-state.v4.schema.json`), kept for the readers of format 5.
Format 4 held no incarnation of the root. docs/adr/0150, D6, says how such a text is read: the root and every
session of its tree have none, and the identity each hands a host is the one it had, which held none. A restored
root is saved again without an incarnation, so the text it writes is format 5 with no `incarnation` member.

Every backend restores each text here with a machine of its document, at the wall-clock moment `1700000000000`,
as for the shared instances in `../`. Saved again at once, it writes, byte for byte, the format-5 text of the same
name in `read_as/`. That text is the shared format-5 instance of the same name in `../` without its incarnation,
and `sce-repository-tests/tests/saved_state_schema.rs` holds it to both.

| Fixture | What it is | Read as |
|---|---|---|
| `static_invoke_tree_working.json` | The shared tree as every backend wrote it in format 4. Its child runs the host-run invocation `clock`. | `read_as/static_invoke_tree_working.json` |

The host-run invocation fixture of the same kind is
`sce-build/tests/fixtures/host_processor/saved/format4/statechart_static_host_invoke_running.json`, read as
`read_as/statechart_static_host_invoke_running.json` beside it: a restored invocation is started again under the
identity it had, with no incarnation.
