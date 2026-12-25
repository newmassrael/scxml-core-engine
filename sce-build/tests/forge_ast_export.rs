// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Forge AST export drift guard.
//
// The wire contract for `apis/forge-ast.v1.schema.json` is single-sourced
// in three places: (1) the Rust `ParsedForge` type tree in
// `sce-build/src/forge/model.rs`, (2) the `ForgeAstEnvelope` wrapper in
// `sce-build/src/forge/ast_export.rs`, and (3) the JSON Schema file at
// `apis/forge-ast.v1.schema.json`. This test enforces the invariants that
// keep the three in sync:
//
//   - kind enum sync:        `ForgeKind::ALL_ATTR_NAMES`
//                            == schema's `definitions.ForgeDocument.properties.kind.enum`
//                            == schema's `definitions.ForgeDocument.oneOf[*].properties.kind.const`
//   - envelope shape frozen: schema's top-level `required` is exactly
//                            {v, generator, ast} and `additionalProperties: false`
//   - emitted envelope:      Every fixture under `tests/forge/resources/`
//                            emits an envelope whose top-level keys are a
//                            subset of the schema's, and whose `ast.document.kind`
//                            sits in the closed enum.
//   - closed world:          Every document of the corpus exports only fields
//                            its schema declares, and each type schema written
//                            by hand names exactly the shapes its serializer
//                            writes. (`schema_drift` in `ast_export.rs` holds
//                            the file to what the types generate; these hold
//                            what is serialized to the file.)
//
// The point is to fail loudly the next time a developer renames a
// `ForgeKind` variant, drops the `generator` stamp, or adds a new
// kind without updating the schema — not to perform exhaustive JSON
// Schema validation (which would pull in `jsonschema` for marginal
// coverage given how few constraints the schema actually carries
// beyond `additionalProperties: true` at inner-shape level).

use sce_build::forge::ast_export::{
    write_envelope, ForgeAstEnvelope, FORGE_AST_SCHEMA_STATUS, FORGE_AST_WIRE_VERSION,
};
// FORGE_AST_SCHEMA_STATUS is intentionally *not* a wire field — it is
// the in-process mirror of the schema file's `x-sce-schema-status`
// header. The `envelope_constants_match_schema_header` test asserts
// the two stay in lockstep when the const flips pre-release → stable.
use sce_build::forge::model::ForgeKind;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::value_type::{
    Bound, DecimalType, MemberSort, TypeOf, ValueType, WrittenType,
};
use sce_build::{DocumentLabel, GENERATOR_SOURCE_DIGEST};

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build's parent is the repo root")
        .to_path_buf()
}

fn load_schema() -> Value {
    let path = repo_root().join("apis/forge-ast.v1.schema.json");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn fixture(name: &str) -> PathBuf {
    repo_root().join("tests/forge/resources").join(name)
}

/// Parse a fixture into the AST-export `ParsedForge` envelope shape.
/// Routes statechart fixtures through the SCXML parser+analyzer (the
/// production AST-export path used by `cmd_generate` / `emit_orchestrate_
/// asts`) and every other fixture through the forge `parse_forge_with_
/// imports` path. The two arms converge on `ParsedForge` via
/// `ast_export::statechart_parsed_forge` so downstream test code (the
/// schema-validation loop, the round-trip checks) does not branch
/// on kind.
fn parse_fixture(path: &PathBuf) -> sce_build::forge::model::ParsedForge {
    let content =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("fixture has a UTF-8 stem");
    let label = DocumentLabel {
        identifier: stem,
        diagnostic_label: stem,
    };
    match parse_forge_with_imports(&content, label) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => {
            // Statechart: run the SCXML pipeline's parse + analyze
            // and wrap the analyzed model in the v1 envelope.
            let mut parser = sce_build::parser::SCXMLParser::new();
            let path_str = path.to_str().expect("UTF-8 fixture path");
            let mut model = parser
                .parse_file(path_str)
                .unwrap_or_else(|e| panic!("scxml parse {}: {e:?}", path.display()));
            sce_build::analyzer::analyze(&mut model, path_str);
            sce_build::forge::ast_export::statechart_parsed_forge(model)
        }
        Err(e) => panic!("parse {}: {e:?}", path.display()),
    }
}

#[test]
fn envelope_constants_match_schema_header() {
    let schema = load_schema();
    assert_eq!(
        schema["x-sce-schema-status"].as_str(),
        Some(FORGE_AST_SCHEMA_STATUS),
        "schema header `x-sce-schema-status` must match \
         `ast_export::FORGE_AST_SCHEMA_STATUS` — pre-release/stable \
         flips must update both in one commit"
    );
    assert_eq!(
        schema["properties"]["v"]["const"].as_u64(),
        Some(FORGE_AST_WIRE_VERSION as u64),
        "schema's `v` const must match `FORGE_AST_WIRE_VERSION`"
    );
}

#[test]
fn envelope_top_level_required_fields_frozen() {
    let schema = load_schema();
    let required: BTreeSet<&str> = schema["required"]
        .as_array()
        .expect("top-level required is an array")
        .iter()
        .map(|v| v.as_str().expect("required entries are strings"))
        .collect();
    let expected: BTreeSet<&str> = ["v", "generator", "ast"].into_iter().collect();
    assert_eq!(
        required, expected,
        "envelope's top-level required keys must remain exactly \
         {{v, generator, ast}} — schema lifecycle status (pre-release / \
         stable) is carried by the schema file's `x-sce-schema-status` \
         header, NOT a wire field, matching the diagnostic schema \
         precedent. `generator` is required because registry policy 1 \
         makes pinning a specific commit the consumer's obligation \
         while this surface is pre-release; it landed as a required \
         field under that same pre-release allowance (§8.1 permits a \
         non-additive change without a version bump), following the \
         diagnostic and symbol-lookup surfaces."
    );
    assert_eq!(
        schema["additionalProperties"].as_bool(),
        Some(false),
        "envelope's `additionalProperties` must remain false so consumers \
         can confidently reject unknown top-level keys"
    );
}

/// Schema's `ast.document.kind` enum lists every kind that appears in
/// `enum ForgeDocument`. Every variant of `ForgeKind::ALL_ATTR_NAMES`
/// carries a matching `ForgeDocument` arm — including `Statechart`,
/// which the AST-export v1 second atomic added so the envelope covers
/// SCE's full IR surface (15 forge kinds + 1 statechart). One filter is
/// applied, and it is a fact of the model rather than a list: a kind the
/// statechart parser reads other than the statechart itself — a
/// `test-component` (docs/SCE_TEST_PROFILE.md §11.5) — is exported through
/// the statechart arm, its profile under `test_component`, and has no arm
/// of its own ([`a_test_component_is_exported_through_the_statechart_arm`]).
/// The test fails loudly if a future kind addition lands in `ForgeKind`
/// without a matching `ForgeDocument` variant.
fn emittable_kind_attr_names() -> Vec<&'static str> {
    ForgeKind::ALL_ATTR_NAMES
        .iter()
        .copied()
        .filter(|name| {
            ForgeKind::from_attr(name)
                .is_some_and(|kind| kind == ForgeKind::Statechart || !kind.reads_as_statechart())
        })
        .collect()
}

/// A `test-component` is a statechart (docs/SCE_TEST_PROFILE.md §11.5): its
/// envelope is the statechart arm's, valid against the same schema, and the
/// profile it declares is under `test_component`.
#[test]
fn a_test_component_is_exported_through_the_statechart_arm() {
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must be valid JSON Schema");
    let parsed = parse_fixture(&fixture("test_component_ast_export_min.scxml"));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    let json: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");
    if let Err(errors) = validator.validate(&json) {
        let collected: Vec<String> = errors
            .map(|e| format!("  - {} at {}", e, e.instance_path))
            .collect();
        panic!(
            "the test component's envelope fails JSON Schema validation:\n{}",
            collected.join("\n")
        );
    }
    let document = &json["ast"]["document"];
    assert_eq!(document["kind"], Value::from("statechart"));
    assert_eq!(
        document["test_component"]["ports"][0]["id"],
        Value::from("sut")
    );
    assert_eq!(
        document["test_component"]["timers"][0]["duration"],
        Value::from("500ms")
    );
    // A statement is an action of its block, carrying what it does.
    let start = &document["states"]["waiting"]["on_entry_blocks"][0][0];
    assert_eq!(start["type"], Value::from("sce_start_timer"));
    assert_eq!(start["test_statement"]["kind"], Value::from("start-timer"));
    assert_eq!(start["test_statement"]["timer"], Value::from("reply"));
}

#[test]
fn schema_kind_discriminator_matches_forge_kind() {
    // Schemars renders the `#[serde(tag = "kind")]` enum as a `oneOf`
    // where each arm pins its `kind` field to a single-element
    // `enum: ["<name>"]` (not `const`, per schemars 0.8 convention).
    // The drift guard collects those values and asserts the *set*
    // matches `ForgeKind::ALL_ATTR_NAMES` minus the statechart
    // sentinel.
    //
    // Set comparison (not ordered): `ForgeKind` and `ForgeDocument`
    // are two distinct enums declared in two separate sites
    // (`ALL_ATTR_NAMES` impl block vs `enum ForgeDocument`). Their
    // declaration orders happen to differ today (e.g.
    // `ForgeKind` lists `procedure` before `validator`; `ForgeDocument`
    // lists `validator` before `procedure`). The order isn't part of
    // the wire contract — only kind *membership* is — so the test
    // asserts membership equality and leaves ordering to the producer.
    //
    // This is the *externally observable* drift check — a consumer's
    // JSON Schema validator reads the discriminator the same way.
    // The schemars-level field-by-field drift (richer but more
    // schemars-internal) is asserted by the lib's own
    // `forge::ast_export::schema_drift::checked_in_schema_matches_generated`
    // unit test.
    let schema = load_schema();
    let one_of = schema["definitions"]["ForgeDocument"]["oneOf"]
        .as_array()
        .expect("ForgeDocument has a `oneOf` array");
    let schema_kinds: BTreeSet<String> = one_of
        .iter()
        .map(|arm| {
            arm["properties"]["kind"]["enum"][0]
                .as_str()
                .expect("each oneOf arm pins `kind` to a single-element enum")
                .to_string()
        })
        .collect();
    let expected: BTreeSet<String> = emittable_kind_attr_names()
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(
        schema_kinds, expected,
        "schema's per-arm `kind` discriminator set must equal \
         `ForgeKind::ALL_ATTR_NAMES` minus the `statechart` sentinel. \
         Adding a new kind:\n  \
         1. add the variant to `enum ForgeKind` (model.rs)\n  \
         2. append to `ALL_ATTR_NAMES`\n  \
         3. add a `ForgeDocument` variant — the schema regenerates from there\n  \
         4. run `UPDATE_EXPECT=1 cargo test -p sce-build schema_drift` \
         and commit the regenerated schema"
    );
}

#[test]
fn round_trip_transform_fixture() {
    let parsed = parse_fixture(&fixture("transform_multi_output.scxml"));
    let envelope = ForgeAstEnvelope::new(GENERATOR_SOURCE_DIGEST, &parsed);
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
    let json: Value = serde_json::from_slice(&buf).expect("emitted JSON parses");

    assert_eq!(json["v"], Value::from(FORGE_AST_WIRE_VERSION));
    assert!(
        json.get("schema_status").is_none(),
        "schema_status MUST NOT appear on the wire — it lives in the \
         schema file header. Diagnostic schema precedent: header only."
    );
    assert_eq!(json["ast"]["document"]["kind"], Value::from("transform"));
    assert_eq!(
        json["ast"]["document"]["name"],
        Value::from("transform_multi_output")
    );
    // `inputs[0].id == "celsius"` — proves nested fields are reachable.
    assert_eq!(
        json["ast"]["document"]["inputs"][0]["id"],
        Value::from("celsius")
    );

    // Borrowed envelope must serialize identically to the writer form.
    let direct = serde_json::to_value(&envelope).expect("serialize envelope value");
    assert_eq!(direct, json, "envelope value form must match writer form");
}

#[test]
fn round_trip_lookup_fixture() {
    let parsed = parse_fixture(&fixture("lookup_gear_position.scxml"));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
    let json: Value = serde_json::from_slice(&buf).expect("emitted JSON parses");

    assert_eq!(json["ast"]["document"]["kind"], Value::from("lookup"));
    assert_eq!(
        json["ast"]["document"]["name"],
        Value::from("lookup_gear_position")
    );
    // `miss_policy.kind` is an internally-tagged enum — proves the
    // tag=value form survives roundtrip.
    assert_eq!(
        json["ast"]["document"]["miss_policy"]["kind"],
        Value::from("default")
    );
    assert_eq!(
        json["ast"]["document"]["miss_policy"]["value"],
        Value::from("NEUTRAL")
    );
}

#[test]
fn emitted_envelope_kind_is_in_schema_discriminator_set() {
    // Cross-cut: parse every kind-bearing fixture available, emit the
    // envelope, and assert `ast.document.kind` is a member of the
    // schema's per-arm `kind` discriminator set. Catches a future
    // kind variant whose parser routes correctly but whose serialised
    // discriminator drifts (e.g. someone renames
    // `"bounded-collection"` to `"bounded_collection"` in serde
    // without touching the schema).
    let schema = load_schema();
    let schema_kinds: BTreeSet<String> = schema["definitions"]["ForgeDocument"]["oneOf"]
        .as_array()
        .expect("ForgeDocument has a `oneOf` array")
        .iter()
        .map(|arm| {
            arm["properties"]["kind"]["enum"][0]
                .as_str()
                .expect("each oneOf arm pins `kind` to a single-element enum")
                .to_string()
        })
        .collect();

    for (name, expected_kind) in [
        ("transform_multi_output.scxml", "transform"),
        ("lookup_gear_position.scxml", "lookup"),
    ] {
        let parsed = parse_fixture(&fixture(name));
        let mut buf = Vec::new();
        write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
        let json: Value = serde_json::from_slice(&buf).expect("parse emitted");
        let emitted_kind = json["ast"]["document"]["kind"]
            .as_str()
            .expect("kind is a string")
            .to_string();
        assert!(
            schema_kinds.contains(&emitted_kind),
            "{name}: emitted kind `{emitted_kind}` not in schema set {schema_kinds:?}"
        );
        assert_eq!(emitted_kind, expected_kind, "{name}: kind mismatch");
    }
}

/// Per-kind round-trip table. One fixture per emittable kind — the
/// drift guard fails loudly if any kind in `ForgeKind::ALL_ATTR_NAMES`
/// (minus the statechart sentinel) lacks coverage here.
///
/// Adding a new kind requires extending this table; the
/// `every_emittable_kind_has_a_fixture` test below asserts the
/// invariant.
///
/// All fixtures are *standalone* — no `<sce:import>` declarations, so
/// the AST emit path runs without needing sibling files on disk.
/// Cross-doc resolution semantics are exercised by other tests; this
/// table is solely for round-tripping the parsed IR through the wire
/// envelope.
const FIXTURE_PER_KIND: &[(&str, &str)] = &[
    ("statechart", "statechart_ast_export_min.scxml"),
    ("transform", "transform_multi_output.scxml"),
    ("lookup", "lookup_gear_position.scxml"),
    ("condition", "condition_range.scxml"),
    ("codec", "codec_simple_frame.scxml"),
    ("procedure", "procedure_linear.scxml"),
    ("validator", "validator_plausibility_only.scxml"),
    ("filter", "filter_debounce.scxml"),
    ("interpolation", "interpolation_1d_linear.scxml"),
    ("timer", "timer_diag_scheduler.scxml"),
    ("observer", "observer_coolant.scxml"),
    ("algorithm", "algorithm_crc16.scxml"),
    ("link", "link_ast_export_min.scxml"),
    ("buffer-pool", "buffer_pool_ast_export_min.scxml"),
    ("worker", "worker_ast_export_min.scxml"),
    ("bounded-collection", "local_sub_table.scxml"),
    // NL→IR Item C1 Path A: Enum kind round-trip coverage.
    // Minimal-shape fixture (2 variants, uint8 underlying) chosen to
    // mirror `*_ast_export_min` siblings — the round-trip envelope is
    // what's under test, not enum-feature richness.
    ("enum", "enum_ast_export_min.scxml"),
    // NL→IR Item C1 Path A: EventSchema kind round-trip
    // coverage. Minimal-shape fixture (one uint8 field, no enum
    // import) chosen to mirror `*_ast_export_min` siblings — the
    // round-trip envelope is under test, not EventSchema-feature
    // richness. The `ast.export.min` event name is generic and
    // non-reserved so the parse-time built-in-event guard accepts.
    ("event-schema", "event_schema_ast_export_min.scxml"),
    // SCE Protocol-Synthesis RFC §synth-5-P: Queue kind. One producer, one
    // consumer, wait-free, bounded — the shape that needs no participants.
    ("queue", "queue_ast_export_min.scxml"),
    // ADR 0057 §2: a feature model with one requires edge.
    ("feature-model", "feature_model_ast_export_min.scxml"),
    // ADR 0062: a broadcast log. One producer, wait-free, a constant
    // retention: the shape that needs no deploy file.
    ("broadcast-log", "broadcast_log_ast_export_min.scxml"),
    // docs/adr/0087, section 3: a text template with a trusted and an
    // untrusted hole and its fence.
    ("text-template", "text_template_ast_export_min.scxml"),
    // docs/adr/0092, section 1.1: a union of a case that holds a record and
    // an empty one.
    ("union", "union_ast_export_min.scxml"),
    // docs/SCE_TEST_PROFILE.md §11: the declaration kinds of the test
    // profile, each in the smallest shape that carries what its model holds.
    ("test-template", "test_template_ast_export_min.scxml"),
    ("test-port-type", "test_port_type_ast_export_min.scxml"),
    (
        "test-configuration",
        "test_configuration_ast_export_min.scxml",
    ),
    ("test-case", "test_case_ast_export_min.scxml"),
    ("test-suite", "test_suite_ast_export_min.scxml"),
    // docs/adr/0115, D15: a properties document with an observer, an
    // assumption and a guarantee in each form, and an exploration with two
    // events from outside.
    ("properties", "properties_ast_export_min.scxml"),
    ("exploration", "exploration_ast_export_min.scxml"),
    // docs/adr/0151, D1: a view with a viewer, a filtered, a public and a
    // view table, a join of each kind, a where, a group of every column and an
    // order.
    ("view", "view_ast_export_min.scxml"),
    // docs/adr/0164, D1: an inductive document of a record member and a union
    // member that recurse through each other, a case of each kind among the
    // union's.
    ("inductive", "inductive_ast_export_min.scxml"),
    // docs/adr/0170, D1: a seam with a world of a handle, a world state and a
    // call, an abstract state, an init with a declared failure and an
    // operation with every element an operation holds.
    ("seam", "seam_ast_export_min.scxml"),
    // docs/adr/0177, D5: a tensor graph of an argument of each form and the
    // extension its rounding mode requires.
    ("tensor-graph", "tensor_graph_ast_export_min.scxml"),
];

#[test]
fn every_emittable_kind_has_a_fixture() {
    let covered: BTreeSet<&str> = FIXTURE_PER_KIND.iter().map(|(k, _)| *k).collect();
    let expected: BTreeSet<&str> = emittable_kind_attr_names().into_iter().collect();
    assert_eq!(
        covered, expected,
        "FIXTURE_PER_KIND must cover every emittable kind exactly once. \
         Missing kinds break the round-trip drift guard; extra kinds \
         signal that a kind was removed from `ForgeKind` without \
         updating this table."
    );
}

#[test]
fn round_trip_every_kind() {
    // Compile the schema once outside the loop — `jsonschema` builds
    // a validation tree from the source `Value` and we share it
    // across every fixture iteration.
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must be valid JSON Schema");

    for (expected_kind, fixture_name) in FIXTURE_PER_KIND {
        let path = fixture(fixture_name);
        assert!(
            path.exists(),
            "fixture {fixture_name} missing for kind {expected_kind} at {}",
            path.display()
        );
        let parsed = parse_fixture(&path);

        // Round-trip: parse → serialize → re-parse JSON → check kind.
        let mut buf = Vec::new();
        write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed)
            .expect("write_envelope succeeds");
        let json: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");

        // Real JSON Schema validation — the strongest sanity check.
        // A consumer running their own validator against our output
        // gets the same verdict, so any failure here is an immediate
        // wire-format regression rather than a latent consumer break.
        if let Err(errors) = validator.validate(&json) {
            let collected: Vec<String> = errors
                .map(|e| format!("  - {} at {}", e, e.instance_path))
                .collect();
            panic!(
                "fixture {fixture_name}: emitted envelope fails JSON Schema validation:\n{}",
                collected.join("\n")
            );
        }

        assert_eq!(
            json["v"],
            Value::from(FORGE_AST_WIRE_VERSION),
            "fixture {fixture_name}: envelope `v` field"
        );
        let actual_kind = json["ast"]["document"]["kind"]
            .as_str()
            .unwrap_or_else(|| panic!("fixture {fixture_name}: missing kind discriminator"));
        assert_eq!(
            actual_kind, *expected_kind,
            "fixture {fixture_name}: kind discriminator mismatch"
        );

        // The `name` field is derived from the file stem by
        // `parse_fixture` via `DocumentLabel.identifier`; assert it
        // round-trips so a regression in `DocumentLabel` plumbing
        // (or a `name` field rename on a kind model) surfaces here.
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("UTF-8 stem");
        assert_eq!(
            json["ast"]["document"]["name"],
            Value::from(stem),
            "fixture {fixture_name}: `name` field must round-trip from DocumentLabel.identifier"
        );
    }
}

#[test]
fn orchestrate_emit_ast_dir_writes_one_envelope_per_forge_doc() {
    // CLI contract: `orchestrate --emit-ast-dir <dir>` emits one
    // `<stem>.ast.json` per `--forge` input that classifies as a
    // forge document. Statechart inputs / `--scxml` paths silent
    // skip. The emitted files validate against the same v1 schema
    // single-doc `generate --emit-ast` uses.
    let bin = std::path::PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"));
    let scratch_root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("orch_emit_ast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch_root);
    let codegen_out = scratch_root.join("codegen");
    let ast_dir = scratch_root.join("ast");
    std::fs::create_dir_all(&codegen_out).expect("create codegen out");

    let transform = fixture("transform_multi_output.scxml");
    let lookup = fixture("lookup_gear_position.scxml");

    let status = std::process::Command::new(&bin)
        .arg("orchestrate")
        .arg("--forge")
        .arg(&transform)
        .arg("--forge")
        .arg(&lookup)
        .arg("--language")
        .arg("rust")
        .arg("--output-dir")
        .arg(&codegen_out)
        .arg("--emit-ast-dir")
        .arg(&ast_dir)
        .status()
        .expect("spawn sce-codegen orchestrate");
    assert!(
        status.success(),
        "orchestrate --emit-ast-dir failed with status {status:?}"
    );

    // Both forge docs emit one AST file each.
    let transform_ast = ast_dir.join("transform_multi_output.ast.json");
    let lookup_ast = ast_dir.join("lookup_gear_position.ast.json");
    assert!(
        transform_ast.exists(),
        "transform AST missing at {}",
        transform_ast.display()
    );
    assert!(
        lookup_ast.exists(),
        "lookup AST missing at {}",
        lookup_ast.display()
    );

    // Validate the emitted envelopes against the schema, matching
    // the round_trip_every_kind test's contract for the single-doc
    // path. Reuses the same validator builder.
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("schema must compile");

    for ast_file in [&transform_ast, &lookup_ast] {
        let content = std::fs::read_to_string(ast_file).expect("read AST file");
        let json: Value = serde_json::from_str(&content).expect("parse emitted AST");
        let validation = validator.validate(&json);
        let collected: Vec<String> = match validation {
            Ok(()) => Vec::new(),
            Err(errors) => errors
                .map(|e| format!("  - {} at {}", e, e.instance_path))
                .collect(),
        };
        assert!(
            collected.is_empty(),
            "orchestrate AST {} failed schema validation:\n{}",
            ast_file.display(),
            collected.join("\n")
        );
    }

    // Cleanup so repeated runs do not accumulate.
    let _ = std::fs::remove_dir_all(&scratch_root);
}

#[test]
fn schema_self_validates() {
    // Sanity: the checked-in schema is itself a valid Draft-07
    // JSON Schema. Catches a malformed schemars output before any
    // fixture validation runs.
    let schema_value = load_schema();
    jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must compile as a valid JSON Schema");
}

/// The stamp names the sources of *this* build, not merely something
/// schema-shaped.
///
/// Schema validation cannot make this assertion: the pattern admits
/// `unavailable` on purpose, so a build whose witness could not be read
/// emits a schema-valid envelope that attributes nothing. This suite
/// runs from inside the repository, so the sources exist to read —
/// `unavailable` here means the witness is broken, not that there was
/// nothing to read. `version_reports_the_generator_digest` makes the
/// same argument for the CLI's `--version`.
#[test]
fn producer_stamps_the_generator_digest() {
    let parsed = parse_fixture(&fixture("transform_multi_output.scxml"));
    let env = ForgeAstEnvelope::new(GENERATOR_SOURCE_DIGEST, &parsed);
    assert_eq!(
        env.generator, GENERATOR_SOURCE_DIGEST,
        "production constructor must stamp the generator's source digest \
         — the same constant the stdout manifest and every diagnostic \
         record carry, so one run's surfaces agree on who produced them"
    );

    let json = serde_json::to_value(&env).expect("serialise");
    let stamp = json
        .get("generator")
        .and_then(|v| v.as_str())
        .expect("wire form must carry `generator` as a string");
    assert_ne!(
        stamp,
        sce_build::generator_witness::DIGEST_UNAVAILABLE,
        "the stamp is the fallback for a build that could not read its \
         sources, while running inside the repository — the witness in \
         build.rs is broken. The schema admits `unavailable` for vendored \
         builds, so nothing downstream would have caught this."
    );
    assert!(
        stamp.len() == 64
            && stamp
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "stamp must be a SHA-256 in lowercase hex; got {stamp:?}"
    );
}

#[test]
fn envelope_trailing_newline_for_git_diff() {
    let parsed = parse_fixture(&fixture("transform_multi_output.scxml"));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
    assert_eq!(
        buf.last().copied(),
        Some(b'\n'),
        "envelope must end with a trailing newline so `git diff` does \
         not flag 'no newline at end of file' on every emit"
    );
}

/// NL→IR Item C1 Path A — the statechart AST arm publishes
/// `typed_inject_events`: the per-event typed-inject seam set a transport
/// switchboard keys off to choose the typed value path
/// (`<Machine>Inject::raise_<event>`) over the schemaless signal path
/// (`Engine::raise_external_by_name`). The set is the same
/// `event_schema_check::select_native_typed_guards` selection codegen emits
/// the seam from — single SSOT, so the published list never disagrees with
/// the methods actually generated — and is a subset of
/// `external_ingress_events`.
#[test]
fn statechart_typed_inject_events_published_for_native_guard() {
    // `statechart_minimal` imports the minimal EventSchema and reads
    // `_event.data.elapsed_ms` in a `job.completed` transition guard that
    // lowers natively, so the seam (and thus this set) covers
    // `job.completed`. The fixture lives under the EventSchema cross-doc
    // fixtures dir (it has a sibling `<sce:import>`), not `forge/resources`.
    let path = repo_root().join("sce-build/tests/fixtures/event_schema/statechart_minimal.scxml");
    let parsed = parse_fixture(&path);
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
    let json: Value = serde_json::from_slice(&buf).expect("emitted JSON parses");

    assert_eq!(json["ast"]["document"]["kind"], Value::from("statechart"));
    assert_eq!(
        json["ast"]["document"]["typed_inject_events"],
        serde_json::json!(["job.completed"]),
        "the native-lowered `job.completed` guard must publish a typed-inject seam"
    );
    // Subset invariant: every typed-inject event is also an external-ingress
    // event — it is, after all, a `<transition event=...>` trigger.
    let ingress: BTreeSet<String> = json["ast"]["document"]["external_ingress_events"]
        .as_array()
        .expect("external_ingress_events is an array")
        .iter()
        .map(|v| {
            v.as_str()
                .expect("ingress event token is a string")
                .to_string()
        })
        .collect();
    assert!(
        ingress.contains("job.completed"),
        "typed_inject_events must be a subset of external_ingress_events; \
         ingress = {ingress:?}"
    );
}

/// Companion to `statechart_typed_inject_events_published_for_native_guard`:
/// a schemaless statechart (no imported EventSchema, so no guard lowers to a
/// native typed payload) publishes NO seam — the `BTreeSet::is_empty`
/// `skip_serializing_if` omits the key entirely rather than emitting `[]`.
/// Pins the §4 boundary: an event matched by no native typed guard has no
/// inject seam and stays on the schemaless signal path.
#[test]
fn statechart_typed_inject_events_absent_when_schemaless() {
    let parsed = parse_fixture(&fixture("statechart_ast_export_min.scxml"));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope");
    let json: Value = serde_json::from_slice(&buf).expect("emitted JSON parses");

    assert_eq!(json["ast"]["document"]["kind"], Value::from("statechart"));
    assert!(
        json["ast"]["document"].get("typed_inject_events").is_none(),
        "a schemaless statechart must omit typed_inject_events \
         (skip_serializing_if = BTreeSet::is_empty), not emit an empty array"
    );
    // The event is still a valid schemaless signal-path ingress target.
    assert_eq!(
        json["ast"]["document"]["external_ingress_events"],
        serde_json::json!(["go"]),
    );
}

/// The schema refuses an envelope that drops a required field.
///
/// `SCE_WIRE_CONTRACTS.md` policy item 5: a positive sweep alone proves
/// only that everything is accepted — a validator that accepted every
/// input would pass [`round_trip_every_kind`] just as happily. Until
/// this case existed the forge-AST surface had no negative at all, so
/// nothing had ever shown its schema refusing anything.
///
/// The control assertion is what gives the refusal meaning: the
/// envelope is proven valid before the single field is removed, so the
/// rejection is pinned to that removal rather than to some unrelated
/// constraint a hand-typed record would have tripped first.
#[test]
fn ast_schema_rejects_an_envelope_missing_a_required_field() {
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must be valid JSON Schema");

    let (_, fixture_name) = FIXTURE_PER_KIND[0];
    let parsed = parse_fixture(&fixture(fixture_name));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    let mut json: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");

    assert!(
        validator.validate(&json).is_ok(),
        "the control envelope must be valid before mutation, otherwise \
         the rejection below proves nothing: {json}",
    );

    json.as_object_mut()
        .expect("envelope is a JSON object")
        .remove("v")
        .expect("control envelope carried the wire version");
    assert!(
        validator.validate(&json).is_err(),
        "schema must reject an envelope with no `v`: {json}",
    );
}

/// The schema refuses an envelope that cannot name its producer.
///
/// Three ways to fail that, and the schema has to catch each. Dropping
/// the key is the obvious one. The second is what this surface
/// actually shipped: a stamp that is present, is a string, and names
/// nothing — it carried `CARGO_PKG_VERSION`, frozen pre-1.0, so every
/// commit emitted the same value. The third is the commit the stamp
/// held next, which names a committed state rather than the sources a
/// build compiled and changes the stamp on every commit. A required key
/// with no shape constraint would still accept either, which is why the
/// pattern is asserted from a rejection rather than trusted from the
/// schema text.
#[test]
fn ast_schema_rejects_a_generator_that_names_no_sources() {
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must be valid JSON Schema");

    let (_, fixture_name) = FIXTURE_PER_KIND[0];
    let parsed = parse_fixture(&fixture(fixture_name));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    let control: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");

    assert!(
        validator.validate(&control).is_ok(),
        "the control envelope must be valid before mutation, otherwise \
         neither rejection below proves anything: {control}",
    );

    let mut dropped = control.clone();
    dropped
        .as_object_mut()
        .expect("envelope is a JSON object")
        .remove("generator")
        .expect("control envelope carried the generator stamp");
    assert!(
        validator.validate(&dropped).is_err(),
        "schema must reject an envelope with no `generator`: {dropped}",
    );

    let mut crate_version = control.clone();
    crate_version
        .as_object_mut()
        .expect("envelope is a JSON object")
        .insert(
            "generator".to_string(),
            Value::from(env!("CARGO_PKG_VERSION")),
        );
    assert!(
        validator.validate(&crate_version).is_err(),
        "schema must reject a `generator` holding the crate version — \
         it is frozen pre-1.0 and identifies nothing on its own, which \
         is exactly what this surface used to emit: {crate_version}",
    );

    let mut commit = control.clone();
    commit
        .as_object_mut()
        .expect("envelope is a JSON object")
        .insert("generator".to_string(), Value::from("619ff5be8834"));
    assert!(
        validator.validate(&commit).is_err(),
        "schema must reject a `generator` holding a short commit — the \
         stamp names the generator's sources, and a commit is not their \
         digest: {commit}",
    );
}

/// The schema closes the envelope: a field it does not declare is a
/// rejection, not a tolerated extra.
///
/// Consumers are told to ignore unknown fields, which is about
/// *forward* compatibility — it does not license this producer to emit
/// undeclared keys. Without this case `additionalProperties: false`
/// would be a line in a file that nothing exercises.
#[test]
fn ast_schema_rejects_an_undeclared_envelope_field() {
    let schema_value = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("checked-in schema must be valid JSON Schema");

    let (_, fixture_name) = FIXTURE_PER_KIND[0];
    let parsed = parse_fixture(&fixture(fixture_name));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    let mut json: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");

    assert!(
        validator.validate(&json).is_ok(),
        "the control envelope must be valid before mutation: {json}",
    );

    json.as_object_mut()
        .expect("envelope is a JSON object")
        .insert("not_a_declared_field".to_string(), Value::from(1));
    assert!(
        validator.validate(&json).is_err(),
        "schema must reject an envelope carrying an undeclared field: {json}",
    );
}

/// A seam's frame reaches the export: each world call's, the init's and each
/// operation's `<sce:modifies>`, as the fields it lists (docs/adr/0170, the
/// amendment that states the frame, item 6), and the schema declares the list
/// on each of the three. Turns red if `SeamCall`, `SeamInit` or
/// `SeamOperation` leaves `modifies` out of what it serialises, or if the
/// schema stops declaring it.
#[test]
fn a_seams_frame_reaches_the_export() {
    let parsed = parse_fixture(&fixture("seam_ast_export_min.scxml"));
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    let json: Value = serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON");
    let seam = object_with(&json, "operations").expect("the seam's model is exported");
    let listed = |value: &Value| -> Vec<String> {
        value["modifies"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|named| named["field"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(listed(&seam["world"]["calls"][0]), ["held"], "{seam}");
    assert_eq!(listed(&seam["init"]), ["world.held"], "{seam}");
    assert_eq!(listed(&seam["operations"][0]), ["world.held"], "{seam}");
    let schema = load_schema();
    for definition in ["SeamCall", "SeamInit", "SeamOperation"] {
        assert_eq!(
            schema["definitions"][definition]["properties"]["modifies"]["items"]["$ref"],
            "#/definitions/SeamModifies",
            "{definition}"
        );
    }
}

/// The first object of `value`, depth first, that holds `key`.
fn object_with<'v>(value: &'v Value, key: &str) -> Option<&'v Value> {
    match value {
        Value::Object(map) if map.contains_key(key) => Some(value),
        Value::Object(map) => map.values().find_map(|inner| object_with(inner, key)),
        Value::Array(items) => items.iter().find_map(|inner| object_with(inner, key)),
        _ => None,
    }
}

/// The schema `schema` stands for, its `$ref`s followed.
fn resolve<'s>(root: &'s Value, mut schema: &'s Value) -> &'s Value {
    while let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let pointer = reference
            .strip_prefix('#')
            .unwrap_or_else(|| panic!("a reference outside the schema: {reference}"));
        schema = root
            .pointer(pointer)
            .unwrap_or_else(|| panic!("a reference to nothing: {reference}"));
    }
    schema
}

/// Whether a `type` keyword admits `instance`.
fn admits_type(ty: &Value, instance: &Value) -> bool {
    let admits = |name: &str| match name {
        "null" => instance.is_null(),
        "boolean" => instance.is_boolean(),
        "object" => instance.is_object(),
        "array" => instance.is_array(),
        "string" => instance.is_string(),
        "number" => instance.is_number(),
        "integer" => instance.is_i64() || instance.is_u64(),
        _ => true,
    };
    match ty {
        Value::String(name) => admits(name),
        Value::Array(names) => names.iter().filter_map(Value::as_str).any(admits),
        _ => true,
    }
}

/// Whether `instance` has the shape of `schema`: a type it admits, the keys it
/// requires, and the value each pinned key (a `const`, an `enum`) is pinned
/// to. Enough to tell the arm of a tagged or keyed union an instance is, which
/// is all the closed-world walk asks; whether the instance is valid is the
/// validator's question.
fn shaped<'s>(root: &'s Value, schema: &'s Value, instance: &Value) -> bool {
    let schema = resolve(root, schema);
    if let Some(admitted) = schema.as_bool() {
        return admitted;
    }
    if schema
        .get("type")
        .is_some_and(|ty| !admits_type(ty, instance))
    {
        return false;
    }
    if schema.get("const").is_some_and(|pinned| pinned != instance) {
        return false;
    }
    if schema
        .get("enum")
        .and_then(Value::as_array)
        .is_some_and(|choices| !choices.contains(instance))
    {
        return false;
    }
    if let Value::Object(fields) = instance {
        if schema
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|keys| {
                keys.iter()
                    .filter_map(Value::as_str)
                    .any(|key| !fields.contains_key(key))
            })
        {
            return false;
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, property) in properties {
                let Some(value) = fields.get(key) else {
                    continue;
                };
                let property = resolve(root, property);
                if property.get("const").is_some_and(|pinned| pinned != value) {
                    return false;
                }
                if property
                    .get("enum")
                    .and_then(Value::as_array)
                    .is_some_and(|choices| !choices.contains(value))
                {
                    return false;
                }
            }
        }
    }
    if schema
        .get("allOf")
        .and_then(Value::as_array)
        .is_some_and(|members| !members.iter().all(|member| shaped(root, member, instance)))
    {
        return false;
    }
    for combinator in ["oneOf", "anyOf"] {
        if schema
            .get(combinator)
            .and_then(Value::as_array)
            .is_some_and(|arms| !arms.iter().any(|arm| shaped(root, arm, instance)))
        {
            return false;
        }
    }
    true
}

/// The schemas that apply to `instance` under `schema`: the schema itself,
/// each member of its `allOf`, and each arm of a `oneOf` or an `anyOf` the
/// instance is shaped for, followed down. An instance shaped for no arm fails
/// validation, which names it; every arm is taken then, so the walk does not
/// name its fields a second time.
fn applying<'s>(root: &'s Value, schema: &'s Value, instance: &Value, into: &mut Vec<&'s Value>) {
    let schema = resolve(root, schema);
    into.push(schema);
    if let Some(members) = schema.get("allOf").and_then(Value::as_array) {
        for member in members {
            applying(root, member, instance, into);
        }
    }
    for combinator in ["oneOf", "anyOf"] {
        let Some(arms) = schema.get(combinator).and_then(Value::as_array) else {
            continue;
        };
        let shaped_arms: Vec<&'s Value> = arms
            .iter()
            .filter(|arm| shaped(root, arm, instance))
            .collect();
        let taken: Vec<&'s Value> = if shaped_arms.is_empty() {
            arms.iter().collect()
        } else {
            shaped_arms
        };
        for arm in taken {
            applying(root, arm, instance, into);
        }
    }
}

/// Every field of `instance` the schemas that apply to it do not name,
/// recorded by path into `found`, an array's items under `*`.
///
/// The closed-world reading of the schema: an object is closed where a schema
/// that applies to it names its fields (`properties`) or its entries
/// (`additionalProperties`), and a key named by neither is a field the
/// producer writes and the schema does not declare. The validator cannot see
/// one, because the inner objects of a generated schema admit any other key,
/// as a reader that ignores unknown fields must.
fn unnamed_fields<'s>(
    root: &'s Value,
    schema: &'s Value,
    instance: &Value,
    path: &str,
    found: &mut BTreeSet<String>,
) {
    let mut schemas: Vec<&'s Value> = Vec::new();
    applying(root, schema, instance, &mut schemas);
    match instance {
        Value::Object(fields) => {
            let closed = schemas.iter().copied().any(|schema| {
                schema.get("properties").is_some() || schema.get("additionalProperties").is_some()
            });
            if !closed {
                return;
            }
            for (key, value) in fields {
                let at = format!("{path}/{key}");
                let named: Vec<&'s Value> = schemas
                    .iter()
                    .copied()
                    .filter_map(|schema| schema.get("properties").and_then(|named| named.get(key)))
                    .collect();
                if !named.is_empty() {
                    for property in named {
                        unnamed_fields(root, property, value, &at, found);
                    }
                    continue;
                }
                let entries: Vec<&'s Value> = schemas
                    .iter()
                    .copied()
                    .filter_map(|schema| schema.get("additionalProperties"))
                    .filter(|entry| entry.as_bool() != Some(false))
                    .collect();
                if entries.is_empty() {
                    found.insert(at);
                } else {
                    for entry in entries {
                        unnamed_fields(root, entry, value, &at, found);
                    }
                }
            }
        }
        Value::Array(items) => {
            let at = format!("{path}/*");
            for schema in schemas.iter() {
                match schema.get("items") {
                    Some(Value::Array(tuple)) => {
                        for (item, item_schema) in items.iter().zip(tuple) {
                            unnamed_fields(root, item_schema, item, &at, found);
                        }
                    }
                    Some(item_schema) => {
                        for item in items {
                            unnamed_fields(root, item_schema, item, &at, found);
                        }
                    }
                    None => {}
                }
            }
        }
        _ => {}
    }
}

/// Every `.scxml` under `dir`, however deep.
fn documents_under(dir: &Path, into: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry reads").path();
        if path.is_dir() {
            documents_under(&path, into);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "scxml")
        {
            into.push(path);
        }
    }
}

/// The envelope `sce-codegen generate --emit-ast` writes for the document at
/// `path`, or `None` for a document it writes none for: one the forge parser
/// or the SCXML parser refuses, one the analyzer rejects
/// (`document_rejected`), or one whose host declaration is refused. A
/// statechart goes the way `generate` takes it: parsed, analyzed, its host's
/// surfaces declared (here, a host that declares none), and exported.
fn exported(path: &Path) -> Option<Value> {
    let content = std::fs::read_to_string(path).ok()?;
    let stem = path.file_stem()?.to_str()?;
    let label = DocumentLabel {
        identifier: stem,
        diagnostic_label: stem,
    };
    let parsed = match parse_forge_with_imports(&content, label) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => {
            let path_str = path.to_str()?;
            let mut model = sce_build::parser::SCXMLParser::new()
                .parse_file(path_str)
                .ok()?;
            sce_build::analyzer::analyze(&mut model, path_str);
            if model.document_rejected {
                return None;
            }
            sce_build::host_processor_analyzer::declare_host_surfaces(&mut model, &[], &[]).ok()?;
            sce_build::forge::ast_export::statechart_parsed_forge(model)
        }
        Err(_) => return None,
    };
    let mut buf = Vec::new();
    write_envelope(&mut buf, GENERATOR_SOURCE_DIGEST, &parsed).expect("write_envelope succeeds");
    Some(serde_json::from_slice(&buf).expect("emitted envelope re-parses as JSON"))
}

/// Documents the corpus sweep must export, each for a part of the export no
/// kind fixture reaches: a `<send idlocation>` the analyzer counts, an in-line
/// static child the parse describes, and a hybrid invoke's candidates.
const STATECHARTS_THE_SWEEP_EXPORTS: &[&str] = &[
    "static_send_idlocation.scxml",
    "static_invoke.scxml",
    "static_invoke_hybrid.scxml",
];

/// Every document of the corpus exports what its schema declares and nothing
/// more: each envelope the producer writes for a document under
/// `tests/forge/resources/` or `sce-build/tests/fixtures/` passes the
/// validator, and names no field the schema leaves out
/// ([`unnamed_fields`]).
///
/// The schema is generated from the producer's types (`schema_drift` holds
/// the file to the generation), so the two can part only where what is
/// serialized is not what the types declare to the generator: a field the
/// generator is told to skip (`schemars(skip)`) and serde still writes, which
/// [`a_field_the_schema_leaves_out_is_written_for_a_template_alone`] refuses
/// by its attributes. This holds the same on what the producer writes. Turns
/// red if a field the parse or the analysis writes before the export, such as
/// `needs_auto_send_id` or a static child's `child_is_static`, is serialized
/// outside a template again.
#[test]
fn every_export_of_the_corpus_names_only_what_its_schema_declares() {
    let schema = load_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("checked-in schema must be valid JSON Schema");
    let mut documents = Vec::new();
    documents_under(&repo_root().join("tests/forge/resources"), &mut documents);
    documents_under(
        &repo_root().join("sce-build/tests/fixtures"),
        &mut documents,
    );
    documents.sort();

    let mut exported_names: BTreeSet<String> = BTreeSet::new();
    let mut failures: Vec<String> = Vec::new();
    for path in &documents {
        let Some(json) = exported(path) else {
            continue;
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a UTF-8 file name")
            .to_string();
        let shown = path
            .strip_prefix(repo_root())
            .unwrap_or(path)
            .display()
            .to_string();
        exported_names.insert(name);
        if let Err(errors) = validator.validate(&json) {
            for e in errors {
                failures.push(format!("{shown}: {e} at {}", e.instance_path));
            }
        }
        let mut unnamed = BTreeSet::new();
        unnamed_fields(&schema, &schema, &json, "", &mut unnamed);
        for at in unnamed {
            failures.push(format!(
                "{shown}: {at} is a field the schema does not declare"
            ));
        }
    }

    let owed: Vec<&str> = FIXTURE_PER_KIND
        .iter()
        .map(|(_, fixture)| *fixture)
        .chain(STATECHARTS_THE_SWEEP_EXPORTS.iter().copied())
        .filter(|fixture| !exported_names.contains(*fixture))
        .collect();
    assert!(
        owed.is_empty(),
        "the sweep exported none of these, so it says nothing about them: {owed:?}"
    );
    assert!(
        failures.is_empty(),
        "{} of the corpus's exports part from the schema:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// One value of each shape `TypeOf` writes, as a written type: every
/// constructor, each with every key it can write, and a bound left out where
/// one may be.
fn written_types() -> Vec<WrittenType> {
    let mut types: Vec<WrittenType> = [
        "uint32",
        "enum:Level",
        "string",
        "string[8]",
        "string[$N]",
        "bytes[8]",
        "regexp",
        "regexp[16]",
        "optional<int64>",
        "record:Item",
        "union:Shape",
        "list<string>",
        "list<uint8>[3..8]",
        "list<$E>[$N]",
        "map<uint32, bool, order:Before>[4]",
        "set<string[4]>",
        "set<uint16, order:B>[8]",
        "$E",
        "union:Shape[3]",
    ]
    .iter()
    .map(|text| WrittenType::read(text).unwrap_or_else(|e| panic!("{text}: {e:?}")))
    .collect();
    types.extend(constructed());
    types
}

/// The shapes the grammar's reader is not asked for here: a decimal, and a
/// use of a member of an inductive document with its depth stated.
fn constructed<B>() -> Vec<TypeOf<B>> {
    let member = |sort: MemberSort, alias: &str| TypeOf::Inductive {
        sort,
        alias: alias.to_string(),
        nodes: Box::new(Bound::of(8)),
        depth: Some(Box::new(Bound::of(3))),
    };
    vec![
        TypeOf::Decimal(DecimalType::new(9, 2).expect("decimal(9, 2) is in the grammar")),
        member(MemberSort::Record, "Tree"),
        member(MemberSort::Union, "Expr"),
    ]
}

/// The arms of the hand-written schema of a type (`definition`) and the values
/// serialized: each value is valid and names no field the schema leaves out,
/// each arm is the shape of some value, and each field an arm names is
/// written by a value of that arm.
fn holds_the_type_schema_to_its_serializer(schema: &Value, definition: &str, values: &[Value]) {
    let definitions = schema["definitions"].clone();
    let pointer = format!("/definitions/{definition}");
    let compiled = |inner: Value| {
        let wrapper = serde_json::json!({"definitions": definitions, "allOf": [inner]});
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&wrapper)
            .unwrap_or_else(|e| panic!("{definition}: the schema compiles: {e}"))
    };
    let whole = compiled(serde_json::json!({"$ref": format!("#{pointer}")}));
    let type_schema = schema
        .pointer(&pointer)
        .unwrap_or_else(|| panic!("the schema defines {definition}"));
    for value in values {
        assert!(whole.is_valid(value), "{definition}: {value} is not valid");
        let mut unnamed = BTreeSet::new();
        unnamed_fields(schema, type_schema, value, "", &mut unnamed);
        assert!(
            unnamed.is_empty(),
            "{definition}: {value} writes {unnamed:?}"
        );
    }
    let arms = type_schema["anyOf"]
        .as_array()
        .unwrap_or_else(|| panic!("{definition} is an anyOf of its constructors"));
    for arm in arms {
        let validator = compiled(arm.clone());
        let matched: Vec<&Value> = values
            .iter()
            .filter(|value| validator.is_valid(value))
            .collect();
        assert!(
            !matched.is_empty(),
            "{definition}: no value the serializer writes has the shape {arm}"
        );
        let Some(properties) = arm.get("properties").and_then(Value::as_object) else {
            continue;
        };
        for key in properties.keys() {
            assert!(
                matched.iter().any(|value| value.get(key).is_some()),
                "{definition}: the arm {arm} names {key}, which no value of it writes"
            );
        }
    }
}

/// The two type schemas written by hand, `ValueType` and `WrittenType`, name
/// only the shapes `TypeOf`'s hand-written `Serialize` writes, and it writes
/// only the shapes they name.
///
/// The derive keeps every other definition of the schema in step with what is
/// serialized; these two are the ones a person keeps in step, beside
/// `Bound`'s, which they embed. Turns red if an arm names a key `Serialize`
/// never writes (a constructor renamed on one side), or if `Serialize`
/// writes a key or a shape no arm names.
#[test]
fn a_type_schema_written_by_hand_names_what_its_serializer_writes() {
    let schema = load_schema();
    let written: Vec<Value> = written_types()
        .iter()
        .map(|ty| serde_json::to_value(ty).expect("a written type serializes"))
        .collect();
    holds_the_type_schema_to_its_serializer(&schema, "WrittenType", &written);
    let bounded: Vec<ValueType> = written_types()
        .into_iter()
        .filter_map(|ty| ty.bounded().ok())
        .collect();
    let values: Vec<Value> = bounded
        .iter()
        .map(|ty| serde_json::to_value(ty).expect("a type serializes"))
        .collect();
    holds_the_type_schema_to_its_serializer(&schema, "ValueType", &values);
}

/// Every Rust source of `sce-build/src` (where the forge-AST types live), as
/// paths, however deep.
fn rust_sources_under(dir: &Path, into: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry reads").path();
        if path.is_dir() {
            rust_sources_under(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

/// The attribute lines around line `at` of `lines`: the attributes of the
/// item that line marks, the item itself left out.
fn item_attributes(lines: &[&str], at: usize) -> String {
    let is_attribute = |line: &str| line.trim_start().starts_with("#[");
    let mut first = at;
    while first > 0 && is_attribute(lines[first - 1]) {
        first -= 1;
    }
    let mut last = at;
    while last + 1 < lines.len() && is_attribute(lines[last + 1]) {
        last += 1;
    }
    lines[first..=last].join("\n")
}

/// What a `schemars(..)` attribute may say: leave a field out (held below to
/// a serde attribute that leaves it out too), close an object, and title and
/// describe the schema. None of them changes which fields an object has.
const SCHEMA_ONLY_WORDS: &[&str] = &["skip", "deny_unknown_fields", "title", "description"];

/// The words of the `schemars(..)` attribute that starts at line `at` of
/// `lines`, read to its closing `)]` with its quoted values left out: `skip`
/// for `schemars(skip)`, `title` for `title = "..."`. Empty for a line that
/// starts no such attribute.
fn schema_only_words(lines: &[&str], at: usize) -> Vec<String> {
    let opening = lines[at].trim_start();
    if !opening.starts_with("#[") || !opening.contains("schemars(") {
        return Vec::new();
    }
    let mut text = String::new();
    for line in &lines[at..] {
        text.push_str(line);
        text.push('\n');
        if line.trim_end().ends_with(")]") {
            break;
        }
    }
    let mut unquoted = String::new();
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            unquoted.push(c);
        }
    }
    let Some((_, said)) = unquoted.split_once("schemars(") else {
        return Vec::new();
    };
    said.split(',')
        .map(|item| {
            item.split('=')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_end_matches([')', ']'])
                .trim()
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// What the schema leaves out, serde writes for a template alone or not at
/// all, and what serde writes for a template alone the schema leaves out: the
/// field sets of the generated schema and of every serialization but a
/// template's are one, for every type the derive reads.
///
/// The schema and the serialization are derived from one attribute list, and
/// the derives part only where an attribute speaks to one of them: a
/// `schemars(..)` the serializer does not read, or a `skip_serializing_if`
/// whose answer the schema cannot see. So each item's attributes are held:
/// every `schemars(skip)` stands with `#[serde(skip)]` or with a helper of
/// `for_templates` (`model.rs`), every helper of `for_templates` stands with
/// a `schemars(skip)`, and a `schemars(..)` says nothing that changes a field
/// set ([`SCHEMA_ONLY_WORDS`]). The
/// four types whose `Serialize` and schema are written by hand are held by
/// [`a_type_schema_written_by_hand_names_what_its_serializer_writes`].
///
/// Turns red if a field outside the contract keeps `skip_serializing_if =
/// "String::is_empty"` beside its `schemars(skip)` (the drift that let
/// `needs_auto_send_id` into the export), if a helper of `for_templates`
/// marks a field the schema names, or if a `schemars(rename = ..)` appears.
#[test]
fn a_field_the_schema_leaves_out_is_written_for_a_template_alone() {
    let left_out = "schemars(skip)";
    let for_templates = "skip_serializing_if = \"for_templates::";
    let mut sources = Vec::new();
    rust_sources_under(&repo_root().join("sce-build/src"), &mut sources);
    sources.sort();
    let (mut left_out_count, mut for_templates_count) = (0usize, 0usize);
    let mut wrong: Vec<String> = Vec::new();
    for path in &sources {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let lines: Vec<&str> = text.lines().collect();
        let shown = path
            .strip_prefix(repo_root())
            .unwrap_or(path)
            .display()
            .to_string();
        for (at, line) in lines.iter().enumerate() {
            let code = line.trim_start();
            if !code.starts_with("#[") {
                continue;
            }
            let place = format!("{shown}:{}", at + 1);
            for said in schema_only_words(&lines, at) {
                if !SCHEMA_ONLY_WORDS.contains(&said.as_str()) {
                    wrong.push(format!(
                        "{place}: tells the schema what serde is not told: {said}"
                    ));
                }
            }
            if code.contains(left_out) {
                left_out_count += 1;
                let attributes = item_attributes(&lines, at);
                if !attributes.contains("#[serde(skip)]") && !attributes.contains(for_templates) {
                    wrong.push(format!(
                        "{place}: left out of the schema and serialized outside a template"
                    ));
                }
            }
            if code.contains(for_templates) {
                for_templates_count += 1;
                if !item_attributes(&lines, at).contains(left_out) {
                    wrong.push(format!(
                        "{place}: written for a template alone and named by the schema"
                    ));
                }
            }
        }
    }
    // Floors: a walk that read no source, or that no longer recognises the
    // attributes, would find nothing wrong.
    assert!(
        left_out_count >= 100 && for_templates_count >= 80,
        "the walk read {left_out_count} schemars(skip) and {for_templates_count} \
         for_templates attributes, fewer than the sources hold"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
