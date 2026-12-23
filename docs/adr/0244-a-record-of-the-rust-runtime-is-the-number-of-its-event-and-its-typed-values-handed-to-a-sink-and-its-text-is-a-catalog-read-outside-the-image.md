# ADR 0244 — A record of the Rust runtime is the number of its event and its typed values, handed to a sink, and its text is a catalog read outside the image

- Status: Proposed (2026-12-23)
- Date: 2026-12-23
- Scope: `backends/rust/runtime/src/log_seam.rs` (new), the places of the runtime that reported on themselves
  through `sce_log_*!` (`engine.rs`, `compiled.rs`, `invoke.rs`, `host_processor.rs`, `event_payload.rs`,
  `helpers/entry_exit.rs`), the runtime's features (`log-sink`, `log`), the committed catalog
  `backends/rust/runtime/sce-runtime.log-catalog.json`, the name table `sce-codegen generate` writes beside each
  Rust machine (`sce-build/src/name_table.rs`), the wire schema `schemas/sce-log-decoding.v1.schema.json`, and the
  `nostd-mcu` gate's step that weighs an image's records
- Amends: ADR 0053, the amendment of 2026-11-25 (the `log` facade), by its amendment of 2026-12-23
- Related: ADR 0060 (header-only C++ code logs through a sink the program installs)

## Context

The runtime reported on itself at 39 places, each a `sce_log_*!` call with a format string and its arguments. With
the `log` feature each call formatted its text and handed it to the `log` facade; without it the call compiled to
nothing (ADR 0053, amendment of 2026-11-25). A device therefore had two choices: carry every format string and the
formatting machinery of `core::fmt` in its image, or have no record at all. A bare-metal image is where both costs
matter most, and where a record is most often wanted, kept in a ring of RAM or sent over a link and read on a host.

The textbook answer is deferred formatting, as in defmt, in the trace formats of operating systems (Event Tracing
for Windows' manifests, LTTng's metadata) and in the CTF trace format: the device keeps or sends what varies (which
event, and its values), and the text that never varies is a document the reader holds. The device then holds no
text and formats nothing.

## Decision

### D1. An event is declared once, with a number, a level and the kinds of its values

Each place is an event of `log_seam::events`, declared once in `declare_events!`: a `u16` number, a level
(`error`, `warn`, `info`, `debug`), the kinds of the values it carries, and its template, the text it was written
in, with `{}` for each value. A call site names the event and its values (`log_event!(INVOKE_DEFERRED, Str(id))`), and the build refuses a call whose values are not of the event's kinds, in number and in order, by a
constant assertion at the call site.

The kinds are `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `str` (UTF-8 of any length), `state`
and `event`, each named in the catalog with its width in bytes and whether it is signed. A count the runtime holds
as `usize` is a `u32`, the widest it is written as (`log_seam::count`), so a record is the same on every target.

### D2. An event is identified by its provider and its number; a record carries neither the provider nor text

The pair (provider, number) identifies an event. The runtime is one provider, `sce-runtime`, and every record a
`LogSink` is handed is of it, so a record carries the number, the level and the values only: the trait a record
arrives through says whose it is. A second provider, if one comes, has a sink trait of its own.

A number is given once. An event added takes the next number; an event removed leaves its number in
`log_seam::RETIRED`, and the number is never given again, so a reader decoding a record written by an older image
against a newer catalog never reads it as another event. The unit test
`every_number_given_stays_with_its_event` holds every name to its number, and
`no_number_is_zero_given_twice_or_retired` holds the rule.

### D3. A state or an event travels as its id, and the machine's name table names it

A record that names a state carries its `StateId`, and one that names an event the machine declares carries its
`EventId`: two bytes, where the name was a string of any length. An event the machine does not declare (an
external name nothing matched) stays a `str`, since it has no id.

`sce-codegen generate -l rust` writes beside each machine its name table, `<machine>.names.json`: the machine's
states in the order of their `StateId` and its events in the order of their `EventId`, the null event last as the
empty name, with the `source_hash` of the files the table belongs with. A value of kind `state` or `event` is a row
of it. `a_rust_machine_names_its_states_and_events_in_their_id_order` generates two machines, one flat and one of
regions and histories, and holds each table to the `STATES`, `EVENTS`, `get_state_name` and `get_event_name` of the
machine generated beside it.

The four functions of `helpers::entry_exit` took the state's name as `&str`; they now take the state itself,
`Option<P::State>`, generic over the machine's policy, so what they record is the id. They had no caller in this
repository.

### D4. The sink: installed once, with no cost where none is asked for

`LogSink` is a `no_std` trait with one method, `record(&self, &Record)`, and `set_sink` installs one for the
program, once, as a `log` logger is installed; a second call is answered `SinkAlreadySet`. The sink is global,
not a parameter of `Engine`, because the records come from free functions (`helpers::*`, `invoke`) that hold no
engine, and a type parameter on every engine would change every generated machine for a choice the program makes
once. The slot is one compare-exchange on an atomic byte and a cell written once, so it needs no allocator and no
lock on any target.

The runtime's features decide what an image carries:

- **no `log-sink`**: no place records anything. Each call site compiles to a branch never taken that type-checks
  its values, so a call site compiles alike in every build. The image holds no template, no name and no
  formatting.
- **`log-sink`**: each place hands its record to the installed sink, or to nothing when none is installed. The
  image holds no template and no name.
- **`log`** (which asks for `log-sink`): with no sink installed, each record is written to the `log` facade under
  the target `sce`, at its level, in the text it always had: its template with each `{}` the next value, a
  `state` or an `event` written as the name the machine's policy gives it (`#<id>` where the policy has none). A
  sink, once installed, takes every record instead.

### D5. `log` stays, as the adapter from the records to the facade

The text a host's logger shows is the template filled with the values; written by one adapter (`log_seam`'s
facade), it is the same text for every place, where each place formatting its own string would be 39 copies of one
rule. Removing `log` would leave every host that reads the runtime's records through a `log` logger (`env_logger`
in the tests, the sinks of `sce-rust-peer-capi` and `sce-rust-relay-server`) to install a sink and write its own
adapter, the same code in each. So `log` is kept, in `default`, and is the one adapter: a consumer who writes
nothing reads the same records in the same text. `the_facade_writes_each_event_as_its_call_site_did` holds every
template, filled, to the string its call site formatted before.

The exported `sce_log_*!` macros stay for the crates and the generated code that write text of their own through
the runtime's facade; the runtime's own places no longer use them.

### D6. The catalog is generated, committed and held to the declarations

`log_seam::catalog_json` writes the catalog from the declarations: its `format` (`sce-log-catalog`), `v`, the
`status` of its schema, the provider, every kind with its width and whether it is signed (and, for `state` and
`event`, the member of the name table it is a row of), every level with its number, the retired numbers, and every
event with its number, name, level, kinds and template. The committed `sce-runtime.log-catalog.json` is that text
(`the_committed_catalog_is_what_the_declarations_write`; `UPDATE_EXPECT=1` writes it again), and it reads back as
the declarations (`the_committed_catalog_reads_back_as_the_declarations`). A reader on a host decodes a device's
records with the catalog of the runtime the device was built with and the name table of each machine.

Both documents are one wire surface, `schemas/sce-log-decoding.v1.schema.json`, `pre-release`
(`SCE_WIRE_CONTRACTS.md`; the runtime's `CATALOG_SCHEMA_STATUS`). Neither carries a `generator` stamp: the catalog
is a committed file and a name table a file of every committed generated tree, and a stamp would move each with
every generator change.

### D7. A gate weighs what an image holds

The `nostd-mcu` gate builds the footprint probe for thumbv7em three times: with no feature, with `log-sink` and a
sink installed, and with `log`. It finds each template of the catalog by its longest run of literal text in the
image's bytes, and formatting by the symbols of `core::fmt` the image defines, leaving out the four impls
`compiler_builtins` has for its own integers: the toolchain puts that crate whole into every staticlib. The first two
images must hold no template and no symbol of `core::fmt`; the third must hold every template and link formatting, or
the reading is blind and proves nothing. The third installs a logger: with none, nothing raises the facade's maximum
level from `Off`, the optimiser drops every record, and the image holds no template although the feature writes text.
The step prints what a sink costs in bytes.

## Consequences

- A device keeps or sends a record in a few bytes (a number, a level, its values) and carries no text for it; the
  reader holds the text.
- The records a `log` logger receives are unchanged in level, target and text. Their `module_path` and `line` are
  now those of the adapter in `log_seam`, not of the place that made the record: the event's number names the
  place.
- Every committed Rust tree `generate` writes gains a `<machine>.names.json` per machine, which the regeneration
  writes and `sce_generated_tree.sh` and `materialize::is_generated_file` recognise as generated. The W3C route that
  generates the conformance machines writes none.
- A public signature changed: the four functions of `helpers::entry_exit` (D3).

## Alternatives considered

- **Format on the device and send the text.** What the runtime did; the cost this ADR removes.
- **Intern the format strings in a linker section, as defmt does.** It needs a linker script and a host tool that
  reads the ELF, on every target the runtime supports. The catalog written from the declarations gives the reader
  the same table with neither, and a test holds it to the code.
- **A sink as a type parameter of `Engine`.** It reaches only the engine's own places and changes every generated
  machine; rejected in D4.
- **Drop the `log` feature.** Rejected in D5: every consumer would write the same adapter.
