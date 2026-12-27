// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Cross-surface stability registry guard.
//
// `SCE_WIRE_CONTRACTS.md` is the single registry declaring the
// stability status of every wire surface. Per the
// doc-as-contract rule, the registry's claims must be machine-anchored
// so it cannot silently go stale:
//
//   1. Every wire surface declares a valid `x-sce-schema-status`
//      (`pre-release` or `stable`) in its schema-file header — JSON
//      surfaces in the `x-sce-schema-status` field, XSD surfaces in the
//      first `<xs:documentation>` annotation.
//   2. The registry lists every surface (keyed by its schema filename),
//      so dropping a surface from the registry fails this test.
//   3. Every schema file checked into `schemas/`, `apis/` and
//      `tools/authoring/schema/` appears in the surface lists above, or in
//      the list of schemas that are no surface, with its reason. Without
//      this direction the lists are self-certifying: a schema can land on
//      disk, be consumed by an external tool, and never acquire a status
//      header or a registry row, because nothing walks from the tree back
//      to the lists.
//
// Per-surface producer-const ↔ schema-header lockstep is guarded
// separately next to each producer (diagnostic.rs, ast_export.rs,
// sourcemap.rs); this test owns the cross-surface invariant only.

use std::path::{Path, PathBuf};

/// Repo root = the crate manifest dir's parent (`sce-build/..`).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent dir")
        .to_path_buf()
}

fn read(rel: &str) -> String {
    let p = repo_root().join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

const JSON_SURFACES: &[&str] = &[
    "schemas/sce-diagnostic.v1.schema.json",
    "apis/forge-ast.v1.schema.json",
    "schemas/sce-sourcemap.v1.schema.json",
    "schemas/sce-manifest.v1.schema.json",
    "schemas/sce-symbol-lookup.v1.schema.json",
    "schemas/sce-saved-state.v1.schema.json",
    "schemas/sce-saved-state.v2.schema.json",
    "schemas/sce-saved-state.v3.schema.json",
    "schemas/sce-saved-state.v4.schema.json",
    "schemas/sce-saved-state.v5.schema.json",
    "schemas/sce-kind-catalog.v1.schema.json",
    "schemas/sce-authoring-profile.v1.schema.json",
    "schemas/sce-scenario-set.v1.schema.json",
    "schemas/sce-observation-trace.v1.schema.json",
    "schemas/sce-transition-table.v1.schema.json",
    "schemas/sce-source-hash.v1.schema.json",
    "schemas/sce-payload-schema.v1.schema.json",
    "schemas/sce-ttcn3-types-manifest.v1.schema.json",
    "schemas/sce-ttcn3-witness.v1.schema.json",
    "schemas/sce-test-log.v1.schema.json",
    "schemas/sce-test-trace.v1.schema.json",
    "schemas/sce-test-run-frame.v1.schema.json",
    "schemas/sce-test-run-request.v1.schema.json",
    "schemas/sce-mesh-checkpoint.v1.schema.json",
    "schemas/sce-formal-models.v1.schema.json",
    "schemas/sce-formal-proofs.v1.schema.json",
    "schemas/sce-formal-seams.v1.schema.json",
    "schemas/sce-formal-traces.v1.schema.json",
    "schemas/sce-observed-run.v1.schema.json",
    "schemas/sce-event-run.v1.schema.json",
    "schemas/sce-formal-toolchain.v1.schema.json",
    "schemas/sce-formal-verdicts.v1.schema.json",
    "schemas/sce-formal-unit-list.v1.schema.json",
    "schemas/sce-formal-quantities.v1.schema.json",
    "schemas/sce-sim-schedule.v1.schema.json",
    "schemas/sce-formal-paths.v1.schema.json",
    "schemas/sce-discharge-record.v1.schema.json",
    "schemas/sce-obligations.v1.schema.json",
    "schemas/sce-costs.v1.schema.json",
    "schemas/sce-formal-allowlist.v1.schema.json",
    "schemas/sce-limits.v1.schema.json",
    // The authoring tools' forms (docs/adr/0026, 0036, 0039 and 0040), each
    // written and read by `tools/authoring` and read by a host beside it.
    "tools/authoring/schema/extraction.v1.schema.json",
    "tools/authoring/schema/conversion.v1.schema.json",
    "tools/authoring/schema/scope.v1.schema.json",
    "tools/authoring/schema/ledger.v1.schema.json",
    "tools/authoring/schema/ledger-report.v1.schema.json",
    "tools/authoring/schema/carry-report.v1.schema.json",
    "schemas/sce-formal-grandfathered.v1.schema.json",
    "schemas/sce-discharge-judgment.v1.schema.json",
    "schemas/sce-formal-executors.v1.schema.json",
    "schemas/sce-diagram.v1.schema.json",
    "schemas/sce-annotation-overlay.v2.schema.json",
    "schemas/sce-log-decoding.v1.schema.json",
];

const XSD_SURFACES: &[&str] = &["schemas/sce-forge.xsd", "schemas/sce-forge-ext.xsd"];

fn is_valid_status(s: &str) -> bool {
    matches!(s, "pre-release" | "stable")
}

#[test]
fn every_json_surface_declares_valid_status() {
    for rel in JSON_SURFACES {
        let parsed: serde_json::Value =
            serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("{rel} invalid JSON: {e}"));
        let status = parsed
            .get("x-sce-schema-status")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| {
                panic!(
                    "{rel} must declare top-level x-sce-schema-status — see SCE_WIRE_CONTRACTS.md"
                )
            });
        assert!(
            is_valid_status(status),
            "{rel}: x-sce-schema-status must be 'pre-release' or 'stable'; got {status:?}",
        );
    }
}

#[test]
fn every_xsd_surface_declares_valid_status() {
    for rel in XSD_SURFACES {
        let body = read(rel);
        let marker = "x-sce-schema-status:";
        let idx = body.find(marker).unwrap_or_else(|| {
            panic!(
                "{rel} must carry an x-sce-schema-status: annotation — see SCE_WIRE_CONTRACTS.md"
            )
        });
        let after = body[idx + marker.len()..].trim_start();
        let status: String = after
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '<')
            .collect();
        assert!(
            is_valid_status(&status),
            "{rel}: x-sce-schema-status must be 'pre-release' or 'stable'; got {status:?}",
        );
    }
}

/// Directories that hold checked-in schemas. A schema landing in `schemas/`
/// or `apis/` is a wire surface by construction — it exists to be read by
/// something outside this crate. `tools/authoring/schema/` holds the
/// authoring tools' forms beside the inputs those tools read, so a schema
/// there is a surface or is named in [`NOT_SURFACES`] with its reason.
const SCHEMA_DIRS: &[&str] = &["schemas", "apis", "tools/authoring/schema"];

/// Schemas in a walked directory that are not wire surfaces: `(schema, why)`.
///
/// Each is an input the authoring tools read; none declares a stability
/// status, and whether one becomes a surface is a
/// decision of its own, made by adding it to `JSON_SURFACES` with a status
/// and a row. Registered rather than skipped, so the reverse walk still
/// refuses a schema nobody classified, and checked both ways by
/// `a_schema_that_is_no_surface_declares_no_status_and_is_named_in_the_registry`.
const NOT_SURFACES: &[(&str, &str)] = &[
    (
        "tools/authoring/schema/interface-model.v1.schema.json",
        "a pack's input: what exists outside a document, supplied by a pack",
    ),
    (
        "tools/authoring/schema/conventions.v1.schema.json",
        "a pack's input: a subject matter's answers to what prose never says",
    ),
    (
        "tools/authoring/schema/examples.v1.schema.json",
        "a pack's input: the cases that show a subject matter behaving",
    ),
    (
        "tools/authoring/schema/binding.v1.schema.json",
        "an input written beside a specification: which addresses of the \
         interface model its inputs and outputs are",
    ),
    (
        "tools/authoring/schema/decisions.v1.schema.json",
        "the owner's record of answers, written by the owner and read by \
         `decisions`",
    ),
    (
        "tools/authoring/schema/requirement-lineage.v1.schema.json",
        "kept beside a requirement manifest and read when a later list is \
         built against it",
    ),
];

/// Lower bound on the surfaces the reverse walk must observe. A scan
/// that reads zero files passes every per-file assertion vacuously, so
/// the count is asserted alongside them: the guard must fail when the
/// walk stops finding the tree rather than quietly certifying nothing.
const MIN_DISCOVERED_SURFACES: usize = 7;

/// Every schema file on disk is a declared surface.
///
/// The forward direction (`registry_lists_every_surface`) walks the
/// hardcoded lists and cannot observe a file the lists never named.
/// This walks the tree instead, so a new schema is a build failure
/// until it is classified, given a status header, and registered.
#[test]
fn every_checked_in_schema_is_a_declared_surface() {
    let mut discovered = 0usize;
    for dir in SCHEMA_DIRS {
        let abs = repo_root().join(dir);
        let entries =
            std::fs::read_dir(&abs).unwrap_or_else(|e| panic!("read_dir {}: {e}", abs.display()));
        for entry in entries {
            let path = entry.expect("dir entry readable").path();
            let name = match path.file_name().and_then(|f| f.to_str()) {
                Some(n) => n,
                None => continue,
            };
            let is_json_schema = name.ends_with(".schema.json");
            let is_xsd = name.ends_with(".xsd");
            if !is_json_schema && !is_xsd {
                continue;
            }
            discovered += 1;
            let rel = format!("{dir}/{name}");
            let declared = if is_json_schema {
                JSON_SURFACES.contains(&rel.as_str())
                    || NOT_SURFACES.iter().any(|(schema, _)| *schema == rel)
            } else {
                XSD_SURFACES.contains(&rel.as_str())
            };
            assert!(
                declared,
                "{rel} is checked in but is not a declared wire surface. Add it to \
                 JSON_SURFACES / XSD_SURFACES, give it an x-sce-schema-status header, \
                 and register it in SCE_WIRE_CONTRACTS.md, or name it in \
                 NOT_SURFACES with its reason.",
            );
        }
    }
    assert!(
        discovered >= MIN_DISCOVERED_SURFACES,
        "reverse walk found only {discovered} schema files; expected at least \
         {MIN_DISCOVERED_SURFACES}. A walk that finds nothing certifies nothing.",
    );
}

/// Instance-validation coverage: `(surface, test fn, file declaring it)`.
///
/// A schema nothing is validated against is a document, not a
/// contract. Every other guard in this file compares a constant to a
/// header or a filename to a list — none of them puts a produced
/// artifact through the schema, so a producer could drift out of its
/// own schema with every status check still green.
///
/// This table names the test that does the validating, per surface.
/// The XSD surfaces are absent deliberately: `forge::xsd_validator`
/// validates every input document on the production path, which is
/// stronger than a test over a fixture set, and it is not a draft-07
/// validator, so it does not belong in this table's shape.
const INSTANCE_VALIDATION: &[(&str, &str, &str)] = &[
    (
        "schemas/sce-diagnostic.v1.schema.json",
        "every_golden_record_validates_against_the_wire_schema",
        "sce-build/src/forge/diagnostic.rs",
    ),
    (
        "schemas/sce-diagnostic.v1.schema.json",
        "every_formal_record_is_as_the_contract_asks",
        "sce-build/crates/formal/src/formal/error.rs",
    ),
    (
        "schemas/sce-diagnostic.v1.schema.json",
        "every_mesh_record_is_as_the_contract_asks",
        "sce-build/crates/emit/src/mesh/error.rs",
    ),
    (
        "schemas/sce-diagnostic.v1.schema.json",
        "every_cli_diagnostic_in_the_fixture_corpus_validates_against_the_schema",
        "sce-build/tests/diagnostic_corpus_schema.rs",
    ),
    (
        "apis/forge-ast.v1.schema.json",
        "round_trip_every_kind",
        "sce-build/tests/forge_ast_export.rs",
    ),
    (
        "schemas/sce-sourcemap.v1.schema.json",
        "committed_sourcemaps_validate_against_the_wire_schema",
        "sce-build/tests/committed_sourcemap_drift.rs",
    ),
    (
        "schemas/sce-manifest.v1.schema.json",
        "generate_manifest_instance_validates_against_schema",
        "sce-build/crates/emit/src/manifest.rs",
    ),
    (
        "schemas/sce-manifest.v1.schema.json",
        "check_manifest_validates_against_the_wire_schema",
        "sce-build/tests/cli_check.rs",
    ),
    (
        "schemas/sce-symbol-lookup.v1.schema.json",
        "both_lookup_directions_validate_against_the_wire_schema",
        "sce-build/tests/sourcemap_addr2sce.rs",
    ),
    (
        "schemas/sce-saved-state.v1.schema.json",
        "every_shared_saved_state_fixture_is_a_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v2.schema.json",
        "a_tree_of_sessions_is_a_format_2_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v3.schema.json",
        "every_shared_saved_state_fixture_is_a_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v3.schema.json",
        "a_tree_of_sessions_is_a_format_3_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v3.schema.json",
        "each_format_3_reading_fixture_is_read_as_the_format_4_reading_of_its_name",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v4.schema.json",
        "every_shared_saved_state_fixture_is_a_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v4.schema.json",
        "a_tree_of_sessions_is_a_format_4_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v4.schema.json",
        "each_format_4_reading_fixture_is_read_as_the_shared_instance_with_no_incarnation",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "every_shared_saved_state_fixture_is_a_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "a_tree_of_sessions_is_a_format_5_saved_state",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "every_format_5_instance_is_written_in_the_one_text_form",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "each_format_2_reading_fixture_is_read_as_the_table_of_section_7_says",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-kind-catalog.v1.schema.json",
        "the_catalog_validates_against_the_wire_schema",
        "sce-build/src/forge/kind_catalog.rs",
    ),
    (
        "schemas/sce-authoring-profile.v1.schema.json",
        "every_profile_the_product_reads_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/authoring_profile.rs",
    ),
    (
        "schemas/sce-scenario-set.v1.schema.json",
        "every_set_the_product_reads_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/scenario_set.rs",
    ),
    (
        "schemas/sce-observation-trace.v1.schema.json",
        "every_trace_the_product_reads_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/scenario_judge.rs",
    ),
    (
        "schemas/sce-transition-table.v1.schema.json",
        "every_stream_the_product_writes_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/transition_table.rs",
    ),
    (
        "schemas/sce-source-hash.v1.schema.json",
        "every_line_source_hash_prints_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/source_hash.rs",
    ),
    (
        "schemas/sce-payload-schema.v1.schema.json",
        "every_schema_the_product_writes_validates_against_the_wire_schema",
        "sce-build/tests/a_payload_schema_holds_what_its_type_holds.rs",
    ),
    (
        "schemas/sce-ttcn3-types-manifest.v1.schema.json",
        "every_manifest_the_export_writes_validates_against_the_wire_schema",
        "sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs",
    ),
    (
        "schemas/sce-ttcn3-witness.v1.schema.json",
        "every_witness_the_export_writes_validates_against_the_wire_schema",
        "sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs",
    ),
    (
        "schemas/sce-test-log.v1.schema.json",
        "every_log_the_runtime_writes_validates_against_the_wire_schema",
        "sce-repository-tests/tests/a_test_log_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-test-trace.v1.schema.json",
        "every_trace_the_reader_reads_validates_against_the_wire_schema",
        "sce-repository-tests/tests/a_test_trace_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-test-run-frame.v1.schema.json",
        "every_frame_of_the_exchanges_validates_against_the_wire_schema",
        "sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs",
    ),
    (
        "schemas/sce-test-run-request.v1.schema.json",
        "every_request_of_the_exchanges_validates_against_the_wire_schema",
        "sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs",
    ),
    (
        "schemas/sce-mesh-checkpoint.v1.schema.json",
        "every_shared_checkpoint_is_a_checkpoint",
        "sce-repository-tests/tests/mesh_checkpoint_schema.rs",
    ),
    (
        "schemas/sce-formal-models.v1.schema.json",
        "this_repositorys_formal_manifest_validates_against_the_wire_schema",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-proofs.v1.schema.json",
        "this_repositorys_proofs_manifest_validates_against_the_wire_schema",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-seams.v1.schema.json",
        "a_seams_manifest_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/seams.rs",
    ),
    (
        "schemas/sce-formal-traces.v1.schema.json",
        "this_repositorys_traces_manifest_validates_against_the_wire_schema",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-observed-run.v1.schema.json",
        "every_observed_run_the_reader_reads_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/observed_run.rs",
    ),
    (
        "schemas/sce-event-run.v1.schema.json",
        "every_line_of_an_event_run_the_reader_reads_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/event_run.rs",
    ),
    (
        "schemas/sce-formal-toolchain.v1.schema.json",
        "the_pinned_toolchain_validates_against_the_wire_schema",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-quantities.v1.schema.json",
        "this_repositorys_quantities_manifest_validates_against_the_wire_schema",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-verdicts.v1.schema.json",
        "a_record_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/verdicts.rs",
    ),
    (
        "schemas/sce-formal-unit-list.v1.schema.json",
        "every_line_of_a_unit_list_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/units.rs",
    ),
    (
        "schemas/sce-sim-schedule.v1.schema.json",
        "every_schedule_the_kit_holds_validates_against_the_wire_schema",
        "sce-repository-tests/tests/a_sim_schedule_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-log-decoding.v1.schema.json",
        "the_log_catalog_and_a_name_table_validate_against_the_wire_schema",
        "sce-build/tests/the_log_decoding_documents_are_held_to_their_wire_schema.rs",
    ),
    (
        "schemas/sce-formal-paths.v1.schema.json",
        "a_suite_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/paths.rs",
    ),
    (
        "schemas/sce-discharge-record.v1.schema.json",
        "a_record_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/discharge.rs",
    ),
    (
        "schemas/sce-obligations.v1.schema.json",
        "a_manifest_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/obligations.rs",
    ),
    (
        "schemas/sce-costs.v1.schema.json",
        "a_listing_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/costs.rs",
    ),
    (
        "schemas/sce-formal-allowlist.v1.schema.json",
        "an_allowlist_validates_against_the_wire_schema",
        "sce-build/crates/facade/formal/allowlist.rs",
    ),
    (
        "schemas/sce-limits.v1.schema.json",
        "a_limits_file_validates_against_the_wire_schema",
        "sce-build/src/limits.rs",
    ),
    // The authoring tools are Python, and so are the tests that hold their
    // forms to these schemas (`declares_test` reads a `def` there).
    (
        "tools/authoring/schema/extraction.v1.schema.json",
        "test_what_the_code_writes_the_schema_accepts",
        "tools/authoring/tests/test_the_extraction_schema_says_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/conversion.v1.schema.json",
        "test_what_the_code_writes_the_schema_accepts_and_the_other_way_round",
        "tools/authoring/tests/test_a_conversion_is_one_form_and_is_made_and_checked_from_the_command_line.py",
    ),
    (
        "tools/authoring/schema/scope.v1.schema.json",
        "test_what_the_code_writes_the_schemas_accept",
        "tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/ledger.v1.schema.json",
        "test_what_the_code_writes_the_schemas_accept",
        "tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/ledger.v1.schema.json",
        "test_every_good_ledger_is_read_and_the_schema_takes_it",
        "tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/ledger-report.v1.schema.json",
        "test_every_report_the_tools_write_validates_against_its_schema",
        "tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py",
    ),
    (
        "tools/authoring/schema/carry-report.v1.schema.json",
        "test_every_report_the_tools_write_validates_against_its_schema",
        "tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py",
    ),
    (
        "schemas/sce-formal-grandfathered.v1.schema.json",
        "a_grandfather_list_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/grandfather.rs",
    ),
    (
        "schemas/sce-discharge-judgment.v1.schema.json",
        "a_judgment_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/attestation.rs",
    ),
    (
        "schemas/sce-formal-executors.v1.schema.json",
        "an_executors_file_validates_against_the_wire_schema",
        "sce-build/crates/formal/src/formal/attestation.rs",
    ),
    (
        "schemas/sce-diagram.v1.schema.json",
        "every_document_the_product_writes_validates_against_the_wire_schema",
        "sce-build/crates/diagram/src/diagram/json.rs",
    ),
    (
        "schemas/sce-diagram.v1.schema.json",
        "the_json_form_holds_the_figures_the_svg_form_draws",
        "sce-build/tests/diagram_cli.rs",
    ),
    (
        "schemas/sce-annotation-overlay.v2.schema.json",
        "every_overlay_the_product_writes_validates_against_the_wire_schema",
        "sce-build/crates/emit/src/annotation_overlay.rs",
    ),
];

/// Negative-case coverage: `(surface, test fn, file declaring it)`.
///
/// `SCE_WIRE_CONTRACTS.md` policy item 5 says a positive sweep alone
/// proves only that everything is accepted — a validator that accepted
/// every input would pass one. The negative case is what shows the
/// schema refusing something.
///
/// That requirement went unenforced: the table above lists only
/// positives, and the symbol-lookup surface reached `pre-release` with
/// no negative case at all while its row here looked complete. Naming
/// the negatives in their own table makes "which surfaces can actually
/// reject" answerable instead of assumed.
///
/// Each named test must start from a record it first asserts is valid,
/// then change exactly one thing. Without that control the refusal may
/// be tripping some unrelated constraint, and the case proves nothing
/// about the field it is named after.
const NEGATIVE_VALIDATION: &[(&str, &str, &str)] = &[
    (
        "schemas/sce-diagnostic.v1.schema.json",
        "diagnostic_schema_rejects_a_missing_required_field",
        "sce-build/src/forge/diagnostic.rs",
    ),
    (
        "apis/forge-ast.v1.schema.json",
        "ast_schema_rejects_an_envelope_missing_a_required_field",
        "sce-build/tests/forge_ast_export.rs",
    ),
    (
        "apis/forge-ast.v1.schema.json",
        "ast_schema_rejects_a_generator_that_names_no_sources",
        "sce-build/tests/forge_ast_export.rs",
    ),
    (
        "schemas/sce-sourcemap.v1.schema.json",
        "sourcemap_schema_rejects_a_missing_required_field",
        "sce-build/tests/committed_sourcemap_drift.rs",
    ),
    (
        "schemas/sce-manifest.v1.schema.json",
        "schema_rejects_a_missing_required_field",
        "sce-build/crates/emit/src/manifest.rs",
    ),
    (
        "schemas/sce-symbol-lookup.v1.schema.json",
        "lookup_schema_rejects_a_record_without_the_generator_stamp",
        "sce-build/tests/sourcemap_addr2sce.rs",
    ),
    (
        "schemas/sce-saved-state.v1.schema.json",
        "the_schema_refuses_what_no_backend_writes",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v2.schema.json",
        "the_format_2_schema_refuses_what_no_backend_writes",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v3.schema.json",
        "the_format_3_schema_refuses_what_no_backend_writes",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v4.schema.json",
        "the_format_4_schema_refuses_what_no_backend_writes",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "the_format_5_schema_refuses_what_no_backend_writes",
        "sce-repository-tests/tests/saved_state_schema.rs",
    ),
    (
        "schemas/sce-kind-catalog.v1.schema.json",
        "the_catalog_schema_rejects_a_kind_the_product_does_not_have",
        "sce-build/src/forge/kind_catalog.rs",
    ),
    (
        "schemas/sce-authoring-profile.v1.schema.json",
        "the_profile_schema_rejects_a_setting_the_product_does_not_know",
        "sce-build/crates/emit/src/authoring_profile.rs",
    ),
    (
        "schemas/sce-scenario-set.v1.schema.json",
        "the_wire_schema_rejects_what_the_reader_does_not_accept",
        "sce-build/crates/emit/src/scenario_set.rs",
    ),
    (
        "schemas/sce-observation-trace.v1.schema.json",
        "the_wire_schema_rejects_what_the_reader_does_not_accept",
        "sce-build/crates/emit/src/scenario_judge.rs",
    ),
    (
        "schemas/sce-transition-table.v1.schema.json",
        "the_wire_schema_rejects_what_the_producer_does_not_write",
        "sce-build/crates/emit/src/transition_table.rs",
    ),
    (
        "schemas/sce-source-hash.v1.schema.json",
        "the_source_hash_schema_rejects_what_the_command_does_not_print",
        "sce-build/crates/emit/src/source_hash.rs",
    ),
    (
        "schemas/sce-payload-schema.v1.schema.json",
        "the_wire_schema_rejects_what_the_producer_does_not_write",
        "sce-build/tests/a_payload_schema_holds_what_its_type_holds.rs",
    ),
    (
        "schemas/sce-ttcn3-types-manifest.v1.schema.json",
        "the_wire_schema_rejects_what_the_export_does_not_write",
        "sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs",
    ),
    (
        "schemas/sce-ttcn3-witness.v1.schema.json",
        "the_witness_schema_rejects_what_the_export_does_not_write",
        "sce-build/tests/a_test_suite_is_exported_to_ttcn3.rs",
    ),
    (
        "schemas/sce-test-log.v1.schema.json",
        "the_test_log_schema_rejects_what_the_runtime_does_not_write",
        "sce-repository-tests/tests/a_test_log_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-test-trace.v1.schema.json",
        "the_trace_schema_rejects_what_the_reader_does_not_accept",
        "sce-repository-tests/tests/a_test_trace_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-test-run-frame.v1.schema.json",
        "the_frame_schema_rejects_what_no_executable_writes",
        "sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs",
    ),
    (
        "schemas/sce-test-run-request.v1.schema.json",
        "the_request_schema_rejects_what_no_executable_takes",
        "sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs",
    ),
    (
        "schemas/sce-mesh-checkpoint.v1.schema.json",
        "the_checkpoint_schema_rejects_what_the_core_does_not_write",
        "sce-repository-tests/tests/mesh_checkpoint_schema.rs",
    ),
    (
        "schemas/sce-formal-models.v1.schema.json",
        "the_models_schema_rejects_what_the_judge_refuses",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-proofs.v1.schema.json",
        "the_proofs_schema_rejects_what_the_judge_refuses",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-seams.v1.schema.json",
        "the_seams_schema_rejects_what_the_judge_refuses",
        "sce-build/crates/formal/src/formal/seams.rs",
    ),
    (
        "schemas/sce-formal-traces.v1.schema.json",
        "the_traces_schema_rejects_what_the_judge_refuses",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-observed-run.v1.schema.json",
        "the_observed_run_schema_rejects_what_the_reader_refuses",
        "sce-build/crates/emit/src/observed_run.rs",
    ),
    (
        "schemas/sce-event-run.v1.schema.json",
        "the_event_run_schema_rejects_what_the_reader_refuses",
        "sce-build/crates/formal/src/formal/event_run.rs",
    ),
    (
        "schemas/sce-formal-toolchain.v1.schema.json",
        "the_toolchain_schema_rejects_what_the_judge_refuses",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-quantities.v1.schema.json",
        "the_quantities_schema_rejects_what_the_judge_refuses",
        "sce-build/tests/formal_surfaces_are_held_to_their_wire_schemas.rs",
    ),
    (
        "schemas/sce-formal-verdicts.v1.schema.json",
        "the_verdicts_schema_rejects_what_the_judge_does_not_write",
        "sce-build/crates/formal/src/formal/verdicts.rs",
    ),
    (
        "schemas/sce-formal-unit-list.v1.schema.json",
        "the_unit_list_schema_rejects_what_the_judge_does_not_write",
        "sce-build/crates/formal/src/formal/units.rs",
    ),
    (
        "schemas/sce-sim-schedule.v1.schema.json",
        "the_schedule_schema_rejects_what_no_host_writes",
        "sce-repository-tests/tests/a_sim_schedule_is_held_to_its_wire_schema.rs",
    ),
    (
        "schemas/sce-log-decoding.v1.schema.json",
        "the_log_decoding_schema_rejects_what_no_writer_writes",
        "sce-build/tests/the_log_decoding_documents_are_held_to_their_wire_schema.rs",
    ),
    (
        "schemas/sce-formal-paths.v1.schema.json",
        "the_paths_schema_rejects_what_the_generator_does_not_write",
        "sce-build/crates/formal/src/formal/paths.rs",
    ),
    (
        "schemas/sce-discharge-record.v1.schema.json",
        "the_record_schema_rejects_what_the_store_does_not_write",
        "sce-build/crates/formal/src/formal/discharge.rs",
    ),
    (
        "schemas/sce-obligations.v1.schema.json",
        "the_obligations_schema_rejects_what_the_generator_does_not_write",
        "sce-build/crates/formal/src/formal/obligations.rs",
    ),
    (
        "schemas/sce-costs.v1.schema.json",
        "the_costs_schema_rejects_what_the_generator_does_not_write",
        "sce-build/crates/formal/src/formal/costs.rs",
    ),
    (
        "schemas/sce-formal-allowlist.v1.schema.json",
        "the_allowlist_schema_rejects_what_the_judge_refuses",
        "sce-build/crates/facade/formal/allowlist.rs",
    ),
    (
        "schemas/sce-limits.v1.schema.json",
        "the_limits_schema_rejects_what_the_reader_refuses",
        "sce-build/src/limits.rs",
    ),
    (
        "tools/authoring/schema/extraction.v1.schema.json",
        "test_a_recognised_block_must_say_how_sure_it_is_and_a_text_block_must_not",
        "tools/authoring/tests/test_the_extraction_schema_says_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/conversion.v1.schema.json",
        "test_the_extraction_it_is_of_is_named_by_a_revision_and_not_by_anything_else",
        "tools/authoring/tests/test_a_conversion_is_one_form_and_is_made_and_checked_from_the_command_line.py",
    ),
    (
        "tools/authoring/schema/scope.v1.schema.json",
        "test_a_scope_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take",
        "tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/ledger.v1.schema.json",
        "test_a_ledger_the_code_refuses_the_schema_refuses_and_the_nearest_good_one_both_take",
        "tools/authoring/tests/test_the_scope_and_ledger_schemas_say_what_the_code_enforces.py",
    ),
    (
        "tools/authoring/schema/ledger-report.v1.schema.json",
        "test_the_ledger_report_schema_rejects_what_the_check_does_not_write",
        "tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py",
    ),
    (
        "tools/authoring/schema/carry-report.v1.schema.json",
        "test_the_carry_report_schema_rejects_what_the_carry_does_not_write",
        "tools/authoring/tests/test_the_reports_of_a_ledger_say_what_their_schemas_say.py",
    ),
    (
        "schemas/sce-formal-grandfathered.v1.schema.json",
        "the_grandfather_schema_rejects_what_the_reader_refuses",
        "sce-build/crates/formal/src/formal/grandfather.rs",
    ),
    (
        "schemas/sce-discharge-judgment.v1.schema.json",
        "the_judgment_schema_rejects_what_the_reader_refuses",
        "sce-build/crates/formal/src/formal/attestation.rs",
    ),
    (
        "schemas/sce-formal-executors.v1.schema.json",
        "the_executors_schema_rejects_what_the_reader_refuses",
        "sce-build/crates/formal/src/formal/attestation.rs",
    ),
    (
        "schemas/sce-diagram.v1.schema.json",
        "the_wire_schema_rejects_what_the_producer_does_not_write",
        "sce-build/crates/diagram/src/diagram/json.rs",
    ),
    (
        "schemas/sce-annotation-overlay.v2.schema.json",
        "the_wire_schema_rejects_what_the_producer_does_not_write",
        "sce-build/crates/emit/src/annotation_overlay.rs",
    ),
];

/// The field a surface names its producer in.
///
/// One name across surfaces is part of the contract: a consumer that
/// reads two surfaces from one run should not need a per-surface key
/// to answer the same question.
const ATTRIBUTION_FIELD: &str = "generator";

/// A SHA-256 in lowercase hex, the digest of the producer's sources, or
/// the `unavailable` a build that could not read them carries.
///
/// The required-key check alone is satisfied by any string. A stamp
/// whose shape is unconstrained can hold a value that names nothing
/// and still pass — which is exactly how this surface failed: it
/// carried `CARGO_PKG_VERSION`, the crate version the manifest
/// schema's own `generator` description calls out as identifying
/// "nothing on its own" because it is frozen pre-1.0. A commit is
/// refused too: it names a committed state rather than the sources a
/// build compiled, and stamped into a build output it makes every
/// commit a new output when nothing the output is made from changed.
const ATTRIBUTION_PATTERN: &str = "^([0-9a-f]{64}|unavailable)$";

/// Surfaces that deliberately do not carry the stamp: `(surface, reason,
/// the sentence of SCE_WIRE_CONTRACTS.md that states the reason)`.
///
/// An exemption is a claim, so it is registered rather than assumed,
/// and the test below checks it in both directions: an exempt surface
/// must NOT carry the field (otherwise this list is stale), and the
/// registry must state the reason where consumers read it. Each exemption
/// names its own sentence, so a second one cannot pass on the first's.
const ATTRIBUTION_EXEMPT: &[(&str, &str, &str)] = &[
    (
        "schemas/sce-sourcemap.v1.schema.json",
        "committed artifact: a generator stamp would move whenever any \
         generator source moved, so every change to the generator would \
         have to regenerate every sidecar with no byte of output changed. \
         source_hash identifies the inputs instead, and a consumer needing \
         the emitting generator reads it from the manifest of the run that \
         produced the sidecar, or from a lookup record naming it.",
        "sourcemap sidecar deliberately does",
    ),
    (
        "schemas/sce-saved-state.v1.schema.json",
        "written by generated code, which would have to embed the \
         generator's stamp: every committed machine and every shared fixture \
         would then change whenever a generator source did. What a saved \
         state must identify is what it restores into, and its `shape` does \
         that; the generator that built the machine is the build's to \
         record.",
        "saved state deliberately does",
    ),
    (
        "schemas/sce-saved-state.v2.schema.json",
        "format 2 is written by the same generated code as format 1, for the \
         same reason: every committed machine and every shared fixture would \
         change whenever a generator source did. Each session of the tree \
         carries the `shape` \
         of its own document, which is what it restores into.",
        "Format 2 of the saved state deliberately does",
    ),
    (
        "schemas/sce-saved-state.v3.schema.json",
        "format 3 is format 2's tree written by the same generated code, with \
         only the origin of its events changed: every committed machine and \
         every shared fixture would again change whenever a generator source \
         did. Each \
         session carries the `shape` of its own document, which is what it \
         restores into.",
        "Format 3 of the saved state deliberately does",
    ),
    (
        "schemas/sce-saved-state.v4.schema.json",
        "format 4 is format 3's tree written by the same generated code, with \
         only each host-run invocation's start number and each session's count \
         of them added: every committed machine and every shared fixture would \
         again change whenever a generator source did. Each session carries \
         the `shape` of its \
         own document, which is what it restores into.",
        "Format 4 of the saved state deliberately does",
    ),
    (
        "schemas/sce-saved-state.v5.schema.json",
        "format 5 is format 4's tree written by the same generated code, with \
         only the root's incarnation added: every committed machine and every \
         shared fixture would again change whenever a generator source did. \
         Each session carries the `shape` of its own document, which is what \
         it restores into.",
        "Format 5 of the saved state deliberately does",
    ),
    (
        "schemas/sce-authoring-profile.v1.schema.json",
        "written by the specification's owner, not emitted by SCE: there is \
         no run to stamp, and a generator stamp the owner never chose would sit in a \
         file whose bytes are what an acceptance record pins, so every \
         regeneration would change the digest that names the profile. What \
         identifies a profile is its own sha256, which the manifest and the \
         acceptance record both carry.",
        "authoring profile deliberately does",
    ),
    (
        "schemas/sce-scenario-set.v1.schema.json",
        "written by the specification's owner, or proposed by an AI client for \
         the owner to confirm, and never emitted by SCE: there is no run to \
         stamp, and a generator stamp nobody chose would sit in a file whose bytes an \
         acceptance can pin. What identifies a scenario set is its own sha256, \
         and the specification it quotes is named by `specification.doc_id` \
         and `rev`.",
        "scenario set deliberately does",
    ),
    (
        "schemas/sce-observation-trace.v1.schema.json",
        "written by an engine driver, a program separate from SCE, and never \
         emitted by SCE itself: there is no SCE run to stamp, and the \
         producer a consumer needs to know is the driver, which the trace \
         names in `engine`. What ties a trace to what it was taken against is \
         the digest of the scenario set in `scenario_set.sha256`.",
        "observation trace deliberately does",
    ),
    (
        "schemas/sce-transition-table.v1.schema.json",
        "the rows carry no stamp: the export is diffed across generator \
         changes, so a stamp on every line would change every line of it. The \
         stamp rides \
         on the one `header` record, which `--header` adds and which is what \
         ties an export to a machine; its `source_hash` identifies the \
         inputs.",
        "transition table deliberately does",
    ),
    (
        "schemas/sce-payload-schema.v1.schema.json",
        "a constant of committed generated units: a generator stamp would \
         change every committed tree whenever a generator source moved. Its \
         `x-sce-source-hash`, the source-hash of the files it is written \
         into, names its inputs instead, as the sourcemap sidecar's \
         `source_hash` does.",
        "payload schema deliberately does",
    ),
    (
        "schemas/sce-ttcn3-types-manifest.v1.schema.json",
        "written beside the types module it describes, as part of an export \
         a consumer commits and regenerates expecting no diff: a generator \
         stamp would change it on every generator change with no type changed. \
         It states the \
         structure of the module and nothing of the run; the module's header \
         names its inputs.",
        "TTCN-3 types manifest deliberately does",
    ),
    (
        "schemas/sce-ttcn3-witness.v1.schema.json",
        "written beside the two modules it relates the documents to, as part \
         of an export a consumer commits and regenerates expecting no diff: a \
         generator stamp would change it on every generator change with no \
         construct changed. It states the correspondence and nothing of the \
         run; the \
         modules' headers name their inputs.",
        "TTCN-3 correspondence witness deliberately does",
    ),
    (
        "schemas/sce-test-log.v1.schema.json",
        "compared byte for byte with the log the TTCN-3 side writes of the \
         same run (docs/adr/0091, C3): a stamp names the producer, which \
         differs between the two sides, so two runs that agree would write \
         two logs that differ. It states the run and nothing of who ran it.",
        "test log deliberately does",
    ),
    (
        "schemas/sce-test-trace.v1.schema.json",
        "written by hand for the corpus or by the downstream lane's \
         recorder, never by a run of SCE, so there is no SCE run to stamp; \
         and both sides of a comparison replay the one file, so a stamp of \
         either side would name a producer the other is not.",
        "recorded input trace deliberately does",
    ),
    (
        "schemas/sce-test-run-frame.v1.schema.json",
        "a frame of an exchange whose first frame, `hello`, carries the stamp: \
         one process writes every frame of a stream, so the stamp on each \
         record of a run would say the same thing again at every line.",
        "test run frame deliberately does",
    ),
    (
        "schemas/sce-test-run-request.v1.schema.json",
        "written by a test manager, a program separate from SCE, and never \
         emitted by SCE: there is no SCE run to stamp, and the executable that \
         reads it needs only the protocol it is of, which it names.",
        "test run request deliberately does",
    ),
    (
        "schemas/sce-mesh-checkpoint.v1.schema.json",
        "written by a host core while it runs, many times a second, and read \
         back by a later build of the same program after a crash: what a \
         restore must know is that it reads the format (`format`) and that \
         the saved tree fits the machine (the state's `shape`), and the \
         build of the writer is the host's to record. A stamp would \
         also make two checkpoints of the same state differ by build.",
        "Mesh checkpoint deliberately does",
    ),
    (
        "schemas/sce-formal-models.v1.schema.json",
        "written by hand by the repository that owns the models, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal models manifest deliberately does",
    ),
    (
        "schemas/sce-formal-proofs.v1.schema.json",
        "written by hand by the repository that owns the proofs, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal proofs manifest deliberately does",
    ),
    (
        "schemas/sce-formal-seams.v1.schema.json",
        "written by hand by the repository that owns the bodies, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal seams manifest deliberately does",
    ),
    (
        "schemas/sce-formal-traces.v1.schema.json",
        "written by hand by the repository that owns the runs, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal traces manifest deliberately does",
    ),
    (
        "schemas/sce-observed-run.v1.schema.json",
        "written by whatever stands at a chart's boundary, a host, a log or a \
         person, never by a run of SCE, so there is no SCE run to stamp; who \
         observed the run is named in `observer`, and the judge that reads it \
         is named by the revision the repository pins.",
        "observed run deliberately does",
    ),
    (
        "schemas/sce-event-run.v1.schema.json",
        "written by a repository's recorder or by hand, a line an event, \
         never by a run of SCE, so there is no SCE run to stamp; the header \
         says what the recorder knew, and the judge that reads the run is \
         named by the revision the repository pins.",
        "event run deliberately does",
    ),
    (
        "schemas/sce-formal-toolchain.v1.schema.json",
        "the file the build compiles in, printed as it is: the pins are the \
         revision's, which a consumer already pins, and a stamp would move a \
         cache key keyed on the output with every build of an unchanged pin.",
        "formal toolchain deliberately does",
    ),
    (
        "schemas/sce-formal-quantities.v1.schema.json",
        "written by hand by the repository that owns the models, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal quantities manifest deliberately does",
    ),
    (
        "schemas/sce-sim-schedule.v1.schema.json",
        "compared byte for byte between the hosts of two lanes and between \
         two runs of one seed; a stamp names the producer, which differs \
         between the lanes, so two hosts that agree would write two \
         schedules that differ.",
        "sim schedule deliberately does",
    ),
    (
        "schemas/sce-formal-paths.v1.schema.json",
        "a committed artifact: a generator stamp, or a digest of the generator \
         that chose it, would move every suite kept beside its documents \
         whenever a generator source moved though no path did. Its digests \
         name the documents it was chosen for, and a generator that would \
         choose other paths is found by choosing them again and holding the \
         suite to the one kept.",
        "formal paths suite deliberately does",
    ),
    (
        "schemas/sce-formal-allowlist.v1.schema.json",
        "written by hand by the repository whose files it allows, never by a \
         run of SCE, so there is no SCE run to stamp; the judge that reads it \
         is named by the revision the repository pins.",
        "formal allowlist manifest deliberately does",
    ),
    (
        "schemas/sce-limits.v1.schema.json",
        "written by hand by the repository that owns the build, never by a \
         run of SCE, so there is no SCE run to stamp; the commands that read \
         it are named by the revision the repository pins.",
        "limits file deliberately does",
    ),
    (
        "tools/authoring/schema/extraction.v1.schema.json",
        "named by its revision, the SHA-256 of its canonical text, and kept by \
         that hash in the specs folder: a stamp of the tools that read it would \
         give two readings of one document by two releases of the tools two \
         names though their blocks are the same. It names its extractor and \
         that extractor's version instead.",
        "authoring extraction deliberately does",
    ),
    (
        "tools/authoring/schema/conversion.v1.schema.json",
        "named by its revision, the SHA-256 of its canonical text, and kept by \
         that hash: a stamp of the tools would rename a conversion whose blocks \
         did not change. It names its converter, by kind, name and version, \
         instead.",
        "authoring conversion deliberately does",
    ),
    (
        "tools/authoring/schema/scope.v1.schema.json",
        "the owner's choice of blocks, named by its revision and by the \
         extraction it is of: there is no run to stamp, and a stamp would \
         rename the same choice.",
        "authoring scope deliberately does",
    ),
    (
        "tools/authoring/schema/ledger.v1.schema.json",
        "the owner's division, saved as a chain of ledgers each named by its \
         own digest: there is no run to stamp, and a stamp would give the same \
         division a second name and move the head of the chain with nothing \
         divided differently.",
        "authoring ledger deliberately does",
    ),
    (
        "tools/authoring/schema/ledger-report.v1.schema.json",
        "printed by the authoring tools, which are not built and so have no \
         digest of the sources a build compiled (policy item 2); the host that \
         runs `check-ledger` pins the tools it runs, and the report names the \
         extraction and the ledger it counted by their revisions.",
        "ledger report deliberately does",
    ),
    (
        "tools/authoring/schema/carry-report.v1.schema.json",
        "printed by the authoring tools, which are not built and so have no \
         digest of the sources a build compiled (policy item 2); the host that \
         runs `carry-ledger` pins the tools it runs, and the report names both \
         extractions and the draft ledger by their revisions.",
        "carry report deliberately does",
    ),
    (
        "schemas/sce-formal-grandfathered.v1.schema.json",
        "a committed artifact the generator writes where a kind's derivation \
         is introduced and that only shrinks after: a generator stamp would \
         move the list whenever a generator source moved though no entry did. \
         Its entries name obligations, which name their documents, and the \
         judge holds each to the derivation of the revision the repository \
         pins.",
        "grandfather list deliberately does",
    ),
    (
        "schemas/sce-formal-executors.v1.schema.json",
        "written by hand by the repository whose judge trusts the keys it \
         names, never by a run of SCE, so there is no SCE run to stamp; the \
         judge that reads it is named by the revision the repository pins.",
        "executors file deliberately does",
    ),
    (
        "schemas/sce-log-decoding.v1.schema.json",
        "the catalog is a committed file of the runtime and the name table a \
         file of every committed generated Rust tree: a generator stamp would \
         move each whenever a generator source moved though no event and no \
         name did. The catalog names its `provider` and `v`, and a name \
         table its machine and the `source_hash` of the files it is read \
         with.",
        "log decoding documents deliberately do",
    ),
];

/// Lower bound on surfaces that must actually be checked for a stamp.
/// Without it, an exemption list that grew to cover everything would
/// leave this test asserting nothing while still passing.
const MIN_ATTRIBUTED_SURFACES: usize = 4;

/// Every JSON surface names the generator that produced it.
///
/// Registry policy 1 makes pinning a specific SCE commit the
/// consumer's obligation while a surface is `pre-release`, and rules
/// out relying on "a version number alone"; policy 2 answers that
/// obligation from the payload side, with the digest of the producer's
/// sources that the pinned build reports too. Nothing enforced either.
///
/// The three checks that did exist — status header, instance
/// validation, negative validation — all stayed green on a surface
/// whose stamp was optional and held a crate version, because none of
/// them looks at attribution. The failure path is where it costs: a
/// rejected run writes no manifest at all, so a payload that cannot
/// name its producer cannot be attributed by a second invocation
/// either.
#[test]
fn every_json_surface_names_the_generator_that_produced_it() {
    let registry = read("SCE_WIRE_CONTRACTS.md");
    let mut attributed = 0usize;

    for rel in JSON_SURFACES {
        let parsed: serde_json::Value =
            serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("{rel} invalid JSON: {e}"));
        let field = parsed
            .get("properties")
            .and_then(|p| p.get(ATTRIBUTION_FIELD));

        if let Some((_, reason, sentence)) = ATTRIBUTION_EXEMPT.iter().find(|(s, _, _)| s == rel) {
            assert!(
                field.is_none(),
                "{rel} is registered as exempt from the `{ATTRIBUTION_FIELD}` \
                 stamp but declares it. Drop the exemption from \
                 ATTRIBUTION_EXEMPT and from SCE_WIRE_CONTRACTS.md, or drop \
                 the field. Reason on record: {reason}",
            );
            assert!(
                registry.contains(sentence),
                "SCE_WIRE_CONTRACTS.md must state why {rel} carries no \
                 `{ATTRIBUTION_FIELD}` — an exemption a consumer cannot read \
                 is indistinguishable from an oversight.",
            );
            continue;
        }

        let required: Vec<&str> = parsed
            .get("required")
            .and_then(|r| r.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        assert!(
            required.contains(&ATTRIBUTION_FIELD),
            "{rel} must require `{ATTRIBUTION_FIELD}`. Registry policy 1 \
             tells consumers to pin a specific SCE commit while a surface \
             is pre-release and rules out relying on a version number \
             alone; a stamp a producer MAY omit cannot discharge that. \
             Either add it, or register an exemption with its reason in \
             ATTRIBUTION_EXEMPT and SCE_WIRE_CONTRACTS.md.",
        );
        assert_eq!(
            field
                .and_then(|f| f.get("pattern"))
                .and_then(|p| p.as_str()),
            Some(ATTRIBUTION_PATTERN),
            "{rel}: `{ATTRIBUTION_FIELD}` must constrain its shape to \
             {ATTRIBUTION_PATTERN:?}. A required string with no pattern is \
             satisfied by a value that identifies nothing.",
        );
        attributed += 1;
    }

    assert!(
        attributed >= MIN_ATTRIBUTED_SURFACES,
        "only {attributed} surface(s) were checked for a producer stamp, \
         below the {MIN_ATTRIBUTED_SURFACES} on record. Either the surface \
         list stopped being read or the exemption list swallowed it — \
         both leave this guard certifying nothing.",
    );
}

/// Whether `body`, the text of `file`, declares the test `test_fn`: a Rust
/// test as `fn`, and a test of the Python authoring tools as `def`, in the
/// language its file is written in.
fn declares_test(file: &str, body: &str, test_fn: &str) -> bool {
    let keyword = if file.ends_with(".py") { "def" } else { "fn" };
    body.contains(&format!("{keyword} {test_fn}("))
}

/// Every schema the reverse walk takes as no surface is one: it declares no
/// stability status, it is no surface as well, and the registry names it
/// where it says why. A schema that gained a status here would be claiming
/// a promise no row records.
#[test]
fn a_schema_that_is_no_surface_declares_no_status_and_is_named_in_the_registry() {
    let registry = read("SCE_WIRE_CONTRACTS.md");
    for (rel, why) in NOT_SURFACES {
        let parsed: serde_json::Value =
            serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("{rel} invalid JSON: {e}"));
        assert!(
            parsed.get("x-sce-schema-status").is_none(),
            "{rel} declares a stability status but is listed in NOT_SURFACES \
             ({why}). Make it a surface (JSON_SURFACES, a row, its tests) or \
             drop the status.",
        );
        assert!(
            !JSON_SURFACES.contains(rel),
            "{rel} is both a surface and listed as no surface",
        );
        let filename = Path::new(rel)
            .file_name()
            .and_then(|f| f.to_str())
            .expect("schema path has a filename");
        assert!(
            registry.contains(filename),
            "SCE_WIRE_CONTRACTS.md must name {filename:?} among the schemas \
             that are no surface, with why ({why})",
        );
    }
}

/// Every JSON surface can be shown refusing something, and every test
/// the negative table names still exists where it says it does.
#[test]
fn every_json_surface_has_a_negative_validation_test() {
    for rel in JSON_SURFACES {
        assert!(
            NEGATIVE_VALIDATION
                .iter()
                .any(|(surface, _, _)| surface == rel),
            "{rel} has no negative-validation test. A positive sweep \
             alone proves only that everything is accepted — add a case \
             that mutates one field of a known-valid record and asserts \
             the schema rejects it, then register it here and in \
             SCE_WIRE_CONTRACTS.md.",
        );
    }

    for (surface, test_fn, file) in NEGATIVE_VALIDATION {
        let body = read(file);
        assert!(
            declares_test(file, &body, test_fn),
            "{file} no longer declares `{test_fn}` (registered as \
             the negative-validation test for {surface}). Update the \
             NEGATIVE_VALIDATION table and SCE_WIRE_CONTRACTS.md.",
        );
    }
}

/// Every JSON surface has at least one instance-validation test, and
/// every test the table names still exists where it says it does.
///
/// Without the first half a new surface can register, declare a
/// status, and never have one artifact checked against its schema.
/// Without the second the table decays into names that moved.
#[test]
fn every_json_surface_has_an_instance_validation_test() {
    for rel in JSON_SURFACES {
        assert!(
            INSTANCE_VALIDATION
                .iter()
                .any(|(surface, _, _)| surface == rel),
            "{rel} has no instance-validation test. A surface whose \
             schema no produced artifact is checked against is a \
             document, not a contract — add a test that runs emitted \
             records through it and register the test here and in \
             SCE_WIRE_CONTRACTS.md.",
        );
    }

    for (surface, test_fn, file) in INSTANCE_VALIDATION {
        let body = read(file);
        assert!(
            declares_test(file, &body, test_fn),
            "{file} no longer declares `{test_fn}` (registered as \
             the instance-validation test for {surface}). Update the \
             INSTANCE_VALIDATION table and SCE_WIRE_CONTRACTS.md.",
        );
    }
}

/// The registry names the same tests this table does.
///
/// The doc-as-contract rule cuts both ways: a reader of
/// `SCE_WIRE_CONTRACTS.md` decides how much to trust a surface partly
/// from which tests cover it, so a name that drifts out of the code
/// has to fail here rather than mislead there.
#[test]
fn registry_names_every_instance_validation_test() {
    let registry = read("SCE_WIRE_CONTRACTS.md");
    for (surface, test_fn, _) in INSTANCE_VALIDATION {
        assert!(
            registry.contains(test_fn),
            "SCE_WIRE_CONTRACTS.md must name the instance-validation \
             test for {surface}; missing {test_fn:?}",
        );
    }
    for (surface, test_fn, _) in NEGATIVE_VALIDATION {
        assert!(
            registry.contains(test_fn),
            "SCE_WIRE_CONTRACTS.md must name the negative-validation \
             test for {surface}; missing {test_fn:?}",
        );
    }
}

/// Every surface file points back at the registry.
///
/// The reverse of `registry_lists_every_surface`, and the direction a
/// consumer actually travels: they hold one schema file, read
/// `x-sce-schema-status: pre-release` on it, and need somewhere to
/// learn what that obliges them to do. §8.1 tells them to pin a
/// commit — a sentence that lives in the registry, not in the schema.
///
/// Six of the seven surfaces carried the pointer and the diagnostic
/// schema, the most-read one, did not. A convention six files follow
/// is not a contract; nothing was going to notice the seventh.
#[test]
fn every_surface_points_at_the_registry() {
    const REGISTRY: &str = "SCE_WIRE_CONTRACTS.md";
    let mut checked = 0usize;
    for rel in JSON_SURFACES.iter().chain(XSD_SURFACES.iter()) {
        checked += 1;
        let body = read(rel);
        assert!(
            body.contains(REGISTRY),
            "{rel} declares a stability status but never names {REGISTRY}, so a \
             consumer holding only this file has no route to the policy the \
             status belongs to. Say where the shared policy lives, as the \
             other surfaces do.",
        );
    }
    assert!(
        checked >= MIN_DISCOVERED_SURFACES,
        "only {checked} surface(s) checked; the declared lists shrank and this \
         guard would pass on almost nothing",
    );
}

#[test]
fn registry_lists_every_surface() {
    let registry = read("SCE_WIRE_CONTRACTS.md");
    for rel in JSON_SURFACES.iter().chain(XSD_SURFACES.iter()) {
        let filename = Path::new(rel)
            .file_name()
            .and_then(|f| f.to_str())
            .expect("surface path has a filename");
        assert!(
            registry.contains(filename),
            "SCE_WIRE_CONTRACTS.md must list every wire surface; missing {filename:?}",
        );
    }
}
