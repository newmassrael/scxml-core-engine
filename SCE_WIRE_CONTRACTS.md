# SCE Wire Contracts — Stability & Deprecation Policy

This document is the single registry for SCE's **surfaces**: the
checked-in schemas, stores and emitted artifacts that something outside
the code writing them reads as authority. Two kinds share the one table
below, and the `Format owner` column is what separates them.

**Wire surfaces** are produced by SCE, which owns their schema. An
external consumer builds tooling against them — a code generator that
reads SCE's output, a validator that lints Extended SCXML before
codegen, a traceability tool that maps generated symbols back to source
— so for these the registry answers one question without the consumer
reading the engine source: **"How stable is this surface, and how will
I learn when it changes?"**

**Spec-bearing surfaces** are checked-in machine-readable artifacts
carrying the specification model itself: which sections exist, which
code and which tests are bound to them, which fixtures the conformance
suites run, and what the vendored upstream said. Several are owned by
mnemosyne, an external tool, so registering one records **that it
exists and what it holds** — it does not move the format into SCE.
They are here because a surface nobody can find gets rebuilt: on
2026-09-13 this repository spent a day designing a requirement-trace
table that `docs/spec/scxml/.atomic/` had been running for months,
because the search vocabulary did not overlap and no entry document
named the stores.

This registry therefore covers the *stability contract* for wire
surfaces and *existence and content* for spec-bearing ones. The *shape*
of each surface is defined by its own schema file and per-surface
governance doc (linked below).

## Surfaces

| Surface | Format owner | Schema / artifact | Status source (producer ↔ schema header) | Current status | Shape governance |
|---|---|---|---|---|---|
| Diagnostics (`--error-format=json`) | SCE | `schemas/sce-diagnostic.v1.schema.json` | `SCHEMA_STATUS` (`sce-build/src/forge/diagnostic.rs`) ↔ `x-sce-schema-status` | `pre-release` | `SCE_ERROR_CONTRACT.md` §8 |
| Forge AST export (`--emit-ast`) | SCE | `apis/forge-ast.v1.schema.json` | `FORGE_AST_SCHEMA_STATUS` (`sce-build/src/forge/ast_export.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_FORGE_AST.md` §3 |
| Sourcemap sidecar (`out/{lang}/sce_sourcemap.json`) | SCE | `schemas/sce-sourcemap.v1.schema.json` | `SOURCEMAP_SCHEMA_STATUS` (`sce-build/src/forge/sourcemap.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/src/forge/sourcemap.rs` (producer); reverse-lookup via `sce-codegen addr2sce`. Its `source_hash` is the §synth-6.2.6 `source-hash` of the machines it maps when they share one, else the sha256 of their distinct hashes (`sourcemap::source_hash_of_machines`); each machine's is its document's input closure (ADR 0094). Every `scxml_file` is a document an author wrote and `line_range` its rows: a symbol of a machine written in-line in an `<invoke>`'s `<content>` names the document that holds the text, at the rows written there, and carries `scxml_invoke_path`, the invoke ids that lead to it, which its generated files spell `// From: <document>#<invoke path>` (`sce_build::inline_child_provenance`). Until 2026-11 such a symbol named a `<parent>__sce_synth_invoke__<id>.scxml` no author wrote, at rows of a text built in memory; changed in place under policy item 1. A symbol of a document written against a feature model carries `presence` and `requires`, its node's effective and own condition in canonical form (ADR 0057 §7, additive); a variant's own map (`generate --features`) names each node by its position in the document and carries neither |
| Authoring grammar (Extended SCXML) | SCE | `schemas/sce-forge.xsd`, `schemas/sce-forge-ext.xsd` | `<xs:documentation>x-sce-schema-status: …</xs:documentation>` (first child of `<xs:schema>`) | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` |
| Stdout manifest (`generate`, `check`, `orchestrate`) | SCE | `schemas/sce-manifest.v1.schema.json` | `MANIFEST_SCHEMA_STATUS` (`sce-build/crates/emit/src/manifest.rs`) ↔ `x-sce-schema-status` | `pre-release` | `SCE_ERROR_CONTRACT.md` §10 |
| Symbol lookup (`addr2sce`, `sce2sym`) | SCE | `schemas/sce-symbol-lookup.v1.schema.json` | `SYMBOL_LOOKUP_SCHEMA_STATUS` (`sce-build/src/forge/sourcemap.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/src/forge/sourcemap.rs` (producer) |
| Kind catalog (`sce-codegen kinds`) — what each `sce:kind` is for, the evidence a specification offers for it, what separates it from its neighbours, and an embedded example `check` accepts, for an author choosing a kind outside this tree | SCE | `schemas/sce-kind-catalog.v1.schema.json` | `KIND_CATALOG_SCHEMA_STATUS` (`sce-build/src/forge/kind_catalog.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/src/forge/kind_catalog.rs` (producer, one exhaustive table over `ForgeKind`); read by the authoring MCP's `scxml_kinds` |
| Authoring profile (`--profile` on `check`, `generate`, `orchestrate`, `accept`, `acceptance-check`) — what a specification's owner configures about how a design is authored for them: a file beside the specification, written by the owner, never emitted by SCE. Every setting belongs to one class the schema fixes (enforced, reported, guidance); the enforced ones are the interface, the spelling of the names a document defines and the anchoring of its evidence, the one guidance setting is a list of instructions nothing checks, and no setting is reported yet | SCE | `schemas/sce-authoring-profile.v1.schema.json` | `PROFILE_SCHEMA_STATUS` (`sce-build/crates/emit/src/authoring_profile.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` §2.17 + `sce-build/crates/emit/src/authoring_profile.rs` (producer of nothing and the only reader: a setting this build does not know refuses the whole profile as `cli/profile-unusable`, so a profile written for a newer tool is never half applied); a setting is added without a `v` bump. Its sha256 is pinned by the acceptance record and published on the manifest's `profile` |
| Scenario set (`sce-codegen scenarios`) — examples of what a specification says a machine does, each anchored to a sentence of it word for word: events sent in, virtual time passing, and what must be observed (events sent outward, whether the machine finished, a named condition, a named data item), written against an interface the owner accepts with them: a file beside the specification, written by the owner or proposed by an AI client for the owner to confirm, never emitted by SCE. It is the input of the evidence column `needs-scenario` waits for; this surface runs nothing and says nothing about any design | SCE | `schemas/sce-scenario-set.v1.schema.json` | `SCENARIO_SET_SCHEMA_STATUS` (`sce-build/crates/emit/src/scenario_set.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` §2.18 + `sce-build/crates/emit/src/scenario_set.rs` (producer of nothing and the only reader: a file it does not know is refused as `cli/closure-input-unusable`, so a set written for a newer tool is never half read, while a set that is one and has problems is answered with every problem at once, `PROBLEM_CODES`); a field is added without a `v` bump |
| Observation trace (`sce-codegen judge-scenarios`) — what an engine driver observed running a scenario set against one design: per step of every scenario, the events sent outward, whether the machine had finished, the active states and the data it could read, with a declaration of which of those the driver can see at all. Written by a driver, a program separate from SCE, never emitted by SCE; read by the judge, which compares it with what the scenarios expect and answers `pass`, `fail`, `not-judged` (a check the driver could not see: a gap, not a failure), `blocked` or `awaiting-decision`. It records a run and says nothing about whether a design is right | SCE | `schemas/sce-observation-trace.v1.schema.json` | `TRACE_SCHEMA_STATUS` (`sce-build/crates/emit/src/scenario_judge.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` §2.19 + `sce-build/crates/emit/src/scenario_judge.rs` (producer of nothing and the only reader: a file it does not know is refused as `cli/closure-input-unusable`; a trace that is one and has problems is answered with them and the scenarios it cannot vouch for are `not-judged`, `TRACE_PROBLEM_CODES`); a field is added without a `v` bump |
| Replay scenario (`sce-codegen scenarios` on a file that names its `machine` and carries no `record`) — the engine-neutral steps every backend's driver replays against a generated `sce-static` machine: an event sent in or time moved on, and what the machine must hold after it (its state, its configuration, its variables as its saved state writes them, what it asked of its host, its child hosts, what it sent its Mesh peers, whether it ended), each byte string written `{"hex": "<digits>"}`, and, for a machine built from the values its deployment supplies, that configuration as a host's file holds it (`deployment`); written by a project beside its machines, never emitted by SCE; in two dialects, the machine's drivers' and the standard host features' | SCE | none — a bare object with no `record`, `v` or checked-in schema file | none — its vocabulary is `sce-build/crates/emit/src/scenario_replay.rs` | `registered` | `docs/SCE_ACCEPTED_SUBSET.md` §2.15 and §2.18 + `sce-build/crates/emit/src/scenario_replay.rs` (the only checker, answering every problem at once, `PROBLEM_CODES`; the drivers of each dialect are its readers, and `sce-build/tests/every_replay_scenario_keeps_to_its_vocabulary.rs` holds every committed file to it); a member is added in that module, in every driver of its dialect and in the files that use it, in one change; a spelling that replaces another is made the same way, and the one it replaces is refused by a code that names the new one (a byte string's Latin-1 text, `bytes-not-hex`, 2026-12). A step's wait is written `advance_ms` or `advance_us`, the second added 2026-12 beside the first in both dialects (docs/adr/0134), and stated once (`time-in-two-units`) |
| Transition table (`sce-codegen transition-table`) — one NDJSON row per node of a design that can carry a requirement, in document order, from the walk the requirements report and the manifest classification share (one `node_path` names a node in all three); a `transition` row also carries its `index` within the state and its `targets`. A row of a document written against a feature model whose node is not in every variant carries `presence`, the node's effective condition in canonical form (ADR 0057 §7, the featured table; the forge AST and the sourcemap carry the same value under the same name), and `--features` writes one variant's own table. `--header` leads the stream with one record naming the machine and the §synth-6.2.6 `source_hash` of the document's input closure (ADR 0094), so an export kept apart from the build is checkable against the machine compiled from the same document. The `sce:req` tokens are opaque: nothing reads their shape | SCE | `schemas/sce-transition-table.v1.schema.json` | `TRANSITION_TABLE_SCHEMA_STATUS` (`sce-build/crates/emit/src/transition_table.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/crates/emit/src/transition_table.rs` (producer) over `sce-build/src/transition_records.rs` (the one list of a machine's transitions); the columns that predate `kind`, `index`, `targets` and `presence` keep their text and order, and a field is added without a `v` bump |
| Print diagram (`sce-codegen diagram --format json`) — the print figures of a statechart as one document, `<out>/diagram.json`, for a host that draws them itself: every figure of the split (the document's top level and each compound or parallel state), and in each its boxes (the frame of the container it opens, the states drawn as themselves, the compounds drawn folded with the figure that opens each, the states of other figures it reaches with the figure each is drawn in), its arrows (their transitions, paths, label places, and whether each is a brief arrow for transitions another figure describes), its initial marker and its table of transitions, with the page they were fitted to. The figures are split, fitted and routed once, by the code that writes them as SVG, and every number is the one the SVG writes, so the two forms of one run hold the same pages, elements and coordinates. Every element is keyed by the document's identifiers as `key`, with the annotation overlay's own key (`NodeKey`, `sce-build/crates/emit/src/annotation_overlay.rs`) written as the same object: a box by `state_id`, or `history_id` for a `<history>`; an arrow's transition and a row by `state_id` and `transition_index`, or a history's default by `history_id` and `transition_index` 0. An arrow names every other element it reaches by the same keys: each end by the key of the box it is drawn to, taken from that box, and the target of each transition and the state inside a folded box it leaves by the function that keys the boxes (`diagram::element_key`). The definitions of the keys it draws are the overlay schema's, word for word (`the_diagram_and_the_overlay_schemas_define_one_key`); the SVG writes the same keys on the same elements (`data-sce-key`, `data-sce-transitions`) | SCE | `schemas/sce-diagram.v1.schema.json` | `DIAGRAM_SCHEMA_STATUS` (`sce-build/crates/diagram/src/diagram/json.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/crates/diagram/src/diagram/json.rs` (producer) over the `Printed` figures of `sce-build/crates/diagram/src/diagram/fit.rs`, which `sce-build/crates/diagram/src/diagram/svg.rs` draws too; a field is added without a `v` bump |
| Annotation overlay (`sce-codegen annotation-overlay`, and `annotation_overlay()` of the codegen WASM the visualizer loads) — every node of a statechart the requirements walk yields, with the requirements each claims, and per requirement the dependency closure its evidence rests on as the acceptance report derives it. Every node is placed by the document's identifiers with `NodeKey`: a node that is an element a drawing shows (a state, a transition, an invoke) carries its key as `key`, and no two nodes of a document share one — an invoke is keyed by `state_id` and `invoke_index`, never by a transition's fields; a node inside such an element (an action, a `<data>`) carries that element's key as `within`, a history's default content the default's key (`history_id`, `transition_index` 0). A host joins a node to what a drawing draws by comparing keys, never by filtering on `node_type` | SCE | `schemas/sce-annotation-overlay.v2.schema.json` | `OVERLAY_SCHEMA_STATUS` (`sce-build/crates/emit/src/annotation_overlay.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/crates/emit/src/annotation_overlay.rs` (producer, over `requirements_report::walk_nodes` and `acceptance_report::fragment`); `v` is the version the visualizer (`web/visualizer/annotation-overlay.js`) refuses an overlay of another one by, since a deployed page outlives the build that wrote its data. Registered at `v` 2: version 1 keyed an invoke by its state's `transition_index`, the key of the state's transition of the same position, and placed every node, an action among them, by the fields of the element it sits in |
| Source hash (`sce-codegen source-hash`) — one NDJSON line per document, per set of documents taken together (`--together`) or per directory (`--directory`, the set form): the §synth-6.2.6 `source-hash` generation writes into the drift header of the files generated from them, with the input closure it is the digest of (ADR 0094), each member by the key the fold names it and the sha256 of its bytes, the header's `source:` lines and the files on disk a depfile names. It is computed by the closure every route that heads a file takes and spelled as the header spells it, so for the same documents under the same closure options it is byte-equal to the header of every file generated from them and to the sourcemap of a directory holding their one machine; a repository that checks its committed tree asks the generator it pins for it rather than keeping a copy of the rule (docs/adr/0218). The hash covers no generator: `generator` names the one that printed the line, whose rule it was taken by. It compares nothing: a tree's headers against their closures are `verify`'s, a tree's content `--check`'s | SCE | `schemas/sce-source-hash.v1.schema.json` | `SOURCE_HASH_SCHEMA_STATUS` (`sce-build/crates/emit/src/source_hash.rs`) ↔ `x-sce-schema-status` | `pre-release` | This doc + `sce-build/crates/emit/src/source_hash.rs` (producer) over `sce-build/src/forge/drift.rs` (`InputClosure`, `DriftHeader`, the one rule of the hash); a field is added without a `v` bump |
| Payload schema (`JSON_SCHEMA` of every schema unit, and `sce-codegen payload-schema`) — the JSON Schema (2020-12) of the payload of an event schema, or of a value of a union document (ADR 0092 section 3.1 item 4: its root is the `oneOf` of its cases, no record, and its `$id` names its tag enum's revision): one spelling of each value of its type, a record with every key required and no other, a 64-bit integer as the quoted text of its digits, every bound as the build resolved it (`--limit` moves it), a list's lower count as `minItems` where its type states one (ADR 0086 section 15, which no `--limit` moves), a union as a `$ref` to its definition in `$defs`, the `oneOf` of one object per case, each holding its tag as a required string `const` before the case's fields written inline (ADR 0092 section 3.1, so a converter can prove the cases disjoint), a text's `maxLength` in characters beside `x-sce-max-bytes` in the UTF-8 bytes the type bounds, a JSON object of no schema as an object of any key beside `x-sce-max-bytes`, `x-sce-max-depth` and `x-sce-max-members`, which a reader enforces and a validator does not (ADR 0163, amendment of 2026-12-25), compact, ASCII (every other character escaped, hex in lowercase), each object's keywords in one order (the declaration order of `Keyword` in `sce-build/src/forge/value_type.rs`) and a record's `properties` and `required` in the order its document declares its keys, which is the order a decoder held to the schema writes them in; `$id` is `urn:sce:schema:<document>:<revision>` (a schema is named by its document's file), the unit's `SCHEMA_ID`, and `x-sce-source-hash` the `source-hash` of the files it is written into, the input closure of the schema's document (ADR 0094). Its second spelling, the GBNF grammar of the same type, is a compilation target written only where a grammar is used (`payload-schema --format gbnf`; an answer schema's table, ADR 0087 landing step 6), never by every unit: it counts each text's bytes exactly, so its size is linear in the largest text bound. It is written by the same recursion in a format SCE does not own (llama.cpp's `grammars/README.md`) and has no schema file; it states a record's keys in the same declared order, and every bound is a chain of rules, and its shape is held by the goldens of `sce-build/src/forge/value_type.rs` and a recognizer `sce-build/tests/a_payload_schema_holds_what_its_type_holds.rs` holds. A schema whose type has no grammar (an open enum, two records of different documents under one name) has neither: its unit says why, and `payload-schema` refuses it by name; one that holds a JSON object of no schema has its JSON Schema and no GBNF grammar, which cannot count across a nested value | SCE | `schemas/sce-payload-schema.v1.schema.json` | `PAYLOAD_SCHEMA_STATUS` (`sce-build/src/forge/payload_schema.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/adr/0087-a-statechart-asks-a-model-for-a-value-of-a-schema-and-keeps-or-refuses-its-answer-as-data.md` section 1 + `sce-build/src/forge/payload_schema.rs` (producer) over the folds of `sce-build/src/forge/value_type.rs`; the unit constants and `payload-schema` print one text, held by `sce-build/tests/a_schema_unit_declares_the_grammar_of_its_payload.rs` |
| TTCN-3 types manifest (`sce-codegen export-ttcn3`) — the structural manifest of the types module the TTCN-3 export of a test suite writes beside it (`<suite>_Types.manifest.json`, ADR 0091 C2): every definition of the module by its name, its kind and its structure (the integer types of the type grammar with their ranges, each enumerated type with its variants' numbers, each record with its fields in order, their types and whether each is optional, and the event it travels under, each union with its alternatives, a text's bound in bytes of UTF-8 and a byte string's in octets, a list's lengths), and the external codec functions the module declares and does not implement, of each type a system port carries, so that a types module written apart from SCE, with a codec of its own, can be held to the exported one. A codec message type is its codec's record view (ADR 0102 §1.1): a record a view holds states no event, a line record its codec and entry, a byte string the exact length its codec states, a type the suite binds to a consumer's module the member `module`, and each codec function pair its binding, the reference binding of its encoding with its document or the consumer's module (ADR 0102 §1.4); the octets message type of a bound is a definition of the kind `octetstring`, `octets_<N>`, whose functions have the binding `octets` (ADR 0102, amendment of 2026-12-23); and where a port type takes octets in, the record `unreadable_octets`, with no event and no function, of a text of the kind `charstring` and an `octetstring` with no bound (ADR 0102, amendment of 2026-12-26). Every name is a name of the documents as it is written (`test-profile/export-name` refuses one the export cannot write), and every value that may pass 2^53 is the text of its digits | SCE | `schemas/sce-ttcn3-types-manifest.v1.schema.json` | `TYPES_MANIFEST_SCHEMA_STATUS` (`sce-build/crates/ttcn3/src/ttcn3_export/manifest.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_TEST_PROFILE.md` §9.5 + `sce-build/crates/ttcn3/src/ttcn3_export/manifest.rs` (producer) over the model of `sce-build/crates/ttcn3/src/ttcn3_export/types.rs`, which the module is written from too, held by `sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs` |
| TTCN-3 correspondence witness (`sce-codegen export-ttcn3`) — the witness the TTCN-3 export of a test suite writes beside its two modules (`<suite>.witness.json`, ADR 0091 answer 12): one entry per construct of the suite's documents and rule of the profile's §9.2 that translated it, each naming every place of the modules that rule wrote for it, a place being a module and a path from its top (a definition by its kind and name, an `import` of a consumer's module under rule E16 (ADR 0102 §1.4), then the steps into it: a member of a component type, a local, a label, a statement by its position, the two blocks of an `if`, an alternative of an `alt`); an `alt` claims the transitions of its alternatives in order, and an alternative the states its block exits and enters, for a validator separate from the exporter to compute again. Every definition and statement the export writes is one place of one entry; a document is named relative to the suite's directory, so the witness is the same bytes wherever the suite is read from | SCE | `schemas/sce-ttcn3-witness.v1.schema.json` | `WITNESS_SCHEMA_STATUS` (`sce-build/crates/ttcn3/src/ttcn3_export/witness.rs`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_TEST_PROFILE.md` §9.4 + `sce-build/crates/ttcn3/src/ttcn3_export/witness.rs` (producer) over the models both modules are written from, held by `sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs` |
| Test log (`TestCaseResult::canonical_log` of a runtime of the test profile) — the log of one run of one test case (ADR 0091 C3 and answer 8): its verdict and the records of TCI's test logging interface (ETSI ES 201 873-6), test case started and ended, component created, killed (the kill of P9 alone) and done, message sent, detected (each input of the system adapter as it is queued, docs/adr/0102 section 2.4) and received, timer started, stopped and timed out, verdict set and log, each where the profile's semantics places its event and in the order the round scheduler produces them. A message carries its record type's name as the export's types module names it, and its value in the canonical form of the profile's types; a detected or received message holds in its place the `octets` of an input no codec reads, whole, and not why, which two codecs word each in its own way (ADR 0102, amendment of 2026-12-26); and the text is the JSON Canonicalization Scheme (RFC 8785) of a log that holds no number, so two runtimes agree on a run exactly when their logs are the same bytes | SCE | `schemas/sce-test-log.v1.schema.json` | `TEST_LOG_SCHEMA_STATUS` (`backends/rust/runtime/src/test/test_log.rs`, `sce/include/test/TestLog.h`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_TEST_PROFILE.md` §12.5 + `backends/rust/runtime/src/test/test_log.rs` (producer) over the runs of `backends/rust/runtime/src/test/run.rs`, held by `sce-repository-tests/tests/a_test_log_is_held_to_its_wire_schema.rs`; `sce/include/test/TestLog.h` (C++ producer) over the runs of `sce/include/test/TestCaseRun.h`, held to the Rust producer's bytes by `sce-build/tests/fixtures/test_profile/runtime/expected_logs/` |
| Recorded input trace (`Trace` of a runtime of the test profile, read by its trace player and by a suite's runner program) — the inputs of one run of one test case from the system under test, each at its logical instant (`at`, `NOW` in microseconds as the text of its digits), on a system port of the test case's configuration, of a record type named as the export's types module names it and with its value in the canonical form a message record of the test log writes, in order of their instants and, at one instant, in the order they are appended to their ports' queues; a message of a codec type may hold instead the octets it was on the wire, and a recorder's trace holds the outputs the run sent, in send order (docs/adr/0102, section 2.1; read on Rust, refused by the other readers as a member of no shape of theirs). The text is the JSON Canonicalization Scheme (RFC 8785) of a trace that holds no number, so a trace has one spelling, and a native runtime and the TTCN-3 side replay the same inputs at the same instants | SCE | `schemas/sce-test-trace.v1.schema.json` | `TEST_TRACE_SCHEMA_STATUS` (`backends/rust/runtime/src/test/trace.rs`, `sce/include/test/Trace.h`, `backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/test/Trace.kt`, `backends/python/runtime/sce_runtime/testprofile/trace.py`), `TestTraceSchemaStatus` (`backends/go/runtime/testprofile/trace.go`), `testTraceSchemaStatus` (`backends/swift/runtime/Sources/SceTestProfile/Trace.swift`), `SCE_TEST_INPUT_TRACE_SCHEMA_STATUS` (`backends/c/runtime/include/sce/test/input_trace.h`) ↔ `x-sce-schema-status` | `pre-release` | `docs/SCE_TTCN3_LANE.md` §10 + `backends/rust/runtime/src/test/trace.rs` (reader and player), each value read by the reader of its record the unit of the test case's configuration generates over the walk its writer shares (`sce-build/crates/emit/src/forge/generator/test_template_walk.rs`, `canonical_form`), held by `sce-repository-tests/tests/a_test_trace_is_held_to_its_wire_schema.rs`; `sce/include/test/Trace.h` (C++ reader and player), held to the Rust reader's refusals by `tests/test_runtime/TraceTest.cpp`; the readers and players of Kotlin (`backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/test/Trace.kt`, `TraceTest.kt`), Go (`backends/go/runtime/testprofile/trace.go`, `trace_test.go`), Python (`backends/python/runtime/sce_runtime/testprofile/trace.py`, `backends/python/tests/testprofile/test_a_recorded_trace_is_read_and_replayed.py`), Swift (`backends/swift/runtime/Sources/SceTestProfile/Trace.swift`, `TraceTests.swift`) and C11 (`backends/c/runtime/include/sce/test/input_trace.h`, `backends/c/tests/unit/input_trace_test.c`), each held to the same refusals. Producers: the traces of the corpus, written by hand (`sce-build/tests/fixtures/test_profile/runtime/traces/`); the native runners' recorder, `--record-dir` (`backends/rust/runtime/src/test/recorder.rs`, docs/adr/0102 section 3), whose records of the corpus are `expected_records/` beside its traces; and the downstream lane's recorder. Readers: the native trace players, `sce-codegen check-trace` (`sce-build/crates/ttcn3/src/ttcn3_export/trace_check.rs`, which checks a trace against its suite without running it, through the Rust reader, held by `sce-build/tests/a_trace_is_checked_against_its_suite.rs`), and the downstream lane's |
| Test run frame (a test suite's executable, run by a test manager) — one line the executable of a generated test suite writes on its standard output, in the protocol `sce-test-run.v1` a manager in another process runs one test case by: `hello`, which says the suite, its version and the SCE runtime; `suite`, what a world selects and every value a run may be given; `started`, with the UTC of the run's instant 0 where its clock is a real one; a `record` of the test log, a `crossing` of the trace or, in its place, a message the system adapter did not take (`unsent`), one at a time as the run makes it, a `message-detected` of octets no codec reads with `detail`, why, beside its record (ADR 0102, amendment of 2026-12-26); and `end`, the only frame that says how the exchange ended, by a verdict, by a failure of the test system with where it arose, by a stop, or with every refusal of the request. A stream with no `end` frame, or whose process does not then end by itself with status 0, is a failure of the test system and never a verdict. The place of the operations TCI's test management interface has the executable call (ETSI ES 201 873-6) | SCE | `schemas/sce-test-run-frame.v1.schema.json` | `TEST_RUN_FRAME_SCHEMA_STATUS` (`backends/rust/runtime/src/test/managed.rs` and, for C++, `sce/include/test/managed/Frame.h`) ↔ `x-sce-schema-status`; no other runtime writes the frames yet, and each that does declares the constant beside them (docs/adr/0247, order step 6) | `pre-release` | docs/adr/0247 (D2 to D11), with the exchanges `sce-build/tests/fixtures/test_run_exchanges/`, held by `sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs`. A `record` holds a record of `schemas/sce-test-log.v1.schema.json` and a `crossing` a message of `schemas/sce-test-trace.v1.schema.json`, each by reference, and both are closed: a manager puts them together into a log that is compared byte for byte and a trace that goes back into a request, so a member added to either, like a new version of it, is a new version of the protocol. A member is added to a frame itself without one, since a reader ignores a member it does not know: the published schema is the reader's and leaves every object of a frame open, and what a program writes is held to the same file with every object closed, which the test derives from it. A kind of frame, an outcome, a class of failure or a reason of a refusal is not added so, since each is a closed list a reader decides by |
| Test run request (a test manager, to a test suite's executable) — one line a manager writes on the standard input of the executable of a generated test suite, in the protocol `sce-test-run.v1`: one `describe`, `check` or `run`, which names the world, the test cases and the values of module parameters, and during a `run` a `stop`; the end of the input during a `run` is a stop as well. Written by a manager, never by SCE. The place of the operations TCI's test management interface has the manager call (ETSI ES 201 873-6) | SCE | `schemas/sce-test-run-request.v1.schema.json` | `TEST_RUN_REQUEST_SCHEMA_STATUS` (`backends/rust/runtime/src/test/managed.rs` and, for C++, `sce/include/test/managed/Frame.h`) ↔ `x-sce-schema-status`; no other runtime reads the requests yet, and each that does declares the constant beside them (docs/adr/0247, order step 6) | `pre-release` | docs/adr/0247 (D2, D4, D5, D9), with the exchanges and the test of the row above. The one reader that does not ignore a member it does not know: a request is an instruction, and one that cannot be obeyed is refused by name, as a scenario set or a trace of another shape is; so its schema is closed, and a member added to a request is a new version of the protocol |
| Suite image (docs/adr/0242, D3) — the binary surface a test suite's documents are read into: the types, each component's tables in the bits of `sce/engine/tables.h`, the tables of the configurations, test cases and suite, and its provenance; it holds no behaviour yet and no command writes one | SCE | `docs/SCE_SUITE_IMAGE.md` | `SUITE_IMAGE_STATUS` (`sce-build/src/suite_image.rs`) ↔ the document's `x-sce-schema-status` line | `pre-release` | `docs/SCE_SUITE_IMAGE.md` + `sce-build/src/suite_image.rs` (producer and reader) |
| Saved state (a `sce-static` machine's `save()` / `restore()`) — one surface in five formats, told apart by the in-band `format`: format 1, a machine with its running children named by id; format 2, a tree of sessions with each running child's own state (`docs/adr/0045-a-saved-state-holds-its-running-children-and-a-restore-resumes-them-where-they-were.md`); format 3, format 2's tree with each queued event and each waiting send of an event carrying its origin as one pair, `{processor, address}` or `null`, and the session that sent it, `sender` (`docs/adr/0090-an-event-origin-is-the-reply-address-its-processor-writes-and-one-value-holds-both-fields.md`, section 7, whose "Text form" fixes the bytes); and format 4, format 3's tree with each running host-run invocation carrying `start`, which start of its `<invoke>` it is, and each session carrying `hostinvokestarts`, its count of those starts, so a restore starts the invocation again under the identity it had (`docs/adr/0107-a-server-keeps-a-durable-session-per-key-and-a-client-reaches-it-by-mesh-over-http.md`, D4); a session of format 4 may carry `links`, the table of a machine's link instances by the alias of each link, each entry's generation and whether it was open (docs/adr/0111, D1, as amended 2026-12-06), an addition this `pre-release` format took without a format step; and format 5, format 4's tree with its root carrying `incarnation`, the 16 bytes drawn with the root's id when it was created, in 32 lowercase hexadecimal digits right after `sessionid`, which every session of the tree is of and no child carries (`docs/adr/0150-an-outbound-http-exchange-is-bounded-by-name-carries-bodies-and-credentials-by-handle-and-is-retried-only-under-its-invocations-key.md`, D6). Every backend writes format 5; a reader of format 5 reads formats 1, 2, 3 and 4 too, a format-2 origin by the table of that section, a host-run invocation of an earlier format as the first start of its `<invoke>`, and a root of an earlier format as holding no incarnation, the identity it was started under, which it is written again without, so a state saved before any step is never stranded | SCE | `schemas/sce-saved-state.v1.schema.json` (format 1), `schemas/sce-saved-state.v2.schema.json` (format 2), `schemas/sce-saved-state.v3.schema.json` (format 3), `schemas/sce-saved-state.v4.schema.json` (format 4) and `schemas/sce-saved-state.v5.schema.json` (format 5) | `SCHEMA_STATUS` (`backends/rust/runtime/src/saved_state.rs`) and `SavedState.SCHEMA_STATUS` (`backends/kotlin/runtime/.../SavedState.kt`) ↔ `x-sce-schema-status` of all five files; each of the two producers' own tests reads every format's header. The Go (`SavedSchemaStatus`), Python (`SAVED_SCHEMA_STATUS`), Swift (`SavedState.schemaStatus`), C++ (`kSavedSchemaStatus`) and C11 (`SCE_SAVED_SCHEMA_STATUS`) runtimes hold the same constant, with no test of their own | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` §2.15 "Saving and restoring"; the backends are held to the shared instances in `sce-build/tests/fixtures/static_datamodel/saved/` and `sce-build/tests/fixtures/host_processor/saved/` (format 5, which every backend writes byte for byte, its root under the id `fixture-root` and the incarnation `000102030405060708090a0b0c0d0e0f`), `saved/format1/` (format 1, which every backend restores), `saved/format2/` (format-2 reading fixtures, each beside the format-5 text it is read as in `saved/format2/read_as/`), `saved/format3/` (format-3 reading fixtures, each read as the format-4 reading of its name in `saved/format4/read_as/`) and `saved/format4/` (format-4 reading fixtures, each beside the format-5 text it is read as in `saved/format4/read_as/`: the shared text of its name with no incarnation), which `sce-repository-tests/tests/saved_state_schema.rs` validates against the format-5, format-1, format-2, format-3 and format-4 schemas, holds to the text form, and holds each reading to its rule, beside hand-written trees that use every member formats 2, 3, 4 and 5 add. Formats 2, 3, 4 and 5 are each a version step although this surface is `pre-release` (policy item 1 would allow an in-place change): a saved state is read by a LATER build than the one that wrote it, often on a device that cannot pin a commit, so an old reader must refuse a new text by its `format` rather than read part of it. Format 3 changes what `origin` means, not only its shape, so no additive member could carry it. Format 4's members are in every text that runs or has run a host-run invocation, and a reader that skipped them would start a restored invocation without the number a host keys its first result by, so they are a version step rather than additive members. Format 5's member is in every text a root drawn on this format writes, and a reader that skipped it would start a restored invocation under an identity without it, a key no host's first result is kept under, so it is a version step rather than an additive member. `null` joined the `value` of both formats additively, with `format` unchanged, for a value of an optional type (docs/adr/0055): an older reader meets it only in a machine that declares one, which its own build does not, and refuses it there as a value its type cannot hold. `features` joined both formats additively, with `format` unchanged, for the configuration of a product line a machine was built for (docs/adr/0057 §7): only a machine of a document written against a feature model writes it, so every other text is the one it was |
| Saved-state shape file (`sce-codegen shape`, `shapes/<version>.shape`) — the text whose SHA-256 a saved state of format 2 or later names as its `shape`: every state with its kind and parent, every history, invocation and variable with its type and bound, and the lines of what a variable's type holds, one per line, each ending in a newline (`static_lowering::saved_shape`). An author commits it for each released version of a document, and a later version's `<sce:migration from to>` names two of them (docs/adr/0109, D11) | SCE | none — a text whose first line, `sce-saved-state-shape 1`, is its version; the reader is `forge::saved_migration::Shape::read`, which refuses a line of a kind it does not know | the header line ↔ `saved_migration::SHAPE_HEADER`, which `static_lowering::saved_shape` begins every text with | `pre-release` | `docs/SCE_ACCEPTED_SUBSET.md` §2.15, "A declared migration"; the build holds the last step's `to` to the document's own shape, so a committed file that drifted from its document is refused (`validation/migration-chain-broken`) |
| Mesh checkpoint (`sce-mesh-checkpoint`, a Mesh host core's `Checkpoint::to_json` / `from_json`) — a machine's saved tree (a saved state of format 5, held as its JSON value) and the state of every endpoint in it, written by the host in one durable write and read back by a restore (SCE_MESH.md section 10.11, docs/adr/0045 section 4, docs/adr/0107 D5): per endpoint its peers' sequence counters, waiting and unacknowledged envelopes and durable marks (and, for an instance of an open machine, the requests waiting on each, docs/adr/0113 D4), its senders' duplicate windows, held envelopes and reply caches, the envelopes produced and not yet released, its retries, for whom each envelope that waits for an instance is where the instances of its machine act for persons (docs/adr/0116, the amendment of 2026-12-28), what it released for the machine that was not yet applied, and what the machine holds of the values it subscribes to (docs/adr/0152 D7); format 2 is the checkpoint of a session whose tables its store keeps by their rows, whose state holds none of them and which names how many rows each has (docs/adr/0249 D4) | SCE | `schemas/sce-mesh-checkpoint.v1.schema.json` | `checkpoint::SCHEMA_STATUS` (`backends/rust/mesh/src/checkpoint.rs`) ↔ `x-sce-schema-status`; `schema_file_declares_status` beside the producer reads the header. `sce-kotlin-mesh` writes none yet | `pre-release` | SCE_MESH.md section 10.11; the shared instances `sce-build/tests/fixtures/mesh_checkpoint/checkpoint.json` and `checkpoint_by_rows.json`, one of each format, which `every_shared_checkpoint_is_a_checkpoint` (`sce-repository-tests/tests/mesh_checkpoint_schema.rs`) holds to this schema and their states to the format-5 saved-state schema, `the_checkpoint_schema_rejects_what_the_core_does_not_write` holds the schema to refusing broken copies of them, and `the_shared_instance_is_what_this_core_writes` holds the producer to reading them and writing them back byte for byte. No `generator` stamp (policy item 2) |
| Sealed record (`SCE-SEALED-1`, a sealing store's `Sealed<S>` of `sce_rust_crypto::sealed` and `SCE::StandardHost::SealedRecord`) — the value of every row a store sealed at rest keeps (docs/adr/0109, D8): the magic, the sealing key's id after its length in one byte, a 192-bit nonce, and the XChaCha20-Poly1305 ciphertext with its tag, authenticating the header, the store's name and the row's entry; each row kept under its entry, the HMAC-SHA-256 of its key under the store's index key, and each store's plaintext a deterministic CBOR array the document fixes | SCE | none — a binary record whose first twelve bytes, `SCE-SEALED-1`, are its version; the readers are `sealed::open_record` (`backends/rust/crypto/src/sealed.rs`) and `SealedRecord::open` (`sce/include/host/SealedRecord.h`), which refuse any other | the magic ↔ `sealed::RECORD_MAGIC` and `SealedRecord::MAGIC`, which every record each writes begins with | `pre-release` | `docs/SCE_SEALED_RECORD.md`; the vectors `tests/host_features/sealed_cross_language.json`, computed with libsodium, which `backends/rust/crypto/tests/sealed.rs` and `tests/integration/ASealedRecordTest.cpp` hold the Rust and C++ records to byte for byte |
| Audit log (`sce-audit-1`, a host's durable audit log of `sce_rust_crypto::audit` and `SCE::StandardHost::AuditFeature`) — what a reader holding a host's audit public key verifies a stream by (docs/adr/0109, D14): each row's entry the record a statechart gave, redacted by its schema's marks (`sce-secret`, `sce-personal:` and the HMAC-SHA-256 of a personal text under the pseudonymisation key) and written in a canonical JSON form; each row's chain the SHA-256 of the chain before it and the deterministic CBOR array `[stream, sequence, at_ms, entry]`, from 32 zero bytes; a checkpoint the tagged `COSE_Sign1`, EdDSA on Ed25519 under the key `audit:sign`, of the deterministic CBOR array `["sce-audit-1", stream, sequence, chain]`; retention by whole segments that each end at a checkpoint | SCE | none — rows of a store and a `COSE_Sign1` whose payload's first item, `sce-audit-1`, is its version; the readers are `sce_rust_crypto::audit::verify` (`backends/rust/crypto/src/audit.rs`) and `AuditFeature::verify` (`sce/include/host/AuditHost.h`), which refuse a checkpoint of any other context | the context ↔ `audit::CHECKPOINT_CONTEXT` and `AUDIT_CHECKPOINT_CONTEXT`, which every checkpoint each signs begins with | `pre-release` | `docs/SCE_AUDIT_LOG.md`; the vectors `tests/host_features/audit_cross_language.json`, computed with Python's `hashlib`, `hmac` and `cryptography` apart from both hosts, which `backends/rust/crypto/tests/audit.rs`, `backends/rust/host-features/tests/audit.rs` and `tests/integration/AStandardHostAuditTest.cpp` hold the Rust and C++ hosts to byte for byte |
| Mesh `https` message signatures (the `sce-mesh-1` profile of HTTP Message Signatures, RFC 9421; docs/adr/0109, D9) — what proves a `200` is its server's and a request its client's across any intermediary: Ed25519 (`alg="ed25519"`), `tag="sce-mesh-1"`, under the label `sce` in `Signature-Input` and `Signature`; a `200`'s signature covers `@status`, `content-digest` (RFC 9530, `sha-256`), `sce-mesh-epoch`, `sce-mesh-first` when the response carries one, `sce-mesh-untaken` when it names what of the request was not taken in (docs/adr/0248, D5), and of its request (`;req`) `@method`, `@target-uri`, `sce-mesh-ack` and `sce-mesh-nonce`, with `keyid` the server's `sign` key's id; a request's under the `key` authenticator covers `@method`, `@target-uri`, `content-digest`, `sce-mesh-ack`, `sce-mesh-epoch` when the request carries one, `sce-mesh-hold-ms`, `sce-mesh-nonce` and, when the request says it may be taken in part, `sce-mesh-partial`, with `created` and `keyid` the base64url of the key's COSE key thumbprint (RFC 9679), the key offered in `Sce-Mesh-Key` as the COSE_Key of the members its key type requires; a target URI normalized (scheme and host in lower case, the scheme's own port left out); a message of the blob routes (docs/adr/0153, D6) is signed by the same profile under `tag="sce-mesh-blob-1"`, over the components SCE_MESH.md section 22.10 lists, and read by the Rust module alone | SCE | none — header fields; the readers are `sce_rust_mesh::https::signature` (`backends/rust/mesh/src/https/signature.rs`) and `SCE::Mesh::Https::Signatures` (`sce/include/mesh/transports/HttpsSignature.h`), which refuse a signature of any other tag, algorithm, parameters or covered list | the tag ↔ `signature::TAG` and `Signatures::kTag`, which every signature each makes names | `pre-release` | SCE_MESH.md section 22.9; RFC 9421 Appendix B.2.6, held in both lanes, and `tests/mesh/https_signature_cross_language.json`, computed with libsodium, which `backends/rust/mesh/tests/https_signature_cross_language.rs` and `tests/mesh/HttpsSignatureTest.cpp` hold the Rust and C++ request signatures to byte for byte |
| Server metrics (`sce-metrics-2`, the names an SCE server's parts report through the metrics port and the reference adapter renders as the OpenMetrics 1.0 text exposition; docs/adr/0109, D16) — what a dashboard or an alert is written against: every family's name, type and unit, its label names, and each label's closed set of values; no label carries a client's name or a session's key, since every value is a variant of an enum of the port | SCE (the names); the OpenMetrics project (the text format) | none — the registry is code: `sce_rust_metrics::FAMILIES` and the label enums (`backends/rust/metrics/src/lib.rs`), and `sce/include/host/Metrics.h` for the families the C++ side reports | the registry's name ↔ `sce_rust_metrics::REGISTRY` and `SCE::Metrics::kRegistry`, which the exposition's `sce_metrics_info` series names | `pre-release` | `docs/SCE_SERVER_DEPLOY.md` section 10; the exposition read back by the strict OpenMetrics parser of `backends/rust/metrics/tests/openmetrics.rs`, and the C++ families and label values checked by `tests/integration/AStandardHostMetricsTest.cpp` |
| Server configuration (the JSON file a generated server program reads once at its start, its one argument; docs/adr/0238, D1) — what of a server belongs to the one place a process runs in and so is no key of its deploy.yaml: the name it holds its leases under, its store's file, where each secret is kept (`{"file"}` or `{"variable"}`, never the secret itself), and per address its certificates, its clients' and the bounds of its listener; written by an operator, never emitted by SCE. Which members a server takes follows from its deployment and its machines' documents, so the generator writes each server a schema of its own (`<server>.config.schema.json`, JSON Schema 2020-12, closed) beside its composition root (`sce-codegen orchestrate --deploy <path> --server <name>`) | SCE | none — the schema is an output of each generation, with no checked-in file | none — it carries no version: a server and its schema are written by one run, and the program refuses a member it does not read | `registered` | `docs/SCE_SERVER_DEPLOY.md` section 2.7; `sce-build/crates/emit/src/mesh/server_program.rs` (`config_schema`, the producer of the schema) and `backends/rust/server/src/configuration.rs` (the only reader), held to one answer over the same files by `tests/server/tests/the_configuration_schema_and_its_reader_agree.rs` |
| Provenance roster (`sce-codegen provenance-roster`) — per `DiagnosticCode`, whether a diagnostic of that code carries a spec anchor, and the reason when it does not | SCE | none — a TSV stream, `<code>\t<verdict>\t<reason>`, with no checked-in schema file | `PROVENANCE_ROSTER_STATUS` (`sce-build/src/forge/diagnostic.rs`) ↔ this row, guarded by `the_registry_declares_the_rosters_status`; ⚠ it has no schema file, so the reverse walk over `schemas/` + `apis/` cannot reach it and the anchor is per-surface | `pre-release` | `SCE_ERROR_CONTRACT.md` §2.1.2, which directs a consumer to this command as the lookup that settles what an absent `spec_provenance` means; wire held to the producer by `sce-build/tests/cli_provenance_roster_wire.rs` (spawns the binary) |
| Acceptance record (`sce-codegen accept`) — what a person accepted: the document, and for a design of several documents every document named (`documents`, the entry first) and whether the set also holds every document they reach (`with_imports`; `docs/SCE_ACCEPTED_SUBSET.md` beside `requirements` over several documents), every file the parse of each document read, the requirement manifest (and, when the caller gave it with `--sidecar`, the sha256 of its sidecar as `manifest.sidecar_sha256`: a manifest is coordinates only, so the words behind the ids are what tell two lists of one shape apart; only the digest is kept, never a sentence), the variant, and the specification and decision record it was authored from and the authoring profile and scenario set it was held to, each by sha256, and the text of each house rule of the profile the design applied (`applied_rules`, with the places that cite it), and which surface stated the acceptance (`channel`: `direct` for the surface the owner acts on, `relayed` for a client's report; the caller's statement, recorded and never verified), and what each requirement rested on (`evidence`: per requirement id the sorted sha256 digests of the report rows of its dependency closure; `unclaimed`: the digests of the rows that claim nothing; `evidence_rule`: the rule those digests were made under, named whenever evidence is stated, absent meaning rule 1, and `acceptance-delta` refuses a record of any rule but the current one; stated, never enforced, and it cannot lapse), and the record it replaced (`succeeds`: path and sha256); read back by `acceptance-check`, by `acceptance-impact` (many records at once, each lapse as data beside its sentence: its report lines carry the status of this row), by `acceptance-delta` (one record against a design now, per requirement `unchanged` / `changed` / `new` / `dropped` with the places and counts that moved, then the rows that claim nothing and a summary; lines of JSON `v: 1`, kinds `acceptance-delta`, `acceptance-delta-unclaimed` and `acceptance-delta-summary`, carrying the status of this row) and the authoring MCP's `scxml_acceptance_check` / `scxml_accepted_for` / `scxml_acceptance_impact` / `scxml_acceptance_delta` | SCE | none — a bare record naming itself (`record: "sce-acceptance-record"`, `v: 1`), with no checked-in schema file | `ACCEPTANCE_RECORD_STATUS` (`sce-build/crates/emit/src/acceptance_record.rs`) ↔ this row, guarded by `the_registry_declares_the_records_status` | `pre-release` | `sce-build/crates/emit/src/acceptance_record.rs` (producer and the only reader: `from_json` refuses what `take` would not write); an optional field is added without a `v` bump, and `authored_from`, `applied_rules`, `evidence` and `unclaimed` are omitted when empty, and `channel`, `evidence_rule`, `succeeds` and `manifest.sidecar_sha256` when not stated, and `documents` when one document was named and `with_imports` when false, so a record taken without them keeps its bytes (the `examples` role of `authored_from`, `applied_rules`, `channel`, `evidence`, `unclaimed`, `evidence_rule`, `succeeds`, `manifest.sidecar_sha256`, `documents` and `with_imports` were added this way; `docs/adr/0007-an-acceptance-keeps-what-each-requirement-rests-on.md`). Wire held to the library by `sce-build/tests/cli_acceptance_record_wire.rs`, for a design of several documents by `sce-build/tests/an_acceptance_answers_for_a_design_of_several_documents.rs` and, for the `acceptance-delta` lines, `sce-build/tests/an_acceptance_says_what_moved_since_it_was_taken.rs` (both spawn the binary; `docs/adr/0008-an-acceptance-says-what-moved-since-it-was-taken.md`) |
| W3C SCXML section mirror — the section set SCE's `§scxml-<id>` citations are checked against, each section carrying its normative excerpt, `coverage_expectation`, `decision_status` and its `implements` / `verifies` bindings | mnemosyne | `docs/spec/scxml/.atomic/workspace.atomic.json` | none — the store carries mnemosyne's own `schema_version`; declared to SCE by `[atomic].sidecar_path` in `docs/spec/scxml/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from the vendored snapshot by `tools/mnemosyne-adoption/scxml_toc_to_manifest.py`, read by `mnemosyne-cli` through `docs/spec/scxml/mnemosyne.toml` |
| W3C SCXML verify bindings — which test file and symbol verifies which section | mnemosyne | `docs/spec/scxml/.atomic/verifies-catalog.json` | none — the file declares `format: verifies-catalog/v1`; pinned by `[verifies_catalog].sha256` in `docs/spec/scxml/mnemosyne.toml` | `registered` | mnemosyne takes the neutral `verifies-catalog/v1` contract only; the records are generated from each test's W3C `metadata.txt specnum` by `tools/mnemosyne-adoption/gen_verifies_catalog.py` |
| W3C SCXML Recommendation, human-readable rendering — the content SSOT every stored `normative_excerpt` is hashed against | W3C | `docs/spec/scxml/.atomic/epub/scxml-REC-20150901.epub` | none — pinned by `[workspace.spec_source].epub_sha256` in `docs/spec/scxml/mnemosyne.toml`, re-hashed on every load | `registered` | W3C (`REC-scxml-20150901`); vendored, never edited here |
| Protocol-synthesis RFC section mirror — the `§synth-<id>` section set | mnemosyne | `docs/spec/synth/.atomic/workspace.atomic.json` | none — mnemosyne `schema_version`; declared by `[atomic].sidecar_path` in `docs/spec/synth/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from `docs/spec/synth/rfc-sce-protocol-synthesis.md` by `tools/mnemosyne-adoption/synth_rfc_to_manifest.py` |
| Mesh design-ledger section mirror — the `§mesh-<id>` section set | mnemosyne | `docs/sce-ledger/mesh/.atomic/workspace.atomic.json` | none — mnemosyne `schema_version`; declared by `[atomic].sidecar_path` in `docs/sce-ledger/mesh/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from `SCE_MESH.md` by `tools/mnemosyne-adoption/sce_mesh_md_to_manifest.py` |
| Mesh verify bindings — which test verifies which `§mesh-<id>` section | mnemosyne | `docs/sce-ledger/mesh/.atomic/verifies-catalog.json` | none — `format: verifies-catalog/v1`; declared by `[verifies_catalog].path` in `docs/sce-ledger/mesh/mnemosyne.toml` | `registered` | mnemosyne takes the `verifies-catalog/v1` contract only; records generated by `tools/mnemosyne-adoption/gen_mesh_verifies_catalog.py` |
| Wire RFC section mirror — the `§wire-W<id>` section set | mnemosyne | `docs/sce-ledger/wire/.atomic/workspace.atomic.json` | none — mnemosyne `schema_version`; declared by `[atomic].sidecar_path` in `docs/sce-ledger/wire/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from `docs/sce-ledger/wire/rfc-sce-diagnostic-wire-unification.md` by `tools/mnemosyne-adoption/sce_wire_rfc_to_manifest.py` |
| Bytes-guard RFC section mirror — the `§bytesguard-<id>` section set | mnemosyne | `docs/sce-ledger/bytesguard/.atomic/workspace.atomic.json` | none — mnemosyne `schema_version`; declared by `[atomic].sidecar_path` in `docs/sce-ledger/bytesguard/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from `docs/sce-ledger/bytesguard/rfc-eventschema-bytes-guard.md` by `tools/mnemosyne-adoption/bytesguard_rfc_to_manifest.py` |
| TOSA section mirror — the `§tosa-<id>` section set of Arm's TOSA specification v1.1.0, the contract a `tensor-graph` document means (ADR 0177 D3), each section carrying its normative excerpt and a `coverage_expectation` derived from the specification's own profile tables | mnemosyne | `docs/spec/tosa/.atomic/workspace.atomic.json` | none — mnemosyne `schema_version`; declared by `[atomic].sidecar_path` in `docs/spec/tosa/mnemosyne.toml` | `registered` | mnemosyne (upstream tool); regenerated from the vendored snapshot by `tools/mnemosyne-adoption/tosa_toc_to_manifest.py`, which also derives and carries each section's classification |
| TOSA specification v1.1.0, human-readable rendering — the content SSOT every stored TOSA excerpt is hashed against, the licence preamble included | Arm | `docs/spec/tosa/.atomic/epub/tosa-1.1.0.epub` | none — pinned by `[workspace.spec_source].epub_sha256` in `docs/spec/tosa/mnemosyne.toml`, re-hashed on every load | `registered` | Arm (`v1.1.0`, under the TOSA Specification License); rendered from the vendored snapshot by medium-forge, never edited here |
| W3C statechart conformance registry — which upstream tests this repository runs and which harness each needs | SCE | `tests/w3c/conformance/fixtures.json` | none — carries `version`; `$schema` points at the sibling below | `registered` | `tests/w3c/conformance/fixtures.schema.json`; read by `sce-codegen list-fixtures` / `generate-w3c`, by `tests/CMakeLists.txt`, and by the visualizer's test list. Registration procedure: `docs/SCE_W3C_TEST_REGISTRATION.md`. ⚠ It names no spec section — which section a fixture verifies is answered only by `docs/spec/scxml/.atomic/verifies-catalog.json`, derived from `resources/<id>/metadata.txt specnum`, and `W3cRegistry::load` refuses a `summary` that states one |
| Shape of the W3C conformance registry | SCE | `tests/w3c/conformance/fixtures.schema.json` | none — a draft-07 schema with no `x-sce-schema-status`; it describes an in-tree registry, not a wire payload | `registered` | itself; the registry it describes is the row above |
| Forge cross-language conformance registry — the fixture catalog every language arm runs | SCE | `tests/forge/conformance/fixtures.json` | none — carries `version`; ⚠ its `$schema` is editor-only, runtime validation is hand-rolled in `sce-build/crates/emit/src/conformance.rs` | `registered` | `tests/forge/conformance/fixtures.schema.json` (advisory) + `sce-build/crates/emit/src/conformance.rs` (enforcing) |
| Shape of the forge conformance registry | SCE | `tests/forge/conformance/fixtures.schema.json` | none — draft-07, advisory only per the row above | `registered` | itself; ⚠ not the enforcing authority — `sce-build/crates/emit/src/conformance.rs` is |
| Forge numerical reference — the values all five language arms must agree on | SCE | `tests/forge/conformance/numerical_reference.json` | none — carries `version` and `float_tolerance` | `registered` | itself (`description` / `expected_shape` fields); consumed by the per-language conformance arms |
| Queue contract scenarios — the single-threaded operation sequences, and the result each must give, that every language arm of `sce:kind="queue"` runs (SCE Protocol-Synthesis RFC §synth-5-P, verification layer 1) | SCE | `tests/forge/conformance/queue_contract.json` | none — carries `version`; its step grammar is stated in its own `description` | `registered` | itself (`description`); read by `backends/rust/generator-judged/tests/judged/forge_queue.rs`, which refuses by name a storage row it has no runtime for |
| Buffer-pool lending contract — the scenarios, and the outcome each step must give, that every language arm runs against the lending type of each pool the contract names, each pool a document beside it (docs/adr/0111, D4) | SCE | `tests/forge/conformance/buffer_pool/pool_contract.json` | none — carries `version`; its step grammar is stated in its own `description` | `registered` | itself (`description`); read by `backends/rust/forge-conformance/tests/forge_buffer_pool.rs` and `backends/c/forge-runtime/tests/conformance/buffer_pool_test.c` |
| Simulation host conformance kit — the generator vectors of SplitMix64, of a number below n and of pct, and the deployments and runs every lane's simulation host must reproduce, each run with the schedule it must write and each machine's steps, a JSON Lines file of the steps its trace port is told (docs/adr/0178, D8 and amendment A15) | SCE | `tests/forge/conformance/sim_host/kit.json` | none — carries `version`; its form is stated in its own `about` | `registered` | itself (`about`) and docs/SCE_SIM_HOST.md; read by `backends/c/tests/integration/test_a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.c` and by `backends/rust/world/tests/a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.rs`, and its schedules held to the wire schema and its steps to the run trace format by `sce-repository-tests/tests/a_sim_schedule_is_held_to_its_wire_schema.rs` |
| View cases — for each view of `sce-build/tests/fixtures/view/`, seeded steps that put and remove rows and the view's value after each step, in the language-neutral value form (docs/adr/0151, D11). Written by the independent model `tests/forge/conformance/view_model.py`, never by hand | SCE | `tests/forge/conformance/view_cases.json` | none — carries no version; its form is stated in its own `about` | `registered` | itself (`about`); written by `tests/forge/conformance/gen_cases.py`, whose `--check` refuses a committed file it would not write, and answered by `sce-build/tests/a_view_is_answered_by_its_plan.rs` |
| View page cases — for each view read by pages of `sce-build/tests/fixtures/view/`, seeded steps that put and remove rows, each followed by a read of a page (the parameters' values, the seek key it is read after and a limit), and the page that read answers, in the language-neutral value form (docs/adr/0194, D4). Written by the independent model `tests/forge/conformance/view_model.py`, never by hand | SCE | `tests/forge/conformance/view_page_cases.json` | none — carries no version; its form is stated in its own `about` | `registered` | itself (`about`); written by `tests/forge/conformance/gen_cases.py`, whose `--check` refuses a committed file it would not write, and answered by `sce-build/tests/a_page_is_a_seek_in_the_total_order.rs` |
| Graph cases — graphs drawn from recorded seeds under a size bound the file names (`bound`), each the two tables a graph is declared over in the order their entries were put, its roots, and the answer of every graph statement over it (the vertices reached, the breadth-first and the shortest-path tree, the topological order of every vertex and of those reached with its witness cycle, and what a prune keeps), results in the ascending order of their keys, over keys of an integer, a record and a text (docs/adr/0165, D2 and step 4). Written by the independent model `tests/forge/conformance/graph_model.py`, never by hand | SCE | `tests/forge/conformance/graph_cases.json` | none — carries no version; its form is stated in its own `about` | `registered` | itself (`about`); written by `tests/forge/conformance/gen_cases.py`, whose `--check` refuses a committed file it would not write, and answered by `backends/rust/forge-conformance/tests/forge_graph.rs` |
| Stack bounds — the bound of the stack one event takes, of each machine in each lane: per row the lane, the machine, the bound in bytes and whether it was measured, and of a measured row the measure, the day it was taken and its margin, its bound the measure with the margin rounded up to a KiB; an unmeasured row holds 128 KiB until its machine is measured (docs/adr/0111, amendment of 2026-12-09). Written from the rows each lane's run prints, never by hand | SCE | `tests/forge/conformance/stack_bounds.json` | none — a bare record naming itself (`record: "sce-stack-bounds"`, `v: 1`), with no checked-in schema file | `registered` | itself (`about`); read by `backends/rust/forge-conformance/tests/one_event_stays_within_its_stack_bound.rs`, which also holds the table to its shape and its margins, and by `backends/c/tests/integration/test_one_event_stays_within_its_stack_bound.c`; a machine with no row fails its test |
| Queue history — what the participants of one stress run of a queue observed: per participant, its operations in program order, each with the two readings of one shared clock it was invoked and returned at, so one linearizability checker can judge the run of every backend (SCE Protocol-Synthesis RFC §synth-5-P, verification layer 2). Written by each backend's stress run, never by SCE | SCE | `tests/forge/conformance/queue_history.schema.json` | none — carries `version`, which `HISTORY_FORMAT_VERSION` (`sce-build/crates/emit/src/queue_history.rs`) holds and the reader checks | `registered` | `sce-build/crates/emit/src/queue_history.rs` (the checker, the reader and the writer: `History::from_json` refuses a document the schema would, and a field it does not know, so a field a writer adds is never silently dropped) and `sce-codegen check-queue-history`, which judges the files; the corpus of histories under `sce-build/tests/fixtures/queue_histories/` is judged as its names say by `sce-build/tests/queue_history_format.rs`, which also holds the schema as strict as the reader |
| Broadcast-log history — what the one publisher and the readers of one run of a bounded broadcast log observed: per participant, its operations (`publish`, `open`, `read`, `head`) in program order, each with the two readings of one shared clock it was invoked and returned at, so one linearizability checker can judge the run of every backend (ADR 0062 section 5). Written by each backend's stress run, never by SCE | SCE | `tests/forge/conformance/broadcast_history.schema.json` | none — carries `version`, which `HISTORY_FORMAT_VERSION` (`sce-build/crates/emit/src/broadcast_history.rs`) holds and the reader checks | `registered` | `sce-build/crates/emit/src/broadcast_history.rs` (the checker, the reader and the writer: `History::from_json` refuses a document the schema would, and a field it does not know, so a field a writer adds is never silently dropped) and `sce-codegen check-broadcast-history`, which judges the files; the corpus of histories under `sce-build/tests/fixtures/broadcast_histories/` is judged as its names say by `sce-build/tests/broadcast_history_format.rs`, which also holds the schema as strict as the reader |
| Inbox history — what the posters and the owner thread of one run of ADR 0084's door observed: the sessions the tree holds, whether the runtime closes an ended session's inbox and the capacity of a bounded one, and per thread its operations in program order (a poster's `post`, taken or refused with its reason, `full`, `ended` or `unknown`; the owner's `enqueue` of every item that entered a session's external queue, marked `posted` or `own`, and `end`), each with the two readings of one shared clock it was invoked and returned at, so one linearizability checker can judge the inbox of every runtime against `docs/formal/InboxService.tla` (docs/adr/0147, D3). Written by each runtime's inbox conformance test, never by SCE | SCE | `tests/forge/conformance/inbox_history.schema.json` | none — carries `version`, which `HISTORY_FORMAT_VERSION` (`sce-build/src/inbox_history.rs`) holds and the reader checks | `registered` | `sce-build/src/inbox_history.rs` (the checker, the reader and the writer: `History::from_json` refuses a document the schema would, and a field it does not know, so a field a writer adds is never silently dropped) and `sce-codegen check-inbox-history`, which judges the files; the corpus of histories under `sce-build/tests/fixtures/inbox_histories/` is judged as its names say by `sce-build/tests/inbox_history_format.rs`, which also holds the schema as strict as the reader |
| Run trace — one run of a machine by one lane as the steps of Appendix D it took (`start`, `eventless`, `internal`, `external`, `stop`, the interpreter's actions of `docs/formal/AppendixD.tla`), each saying every field its kind has and no other: the event taken, by the name `_event.name` holds while it is taken (the whole name it was raised or sent under, §scxml-5.10.1, never the descriptor or the document's event it matched), the transitions selected by their rows of the emitted transition table, the states exited and entered in order, the configuration left and the top-level final state a stop ended in, and, from `version` 2 (docs/adr/0156, D17), the calls of the host each step made with their arguments, the data of the event an event step took and, of a `sce-static` document, whose lanes write its variables, the datamodel once the step was over, each value in the saved form (`schemas/sce-saved-state.v4.schema.json`), so one judge decides whether the run is a behaviour of the document's model (docs/adr/0115, D4 and D8), its data among it; and, from `version` 3 (docs/adr/0111, D3), beside the steps, the steps of a door's tables of host handles (`handles`, the actions of `docs/formal/HostHandle.tla`, each with the count of the run's steps over when it was taken), which the same judge holds to that model (the traces manifest's `doors`); and, within `version` 3 (docs/adr/0111, D1, as amended 2026-12-06), among those `handles`, the steps of a machine's tables of link instances (the dials and the instances of `docs/formal/LinkChannel.tla`: `start-dial`, `complete-dial`, `end-dial`, `host-open`, `claim`, `unclaim`, `host-close`), which it holds to that model (the traces manifest's `links`), an addition the format took without a version step since no reader of version 3 had read a run with them; and, within `version` 3 (docs/adr/0115, D15, as amended 2026-12-07), beside the steps of a scenario, the values its environment gives the machine's data (`deployed`, the deployment's, read as the session starts, and `sampled`, each set of the values the host holds for its inputs from a step on), which a lane replaying the scenario gives, an addition taken the same way, since no lane's trace port writes them; and (as amended 2026-12-08) `host-accept`, the host's accept of an instance on a listener its link names, which says the `listener` beside its table and its handle, added the same way: a reader of version 3 before it refuses the op as one it does not know, and no run written before it changes; and (docs/adr/0156, as amended 2026-12-09) the data of an event, at a step and at an input, one value in the saved form, the object of its schema's fields or the one value its data are, a widening taken the same way, since every run written before it says an object or `null` and every lane's trace port already writes the value its delivery carried; and (docs/adr/0261, D5) at an input of a scenario that came to a child session, the child by the ids of the invokes from the machine to it (`invoke`), added the same way: no lane's trace port writes an input, and a reader of version 3 before it refuses the member as one it does not know. Written by each lane's trace port (the Rust runtime's `trace-port` feature, `trace_port::RunTrace`; the C11 runtime's `sce/trace_port.h`, written by `sce/trace_json.h`; the Kotlin runtime's `StateMachineEngine.tracePort`, written by `RunTrace`; the Python runtime's `Engine.set_trace_port`, written by `sce_runtime.trace_port`; the Go runtime's `Engine.SetTracePort` under the build tag `sce_trace_port`, written by `RunTrace.JSON`; the Swift runtime's `TracePort` trait, `Engine.setTracePort`, written by `RunTrace` in `TracePort.swift`; the C++ runtime's `core/TracePort.h`, `SCE::Core::RunTrace`), never by SCE | SCE | `tests/forge/conformance/run_trace.schema.json` | none — carries `version`, which `TRACE_FORMAT_VERSION` (`sce-build/crates/emit/src/run_trace.rs`) holds and the reader checks; a run of `version` 1, which says no data, or of `version` 2, which says no step of a door, is refused and recorded again | `registered` | `sce-build/crates/emit/src/run_trace.rs` (the reader and the writer of reference: `RunTrace::from_json` refuses a document the schema would, a step that leaves a field of its kind unsaid, and a field it does not know, so a field a writer adds is never silently dropped) and `sce-codegen formal traces`, which judges the runs a traces manifest declares; `sce-build/tests/run_trace_format.rs` holds the schema as strict as the reader and every recorded run under `docs/formal/traces/` to the form |
| Recorded loopback runs — the run trace of the machine `link_events_talker` talking to itself over its loopback link, posted and driven, recorded by the C11, the C++ and the Rust lane (docs/adr/0111, D1; docs/adr/0233, D9 step 2): `tests/forge/conformance/link_events/link_events_talker.posted.c11.json`, `tests/forge/conformance/link_events/link_events_talker.driven.c11.json`, `tests/forge/conformance/link_events/link_events_talker.posted.cpp.json`, `tests/forge/conformance/link_events/link_events_talker.driven.cpp.json`, `tests/forge/conformance/link_events/link_events_talker.posted.rust.json` and `tests/forge/conformance/link_events/link_events_talker.driven.rust.json`. Written by each lane's trace port, never by hand | SCE | `tests/forge/conformance/run_trace.schema.json` (the run trace row above) | none — each carries the run trace's `version` | `registered` | the run trace row above; each lane's run held to its own recording by `backends/c/tests/integration/test_a_machine_talks_to_itself_over_a_loopback_link.c`, `tests/link_cpp/a_machine_talks_to_itself_over_a_loopback_link.cpp` and `backends/rust/forge-conformance/tests/forge_link_loopback.rs`, each of which records its own again when `UPDATE_EXPECT` is set |
| Inbox history — what the posters and the owner thread of one run of ADR 0084's door observed: the sessions the tree holds, whether the runtime closes an ended session's inbox and the capacity of a bounded one, and per thread its operations in program order (a poster's `post`, through the tree's directory or the session's own handle, taken or refused with its reason, `full`, `ended` or `unknown`; the owner's `enqueue` of every item that entered a session's external queue, marked `posted` or `own`, and `end`), each with the two readings of one shared clock it was invoked and returned at, so one linearizability checker can judge the inbox of every runtime against `docs/formal/InboxService.tla` (docs/adr/0147, D3). Written by each runtime's inbox conformance test, never by SCE | SCE | `tests/forge/conformance/inbox_history.schema.json` | none — carries `version`, which `HISTORY_FORMAT_VERSION` (`sce-build/src/inbox_history.rs`) holds and the reader checks | `registered` | `sce-build/src/inbox_history.rs` (the checker, the reader and the writer: `History::from_json` refuses a document the schema would, and a field it does not know, so a field a writer adds is never silently dropped) and `sce-codegen check-inbox-history`, which judges the files; the corpus of histories under `sce-build/tests/fixtures/inbox_histories/` is judged as its names say by `sce-build/tests/inbox_history_format.rs`, which also holds the schema as strict as the reader |
| Formal models manifest (`sce-codegen formal models --manifest`) — what a repository declares of its TLA+ models: each module, the parts that switch a piece of its protocol, its runs and what TLC must answer of each (a count of distinct states, and the depth of its one-worker search where a symbolic run names it, the violation a part taken out finds, a promise, a progress, what must stay possible), and its inductive invariants with the theorems each implies and the runs Apalache answers, written beside the modules it declares by the repository that owns them, this one included (`docs/formal/models.json`); never emitted by SCE | SCE | `schemas/sce-formal-models.v1.schema.json` | `MODELS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/models.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0146 (D1, D5) + docs/adr/0115 (D3, D5, D9) + docs/adr/0220 (D1 to D6) + `sce-build/crates/formal/src/formal/models.rs`, `inductive.rs` and `imports.rs` (the only reader, which refuses a key it does not know, a manifest of another `v` and a declaration not as the tree is, every problem at once, as `formal/declaration`); a field is added without a `v` bump. Two meanings of its keys were widened with no change of its shape (docs/adr/0211, D4 and D14): a violating run's `property` may be one of several its configuration checks, and is then judged again alone; and `refines` names any module the manifest declares, one with runs of its own among them, `abstract` saying only that a module has no run. A manifest the judge took before is taken still, but for an abstract module that names what it refines. Its `imports` (docs/adr/0220), each a models manifest by its path, the modules taken from it and the digest of what is taken that `--record` writes, are an addition this `pre-release` surface took without a `v` bump, and `refines` was widened with them to a module the manifest imports; a manifest that imports nothing is read as before. Held to its instances by `this_repositorys_formal_manifest_validates_against_the_wire_schema` and shown refusing by `the_models_schema_rejects_what_the_judge_refuses` and `the_models_schema_holds_an_import_to_what_the_judge_reads`. The formal models manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the models, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Formal proofs manifest (`sce-codegen formal proofs --manifest`) — what a repository declares of its Verus proofs: each proved file, the module that compiles it, the functions Verus verifies and the changes of it Verus must refuse, read from the root of the Git work tree that holds it, which must declare every file of that tree carrying a contract; written by the repository, this one included (`docs/formal/proofs.json`); never emitted by SCE | SCE | `schemas/sce-formal-proofs.v1.schema.json` | `PROOFS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/proofs.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0146 (D1, D5) + docs/adr/0115 (D10, D13) + `sce-build/crates/formal/src/formal/proofs.rs` (the only reader, which refuses a key it does not know, a manifest of another `v`, a file taken on trust and a contract not declared, every problem at once, as `formal/declaration`); a field is added without a `v` bump. Held to its instance by `this_repositorys_proofs_manifest_validates_against_the_wire_schema` and shown refusing by `the_proofs_schema_rejects_what_the_judge_refuses`. The formal proofs manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the proofs, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Formal seams manifest (`sce-codegen formal seams --manifest`) — what a repository declares of the implementations of its seams: each implementation's seam document, lane, and for a Rust body its crate, implementing type, the file of its body and the module the seam's Rust unit is, or for a C11 body the prefix of the seam's header, the file of its body, the header, the other C files compiled with it and the directories its headers are searched in, the limits its deployment builds it with, what its judgement weighs in a plan of parts (docs/adr/0170, "Amended 2026-12-31"), and the changes of the body the judge must refuse, and the statecharts the repository runs, whose premises no seam covers the judge lists, read from the root of the Git work tree that holds it; `--list` writes every seam document of that tree with each implementation the manifest names of it and the checkers that judge it (Kani, and Verus beside it for a pure seam: docs/adr/0170, the amendment in order step 7; CBMC for a C11 body: the amendment of order step 4); written by the repository, this one included (`docs/formal/seams.json`); never emitted by SCE | SCE | `schemas/sce-formal-seams.v1.schema.json` | `SEAMS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/seams.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0170 (D6, the amendment of order step 3, items 2 and 11, the amendment of order step 4, item 9, the amendment of order step 6, item 10, and the amendment for the first seam written above another, item 4) + docs/SCE_SEAMS.md (the guide that walks a repository through a seam, its body and this manifest, section 6.1) + docs/adr/0146 (D1, D5) + `sce-build/crates/formal/src/formal/seams.rs` (the only reader, which refuses a key it does not know or a key of the other lane, a manifest of another `v`, a C11 `prefix` that is not the one of the seam's header, a mutant whose text is not in the body once, and an interface whose `source-hash` is not the one `generate` heads the seam's unit or header with at the implementation's `limits`, every problem at once, as `formal/declaration`; the limits are among the inputs a verdict is kept under); a field is added without a `v` bump. `limits` was added additively on 2026-12-04, and the lane `c11` with its keys `prefix`, `sources` and `include` on 2026-12-05, and `interface` narrowed under policy item 1 to a path from the body's crate's root (`crate::`), the one whose file the judge finds. `assumed`, the premises the repository takes on trust each with its reason, was added additively on 2026-12-17 (docs/adr/0238, D3); an entry the judge finds no premise of is `formal/declaration`. Held to its instance by `a_seams_manifest_validates_against_the_wire_schema` and shown refusing by `the_seams_schema_rejects_what_the_judge_refuses`. The formal seams manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the bodies, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Formal traces manifest (`sce-codegen formal traces --manifest`) — what a repository declares of the recorded runs of its code: each run trace, the module it must be a behaviour of and the configuration whose constants it is judged under, and its altered runs, each one field of one step given another value, which must be refused at that step, one for every kind of step the run holds; read relative to its directory, which holds the models, and declaring every file of the directory of a declared run; written by the repository, this one included (`docs/formal/traces.json`); never emitted by SCE | SCE | `schemas/sce-formal-traces.v1.schema.json` | `TRACES_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/traces.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0146 (D1, D5) + docs/adr/0115 (D4, D8) + `sce-build/crates/formal/src/formal/traces.rs` (the only reader, which refuses a key it does not know, a manifest of another `v`, an altered run that changes nothing or leaves no run, a kind of step with no altered run and a recorded run not declared, every problem at once, as `formal/declaration`); a field is added without a `v` bump. Its `observed` runs (docs/adr/0190, D7), each a file of the observed run format with its module, configuration, altered runs or the observation it is declared refused at, are an addition this `pre-release` surface took without a `v` bump; a manifest declares at least one run of either kind. A recorded run's `arrival` (`settled`: its host gave each event from outside to a settled machine, so the judge gives the model `ArriveSettled` TRUE; docs/adr/0115, D8 and D15) is an addition it took likewise, as are its `links` runs (docs/adr/0111, D1), the steps of a machine's link tables judged against the model of the link, each with the tables whose steps the model takes and, by table, the `listeners` its link names (as amended 2026-12-08), on one of which the host accepts each instance of that table, and as are its `events` runs (docs/adr/0211, D9 to D12): files of the event run format, each with the map module that reads it as a behaviour of a model a person wrote, the names of the map's operators, the directories the model is read from, the field a run of several sessions is read once for each value of, and its altered runs, its reasons for none, or the event it is declared refused at. Held to its instance by `this_repositorys_traces_manifest_validates_against_the_wire_schema` and shown refusing by `the_traces_schema_rejects_what_the_judge_refuses`, `the_traces_schema_holds_an_observed_run_as_the_judge_does` and `the_traces_schema_holds_an_event_run_as_the_judge_does`, the last over the manifest of the fixture of event runs (`sce-build/tests/fixtures/formal_events`). The formal traces manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the runs, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Observed run (`sce-codegen formal traces`, a traces manifest's `observed`) — what was seen of one run of a chart at its boundary (docs/adr/0190, D1): the events it was given from outside, the calls it made of its host (the operation an `<sce:action>` names, with its arguments and, where it answered, its result) and the events it sent out of its session, in the order they were seen, each perhaps with the milliseconds from the start of the session it was seen at; the interpreter's steps, the delayed sends that come due and the internal events are not in it, and the judge asks whether some behaviour of the document's model makes exactly what was seen, the steps no one saw chosen by the checker (trace validation, D2). Written by whatever stands at the boundary (a host, a log, a lane, a person), never by SCE; not the run trace, which a lane's trace port writes from inside and which states every step, and not the observation trace of a scenario set | SCE | `schemas/sce-observed-run.v1.schema.json` | `OBSERVED_RUN_SCHEMA_STATUS` (`sce-build/crates/emit/src/observed_run.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0190 (D1, D7) + `sce-build/crates/emit/src/observed_run.rs` (the only reader: `ObservedRun::from_json` refuses a field it does not know, an observation that does not say what it is of or says a field of another kind, a `null` where a value is due, a run of no observation and a time before the one ahead of it) and `sce-codegen formal traces`, which judges the observed runs a traces manifest declares; a field is added without a `v` bump, and an event's `data` became one value the same way, the object of a record's fields or any other value the model's type of the event's data reads, and never `null` (docs/adr/0190, the amendment of 2026-12-09). Held to its instance by `every_observed_run_the_reader_reads_validates_against_the_wire_schema` and shown refusing what the reader refuses, one field of a valid record changed at a time, by `the_observed_run_schema_rejects_what_the_reader_refuses`. The observed run deliberately does not carry a `generator` stamp: it is written by whatever stands at a chart's boundary, never by a run of SCE, so there is no SCE run to stamp, and who observed the run is named in `observer` |
| Event run (`sce-codegen formal traces`, a traces manifest's `events`) — a run of code that is no SCXML document's, as the events its recorder kept (docs/adr/0211, D8): a file of JSON Lines whose first line is the header (`v`, `lost`, how many events the recorder could not keep, and perhaps `constants`, what it knew before the run, by the names of constants of the model) and whose every other line is one event, an object with `event`, its kind, and whatever fields the kind has, the places of a run counting its events from 0. A value is a text of printable ASCII, a whole number of 32 bits signed, a boolean, a list or an object of values, which the judge writes into a TLA+ module by its structure, so a key is an identifier of TLA+ and no word TLA+ keeps; `null` is no value. The judge reads the run against a model a person wrote, through the map module the manifest names (D9). Written by the repository's recorder or by hand, never by SCE; not the run trace, which a lane's trace port writes of a document's steps, and not the observed run, which is of a chart's boundary | SCE | `schemas/sce-event-run.v1.schema.json` | `EVENT_RUN_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/event_run.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0211 (D8, D13) + `sce-build/crates/formal/src/formal/event_run.rs` (the only reader: `EventRun::from_jsonl` refuses a file with no header, a header that says a key the form has not, another version or no count of events lost, a line that is empty or no JSON, an event that does not say its kind, a `null`, a number that is no integer TLC holds, a text of other than printable ASCII, a key TLA+ reads as no name and a run of no event) and `sce-codegen formal traces`, which judges the event runs a traces manifest declares and refuses one that lost an event; a field is added without a `v` bump. The schema is of one line, a file of JSON Lines being no one JSON value. Held to its instance, a line at a time, by `every_line_of_an_event_run_the_reader_reads_validates_against_the_wire_schema` and shown refusing what the reader refuses, one line of a valid run changed at a time, by `the_event_run_schema_rejects_what_the_reader_refuses`; the words TLA+ keeps are stated once in the judge and once in the schema, held equal by `the_schema_keeps_the_words_the_judge_keeps`. The event run deliberately does not carry a `generator` stamp: it is written by a repository's recorder or by hand, never by a run of SCE, so there is no SCE run to stamp, and the judge that reads it is named by the revision the repository pins |
| Formal verdicts record (`sce-codegen formal properties --record`, read back with `--recorded`) — the judgement of one machine's properties (docs/adr/0115, D15): whether every macrostep ends, the assumptions no machine of SCE discharges, and each guarantee's verdict by the `sce:req` token it states (holds of the whole space, holds within the bounds named, violated with TLC's run, vacuous with the part that plays none, decided by the bounds named where every fair behaviour ends at one, or not judged and why), with the digests of the machine, the properties and their observers, the exploration and the judge it is of; written by the judge, and kept by a repository beside the documents it judged | SCE | `schemas/sce-formal-verdicts.v1.schema.json` | `VERDICTS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/verdicts.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0115 (D15) + `sce-build/crates/formal/src/formal/verdicts.rs` (producer and the only reader: a record whose digests are not those of the documents and the judge it is read for is no judgement of them, and is refused naming each digest that moved, as `formal/declaration`); a field is added without a `v` bump. Held to its instance by `a_record_validates_against_the_wire_schema` and shown refusing a record of another digest by `a_verdict_of_another_digest_is_not_read`. The record carries no `generator` stamp of its own: the judge's digest, which covers the generator's sources, is one of the digests it is of |
| Formal quantities manifest (`sce-codegen formal quantities --manifest`) — what a repository declares of the JANI models of its documents: each model, the document it is written from, the TLA+ module and configuration it is held to, the environment it is written in, and the traces manifest whose runs of the module are replayed over it; read relative to its directory, which holds the models, and declaring every JANI model there; written by the repository, this one included (`docs/formal/quantities.json`); never emitted by SCE | SCE | `schemas/sce-formal-quantities.v1.schema.json` | `QUANTITIES_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/quantities.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0119 (D2, D4) + docs/adr/0146 (D1, D5) + `sce-build/crates/formal/src/formal/quantities.rs` (the only reader, which refuses a key it does not know, a manifest of another `v`, a model not declared, a model the generator does not write as it stands and a module with no recorded run, every problem at once, as `formal/declaration`); a field is added without a `v` bump. Held to its instance by `this_repositorys_quantities_manifest_validates_against_the_wire_schema` and shown refusing by `the_quantities_schema_rejects_what_the_judge_refuses`. The formal quantities manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the models, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Formal verdicts record (`sce-codegen formal properties --record`, read back with `--recorded`) — the judgement of one machine's properties (docs/adr/0115, D15): whether every macrostep ends, the assumptions no machine of SCE discharges, and each guarantee's verdict by the `sce:req` token it states (holds of the whole space, holds within the bounds named, violated with TLC's run, vacuous with the part that plays none, decided by the bounds named where every fair behaviour ends at one, or not judged and why), with the digests of the machine, the properties and their observers, the exploration and the judge it is of; written by the judge, and kept by a repository beside the documents it judged | SCE | `schemas/sce-formal-verdicts.v1.schema.json` | `VERDICTS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/verdicts.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0115 (D15) + `sce-build/crates/formal/src/formal/verdicts.rs` (producer and the only reader: a record whose digests are not those of the documents and the judge it is read for is no judgement of them, and is refused naming each digest that moved, as `formal/declaration`); a field is added without a `v` bump. Held to its instance by `a_record_validates_against_the_wire_schema` and shown refusing what the judge does not write, one field of a valid record changed at a time, by `the_verdicts_schema_rejects_what_the_judge_does_not_write`; a record of another digest is refused by the reader in `a_verdict_of_another_digest_is_not_read`. The record carries the `generator` stamp, the digest of the judging generator's sources, because it is kept and read apart from the run that wrote it; the judge's digest in `digests.tool` covers the same sources with the pinned tools and says whether a verdict is of this judge |
| Formal models unit list (`sce-codegen formal models --manifest <file> --list`, `sce-codegen formal properties --list` of the judgement of one machine's properties, docs/adr/0230, D6, and `sce-codegen formal seams --manifest <file> --list-units` of the judgement of a seams manifest, docs/adr/0238, D3) — one JSON line per unit of the judgement of a models manifest (its declaration, each run of TLC, inductive run, Houdini entry and symbolic run), or of a machine's properties (the declaration of its documents, the machine's own unit, each guarantee and invariant), or of a seams manifest (its declaration, each implementation of a seam), each by the name `--unit` takes where the judge has one, with its kind, its weight, every file the judge reads when it judges it by path and sha256, the packages of a registry a Rust body is built from as the workspace's lock holds each, and its key under the definition its `scheme` word names; printed by the judge, which judges nothing and admits no tool to print it, and read by a lane that keeps a verdict per key and judges again with `--unit` only the units whose key moved. It answers what a judgement reads and is not the global `--plan`, which answers what files a generation writes and is refused by `formal models` (docs/adr/0226, D5) | SCE | `schemas/sce-formal-unit-list.v1.schema.json` | `UNIT_LIST_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/units.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0226 + `sce-build/crates/formal/src/formal/units.rs` (the only producer: the account of what a unit reads that it prints is the one the judge stages the unit with before it judges it, so a list cannot name less than a judgement reads). The definition of the key is the schema's `description` and is named by the `scheme` const (`UNIT_KEY_SCHEME`, `sce-formal-unit-key.1`): a new definition is a new word and a `const` change, so a consumer never compares keys of two definitions; a field is added without a `v` bump. Held to its instances, the lists of the fixtures' manifests, by `every_line_of_a_unit_list_validates_against_the_wire_schema`, and the list of the turnstile's properties by `a_list_of_properties_names_each_unit_and_validates_against_the_schema`, the list of docs/formal/seams.json by `every_unit_of_the_seams_of_this_repository_validates_against_the_wire_schema`, and shown refusing what the judge does not write, one field of a valid line changed at a time, by `the_unit_list_schema_rejects_what_the_judge_does_not_write`. Each line carries the `generator` stamp, because a key is kept and read apart from the run that listed it; the judge's digest the key holds covers the same sources with the pinned tools |
| Formal paths suite (`sce-codegen formal paths --suite`) — the paths of one machine's model chosen as its tests (docs/adr/0156, D16): each row of the machine's transition table a goal and what became of it (taken by a path, shortest where the path was chosen by its own trap, or reached by no path, in the whole space or within the bounds of the exploration named), and each path with its length and the goals it meets, with the digests of the machine, the properties and their observers and the exploration it was chosen for; written into a directory beside each path's scenario (`<name>.scenario.json`, the run trace form) and each lane's run of it, and kept by a repository beside the documents | SCE | `schemas/sce-formal-paths.v1.schema.json` | `PATHS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/paths.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0156 (D16) + `sce-build/crates/formal/src/formal/paths.rs` (producer and the only reader: a suite whose digests are not those of the documents it is read for is none of them, and is refused naming each digest that moved, as `formal/declaration`; a suite of no path, or a lane that replayed none of it, as `formal/no-paths`); a field is added without a `v` bump. Held to its instance by `a_suite_validates_against_the_wire_schema` and shown refusing what the generator does not write, one field of a valid record changed at a time, by `the_paths_schema_rejects_what_the_generator_does_not_write`. The formal paths suite deliberately does not carry a `generator` stamp, nor a digest of the generator that chose it: it is a committed artifact, and a stamp would move every suite kept beside its documents whenever a generator source moved though no path did. A generator that would choose other paths is found by choosing them again and holding the suite to the one kept, which the formal-models gate does |
| Formal toolchain (`sce-codegen formal toolchain`) — the tools the formal judges run and the Java runtime TLC and Apalache run on, each with its release, where it is fetched from and the sha256 of what is fetched, so a consumer's cache key or installer reads the pins of the revision it builds | SCE | `schemas/sce-formal-toolchain.v1.schema.json` | `TOOLCHAIN_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/toolchain.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0146 (D3) + `tools/formal/toolchain.json`, compiled into the binary and printed as it is; `bx.toml` and the formal workflows read the same file. Held to its instance by `the_pinned_toolchain_validates_against_the_wire_schema` and shown refusing by `the_toolchain_schema_rejects_what_the_judge_refuses`. The formal toolchain deliberately does not carry a `generator` stamp: it is the file the build compiles in, printed as it is, the pins are the revision's, and a stamp would move a cache key keyed on the output with every build of an unchanged pin |
| Simulation schedule (`sce-sim-schedule`, written by a lane's simulation host of every run it makes, `sce_sim_run` on C11, `sim::Host::run` on Rust) — the deployment a run ran, where its choices came from (a seed under `uniform` or `pct`, or a script), one entry per step it took, each naming its kind, its actor, the promise or contract module whose action it is, the action and its arguments, what it was chosen among and, for a machine's step, what its door told during it, and how the run ended: at quiescence, at a bound it names, as a loop, refused at a script's entry by name, at the end of a script, or at a read of the wall clock (docs/adr/0178, D2 to D4). A schedule is also a script, which a host replays. Its text is laid out, one entry to a line, as docs/SCE_SIM_HOST.md section 7 fixes, so two lanes' schedules of one run are the same bytes | SCE | `schemas/sce-sim-schedule.v1.schema.json` | `SCE_SIM_SCHEDULE_SCHEMA_STATUS` (`backends/c/sim/include/sce/sim.h`) and `sim::SCHEDULE_SCHEMA_STATUS` (`backends/rust/world/src/sim.rs`) ↔ `x-sce-schema-status`, each read by `the_schema_file_declares_the_status_this_host_does`, in `c11_a_simulation_host_runs_a_deployment_from_a_seed_or_a_script` and in `sce-rust-world`'s `a_simulation_host_runs_a_deployment_from_a_seed_or_a_script` — one per producer | `pre-release` | docs/adr/0178 (D3, D8 and its amendment) + docs/SCE_SIM_HOST.md (the generator, the strategies, the order of draws and the text, to the bit) + `backends/c/sim/src/sim.c` and `backends/rust/world/src/sim/schedule.rs` (each a writer and the reader of a script, which refuses a schedule of another `version`); the hosts' conformance kit, `tests/forge/conformance/sim_host/kit.json` (its generator vectors, deployments and runs, each with the schedule and each machine's steps every host must write, under its `fixtures/`), read by the C11 and the Rust hosts' tests. Held to its instances by `every_schedule_the_kit_holds_validates_against_the_wire_schema` and shown refusing by `the_schedule_schema_rejects_what_no_host_writes` (`sce-repository-tests/tests/a_sim_schedule_is_held_to_its_wire_schema.rs`). `docs/formal/sim_schedule_inbox_service.json` maps its door entries to the actions of `docs/formal/InboxService.tla` (D7), and `sce-codegen formal schedules` (`sce-build/crates/formal/src/formal/schedules.rs`) reads a schedule through it as an inbox history, refusing one that is not a behaviour of that promise as `formal/schedule-not-a-behaviour`; every schedule the kit holds is judged so by `every_schedule_the_sim_host_kit_holds_is_a_behaviour_of_its_promise` (`sce-build/tests/formal_judge.rs`). The sim schedule deliberately does not carry a `generator` stamp: it is compared byte for byte between the hosts of two lanes and between two runs of one seed, and a stamp names the producer, which differs between the lanes, so two hosts that agree would write two schedules that differ |
| Log decoding documents (`backends/rust/runtime/sce-runtime.log-catalog.json`, and `<machine>.names.json` beside each Rust machine `sce-codegen generate` writes) — what a reader decodes a record of the SCE Rust runtime with (docs/adr/0244). A record is the number of an event of the catalog's `provider`, its level and its values, each of a kind the catalog names by name and width, and carries no text, provider or name: the provider is the one the sink trait is of. The catalog lists every event with its number, name, level, the kinds of its values and the template a reader writes it with (each `{}` the next value), and the numbers of events gone (`retired`), which are never given again; the name table lists a machine's states in the order of their `StateId` and its events in the order of their `EventId`, the null event last as the empty name, and a value of kind `state` or `event` is a row of it | SCE | `schemas/sce-log-decoding.v1.schema.json` | `log_seam::CATALOG_SCHEMA_STATUS` (`backends/rust/runtime/src/log_seam.rs`) ↔ `x-sce-schema-status`, read by `the_schema_states_the_status_the_runtime_declares` | `pre-release` | docs/adr/0244 + `backends/rust/runtime/src/log_seam.rs` (`declare_events!`, the one list of events, and `catalog_json`, the writer of the catalog, which `the_committed_catalog_is_what_the_declarations_write` holds the committed file to) + `sce-build/src/name_table.rs` (the writer of a name table, which `a_rust_machine_names_its_states_and_events_in_their_id_order` holds to the `STATES` and `EVENTS` of the machine it is written beside); a field is added without a `v` bump, an event is added with the next number, and a number is never given twice. Held to its instances by `the_log_catalog_and_a_name_table_validate_against_the_wire_schema` and shown refusing by `the_log_decoding_schema_rejects_what_no_writer_writes` (`sce-build/tests/the_log_decoding_documents_are_held_to_their_wire_schema.rs`). The log decoding documents deliberately do not carry a `generator` stamp: the catalog is a committed file of the runtime and a name table a file of every committed generated Rust tree, so a stamp would move each whenever a generator source moved though no event and no name did |
| Discharge record (`sce-codegen formal theorems`, the discharge cache of docs/adr/0169 D6) — one discharger's statement that every obligation of what it was given was discharged, kept under the sha256 of every input it declares at `<root>/local/<two digits>/<key>.json` (the root is `$SCE_DISCHARGE_CACHE`, else `~/.cache/sce-formal/discharge`); the first discharger is TLAPS on one module of a theorem's proof (docs/adr/0179, D5), the second Kani on the harnesses of one Rust implementation of a seam (`sce-codegen formal seams`, docs/adr/0170, D6), the third Verus on the specification of one implementation of a pure seam (the same command, docs/adr/0170, the amendment in order step 7), and the fourth CBMC on the harness of one C11 implementation (the same command, docs/adr/0170, the amendment of order step 4, item 8); beside the provers, TLC on one run of the properties judge (`sce-codegen formal properties --stored`, docs/adr/0230), whose record says `answered` and holds TLC's status, what it printed and what the judge read of its graph | SCE | `schemas/sce-discharge-record.v1.schema.json` | `DISCHARGE_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/discharge.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D6) and docs/adr/0179 (D5) + `sce-build/crates/formal/src/formal/discharge.rs` (producer and the only reader: a record that cannot be read, is of another version, another key or another discharger is no record, and the discharger runs again; of a prover only a discharge is kept, never a refutation or a result that is no verdict; of TLC an answer that is a function of its key, a property held or a violation found with one worker). Held to its instance by `a_record_validates_against_the_wire_schema` and, for a run of TLC, `a_run_of_tlc_is_kept_as_its_answer` and shown refusing what the store does not write, one field of a valid record changed at a time, by `the_record_schema_rejects_what_the_store_does_not_write`. The record carries the `generator` stamp, which names the judge that wrote it and is no part of the key; a record of the local namespace carries no attestation, since the integrator's signed namespace of ADR 0169 D6 is not built |
| Obligation manifest (`sce-codegen --error-format=json formal obligations`) — what a set of documents must be shown to hold at a build's limits, one record per obligation the generator derives with no input from the author: its name (`<kind>:<document>:<node>:<invariant>:<case>`, stable while the document keeps the node), its statement in one canonical form, the dischargers that take it in the order tried, the inputs it reads by their sha256 (the document's source hash, the flat module, its assumptions, the semantics) and its key, the sha256 of everything its discharge is a function of; the documents with their source hashes and the model each statechart's obligations are stated of; the limits it was derived at; and the kinds of obligation not derived yet. The kind derived is a statechart's inductive obligations, every candidate invariant of its flat module in the initial states and in each action of its `Next` (docs/adr/0169, D2 and D5; docs/adr/0156, D4 and D9); and of a tensor graph, the `well-formed` and `total` obligations of each operator, named `<kind>:<document>:<node>` by its `<sce:op>`, discharged by `operator-check` and `interval-analysis` as the document is read, and reading the document's source hash and the generator's digest (docs/adr/0177, order step 6; held by `a_tensor_graph_lists_the_obligations_of_its_operators` and `the_obligations_schema_rejects_a_graphs_obligation_the_generator_does_not_write`). A build output, never committed (docs/adr/0097); written on stdout as one line | SCE | `schemas/sce-obligations.v1.schema.json` | `OBLIGATIONS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/obligations.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D5 and its amendment of 2026-12-07) + `sce-build/crates/formal/src/formal/obligations.rs` (the only producer; the human form of the same command is a listing, not this surface). The exemption ledger of D4 joins it when order step 3 builds exemptions, and each kind of D2, D3 and D10 when the step that derives it lands, each additively. Held to its instance by `a_manifest_validates_against_the_wire_schema` and shown refusing what the generator does not write, one field of a valid manifest changed at a time, by `the_obligations_schema_rejects_what_the_generator_does_not_write`. The manifest carries the `generator` stamp, which names the generator that derived it and is no part of any key |
| Cost listing (`sce-codegen --error-format=json formal costs`) — what a call of each algorithm and a macrostep of each statechart of a set of documents costs at most, in ticks: each cost's term over the bounds its document states, the term's value at the build's limits in decimal (null where a length it reads has no bound), each bound it reads with its value, and each budget it is held to (`declared`, the kind's `default`, or the `deployment`'s budget of a reaction under `--deploy`) with whether the value is within it; for a statechart, the most microsteps a macrostep takes, or why it has none, with each budget that is then not judged at the build and whether a build of lower limits is held to it, what the microstep that starts it, what runs once after it and each one after it cost, and what each transition costs when it is tested and taken, by its state, its event and its place; and the features the statecharts were read under (docs/adr/0169, D2 item 5). It judges nothing: `generate` and `check` refuse a cost past its budget (`obligation/cost-over-budget`). A build output, never committed (docs/adr/0097); written on stdout as one line | SCE | `schemas/sce-costs.v1.schema.json` | `COSTS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/costs.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D2 item 5, its amendment of 2026-12-09 on the cost of a call and of a macrostep, and its amendment of 2026-12-11 on the microsteps of a macrostep and the passes of a loop) + `sce-build/crates/formal/src/formal/costs.rs` (the only producer; the human form of the same command is a listing, not this surface). Held to its instance by `a_listing_validates_against_the_wire_schema` and shown refusing what the generator does not write, one field of a valid listing changed at a time, by `the_costs_schema_rejects_what_the_generator_does_not_write`. The listing carries the `generator` stamp, which names the generator that computed it |
| Formal allowlist manifest (`sce-codegen formal allowlist --manifest`) — what a downstream repository declares beside its documents: the seams manifest whose implementations it holds, and the files it exempts from the checker, each by a pattern from the work tree's root with its reason; every file Git tracks there that is code must be generated (a file of a tree of `tools/codegen/trees` whose bytes are what the pinned generator writes), the body of a declared seam (Rust, holding nothing but what implements the generator's signatures) or exempted, and an exemption with no reason, one that waives nothing and, with `--base`, one the base's list does not have are refused as `formal/allowlist` (docs/adr/0169, D13 and D14); written by the repository, never emitted by SCE | SCE | `schemas/sce-formal-allowlist.v1.schema.json` | `ALLOWLIST_SCHEMA_STATUS` (`sce-build/crates/facade/formal/allowlist.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D13, D14 and the amendment of 2026-12-07) + `sce-build/crates/facade/formal/allowlist.rs` (the only reader, which refuses a key it does not know, a manifest of another `v`, a path that is not one from the work tree's root and an exemption named twice as `formal/declaration`). Held to its instance by `an_allowlist_validates_against_the_wire_schema` and shown refusing what the judge refuses, one field of a valid manifest changed at a time, by `the_allowlist_schema_rejects_what_the_judge_refuses`. The formal allowlist manifest deliberately does not carry a `generator` stamp: it is written by hand by the repository whose files it allows, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Formal grandfather list (`sce-codegen formal grandfather --list`, this repository's at `docs/formal/grandfathered.json`) — the obligations that failed where the derivation of their kind was introduced, each by its name and kind with the verdict it had, in the order of the names (docs/adr/0169, D9): written by the generator in the commit that introduces a kind's derivation and committed; an entry the base's list does not have, but of a kind the candidate introduces, is refused as `formal/grandfather-grew`, and one whose obligation passes now, is derived no more or is of another kind as `formal/grandfather-stale`; a grandfathered obligation is discharged and reported with every judgment and does not block it | SCE | `schemas/sce-formal-grandfathered.v1.schema.json` | `GRANDFATHERED_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/grandfather.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D9) + `sce-build/crates/formal/src/formal/grandfather.rs` (producer and the only reader, which refuses a key it does not know, a list of another `v`, an entry with an empty part, a kind its name is not of and entries out of the order of their names or named twice as `formal/declaration`). Held to its instance by `a_grandfather_list_validates_against_the_wire_schema` and shown refusing what the reader refuses, one field of a valid list changed at a time, by `the_grandfather_schema_rejects_what_the_reader_refuses`. The formal grandfather list deliberately does not carry a `generator` stamp: it is a committed artifact the generator writes where a kind's derivation is introduced and that only shrinks after, and a stamp would move the list whenever a generator source moved though no entry did; the judge holds each entry to the derivation of the revision the repository pins |
| Discharge judgment (an executor of the integrator, read by `formal::attestation` and by `sce-codegen formal judge --store`) — what one executor concluded of one obligation: the obligation by its name and key, the discharger and the tool by its pinned digest, the verdict (`holds` or `refuted`, with what refutes it), the counts, the bounds a bounded discharger (TLC, Kani, CBMC) explored within, the digest of the tool's output, the host, and the executor with its count of the records it signed; the predicate of an in-toto statement (`https://in-toto.io/Statement/v1`, the obligation the subject under the digest name `sce-discharge-key`) in a DSSE envelope signed once with Ed25519, kept under the obligation's key in the integrator's namespace (`judged`) of the discharge cache (docs/adr/0169, D6 and D15) | SCE | `schemas/sce-discharge-judgment.v1.schema.json` | `JUDGMENT_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/attestation.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D6, D15 and the settlement of open question 4) + `sce-build/crates/formal/src/formal/attestation.rs` (the writer an executor calls and the only reader: a record signed by a key `docs/formal/executors.json` does not name, signed more than once or whose signature does not verify is refused as `formal/discharge-unattested`; one of a revoked tool or of an executor revoked from its sequence is void; a key it does not know, another `v`, a refutation without its detail and a bounded verdict without its bounds as `formal/declaration`; a timeout is never written). Held to its instance by `a_judgment_validates_against_the_wire_schema` and shown refusing what the reader refuses, one field of a valid judgment changed at a time, by `the_judgment_schema_rejects_what_the_reader_refuses`. It carries the `generator` stamp of the judge that discharged it |
| Formal executors file (`docs/formal/executors.json`, read by `formal::attestation` and `sce-codegen formal judge --executors`) — the Ed25519 public keys of the integrator's executors, the only keys whose signature makes a record of the discharge cache evidence, an executor revoked from the record a recomputation disagreed at with its reason, and the tools found unsound by their digests, every record of which is void (docs/adr/0169, D6 and the settlement of open question 4); written by the repository, the signing keys held on the integrator's hosts only | SCE | `schemas/sce-formal-executors.v1.schema.json` | `EXECUTORS_SCHEMA_STATUS` (`sce-build/crates/formal/src/formal/attestation.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0169 (D6) + `sce-build/crates/formal/src/formal/attestation.rs` (the only reader, which refuses a key it does not know, another `v`, a key id named twice, a public key that is not 32 bytes in lowercase hex, a revocation without its reason and a tool revoked twice as `formal/declaration`). Held to its instance by `an_executors_file_validates_against_the_wire_schema` and shown refusing what the reader refuses, one field of a valid file changed at a time, by `the_executors_schema_rejects_what_the_reader_refuses`. The formal executors file deliberately does not carry a `generator` stamp: it is written by hand by the repository whose judge trusts the keys it names, never by a run of SCE, and the judge that reads it is named by the revision the repository pins |
| Limits file (`sce-codegen --limits FILE`) — the numbers one build gives its named bounds, written once: each bound a type names (`bytes[frame_max=64]`) takes the number its name is given in place of the one its document wrote, for every command of the build that is given the file (`generate`, `check`, `orchestrate`, `model` and the `formal` judges alike), a `--limit name=N` of one command line laid over the file's number for that name; an implementation of a seams manifest that names no `limits` is judged at them too; written by the repository that owns the build; never emitted by SCE | SCE | `schemas/sce-limits.v1.schema.json` | `LIMITS_SCHEMA_STATUS` (`sce-build/src/limits.rs`) ↔ `x-sce-schema-status` | `pre-release` | docs/adr/0050 (the amendment of 2026-12-08) + `sce-build/src/limits.rs` (`Limits::from_file_text`, the only reader, which refuses a key it does not know, a file of another `v`, a name that is no limit name and a number that is no positive whole number of 32 bits, every problem at once, as `cli/usage`); a field is added without a `v` bump. Held to its instance by `a_limits_file_validates_against_the_wire_schema` and shown refusing by `the_limits_schema_rejects_what_the_reader_refuses`. The limits file deliberately does not carry a `generator` stamp: it is written by hand by the repository that owns the build, never by a run of SCE, and the commands that read it are named by the revision the repository pins |
| Extraction (`extract` of the authoring tools, `tools/authoring`) — what one extractor made of one member of an original document: its blocks in the order they sit, each with where it is and how it was read, and what it could not carry, named by its revision, the SHA-256 of its canonical text, by which the specs folder keeps it (docs/adr/0026, docs/adr/0036 step 1) | SCE | `tools/authoring/schema/extraction.v1.schema.json` | `extraction.SCHEMA_STATUS` (`tools/authoring/sce_author/extraction.py`) ↔ `x-sce-schema-status`, read by `test_the_schema_is_a_schema_and_says_its_status_as_the_code_does` | `pre-release` | docs/adr/0026 + docs/adr/0036 + `tools/authoring/sce_author/extraction.py` (`Extraction.to_dict` and `from_dict`, the only producer and reader of the tools; the specs folder keeps it by hash and checks it is a JSON object). Held to its instances by `test_what_the_code_writes_the_schema_accepts` and shown refusing by `test_a_recognised_block_must_say_how_sure_it_is_and_a_text_block_must_not` (`tools/authoring/tests/test_the_extraction_schema_says_what_the_code_enforces.py`). The authoring extraction deliberately does not carry a `generator` stamp: it is named by its revision and kept by that hash, so a stamp of the tools that read it would give two readings of one document two names though their blocks are the same; it names its extractor and that extractor's version instead |
| Conversion (`convert` of the authoring tools) — Markdown made of an extraction block by block, each Markdown block naming the blocks it was made from, and the converter that made it, by kind, name and version, named by its revision (docs/adr/0026) | SCE | `tools/authoring/schema/conversion.v1.schema.json` | `conversion.SCHEMA_STATUS` (`tools/authoring/sce_author/conversion.py`) ↔ `x-sce-schema-status`, read by `test_what_the_code_writes_the_schema_accepts_and_the_other_way_round` | `pre-release` | docs/adr/0026 + `tools/authoring/sce_author/conversion.py` (`Conversion.to_dict` and `from_dict`, the only producer and reader). Held to its instance by `test_what_the_code_writes_the_schema_accepts_and_the_other_way_round` and shown refusing by `test_the_extraction_it_is_of_is_named_by_a_revision_and_not_by_anything_else` (`tools/authoring/tests/test_a_conversion_is_one_form_and_is_made_and_checked_from_the_command_line.py`). The authoring conversion deliberately does not carry a `generator` stamp: it is named by its revision and kept by that hash, so a stamp of the tools would rename a conversion whose blocks did not change; it names its converter instead |
| Scope (`ledger-scopes` of the authoring tools, and a host's screen) — the part of an extraction one import is of, chosen by its owner: the ids of its blocks, each once, in the extraction's order, and the extraction by its revision (docs/adr/0039) | SCE | `tools/authoring/schema/scope.v1.schema.json` | `scope.SCHEMA_STATUS` (`tools/authoring/sce_author/scope.py`) ↔ `x-sce-schema-status`, read by `test_each_is_a_schema_and_says_its_status_as_the_code_does` | `pre-release` | docs/adr/0039 + `tools/authoring/sce_author/scope.py` (`Scope.to_dict` and `from_dict`); the specs folder reads a proposal's scope back. Held to its instance by `test_what_the_code_writes_the_schemas_accept` and shown refusing by `test_a_scope_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take` (`tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py`). The authoring scope deliberately does not carry a `generator` stamp: it is the owner's choice of blocks, so there is no run to stamp, and a stamp would rename the same choice |
| Ledger (`make-ledger` and `carry-ledger` of the authoring tools, and a host's screen) — where each paragraph of a divided document went: allotments, each a destination (a spec, a spec to be made, or left out, with a reason) and the blocks that go there, and the extraction by its revision; the draft `carry-ledger` writes of a revised document is a ledger too (docs/adr/0040) | SCE | `tools/authoring/schema/ledger.v1.schema.json` | `ledger.SCHEMA_STATUS` (`tools/authoring/sce_author/ledger.py`) ↔ `x-sce-schema-status`, read by `test_each_is_a_schema_and_says_its_status_as_the_code_does` | `pre-release` | docs/adr/0040 + `tools/authoring/sce_author/ledger.py` (`Ledger.to_dict` and `from_dict`) and the specs folder's reader (`sce-specs`, `crate::ledger`), both held to one list of cases, `tools/authoring/tests/fixtures/ledger_wire_cases.json`. Held to its instances by `test_what_the_code_writes_the_schemas_accept` and `test_every_good_ledger_is_read_and_the_schema_takes_it` and shown refusing by `test_a_ledger_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take` (`tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py`). The authoring ledger deliberately does not carry a `generator` stamp: it is the owner's division, saved as a chain of ledgers each named by its own digest, so there is no run to stamp, and a stamp would give the same division a second name and move the head of the chain with nothing divided differently |
| Ledger report (`check-ledger --json` of the authoring tools) — SCE's count of a ledger against its extraction: the paragraphs with words and where they went, by id those unplaced, contradicting and shared, the spec destinations given nothing, one count for each allotment, and whether the ledger is complete, the extraction and the ledger by their revisions (docs/adr/0040) | SCE | `tools/authoring/schema/ledger-report.v1.schema.json` | `ledger.SCHEMA_STATUS` (`tools/authoring/sce_author/ledger.py`, which states the form, its plan and its report) ↔ `x-sce-schema-status`, read by `test_each_report_schema_is_a_schema_and_says_its_status_as_its_producer_does` | `pre-release` | docs/adr/0040 + `tools/authoring/sce_author/ledger.py` (`LedgerReport.to_dict`, the only producer); its destinations are the ledger's own definition, held word for word by `test_a_destination_is_the_ledgers_own_in_both_reports`. Held to its instances by `test_every_report_the_tools_write_validates_against_its_schema` and shown refusing by `test_the_ledger_report_schema_rejects_what_the_check_does_not_write` (`tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py`). The ledger report deliberately does not carry a `generator` stamp: it is printed by the authoring tools, which are not built and so have no digest of the sources a build compiled (policy item 2); the host that runs `check-ledger` pins the tools it runs, and the report names what it counted by revision |
| Carry report (`carry-ledger --json` of the authoring tools) — what carrying a ledger to the revision of its document did: the draft ledger by its revision, how many paragraphs were carried, and by id what is asked of the owner (a changed paragraph, never carried, a fresh one and a gone one, each with where the old one had been placed), and the old ledger's destinations (docs/adr/0040) | SCE | `tools/authoring/schema/carry-report.v1.schema.json` | `carry.SCHEMA_STATUS` (`tools/authoring/sce_author/carry.py`) ↔ `x-sce-schema-status`, read by `test_each_report_schema_is_a_schema_and_says_its_status_as_its_producer_does` | `pre-release` | docs/adr/0040 + `tools/authoring/sce_author/carry.py` (`Carried.to_dict`, the only producer). Held to its instance by `test_every_report_the_tools_write_validates_against_its_schema` and shown refusing by `test_the_carry_report_schema_rejects_what_the_carry_does_not_write` (`tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py`). The carry report deliberately does not carry a `generator` stamp: it is printed by the authoring tools, which are not built and so have no digest of the sources a build compiled (policy item 2); the host that runs `carry-ledger` pins the tools it runs, and the report names both extractions and the draft by revision |
| Embedded-header symbol manifest — the C++ symbols the vendored embed surface exposes | SCE | `embed/MANIFEST.json` | none — declares `schema: sce-embed-manifest.v1` and stamps `embed_version` + `clang_version` | `registered` | `scripts/emit_embed_manifest.sh` (producer); the `embed-manifest-failfast` gate holds its fail-fast case |
| Specs command replies — every reply, and every kind of refusal, of the command layer the specs folder is reached through: `sce-spec call`, which the authoring MCP runs, and the same layer an application links (the workbench, a repository of its own that builds against this one at one revision) | SCE | none — no file of the replies is kept in this repository. The workbench writes down every reply it is given, its own commands' and these, in a contract file of its own and fails when one moves, so a change here is seen there when it takes a new revision of this repository | none — `describe` carries `command_set_version`, which `COMMAND_SET_VERSION` (`sce-specs/src/commands.rs`) moves when a command's arguments or answer change in a way a caller written against the last one would misread | `registered` | `sce-specs/src/commands.rs` (producer); `sce-specs/tests/` holds the commands to their answers one behaviour at a time, and `sce-specs/tests/cli.rs` holds `sce-spec` to the same layer. The specs folder those commands write is described in `sce-specs/src/store.rs` |
| Vendored W3C SCXML Recommendation snapshot — the offline input the section mirror is built from | W3C | `tools/mnemosyne-adoption/spec-snapshot/scxml-REC-20150901.html` | none — hashed by the `fetched_sha256` in the provenance row below | `registered` | W3C (`REC-scxml-20150901`); vendored so the manifest build is offline and deterministic, never edited here |
| Provenance of that snapshot — url, revision, hash and fetch date | SCE | `tools/mnemosyne-adoption/spec-snapshot/PROVENANCE.json` | none — a bare record; mirrored into `[workspace.spec_source]` in `docs/spec/scxml/mnemosyne.toml` | `registered` | `tools/mnemosyne-adoption/check_spec_drift.py`, which re-fetches the URL and compares; `scripts/gates/spec-snapshot.sh` is the lane |
| Vendored TOSA specification snapshot (Arm, release v1.1.0) — the offline input the TOSA mirror is built from | Arm | `tools/mnemosyne-adoption/spec-snapshot/tosa/tosa-1.1.0.html` | none — hashed by the `fetched_sha256` in the TOSA provenance row below | `registered` | Arm (`v1.1.0`); vendored so the manifest build is offline and deterministic, never edited here |
| The TOSA Specification License, as the snapshot's preamble states it — carried beside the copy because the licence requires a copy of it with any dissemination | Arm | `tools/mnemosyne-adoption/spec-snapshot/tosa/LICENSE.txt` | none — plain text | `registered` | Arm; the preamble of the snapshot, extracted verbatim and never edited here |
| Provenance of the TOSA snapshot — url, revision, hash, fetch date and its licence file | SCE | `tools/mnemosyne-adoption/spec-snapshot/tosa/PROVENANCE.json` | none — a bare record; mirrored into `[workspace.spec_source]` in `docs/spec/tosa/mnemosyne.toml` | `registered` | `tools/mnemosyne-adoption/check_spec_drift.py --provenance`, which re-fetches the URL and compares; `scripts/gates/spec-snapshot.sh` is the lane |

The `Current status` column carries one of two vocabularies, and the
`Format owner` column says which applies:

- **`pre-release`** / **`stable`** — a wire stability promise, pinned by
  a machine check to both the producer-side constant and the schema-file
  header (policy item 4 below). Every wire surface is currently
  `pre-release`; SCE has not yet made a stability promise on any of them.
- **`registered`** — existence and content are on record here, and a gate
  holds this table to the tree. SCE makes **no** cross-version stability
  promise and there is no SCE status constant, because SCE either does
  not own the format or does not publish the artifact to an external
  consumer. `registered` is not a weaker `pre-release`; it is a different
  claim, and a surface does not graduate from one to the other.

### What is a row, and what is not

A row is a **checked-in artifact** that something outside the code
writing it reads as authority. Each kind has its own derivation from the
tree, so the table cannot fall behind what is on disk:

- Wire surfaces — `sce-repository-tests/tests/wire_surface_stability.rs` keys the
  registry by schema filename and walks `schemas/`, `apis/` and
  `tools/authoring/schema/` in reverse, so a schema cannot land without
  a row or a named reason it is no surface. That is also why something with no
  schema file cannot acquire one.
- Spec-bearing surfaces — `sce-repository-tests/tests/spec_surface_registration.rs`
  derives the population from the tree by shape: a `.atomic/` store
  directory, a `conformance/` registry, a `spec-snapshot/` vendored
  upstream, or a JSON whose name puts it in the catalog / reference /
  manifest / provenance / verification family. Any derived path this
  table does not name fails the gate. The population is **derived rather
  than listed** because a hand-written list is how the defect this
  section exists for is produced — measured the same day in a sibling
  gate, a hand-listed set covered 6 of 16 trees and stayed green while
  misclassifying 2000+ files.

So a **build-time refusal is not a surface here**, however contractual it is.
`<invoke type="sce:mesh-rpc">` on a backend with no mesh arm is the worked
example: it is a promise about what SCE will not silently accept, it has no
serialization, no status constant and no instances to validate, and a row for
it would be unkeyable by the very test that guards this table. Its contract
lives where the refusal is derived from — `SCE_MESH.md` §9.5's
backend-coverage table, derived from `tools/codegen/templates/mesh/<dir>/` and
held to the template tree and the CLI by
`sce-build/tests/mesh_rpc_backend_contract.rs`.

The general rule: if a claim has no artifact on the wire, its home is the
document that owns the behaviour, with a test binding it to the tree. This
note exists because the question was asked and answered once already, and the
answer was reached by reading `wire_surface_stability.rs` rather than by
anything written down.

## Where to read the status

Wire surfaces only; a spec-bearing surface has no SCE status header, and
`Spec-bearing surfaces` below says what stands in its place.

The status signal lives in the **schema file header**, never in the
emitted payload:

- JSON schemas (`diagnostic`, `forge-ast`, `sourcemap`): the top-level
  `x-sce-schema-status` field.
- XSD schemas (`sce-forge`, `sce-forge-ext`): the `<xs:documentation>`
  line `x-sce-schema-status: <status>` as the first annotation under
  `<xs:schema>`.

Keeping the status out of the payload means the emitted artifacts
(including the 404 committed `sce_sourcemap.json` sidecars) stay
byte-stable, and a consumer reads the stability signal from the
checked-in schema without linking the `sce-build` crate.

## Policy while `pre-release`

This section governs **wire** surfaces — the rows whose `Format owner`
is SCE and whose status is `pre-release` or `stable`. A spec-bearing
surface carries `registered` and is governed by `Spec-bearing surfaces`
below instead; reading these five items onto one would claim SCE
promises it does not make and enforcement that does not exist.

1. **No cross-version stability guarantee.** While a surface is
   `pre-release`, a non-additive shape change MAY land without a
   version bump. **Consumers MUST pin to a specific SCE commit** rather
   than rely on a version number alone. (This is why, for example, a
   forge-AST consumer pins the exact commit it deserializes against.)
2. **A payload names the generator that produced it.** A MUST the
   consumer cannot check is a convention, so every surface a consumer
   reads without a second invocation carries the producer's identity
   in-band under one name — `generator`, matching
   `^([0-9a-f]{64}|unavailable)$` — on the stdout manifest, on every
   diagnostic record, on every symbol-lookup record, and on every
   forge-AST export. One name across surfaces means a consumer reading
   two of them from the same run does not need a per-surface key to ask
   the same question. The diagnostic case is the one that has to be
   per-record — a rejected run writes **no** manifest at all (stdout is
   empty, the exit code carries the failure), so on the path a repair
   loop iterates on, the diagnostic is the only record the consumer
   receives.

   The identity is the SHA-256 of the sources the producer was built
   from, never the commit. For what `sce-codegen` generates it is the digest
   `sce-build/src/generator_witness.rs` takes of the sources that generate
   (`GENERATOR_SOURCE_DIGEST`), which `--version` reports in parentheses. For
   what a command standing on a generation writes (a formal judge's list,
   verdict or record, a print diagram, the refusals of the TTCN-3 export) it is
   the digest of the whole program's sources (`PROGRAM_SOURCE_DIGEST`), which
   `--version` reports on a line `program <digest>` and `sce-codegen
   verify-generator --root <checkout>` recomputes from a checkout: a change of
   a judge moves this one and leaves the other, so no generated file is
   written again for it. For the C++ runtime it is the digest its build takes of the
   files under `sce/`; and for the Rust runtime the one
   `backends/rust/runtime-digest` takes of the sources of the packages of
   this repository the runtime links, a package of its own so that a
   machine which writes no such payload builds without it. A consumer checks a payload against the commit it
   pinned by comparing `generator` with what the build of that commit
   reports. A build output may carry only what is derived from the inputs
   that made it: two builds of the same sources stamp the same value
   whatever commit they were made at, so the stamp neither changes every
   build's bytes on every commit nor names a committed state the build did
   not compile, and an edit to any of those sources moves it. `unavailable`
   is a build that could not read its sources (a vendored crate, a release
   tarball). The commit stood here until 2026-11.

   `wire_surface_stability.rs::every_json_surface_names_the_generator_that_produced_it`
   enforces this per surface, including the pattern: a required stamp
   whose shape is unconstrained is discharged by a value that names
   nothing. The forge-AST export is why the check exists — it reached
   `pre-release` carrying an optional `sce_producer_version` holding
   the `sce-build` crate version, which is frozen pre-1.0 and so
   identified nothing, while the status, instance and negative checks
   all stayed green because none of them looks at attribution.

   The sourcemap sidecar deliberately does **not** carry it. The sidecar
   is a committed artifact, so a generator stamp would move whenever any
   generator source moved, and every change to the generator would have
   to regenerate all of them with no byte of output changed; its
   `source_hash` identifies the inputs instead, and whether a sidecar is
   current is judged on its bytes. A consumer needing the emitting
   generator for a sidecar reads it from the manifest of the run that
   produced it, or from a lookup record naming that sidecar. That
   exemption is registered in the same test (`ATTRIBUTION_EXEMPT`, with
   its reason) and checked both ways: the sidecar must not carry the
   field, and this registry must state why.

   The saved state deliberately does **not** carry it either. It is
   written by generated code, which would have to embed the generator's
   stamp, so every committed machine and every shared saved-state fixture
   would change whenever a generator source did. What a saved state must
   identify is what it
   restores into, and its `shape` does that — a digest of the states and
   typed variables it names, which a machine checks before it reads
   anything else, with `revisions` naming the revision of each record
   schema past its first (docs/adr/0044, an optional member added
   additively); the generator that built the machine is the build's to
   record (the `generate` manifest names it). Registered the same way.
   Format 2 of the saved state deliberately does not carry it either, for
   the same reason: the same generated code writes it, and each session
   of its tree carries the `shape` of its own document. Registered with
   its own entry. Format 3 of the saved state deliberately does not carry
   it either: it is format 2's tree written by the same generated code,
   with only the origin of its events changed, and every shared fixture
   would again change whenever a generator source did. Registered with
   its own entry.
   Format 4 of the saved state deliberately does not carry it either: it is
   format 3's tree written by the same generated code, with only each
   host-run invocation's start number and each session's count of them
   added, and every shared fixture would again change whenever a
   generator source did. Registered with its own entry.
   Format 5 of the saved state deliberately does not carry it either: it is
   format 4's tree written by the same generated code, with only the root's
   incarnation added, and every shared fixture would again change whenever
   a generator source did. Registered with its own entry.

   The authoring profile deliberately does **not** carry it. It is written
   by the specification's owner and never emitted by SCE, so there is no
   run to stamp, and a generator stamp the owner never chose would sit in a file
   whose bytes are what an acceptance record pins — every regeneration
   would change the digest that names the profile. What identifies a
   profile is its own sha256, which the manifest's `profile` and the
   acceptance record both carry. Registered the same way.

   The scenario set deliberately does **not** carry it. It is written by
   the specification's owner, or proposed by an AI client for the owner to
   confirm, and never emitted by SCE, so there is no run to stamp, and a
   generator stamp nobody chose would sit in a file whose bytes an acceptance can
   pin. What identifies a scenario set is its own sha256, and the
   specification it quotes is named by `specification.doc_id` and `rev`.
   Registered the same way.

   The observation trace deliberately does **not** carry it either. It is
   written by an engine driver, a program separate from SCE, and never
   emitted by SCE itself, so there is no SCE run to stamp; the producer a
   consumer needs to know is the driver, which the trace names in
   `engine`. What ties a trace to what it was taken against is the digest
   of the scenario set in `scenario_set.sha256`. Registered the same way.

   The transition table deliberately does **not** carry it on its rows. The
   export is diffed across generator changes, so a stamp on every line would
   change every line of it. The stamp rides on the one `header` record, which
   `--header` adds and which is what ties an export to a machine: its
   `source_hash` identifies the inputs, and `generator` the generator that
   wrote the stream. Registered the same way.

   The payload schema deliberately does **not** carry it either. It is a
   constant of committed generated units (`JSON_SCHEMA`), so a generator
   stamp would change every committed tree whenever a generator source
   moved, as it would every sidecar. Its `x-sce-source-hash`, the `source-hash` of the files it is
   written into, names its inputs instead, for the reason the sourcemap
   sidecar's `source_hash` does; `payload-schema` prints the same text when it
   is given the source set `generate` was. Registered the same way.

   The TTCN-3 types manifest deliberately does **not** carry it either. It is
   written beside the types module it describes, as part of an export a
   consumer commits and regenerates expecting no diff, so a generator stamp
   would change it on every generator change with no type changed, which
   `docs/SCE_CODEGEN_DETERMINISM.md` §3 rules out for a written file. It states
   the structure of the module and nothing of the run: the module's own header
   names its inputs (`source-hash`), and a consumer needing the emitting
   generator reads it from the run. Registered the same way.

   The TTCN-3 correspondence witness deliberately does **not** carry it
   either, for the manifest's reason: it is written beside the two modules
   it relates the documents to, as part of the same export, and a generator
   stamp would change it on every generator change with no construct
   changed. It states
   the correspondence and nothing of the run; the modules' headers name their
   inputs. Registered the same way.

   The test log deliberately does **not** carry it either. It is compared
   byte for byte with the log the TTCN-3 side writes of the same run
   (ADR 0091 C3), and a stamp names the producer, which differs between the
   two sides: two runs that agree would write two logs that differ. It
   states the run and nothing of who ran it; the suite and the test case it
   names are what tie it to its documents. Registered the same way.

   The recorded input trace deliberately does **not** carry it either. It is
   written by hand for the corpus or by the downstream lane's recorder, never
   by a run of SCE, so there is no SCE run to stamp; and the native runtime and
   the TTCN-3 side replay the one file, so a stamp of either side would name a
   producer the other is not. The suite and the test case it names tie it to
   its documents. Registered the same way.

   A test run frame deliberately does **not** carry it on every line. One
   process writes a stream, so the stamp rides on its first frame, `hello`,
   as the transition table's rides on its `header`: `generator` is the digest
   of the sources of the SCE runtime that writes the frames, `backend` names
   that runtime, and `suite.source_hash` the documents the suite was
   generated from. A test run request deliberately does **not** carry it: it
   is written by a test manager, a program separate from SCE, so there is no
   SCE run to stamp, and what its reader needs is the protocol it names.
   Each is registered with its own entry.

   The Mesh checkpoint deliberately does **not** carry it either. It is
   written by a host core while it runs, as often as its machine steps, and
   read back by a later build of the same program after a crash: what a
   restore must know is that it reads the format (`format`) and that the saved
   tree fits the machine (the state's own `shape`), and the build of the
   writer is the host's to record. A stamp would also make two checkpoints
   of the same state differ by build. Registered the same way.

   The sim schedule deliberately does **not** carry it either. It is
   compared byte for byte between the hosts of two lanes and between two
   runs of one seed (docs/adr/0178, D3 and D8), and a stamp names the
   producer, which differs between the lanes: two hosts that agree would
   write two schedules that differ. It states the run and nothing of who
   ran it; the deployment and the seed or script it names tie it to its
   documents. Registered the same way.

   The log decoding documents deliberately do **not** carry it either. The
   catalog is a committed file of the runtime and a name table a file of
   every committed generated Rust tree, so a stamp would move each whenever
   a generator source moved though no event and no name did. The catalog
   names its `provider` and `v`, and a name table its machine and the
   `source_hash` of the files it is read with. Registered the same way.

   The forms of the authoring tools (`tools/authoring`) deliberately do
   **not** carry it. The extraction, the conversion, the scope and the
   ledger are each named by their revision, the SHA-256 of their
   canonical text, and kept by that hash; the scope and the ledger are an
   owner's choices, with no run to stamp, and the ledgers of one document
   are a chain of such digests. A stamp would give the same blocks or the
   same choice a second name whenever the tools changed. The extraction
   and the conversion name their extractor and converter, with its
   version, instead. The ledger report and the carry report are printed
   by those tools, which are Python and not built, so they have no digest
   of compiled sources to stamp: the host that runs them pins the tools,
   and each report names what it read by revision. Each is registered
   with its own entry and its own sentence in its row.
3. **Additive growth is compatible.** Adding a new optional field is
   compatible within the current version and does NOT bump it.
   Consumers MUST ignore unknown fields.
4. **Each status claim is machine-checked.** A drift guard test pins
   the producer-side constant to the schema-file header for every
   surface, so the table above cannot silently go stale:
   - `schema_file_declares_status` in `diagnostic.rs`
   - `ast_export` / `forge_ast_export` schema-header test
   - `sourcemap.rs::tests::schema_file_declares_status`
   - `manifest.rs::tests::schema_file_declares_status`
   - `sourcemap.rs::tests::symbol_lookup_schema_file_declares_status`
   - `authoring_profile.rs::tests::schema_file_declares_status`
   - `scenario_set.rs::tests::schema_file_declares_status`
   - `scenario_judge.rs::tests::schema_file_declares_status`
   - `transition_table.rs::tests::schema_file_declares_status`
   - `diagram/json.rs::tests::schema_file_declares_status`
   - `annotation_overlay.rs::tests::schema_file_declares_status`
   - `payload_schema.rs::tests::schema_file_declares_status`
   - `ttcn3_export/manifest.rs::tests::schema_file_declares_status`
   - `ttcn3_export/witness.rs::tests::schema_file_declares_status`
   - `checkpoint.rs::tests::schema_file_declares_status` (`sce-rust-mesh`)
   - `test/test_log.rs::tests::schema_file_declares_status` (Rust runtime)
     and `TheTestLog.TheSchemaFileDeclaresTheStatusThisRuntimeDoes`
     (C++ runtime, `tests/test_runtime/TestLogTest.cpp`) — one per producer
   - `test/trace.rs::tests::schema_file_declares_status` (Rust runtime, the
     trace's reader)
   - `saved_state.rs::tests::schema_file_declares_status` (Rust runtime)
     and `StaticDatamodelTest.theSavedStateSchemaFileDeclaresTheStatusThisRuntimeDoes`
     (Kotlin) — one per producer, each reading every format's header
   - `the_schema_file_declares_the_status_this_host_does` (the C11
     simulation host, in `backends/c/tests/integration/
     test_a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.c`,
     and the Rust one, in `backends/rust/world/tests/
     a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.rs`) —
     one per producer
   - `test_the_schema_is_a_schema_and_says_its_status_as_the_code_does`
     (the authoring extraction),
     `test_what_the_code_writes_the_schema_accepts_and_the_other_way_round`
     (the authoring conversion), `test_each_is_a_schema_and_says_its_status_as_the_code_does`
     (the scope and the ledger) and
     `test_each_report_schema_is_a_schema_and_says_its_status_as_its_producer_does`
     (the ledger report and the carry report), each in `tools/authoring/tests/`
     and run by the authoring tools' own suite
   - `sce-repository-tests/tests/wire_surface_stability.rs` (cross-surface: every
     surface declares a valid status, this registry lists every
     surface, and — walking the other way — every schema checked into
     `schemas/`, `apis/` or `tools/authoring/schema/` is a declared
     surface or a schema named below as no surface, so a schema cannot
     land on disk and stay unregistered)
5. **Each shape claim is checked against real instances.** A schema
   nothing is validated against is a document, not a contract: the
   drift guards in item 4 compare a constant to a header and never put
   a produced artifact through the schema. For every JSON surface a
   test runs emitted artifacts through a draft-07 validator, and a
   negative case pins that the validator rejects — a positive sweep
   alone proves only that everything is accepted. The table lives in
   `wire_surface_stability.rs::INSTANCE_VALIDATION`, which fails if a
   surface has no row, if a named test no longer exists, or if this
   list stops naming it:
   - Diagnostics — `every_golden_record_validates_against_the_wire_schema`
     (the golden table, which `every_code_has_a_golden` proves reaches
     every `DiagnosticCode` but the formal judges' and the mesh's),
     `every_formal_record_is_as_the_contract_asks` and
     `every_mesh_record_is_as_the_contract_asks` (the table beside the
     error of each of the two, which reaches each of its codes) and
     `every_cli_diagnostic_in_the_fixture_corpus_validates_against_the_schema`
     (the CLI's own stderr, over the fixture corpus in every backend).
     The two record sets are disjoint: goldens are hand-authored
     instances, the corpus produces different ones.
   - Forge AST — `round_trip_every_kind`
   - Sourcemap sidecar — `committed_sourcemaps_validate_against_the_wire_schema`
     (every committed sidecar; paired with the regeneration gate in the
     same file, this also covers what the generator emits today)
   - Stdout manifest — `generate_manifest_instance_validates_against_schema`,
     `check_manifest_validates_against_the_wire_schema` and
     `orchestrate_manifest_names_exactly_the_files_it_wrote` (which also
     pins the record against a walk of the directory it describes)
   - Symbol lookup — `both_lookup_directions_validate_against_the_wire_schema`
   - Saved state — `every_shared_saved_state_fixture_is_a_saved_state`
     (the shared fixtures, which every backend's static suite saves byte
     for byte and restores from) for format 5, for format 4 the texts
     of `saved/format4/`, and for format 1 the texts of `saved/format1/`; `a_tree_of_sessions_is_a_format_2_saved_state`
     (a tree written by hand, a child and a grandchild with every member
     format 2 adds) for format 2, whose reading fixtures in `saved/format2/`
     the same sweep validates; `a_tree_of_sessions_is_a_format_3_saved_state`
     (that tree with every kind of origin and sender format 3 writes) for
     format 3, whose reading fixtures in `saved/format3/` the same sweep
     validates, and
     `each_format_3_reading_fixture_is_read_as_the_format_4_reading_of_its_name`
     (each one's format-4 reading, derived from the reading of
     docs/adr/0107, D4); `a_tree_of_sessions_is_a_format_4_saved_state`
     (that tree with a running host-run invocation and a session's count of
     starts) and
     `each_format_4_reading_fixture_is_read_as_the_shared_instance_with_no_incarnation`
     (each format-4 reading fixture's format-5 text, the shared text of its
     name with no incarnation, docs/adr/0150, D6) for format 4;
     `a_tree_of_sessions_is_a_format_5_saved_state` (that tree with its
     root's incarnation, and without one, as a root of an earlier format is
     written again) beside the sweep,
     `every_format_5_instance_is_written_in_the_one_text_form` (the order
     of members, the spelling and the start of each running invocation, and
     the incarnation right after the root's id, which the schema cannot say)
     and `each_format_2_reading_fixture_is_read_as_the_table_of_section_7_says`
     (each reading fixture's format-5 text, derived from the table)
   - Kind catalog — `the_catalog_validates_against_the_wire_schema`
     (the whole catalog as the producer builds it; every embedded
     example is separately put through `check --lint` and `pseudo` by
     `sce-build/tests/every_kind_example_is_accepted.rs`)
   - Authoring profile — `every_profile_the_product_reads_validates_against_the_wire_schema`
     (every profile shape the reader takes; it is written by an owner, so
     there is no producer to sweep, and the reader is what is held to the
     schema)
   - Scenario set — `every_set_the_product_reads_validates_against_the_wire_schema`
     (the four sets shipped as fixtures, each also read, quoted word for
     word against its specification and counted; written by an owner or
     an AI client, so the reader is what is held to the schema)
   - Observation trace — `every_trace_the_product_reads_validates_against_the_wire_schema`
     (the trace of a correct retry machine, written by hand before any
     driver existed, judged `pass` on all six scenarios of its set; a driver
     is a separate program, so the reader is what is held to the schema)
   - Transition table — `every_stream_the_product_writes_validates_against_the_wire_schema`
     (every line the producer writes for a document reaching all ten kinds of
     row, with and without the header; a sibling test requires the document to
     reach every kind the schema names, so the sweep cannot narrow unseen).
     `transition_table_closure.rs::the_header_and_the_transitions_agree_with_what_generate_wrote`
     holds the export to two witnesses `generate` wrote for the same document:
     the `source_hash` of the sourcemap, and its transition symbols
   - Print diagram — `every_document_the_product_writes_validates_against_the_wire_schema`
     (the document of a statechart whose figures reach every role a box has,
     a brief arrow, a box describing a targetless transition and a history's
     default, and of the test profile's main test component; the sweep
     asserts it reaches every role the schema names) and
     `the_json_form_holds_the_figures_the_svg_form_draws` (the document
     `diagram --format json` wrote, validated, and compared with the SVG
     set the same command wrote of the same documents: the same pages, and
     in each the same boxes, arrows and rows under the same keys at the same
     coordinates)
   - Annotation overlay — `every_overlay_the_product_writes_validates_against_the_wire_schema`
     (the overlay of a statechart with a state, a transition and an invoke
     on one state, actions in a transition, in entry content and in a
     history's default, a `<data>` of a state and of the document, and a
     top-level `<script>`; the sweep asserts it reaches every kind of `key`
     a node is and every kind of element a node sits in)
   - Source hash — `every_line_source_hash_prints_validates_against_the_wire_schema`
     (a line of a document that reads a file beside it, a standard document
     and a fragment through an include path; of two documents together; of a
     standard document alone, which names no file; and of a directory under a
     deployment and a platform class, so every kind of member is on a line).
     `the_source_hash_command_prints_what_generation_writes.rs` holds the
     printed hash to the header and the sourcemap `generate` wrote for the
     same document, before and after an edit to each file of the closure
   - Payload schema — `every_schema_the_product_writes_validates_against_the_wire_schema`
     (the schema of every event-schema fixture of the conformance tree, each
     also compiled as 2020-12, which validates it against the official
     meta-schema, by the `jsonschema` crate with its 2020-12 draft on).
     `a_fixture_schema_holds_the_values_its_type_holds_and_no_other` puts the
     largest and smallest value of each, written by the Rust runtime's writer,
     through the JSON Schema and through the GBNF grammar read by a recognizer
     the test holds, and one value past each bound, which the grammar refuses
     and the JSON Schema refuses too save a text past its bound in bytes within
     its bound in characters
   - TTCN-3 types manifest — `every_manifest_the_export_writes_validates_against_the_wire_schema`
     (the manifest of every suite the profile's fixtures and the kind examples
     hold, each also read back into the definitions the types module states,
     name for name). Its negative half,
     `the_wire_schema_rejects_what_the_export_does_not_write`, changes one
     member of a manifest the export wrote at a time
   - TTCN-3 correspondence witness — `every_witness_the_export_writes_validates_against_the_wire_schema`
     (the witness of every suite the profile's fixtures and the kind examples
     hold; `every_definition_and_statement_has_one_place_in_the_witness`
     counts its places against the model and its definitions against the
     modules' own). Its negative half,
     `the_witness_schema_rejects_what_the_export_does_not_write`, changes one
     member of a witness the export wrote at a time
   - Test log — `every_log_the_runtime_writes_validates_against_the_wire_schema`
     (the log the Rust runtime writes of a run that reaches every kind of
     record the schema names, which the test reads from the schema, and of a
     run its guard ends in `error`). Its negative half,
     `the_test_log_schema_rejects_what_the_runtime_does_not_write`, changes
     one member of a log the runtime wrote at a time: an instant, an integer
     of a value or a duration as a number, an absent field as `null`, a
     message without its type, a kind the log does not have, a verdict in the
     document's spelling
   - Recorded input trace — `every_trace_the_reader_reads_validates_against_the_wire_schema`
     (every committed trace of the runtime's suite, which the reader reads and
     writes back as its own bytes, and a trace whose values take every form
     of the canonical form). Its negative half,
     `the_trace_schema_rejects_what_the_reader_does_not_accept`, changes one
     member of a trace the reader first reads at a time, and the schema and
     the reader both refuse each: an instant as a number, with a leading zero
     or before the test case, a member the shape does not have, an input of
     no port; a value as a number, a value that is no record and an absent
     field as `null` are refused by the schema by their form
   - Test run frame and test run request — `every_frame_of_the_exchanges_validates_against_the_wire_schema`
     and `every_request_of_the_exchanges_validates_against_the_wire_schema`
     (every line of the exchanges written by hand under
     `sce-build/tests/fixtures/test_run_exchanges/`, but for those an exchange
     says the schema refuses; the sweep asserts they reach every kind of frame,
     outcome, class of failure, reason of a refusal and request the schemas
     name). The frames of a suite's program are held to the closed form of the
     schema as well, which the test derives from the open one that is
     published. The contract comes before its first writer: each runtime that
     lands the protocol is held to the same exchanges.
     `no_exchange_concludes_more_than_its_stream_says` holds what each exchange
     says a manager concludes to the rule of a reader,
     `a_sent_message_is_followed_by_what_became_of_it` each output that crossed
     and each message that was not taken to the record of its sending directly
     before it, and
     `a_verdicts_frames_are_the_test_log_and_the_trace_of_the_corpus` the
     records and the crossings of a run to the log and the record the corpus
     holds. The negative halves,
     `the_frame_schema_rejects_what_no_executable_writes` and
     `the_request_schema_rejects_what_no_executable_takes`, change one member
     of a line of an exchange at a time. That the frames say what the suite's
     documents say is held apart, by
     `sce-build/tests/a_test_run_exchange_says_what_its_suites_documents_say.rs`
   - Simulation schedule — `every_schedule_the_kit_holds_validates_against_the_wire_schema`
     (every schedule the hosts' conformance kit holds, the ones a run must
     write and the scripts it replays; that a host writes them byte for byte
     is the host's own test's to say). Its negative half,
     `the_schedule_schema_rejects_what_no_host_writes`, changes one member of
     a schedule of the kit at a time: no end, another version, a short seed,
     pct with no depth, a `Begin` that decides, a refusal with no reason or
     with one the promise has not, an `Enter` of no input, a machine step of
     the door's module, a choice among no alternative, an end at a bound with
     no limit and a refusal of a script that says not why
   - Log decoding documents — `the_log_catalog_and_a_name_table_validate_against_the_wire_schema`
     (the catalog the runtime's declarations write, which its own test holds
     the committed file to, and the name table of a machine of the
     repository). Its negative half,
     `the_log_decoding_schema_rejects_what_no_writer_writes`, changes one
     member of either at a time: a catalog with no provider, an event of no
     number or numbered 0, a value of a kind the catalog has not and another
     version; a name table with no states, a state of no name and no format
   - The authoring tools' forms and reports, each by a test of the
     authoring tools' own suite (Python, `tools/authoring/tests/`; the
     table names the file, and the check reads a `def` there): the
     extraction by `test_what_the_code_writes_the_schema_accepts`, the
     conversion by
     `test_what_the_code_writes_the_schema_accepts_and_the_other_way_round`,
     the scope and the ledger by `test_what_the_code_writes_the_schemas_accept`,
     the ledger also by `test_every_good_ledger_is_read_and_the_schema_takes_it`
     (the cases its two readers share), and the ledger report and the carry
     report by `test_every_report_the_tools_write_validates_against_its_schema`
     (a complete and an incomplete count, and a carry with a changed, a
     fresh and a gone paragraph)

   The negative half is enforced separately, by
   `wire_surface_stability.rs::NEGATIVE_VALIDATION` and
   `every_json_surface_has_a_negative_validation_test`. Listing only the
   positives left the requirement unenforced, and the symbol-lookup
   surface reached `pre-release` with no negative case at all while its
   row above looked complete. Each of these starts from a record it
   first asserts is valid and changes exactly one thing, so the refusal
   is pinned to that change:
   - Diagnostics — `diagnostic_schema_rejects_a_missing_required_field`
   - Forge AST — `ast_schema_rejects_an_envelope_missing_a_required_field`
     and `ast_schema_rejects_a_generator_that_names_no_sources` (which
     pins each way the stamp can fail: absent, present-but-naming-
     nothing — the crate version this surface used to emit — and a
     commit, which it held next)
   - Sourcemap sidecar — `sourcemap_schema_rejects_a_missing_required_field`
   - Stdout manifest — `schema_rejects_a_missing_required_field`
   - Symbol lookup — `lookup_schema_rejects_a_record_without_the_generator_stamp`
   - Saved state — `the_schema_refuses_what_no_backend_writes` (format 1),
     `the_format_2_schema_refuses_what_no_backend_writes` (twenty-two
     changes to the tree it first shows valid, down to a grandchild),
     `the_format_3_schema_refuses_what_no_backend_writes` (twenty-five
     changes to the format-3 tree it first shows valid: format 2's members
     kept, half a pair, a sender beside no origin, a session's own send at
     another address, an internal send that carries an origin; and three a
     backend writes that it must keep admitting, a sender beside any pair)
     and `the_format_4_schema_refuses_what_no_backend_writes` (ten changes
     to the format-4 tree it first shows valid: format 3 stated, a host-run
     invocation with no start or with one counted from 0 or written as a
     number, a session at any depth with no count, and a count that is no
     count of starts) and `the_format_5_schema_refuses_what_no_backend_writes`
     (six changes to the format-5 tree it first shows valid: format 4 stated,
     an incarnation in uppercase digits, of 15 bytes or written as a number,
     and a child or a grandchild that holds one)
   - Kind catalog — `the_catalog_schema_rejects_a_kind_the_product_does_not_have`
   - Authoring profile — `the_profile_schema_rejects_a_setting_the_product_does_not_know`
   - Scenario set — `the_wire_schema_rejects_what_the_reader_does_not_accept`
     (twenty changes to a set it first shows valid, each of which the
     reader must also refuse or find a problem with)
   - Observation trace — the same name in `scenario_judge.rs`
     (fifteen changes to a trace it first shows valid; the reader refuses
     the file, or the judge reports a problem with it)
   - Transition table — `the_wire_schema_rejects_what_the_producer_does_not_write`
     (eleven changes to a row or header it first shows valid: a transition row
     without its `index` or `targets`, a state row carrying an `index`, a kind
     the product does not have, a row without its `node_path`, a `presence` of
     no term, of an empty term or naming what is no feature name, and a header
     whose `generator` names no generator, whose `source_hash` is no sha256, or
     which lacks its `machine`)
   - Print diagram — the same name in `sce-build/crates/diagram/src/diagram/json.rs`
     (nineteen changes to a document it first shows valid: a `generator`
     that names no generator, another version, a page the diagram does not
     have, no figure, a box without its key, keyed as an invoke or of a role
     the diagram does not have, a frame without its header, a folded box
     that opens no figure, a state box drawn in another figure, a figure
     named by a number, an arrow's transition keyed as a state or without
     its target, an arrow end named by an id or keyed as a transition, an
     arrow of one point, a point of three numbers, a row without its key or
     keyed as a history)
   - Annotation overlay — the same name in `sce-build/crates/emit/src/annotation_overlay.rs`
     (ten changes to an overlay it first shows valid: a `generator` that
     names no generator, the version before invokes had keys of their own,
     an invoke keyed as its state's transition, a state without its key or
     also placed within an element, an action keyed as the element it sits
     in, a key naming a state and a history at once, a history's default at
     another position, a node of a type the walk does not yield, a
     dependency of a relation the report does not have)
   - Source hash — `the_source_hash_schema_rejects_what_the_command_does_not_print`
     (twelve changes to a line of a document and a line of a directory it
     first shows valid: a `generator` that names no generator, a
     `source_hash` that is no sha256 or is in upper case, another version, a
     form the command does not have, a member without its digest or with one
     that is no sha256, a closure of no member, a line without its `files`, a
     member the line does not have, a set form whose source line is not `./`
     and a line of documents whose source line is)
   - Payload schema — the same name in
     `sce-build/tests/a_payload_schema_holds_what_its_type_holds.rs`
     (nine changes to the schema of the decision's example it first shows
     valid: no `$id`, an id that is no schema's, another dialect, a record that
     admits an undeclared key, a text without its bound in bytes, a keyword
     outside the subset, an integer with no ends, a source hash that is no
     sha256, a reference outside `$defs`)
   - Simulation schedule — `the_schedule_schema_rejects_what_no_host_writes`
     (twelve changes to a schedule of the kit it first shows valid)
   - Authoring extraction —
     `test_a_recognised_block_must_say_how_sure_it_is_and_a_text_block_must_not`
   - Authoring conversion —
     `test_the_extraction_it_is_of_is_named_by_a_revision_and_not_by_anything_else`
   - Scope —
     `test_a_scope_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take`
   - Ledger —
     `test_a_ledger_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take`
   - Ledger report — `test_the_ledger_report_schema_rejects_what_the_check_does_not_write`
     (eleven changes to an incomplete count it first shows valid)
   - Carry report — `test_the_carry_report_schema_rejects_what_the_carry_does_not_write`
     (nine changes to a carry it first shows valid)

   The authoring grammar is in neither table because it is not validated
   by a test: `forge::xsd_validator` validates input documents against
   `sce-forge.xsd` on the production path, before codegen, which is the
   stronger property where it holds.

   Six schemas in `tools/authoring/schema/` are no surface and are in
   neither table: `interface-model.v1.schema.json`,
   `conventions.v1.schema.json` and `examples.v1.schema.json` (a
   pack's inputs), `binding.v1.schema.json` (written beside a
   specification), `decisions.v1.schema.json` (the owner's record of
   answers) and `requirement-lineage.v1.schema.json` (kept beside a
   requirement manifest). Each is an input the authoring tools read, and
   none declares a status. The reverse walk takes them from
   `wire_surface_stability.rs::NOT_SURFACES`, each with its reason, and
   `a_schema_that_is_no_surface_declares_no_status_and_is_named_in_the_registry`
   holds each to declaring no status and to being named here. Making one a
   surface is its own decision: a status, a row and its tests, in one
   commit.

   Stated as the producer states it, because this paragraph used to
   claim **every input document** and that is a promise the code does
   not make. `validate_or_skip` spells the guarantee as *"if a schema is
   available, validation runs"*, not *"every invocation validates"*, and
   it has two non-validating outcomes it returns rather than swallows:
   `NotValidated(SchemaNotFound)` when `schemas/` is absent — a
   downstream crate vendoring `sce-build` without it must still build —
   and `NotValidated(FeatureDisabled)` on a build without the `xsd`
   feature, which is how a `wasm32` target avoids reporting the same
   success as a validated one. `warn_if_not_validated` is what makes
   either case audible.

   The distinction is not pedantry here: it is the same axis the C++
   Interpreter sits on. That engine has no XSD stage at all, so an
   unconditional reading of this paragraph would suggest the two engines
   accept the same documents when they do not.

## Spec-bearing surfaces

### What registration means

Registering one of these says two things and no more: **it exists**, and
**this is what it holds**. It does not move the format into SCE, does
not make SCE its producer, and does not add a stability promise. The
distinction is load-bearing for the mnemosyne rows: that format belongs
to an external tool, SCE has no code dependency on it, and each store is
reached only through the `mnemosyne.toml` that declares it. Editing a
store's shape from this side would be SCE appropriating a format it does
not own — the `Format owner` column exists so a reader cannot make that
mistake from the table alone.

For the same reason a spec-bearing row's `Status source` cell reads
`none`. There is no producer-side constant to pin a header to, so what
stands in for it is the declaration path: which config file names this
artifact, and which hash pins it where one does. Those are what the
second derivation below walks.

### How the population is derived

`sce-repository-tests/tests/spec_surface_registration.rs` answers *is there a
surface in the tree this table does not name* with two independent
derivations that must agree:

1. **Shape walk** over `git ls-files` — the tree's own answer, not a
   list in the test. Four rules select candidates, and each is asserted
   non-vacuous, so a rule that stops matching is a failure rather than a
   quiet narrowing.
2. **Config walk** over every tracked `mnemosyne.toml` — each artifact
   path a workspace declares (`[atomic].sidecar_path`,
   `[verifies_catalog].path`, `[workspace.spec_source].epub_path`) must
   be both derived by the shape walk and named here. This is what keeps
   rule 1 from certifying itself: if a workspace ever moves its store out
   of a `.atomic/` directory, the shape rule silently stops seeing it and
   this walk fails.

The gate prints how many surfaces it checked and asserts a floor, so a
walk that finds nothing fails instead of passing vacuously. It also
refuses an exclusion that swallows more than it leaves, and carries a
case that **fabricates** an unregistered surface and asserts the refusal
fires — a guard whose failure path is never exercised is a guard nobody
has seen spec.

### The one exclusion, and what it costs

A candidate under a `fixtures/` **directory** is a test input, not a
surface: it is one member of a corpus some test owns, where a surface
names a population. The discriminator is the directory segment, not the
filename — `tests/w3c/conformance/fixtures.json` is a registry and is
registered above, while
`sce-build/tests/fixtures/requirement_closure/*.manifest.json` is an
input to one test and is not.

What that costs, stated rather than hidden: a genuine surface parked
under a `fixtures/` directory would be excluded and nothing would notice.
The mitigation is the ratio assertion above rather than a promise, and
the right repair if it ever happens is to move the surface, not to widen
the rule.

### Adding one

Add the row to the table above — do **not** start a second table or a
second document. The registry says of itself that it is the single one,
and a parallel register is precisely the defect the gate exists to
prevent. If the artifact's shape is not one the four rules select, add
the rule as well, so the next artifact of that shape is caught rather
than remembered.

## Flipping a surface to `stable`

Wire surfaces only — `registered` is not a rung on this ladder, and a
spec-bearing surface reaches `pre-release` only by SCE taking ownership
of its format and its producer, which is a different decision from
deciding a shape has settled.

The flip is a deliberate editorial act, not an automated threshold. A
maintainer decides a surface has settled — e.g. an external consumer has
committed to the format, or it has been churn-free long enough — and
lands a **single commit** that updates all three of:

1. the producer-side status constant,
2. the schema-file `x-sce-schema-status` header, and
3. this registry's status column for that surface.

Once `stable`, the surface's own evolution rules apply strictly: a
non-additive change requires a new versioned schema (`v2`) coexisting
with the prior version for at least one minor-release cycle. See each
surface's shape-governance doc for the exact rule.

## Announcing changes

- Every surface a consumer reads without a second invocation stamps the
  digest of its producer's sources in-band (policy item 2), so an issue
  report can name the exact generator that produced the payload it
  quotes — including the failure path, where there is no manifest to
  correlate against.
- Surface changes are tracked in git history against the schema file
  and this registry. There is no separate changelog feed while
  `pre-release`; the commit-pin discipline in policy items 1-2 is the
  contract.
- A spec-bearing surface announces nothing to an external consumer,
  because it has none: it changes when the document or the test tree it
  mirrors changes, and its regeneration tool and its gate — both named
  in its `Shape governance` cell — are what hold it to that source. The
  announcement a reader of this registry needs is the row itself.
