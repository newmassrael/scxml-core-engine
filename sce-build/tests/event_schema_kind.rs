//! NL→IR Mapping Roadmap Item C1 Path A — EventSchema kind
//! integration tests.
//!
//! Drives the receive-side typecheck, send-side typecheck, and mesh
//! cross-machine validator through the production orchestrator
//! (`compile_scxml_with_imports`) for the fixture catalogue
//! catalogued in design RFC §3 DL-10'. Each test
//! copies the relevant fixture files into a tempdir, invokes the
//! orchestrator, and asserts the expected outcome:
//!
//!   * Positive fixtures (minimal / multi-field / cross-doc with
//!     enum import / send-typed payload / mesh-matched) compile
//!     cleanly to Rust source.
//!   * Negative fixtures route through the typed [`ValidationError`]
//!     / [`DeployError`] variants reused per Item 4 precedent or
//!     introduced by the EventSchema kind:
//!       - unknown receive field → CrossKindFieldNotFound
//!         (with did-you-mean candidates)
//!       - receive type mismatch → CrossKindTypeMismatch
//!       - builtin event         → EventSchemaOnBuiltinEvent
//!       - unknown send param    → EventPayloadFieldUnknown
//!         (with did-you-mean candidates)
//!       - send leaves out fields → EventPayloadFieldMissing
//!       - send type mismatch    → CrossKindTypeMismatch
//!       - mesh sender-only      → DeployError::EventSchemaMismatch
//!         (reason=SenderOnly)
//!
//! Fixtures live in `sce-build/tests/fixtures/event_schema/`. The
//! orchestrator pass that runs the receive/send-side validators is
//! wired in `compile_scxml_with_imports` between pass-2 SCXML parsing
//! and the worker/BC cross-doc validators; the mesh DL-7' validator
//! is wired in the deploy-aware path after
//! `validate_stateless_accept_externs`.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use sce_build::compile_scxml_with_imports;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

const FIXTURES_DIR: &str = "tests/fixtures/event_schema";

fn template_dir() -> PathBuf {
    sce_build::find_template_dir_for(Language::Rust)
}

fn default_options() -> ForgeCompileOptions {
    ForgeCompileOptions::default()
}

/// Copy the named fixture files from the canonical fixture directory
/// into the tempdir. Returns absolute paths in the same order the
/// names were supplied so callers can build the orchestrator
/// `scxml_files` / `forge_files` slices without re-deriving the
/// paths.
fn stage_fixtures(dst: &Path, names: &[&str]) -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    names
        .iter()
        .map(|name| {
            let src = manifest_dir.join(FIXTURES_DIR).join(name);
            let dst_path = dst.join(name);
            fs::copy(&src, &dst_path)
                .unwrap_or_else(|e| panic!("copy fixture {name}: {e} (src={src:?})"));
            dst_path
        })
        .collect()
}

/// Invoke the orchestrator with `scxml_files` + `forge_files` slices
/// derived from the staged paths. Returns the same shape as
/// `compile_scxml_with_imports` — Ok of generated outputs on success,
/// `Located<ForgeError>` on failure.
fn run(
    scxml_paths: &[&Path],
    forge_paths: &[&Path],
) -> Result<Vec<(String, sce_build::generator::GeneratedOutput)>, Located<ForgeError>> {
    compile_scxml_with_imports(
        scxml_paths,
        forge_paths,
        &template_dir(),
        Language::Rust,
        &default_options(),
        None,
    )
}

// ─── Positive: minimal schema + primitive-typed receive-side cond ───

#[test]
fn positive_minimal_event_schema_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "statechart_minimal.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    let outputs = run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect("orchestrator should accept minimal schema + statechart");
    assert!(
        !outputs.is_empty(),
        "expected at least one generated output for the statechart"
    );
}

// ─── Positive: multi-field schema exercising distinct typed axes ───

#[test]
fn positive_multi_field_schema_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_multi.scxml",
            "statechart_multi_field.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect("orchestrator should accept multi-field schema + statechart");
}

// ─── Positive: cross-doc enum import (schema imports an Enum kind) ──

#[test]
fn positive_cross_doc_enum_import_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "statechart_cross_doc.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect("orchestrator should accept cross-doc enum schema + statechart");
}

// ─── Negative: unknown _event.data.<field> reference ───

#[test]
fn negative_unknown_field_rejects_with_did_you_mean() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "statechart_unknown_field.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    let err = run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect_err("orchestrator should reject statechart with unknown _event.data field");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindFieldNotFound {
                importing_kind: _,
                importing_name: _,
                alias,
                field,
                imported_kind: _,
                imported_name: _,
                candidates,
            } => {
                assert_eq!(alias, "_event.data");
                assert_eq!(field, "status");
                assert!(
                    candidates.iter().any(|c| c == "elapsed_ms"),
                    "expected did-you-mean candidate `elapsed_ms`, got {candidates:?}"
                );
            }
            other => panic!("expected CrossKindFieldNotFound, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Negative: comparison type-mismatch (uint32 vs string literal) ───

#[test]
fn negative_type_mismatch_rejects_with_typed_diagnostic() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "statechart_type_mismatch.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    let err = run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect_err("orchestrator should reject statechart with uint32-vs-string comparison");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field,
                found,
                expected,
                observed,
                ..
            } => {
                assert_eq!(field, "elapsed_ms");
                assert_eq!(found, "a string literal");
                assert_eq!(expected, "uint32");
                // The operand as the author wrote it — what the wire
                // reports as `actual`.
                assert_eq!(observed.as_deref(), Some("'forty-two'"));
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Positive: bytes-field schema + by-value equality guard ───
//     RFC rfc-eventschema-bytes-guard.md §bytesguard-3 — the gate is flipped, so a
//     bytes field is payload-eligible and an equality guard against a
//     printable-ASCII literal compiles (lowers natively on all six).

#[test]
fn positive_bytes_event_schema_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &["schema_signal_bytes.scxml", "statechart_bytes.scxml"],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect("orchestrator should accept bytes schema + equality guard");
}

// ─── Negative: ordering operator on a bytes operand (RFC §bytesguard-3 B3) ───

#[test]
fn negative_bytes_ordering_rejects_with_typed_diagnostic() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_signal_bytes.scxml",
            "negative_statechart_bytes_ordering.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    let err = run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect_err("orchestrator should reject an ordering operator on a bytes field");
    // On the operator itself — row 18 holds `&lt;` at column 63 and a `<`
    // only as the `<transition` bracket, which is what a record naming the
    // decoded `<` on that row used to send a consumer to.
    assert_eq!(
        (err.location.line, err.location.col),
        (Some(18), Some(63)),
        "{err:?}"
    );
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::BytesComparisonNotEquality {
                field,
                op,
                observed,
                ..
            } => {
                assert_eq!(field, "raw");
                assert_eq!(op, "<");
                assert_eq!(observed.as_deref(), Some("&lt;"));
            }
            other => panic!("expected BytesComparisonNotEquality, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Negative: a guard continued over several rows ───

/// A refusal of a piece of a guard is placed on the row that piece sits
/// on, which a guard continued past its `<transition` row does not share
/// with the element — the record's `actual` and its `replace_one_of` fix
/// are only applicable there.
#[test]
fn negative_guard_continued_over_rows_is_refused_on_the_offending_row() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_signal_bytes.scxml",
            "negative_statechart_guard_continued_over_rows.scxml",
        ],
    );
    let err = run(&[staged[1].as_path()], &[staged[0].as_path()])
        .expect_err("orchestrator should reject the undeclared field");
    let source = fs::read_to_string(&staged[1]).expect("the staged fixture");
    let line = err.location.line.expect("a row") as usize;
    let col = err.location.col.expect("a column") as usize;
    let row = source.lines().nth(line - 1).expect("the row exists");
    assert!(
        row[col - 1..].starts_with("_event.data.missing"),
        "placed at {line}:{col}, which reads {row:?}"
    );
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindFieldNotFound { field, .. } => {
                assert_eq!(field, "missing");
            }
            other => panic!("expected CrossKindFieldNotFound, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Negative: non-printable-ASCII literal vs bytes field (RFC §bytesguard-3 B2) ─

#[test]
fn negative_bytes_non_ascii_literal_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_signal_bytes.scxml",
            "negative_statechart_bytes_non_ascii.scxml",
        ],
    );
    let schema_path = &staged[0];
    let scxml_path = &staged[1];
    let err = run(&[scxml_path.as_path()], &[schema_path.as_path()])
        .expect_err("orchestrator should reject a non-printable-ASCII bytes literal");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field, expected, ..
            } => {
                assert_eq!(field, "raw");
                assert_eq!(expected, "bytes");
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Negative: EventSchema declared against W3C built-in event ───

#[test]
fn negative_event_schema_on_builtin_event_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(dir.path(), &["schema_on_builtin_error.scxml"]);
    let schema_path = &staged[0];
    let err = run(&[], &[schema_path.as_path()])
        .expect_err("orchestrator should reject schema declared against `error.execution`");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::EventSchemaOnBuiltinEvent { event_name } => {
                assert_eq!(event_name, "error.execution");
            }
            other => panic!("expected EventSchemaOnBuiltinEvent, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── Schemaless fallback (DL-9'): statechart without schema
//     imports is unaffected by the validator ─────────────────────────

#[test]
fn schemaless_statechart_passes_unchanged() {
    // Statechart with a transition cond that reads `_event.data.X`
    // for an event with NO imported schema. The validator must
    // no-op (schemaless fallback) — the existing dynamic-payload
    // behavior of `_event.data` remains the contract.
    let dir = tempdir().expect("tempdir");
    let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="schemaless_statechart"
       version="1.0"
       initial="waiting"
       datamodel="ecmascript">
  <state id="waiting">
    <transition event="other.event" cond="_event.data.anything === 0" target="done"/>
  </state>
  <state id="done"/>
</scxml>
"##;
    let scxml_path = dir.path().join("schemaless_statechart.scxml");
    fs::write(&scxml_path, scxml).expect("write scxml");
    run(&[scxml_path.as_path()], &[])
        .expect("schemaless statechart should pass — DL-9' fallback no-ops the validator");
}

// ─── DL-4' send-side payload typecheck ───────────────────────────

/// Positive — `<send event="X"><param name="F" expr="...">` whose
/// `F` is declared on the schema and whose `expr` is a primitive
/// literal compatible with the field's declared `sce_type` passes
/// the send-side validator.
#[test]
fn positive_send_typed_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "statechart_send_typed.scxml",
        ],
    );
    run(&[staged[1].as_path()], &[staged[0].as_path()])
        .expect("orchestrator should accept typed send payload matching the schema");
}

/// Negative — `<param name="F">` whose `F` is NOT declared on the
/// schema surfaces `validation/event-payload-field-unknown` with the
/// schema's declared field surface as the closed `Fix::ReplaceOneOf`
/// candidate set.
#[test]
fn negative_send_extra_param_rejects_with_did_you_mean() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "negative_statechart_send_extra_param.scxml",
        ],
    );
    let err = run(&[staged[1].as_path()], &[staged[0].as_path()])
        .expect_err("orchestrator should reject statechart with unknown <param name>");
    // SCE_ERROR_CONTRACT.md §2.2: the record stands where the name it refuses
    // begins, `        <param name="` being 21 columns.
    assert_eq!(
        (err.location.line, err.location.col),
        (Some(21), Some(22)),
        "{err:?}"
    );
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::EventPayloadFieldUnknown {
                event_name,
                field,
                candidates,
                ..
            } => {
                assert_eq!(event_name, "job.completed");
                assert_eq!(field, "missing_field");
                assert!(
                    candidates.iter().any(|c| c == "elapsed_ms"),
                    "expected did-you-mean candidate `elapsed_ms`, got {candidates:?}"
                );
            }
            other => panic!("expected EventPayloadFieldUnknown, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// A statechart under `datamodel` that imports the schema of the file
/// `schema` and says `said` as it enters its one state, which takes the event of
/// either schema a test gives: a session's send to itself that no transition
/// takes is refused as discarded.
fn saying(datamodel: &str, schema: &str, said: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="working" datamodel="{datamodel}" name="saying">
  <sce:import src="{schema}" kind="event-schema" as="Said"/>
  <datamodel>
    <data id="job_id" sce:type="string[64]" expr="'j1'"/>
  </datamodel>
  <state id="working">
    <onentry>
      {said}
    </onentry>
    <transition event="job.completed reading.taken" type="internal"/>
  </state>
</scxml>
"#
    )
}

/// What the build says of [`saying`] beside `text` in the file `schema`.
fn said_beside(datamodel: &str, (schema, text): (&str, &str), said: &str) -> Built {
    let dir = tempdir().expect("tempdir");
    let schema_path = dir.path().join(schema);
    fs::write(&schema_path, text).expect("write the schema");
    let path = dir.path().join("saying.scxml");
    fs::write(&path, saying(datamodel, schema, said)).expect("write the statechart");
    run(&[path.as_path()], &[schema_path.as_path()])
}

/// The schema of three scalars, by its file.
fn three_scalars() -> (&'static str, String) {
    let name = "schema_job_completed_multi.scxml";
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURES_DIR)
        .join(name);
    (name, fs::read_to_string(path).expect("read the schema"))
}

/// docs/adr/0086, section 10.1: every delivery of an event carries each field of
/// its schema's first revision, so a `<send>` that leaves one out, a scalar as
/// any other, is refused where it is read and each such field named at once.
/// Red if a scalar left out builds, whose every delivery the receiver refuses.
#[test]
fn negative_send_that_leaves_fields_out_names_each_of_them() {
    let (name, schema) = three_scalars();
    for datamodel in ["ecmascript", "sce-static"] {
        let err = said_beside(
            datamodel,
            (name, &schema),
            r#"<send event="job.completed"><param name="retried" expr="true"/></send>"#,
        )
        .expect_err("a delivery of the send lacks two fields");
        // The record stands where the send begins, six columns in.
        assert_eq!(
            (err.location.line, err.location.col),
            (Some(10), Some(7)),
            "{err:?}"
        );
        let records = err.error.to_diagnostics();
        assert_eq!(records.len(), 1, "{records:?}");
        let record = &records[0];
        assert_eq!(
            record.code.as_str(),
            "validation/event-payload-field-missing"
        );
        assert_eq!(
            record.expected.as_deref(),
            Some(["elapsed_ms".to_string(), "job_id".to_string()].as_slice())
        );
        assert!(record.fix.is_none(), "{record:?}");
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::EventPayloadFieldMissing {
                    event_name, fields, ..
                } => {
                    assert_eq!(event_name, "job.completed");
                    assert_eq!(fields, ["elapsed_ms", "job_id"]);
                }
                other => panic!("expected EventPayloadFieldMissing, got {other:?}"),
            },
            other => panic!("expected Validation error, got {other:?}"),
        }
    }
}

/// Every way a send has of giving a field counts, a `namelist` name as a
/// `<param>`; a field a later revision added may be left out, since a receiver
/// reads its default (docs/adr/0086, section 10.2); and a `<raise>`, which
/// carries no data to any peer, is held to none. Red if the rule reads the
/// `<param>`s alone, asks every declared field or asks a `<raise>`.
#[test]
fn positive_send_that_gives_the_first_revisions_fields_builds() {
    let (name, schema) = three_scalars();
    let given = r#"<send event="job.completed" namelist="job_id"><param name="elapsed_ms" expr="500"/><param name="retried" expr="true"/></send>"#;
    said_beside("sce-static", (name, &schema), given).expect("a namelist's name gives its field");
    said_beside(
        "ecmascript",
        (name, &schema),
        r#"<raise event="job.completed"/>"#,
    )
    .expect("a raise carries no data");

    let grown = reading_schema("schema_reading", 2, &[LEVEL, URGENT]);
    let reading = ("schema_reading.scxml", grown.as_str());
    said_beside(
        "sce-static",
        reading,
        r#"<send event="reading.taken"><param name="level" expr="4"/></send>"#,
    )
    .expect("`urgent` is a field the second revision added");
    said_beside(
        "sce-static",
        reading,
        r#"<send event="reading.taken"><param name="urgent" expr="true"/></send>"#,
    )
    .expect_err("`level` is a field of the first");
}

/// An optional field of the first revision is carried too, as `null` where it
/// has no value, so a send that says nothing of it is refused; a variable of its
/// type gives it. Red if a field is taken as left out for being optional.
#[test]
fn negative_send_that_leaves_an_optional_field_out_is_refused() {
    let schema = reading_schema(
        "schema_reading",
        1,
        &[
            LEVEL,
            r#"<data id="note" sce:type="optional&lt;uint8&gt;" sce:direction="in"/>"#,
        ],
    );
    let reading = ("schema_reading.scxml", schema.as_str());
    let err = said_beside(
        "sce-static",
        reading,
        r#"<send event="reading.taken"><param name="level" expr="4"/></send>"#,
    )
    .expect_err("a delivery of the send lacks `note`");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::EventPayloadFieldMissing { fields, .. } => {
                assert_eq!(fields, ["note"]);
            }
            other => panic!("expected EventPayloadFieldMissing, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Negative — `<param name="F" expr="literal">` whose literal type
/// does not unify with the field's declared `sce_type` surfaces
/// `validation/cross-kind-type-mismatch` (reused per Item 4
/// precedent — same code, distinct typed message context).
#[test]
fn negative_send_type_mismatch_rejects_with_typed_diagnostic() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "negative_statechart_send_type_mismatch.scxml",
        ],
    );
    let err = run(&[staged[1].as_path()], &[staged[0].as_path()])
        .expect_err("orchestrator should reject statechart with string-vs-uint32 param");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field,
                found,
                expected,
                alias,
                observed,
                ..
            } => {
                assert_eq!(field, "elapsed_ms");
                assert_eq!(found, "a string literal");
                assert_eq!(expected, "uint32");
                assert_eq!(observed.as_deref(), Some("'not-a-number'"));
                // Send-side alias names the offending action shape
                // so the diagnostic message distinguishes it from
                // the receive-side `_event.data` alias.
                assert!(
                    alias.contains("send") && alias.contains("job.completed"),
                    "expected alias to name the <send event=\"job.completed\"> site, got {alias:?}"
                );
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

// ─── DL-7' mesh cross-machine schema validation ──────────────────

fn run_with_deploy(
    scxml_paths: &[&Path],
    forge_paths: &[&Path],
    deploy: &sce_build::mesh::deploy::DeployConfig,
) -> Result<Vec<(String, sce_build::generator::GeneratedOutput)>, Located<ForgeError>> {
    compile_scxml_with_imports(
        scxml_paths,
        forge_paths,
        &template_dir(),
        Language::Rust,
        &default_options(),
        Some(deploy),
    )
}

fn stage_deploy(dst: &Path, name: &str) -> sce_build::mesh::deploy::DeployConfig {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src = manifest_dir.join(FIXTURES_DIR).join(name);
    let dst_path = dst.join(name);
    fs::copy(&src, &dst_path).unwrap_or_else(|e| panic!("copy {name}: {e}"));
    sce_build::mesh::deploy::parse_deploy(&dst_path).expect("parse deploy yaml")
}

/// Positive — two machines on a mesh both import the same schema
/// document; mesh validator finds the two declared alike and
/// accepts.
#[test]
fn positive_mesh_matched_compiles() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "mesh_sender_matched.scxml",
            "mesh_receiver_matched.scxml",
        ],
    );
    let deploy = stage_deploy(dir.path(), "mesh_matched_deploy.yaml");
    run_with_deploy(
        &[staged[1].as_path(), staged[2].as_path()],
        &[staged[0].as_path()],
        &deploy,
    )
    .expect("mesh validator should accept matching schemas across machines");
}

/// Negative — sender imports a schema for `job.completed`; receiver
/// declares no schema for it. Mesh validator rejects with
/// `mesh/event-schema-mismatch` reason=SenderOnly.
#[test]
fn negative_mesh_sender_only_rejects() {
    use sce_build::mesh::error::{DeployError, EventSchemaMismatchReason, MeshError};
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "schema_job_completed_minimal.scxml",
            "negative_mesh_sender_only.scxml",
            "negative_mesh_receiver_schemaless.scxml",
        ],
    );
    let deploy = stage_deploy(dir.path(), "negative_mesh_mismatch_deploy.yaml");
    let err = run_with_deploy(
        &[staged[1].as_path(), staged[2].as_path()],
        &[staged[0].as_path()],
        &deploy,
    )
    .expect_err("mesh validator should reject partial-coverage schema across machines");
    match err.error {
        ForgeError::Mesh(carried) => match carried.downcast_ref::<MeshError>() {
            Some(MeshError::Deploy(boxed_deploy)) => match boxed_deploy.as_ref() {
                DeployError::EventSchemaMismatch {
                    event_name,
                    sender_machine,
                    receiver_machine,
                    reason,
                } => {
                    assert_eq!(event_name, "job.completed");
                    assert_eq!(sender_machine, "alpha");
                    assert_eq!(receiver_machine, "beta");
                    assert!(
                        matches!(reason, EventSchemaMismatchReason::SenderOnly),
                        "expected SenderOnly, got {reason:?}"
                    );
                }
                other => panic!("expected EventSchemaMismatch, got {other:?}"),
            },
            other => panic!("expected MeshError::Deploy, got {other:?}"),
        },
        other => panic!("expected Mesh error, got {other:?}"),
    }
}

// ─── docs/adr/0044: two builds of one deployment on one network ──
//
// The devices of one deployment do not all run one build while it is
// upgraded, so a sender and a receiver may hold two revisions of one
// schema: the older one's delivery takes the newer one's defaults, and
// the newer one's added fields are walked past by the older. The build
// passes such a pair and refuses two schemas that are not revisions of
// one (`forge::schema_revision::divergence`).

/// The first revision's field, which every delivery carries.
const LEVEL: &str = r#"<data id="level" sce:type="uint8" sce:direction="in"/>"#;
/// The field the second revision added.
const URGENT: &str =
    r#"<data id="urgent" sce:type="bool" sce:direction="in" sce:since="2" sce:default="true"/>"#;

/// An event schema of `reading.taken` named `name`, at `revision` (written
/// only past the first), declaring the `<data>` rows `fields`.
fn reading_schema(name: &str, revision: u32, fields: &[&str]) -> String {
    let revision = if revision > 1 {
        format!(r#" sce:revision="{revision}""#)
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}"
       sce:event-name="reading.taken"{revision}>
  <datamodel>
    {}
  </datamodel>
</scxml>
"#,
        fields.join("\n    ")
    )
}

/// The outputs of a build, or its refusal.
type Built = Result<Vec<(String, sce_build::generator::GeneratedOutput)>, Located<ForgeError>>;

/// `alpha`, which sends `reading.taken` to `beta` with the schema
/// `sender_schema`, and `beta`, which takes it with `receiver_schema`: two
/// `sce-static` machines on one device, built with the deploy that names
/// them, as the build of a deployment is. `beta` reads no field of the
/// event, so a field one schema lacks is judged by the cross-machine check
/// and not first by the receive-side one.
fn build_two_machines(sender_schema: &str, receiver_schema: &str) -> Built {
    build_two_machines_holding(sender_schema, receiver_schema, None)
}

/// [`build_two_machines`], where each side also holds an enum document of its
/// own — `enum_sender.scxml` beside alpha and its schema, `enum_receiver.scxml`
/// beside beta and its — imported by its machine as `Mode`, the alias the
/// schemas name it by.
fn build_two_machines_holding(
    sender_schema: &str,
    receiver_schema: &str,
    enums: Option<(&str, &str)>,
) -> Built {
    let dir = tempdir().expect("tempdir");
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
        path
    };
    let mut forge = vec![
        write("schema_sender.scxml", sender_schema),
        write("schema_receiver.scxml", receiver_schema),
    ];
    // The sender gives every field its schema declares, `mode` among them where an enum is held.
    let (sender_enum_import, receiver_enum_import, mode) = match enums {
        Some((sender_enum, receiver_enum)) => {
            forge.push(write("enum_sender.scxml", sender_enum));
            forge.push(write("enum_receiver.scxml", receiver_enum));
            (
                r#"<sce:import src="enum_sender.scxml" kind="enum" as="Mode"/>"#,
                r#"<sce:import src="enum_receiver.scxml" kind="enum" as="Mode"/>"#,
                r#"<param name="mode" expr="Mode.slow"/>"#,
            )
        }
        None => ("", "", ""),
    };
    let alpha = write(
        "alpha.scxml",
        &format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="working" datamodel="sce-static" name="alpha">
  <sce:import src="schema_sender.scxml" kind="event-schema" as="Reading"/>
  {sender_enum_import}
  <state id="working">
    <transition event="report" type="internal">
      <send target="#beta" event="reading.taken">
        <param name="level" expr="4"/>{mode}
      </send>
    </transition>
  </state>
</scxml>
"##
        ),
    );
    let beta = write(
        "beta.scxml",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="beta">
  <sce:import src="schema_receiver.scxml" kind="event-schema" as="Reading"/>
  {receiver_enum_import}
  <datamodel>
    <data id="heard" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="waiting">
    <transition event="reading.taken" type="internal">
      <assign location="heard" expr="heard + 1"/>
    </transition>
  </state>
</scxml>
"#
        ),
    );
    let deploy = write(
        "two_builds_deploy.yaml",
        "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      alpha:\n        \
         source: alpha.scxml\n      beta:\n        source: beta.scxml\n",
    );
    let deploy = sce_build::mesh::deploy::parse_deploy(&deploy).expect("parse deploy yaml");
    let forge: Vec<&Path> = forge.iter().map(|p| p.as_path()).collect();
    run_with_deploy(&[alpha.as_path(), beta.as_path()], &forge, &deploy)
}

/// The reason a build of two machines was refused as
/// `mesh/event-schema-mismatch` on `reading.taken` from `alpha` to `beta`.
fn mismatch_reason(built: Built) -> sce_build::mesh::error::EventSchemaMismatchReason {
    mismatch_reason_on(built, "reading.taken", ("alpha", "beta"))
}

/// The reason a build was refused as `mesh/event-schema-mismatch` on `event`
/// from the first machine of `machines` to the second.
fn mismatch_reason_on(
    built: Built,
    event: &str,
    machines: (&str, &str),
) -> sce_build::mesh::error::EventSchemaMismatchReason {
    use sce_build::mesh::error::{DeployError, MeshError};
    let err = built.expect_err("the two schemas are not revisions of one");
    match err.error {
        ForgeError::Mesh(carried) => match carried.downcast::<MeshError>().map(|error| *error) {
            Ok(MeshError::Deploy(boxed_deploy)) => match *boxed_deploy {
                DeployError::EventSchemaMismatch {
                    event_name,
                    sender_machine,
                    receiver_machine,
                    reason,
                } => {
                    assert_eq!(event_name, event);
                    assert_eq!(sender_machine, machines.0);
                    assert_eq!(receiver_machine, machines.1);
                    reason
                }
                other => panic!("expected EventSchemaMismatch, got {other:?}"),
            },
            other => panic!("expected MeshError::Deploy, got {other:?}"),
        },
        other => panic!("expected Mesh error, got {other:?}"),
    }
}

#[test]
fn two_revisions_of_one_schema_build_as_one_deployment_in_either_direction() {
    let first = reading_schema("schema_sender", 1, &[LEVEL]);
    let second = reading_schema("schema_receiver", 2, &[LEVEL, URGENT]);
    // An older sender: its delivery lacks `urgent`, which the receiver defaults.
    build_two_machines(&first, &second).expect("an older sender is read by a newer receiver");
    // A newer sender: its delivery carries `urgent`, which the receiver walks past.
    build_two_machines(&second, &first).expect("a newer sender is read by an older receiver");
    // One revision on both sides, as before revisions existed.
    build_two_machines(&second, &second).expect("one revision on both sides");
}

/// How a schema declares a field's type, as the reason of a refusal names it.
fn declared(
    sce_type: &str,
    optional_since: Option<u32>,
) -> sce_build::forge::schema_revision::DeclaredType {
    sce_build::forge::schema_revision::DeclaredType {
        sce_type: sce_type.to_string(),
        optional_since,
    }
}

#[test]
fn two_schemas_that_are_not_revisions_of_one_are_refused_with_the_field_they_part_on() {
    use sce_build::forge::schema_revision::{Divergence, Party};
    use sce_build::mesh::error::EventSchemaMismatchReason;

    let first = reading_schema("schema_sender", 1, &[LEVEL]);

    // A field of the first revision re-typed by the second.
    let retyped = reading_schema(
        "schema_receiver",
        2,
        &[
            r#"<data id="level" sce:type="uint16" sce:direction="in"/>"#,
            URGENT,
        ],
    );
    assert_eq!(
        mismatch_reason(build_two_machines(&first, &retyped)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Redeclared {
                field: "level".into(),
                first: declared("uint8", None),
                second: declared("uint16", None),
            }),
        }
    );

    // A field of the first revision removed (or renamed) by the second.
    let without_level = reading_schema("schema_receiver", 2, &[URGENT]);
    assert_eq!(
        mismatch_reason(build_two_machines(&first, &without_level)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Missing {
                field: "level".into(),
                since: 1,
                from: Party::Second,
            }),
        }
    );

    // Two schemas that both say they are the second revision, one of which
    // lacks the field the other says the second revision added.
    let second = reading_schema("schema_sender", 2, &[LEVEL, URGENT]);
    let second_without_urgent = reading_schema("schema_receiver", 2, &[LEVEL]);
    assert_eq!(
        mismatch_reason(build_two_machines(&second, &second_without_urgent)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 2,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Missing {
                field: "urgent".into(),
                since: 2,
                from: Party::Second,
            }),
        }
    );
}

// ─── docs/adr/0055, section 6: a field widened across revisions ──
//
// A later revision may widen a field from `T` to `optional<T>`, and says
// which revision did (`sce:optional-since`): every value an older sender
// writes is a value of the widened field, so the two builds are one
// deployment. Every other change of type, a narrowing among them, and two
// builds that disagree about which revision widened the field, still part
// them, the two types and revisions in the reason.

/// `level` as the first revision declares it, widened by the second.
const LEVEL_WIDENED_AT_2: &str = r#"<data id="level" sce:type="optional&lt;uint8&gt;" sce:direction="in" sce:optional-since="2"/>"#;
/// `level` widened by the third revision.
const LEVEL_WIDENED_AT_3: &str = r#"<data id="level" sce:type="optional&lt;uint8&gt;" sce:direction="in" sce:optional-since="3"/>"#;

#[test]
fn a_field_widened_by_a_later_revision_builds_as_one_deployment_in_either_direction() {
    let first = reading_schema("schema_sender", 1, &[LEVEL]);
    let widened = reading_schema("schema_receiver", 2, &[LEVEL_WIDENED_AT_2]);
    // An older sender writes a value of `uint8`, which the widened field reads
    // as present.
    build_two_machines(&first, &widened)
        .expect("an older sender is read by a receiver that widened the field");
    // A newer sender may write `null`, which the older receiver refuses at run
    // time: the build accepts the pair, and the receivers are upgraded first.
    build_two_machines(&widened, &first)
        .expect("a sender that widened the field and an older receiver are one deployment");
    // Widened alike on both sides, and alike at a later revision of each.
    build_two_machines(&widened, &widened).expect("one widening on both sides");
    let third = reading_schema("schema_sender", 3, &[LEVEL_WIDENED_AT_2]);
    build_two_machines(&first, &third).expect("a widening two revisions past the sender's");
}

#[test]
fn a_change_of_type_other_than_a_widening_is_refused_with_both_types() {
    use sce_build::forge::schema_revision::Divergence;
    use sce_build::mesh::error::EventSchemaMismatchReason;

    let first = reading_schema("schema_sender", 1, &[LEVEL]);

    // A narrowing: optional from the first revision, then `uint8`.
    let optional_first = reading_schema(
        "schema_sender",
        1,
        &[r#"<data id="level" sce:type="optional&lt;uint8&gt;" sce:direction="in"/>"#],
    );
    let narrowed = reading_schema("schema_receiver", 2, &[LEVEL]);
    assert_eq!(
        mismatch_reason(build_two_machines(&optional_first, &narrowed)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Redeclared {
                field: "level".into(),
                first: declared("optional<uint8>", None),
                second: declared("uint8", None),
            }),
        }
    );

    // A widening to the optional of another type.
    let widened_wider = reading_schema(
        "schema_receiver",
        2,
        &[
            r#"<data id="level" sce:type="optional&lt;uint16&gt;" sce:direction="in" sce:optional-since="2"/>"#,
        ],
    );
    assert_eq!(
        mismatch_reason(build_two_machines(&first, &widened_wider)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Redeclared {
                field: "level".into(),
                first: declared("uint8", None),
                second: declared("optional<uint16>", Some(2)),
            }),
        }
    );

    // Two builds that disagree about which revision widened the field.
    let at_2 = reading_schema("schema_sender", 3, &[LEVEL_WIDENED_AT_2]);
    let at_3 = reading_schema("schema_receiver", 3, &[LEVEL_WIDENED_AT_3]);
    assert_eq!(
        mismatch_reason(build_two_machines(&at_2, &at_3)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 3,
            receiver_revision: 3,
            divergence: Box::new(Divergence::Redeclared {
                field: "level".into(),
                first: declared("optional<uint8>", Some(2)),
                second: declared("optional<uint8>", Some(3)),
            }),
        }
    );

    // A schema at the revision that widened the field, which declares it `uint8`.
    let second_unwidened = reading_schema("schema_sender", 2, &[LEVEL]);
    let widened = reading_schema("schema_receiver", 2, &[LEVEL_WIDENED_AT_2]);
    assert_eq!(
        mismatch_reason(build_two_machines(&second_unwidened, &widened)),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 2,
            receiver_revision: 2,
            divergence: Box::new(Divergence::Redeclared {
                field: "level".into(),
                first: declared("uint8", None),
                second: declared("optional<uint8>", Some(2)),
            }),
        }
    );
}

/// A schema of `reading.taken` whose `mode` field is of the enum each side
/// imports as `Mode` from `enum_file`, one revision, beside the level.
fn reading_schema_with_mode(name: &str, enum_file: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}"
       sce:event-name="reading.taken">
  <sce:import src="{enum_file}" kind="enum" as="Mode"/>
  <datamodel>
    {LEVEL}
    <data id="mode" sce:type="enum:Mode" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// The enum `mode` at `revision` (written only past the first), declaring the
/// `<sce:variant>` rows `variants`.
fn mode_enum(revision: u32, variants: &[&str]) -> String {
    let revision = if revision > 1 {
        format!(r#" sce:revision="{revision}""#)
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="mode" sce:underlying-type="uint8"{revision}>
  <datamodel>
    <data id="variants">
      {}
    </data>
  </datamodel>
</scxml>
"#,
        variants.join("\n      ")
    )
}

const SLOW: &str = r#"<sce:variant name="slow" value="0"/>"#;
const FAST: &str = r#"<sce:variant name="fast" value="1"/>"#;
const TURBO: &str = r#"<sce:variant name="turbo" value="2" sce:since="2"/>"#;

#[test]
fn two_revisions_of_one_enum_under_one_field_build_as_one_deployment() {
    let sender_schema = reading_schema_with_mode("schema_sender", "enum_sender.scxml");
    let receiver_schema = reading_schema_with_mode("schema_receiver", "enum_receiver.scxml");
    let first = mode_enum(1, &[SLOW, FAST]);
    let second = mode_enum(2, &[SLOW, FAST, TURBO]);
    // An older sender's enum and a newer receiver's, and the other way round.
    build_two_machines_holding(&sender_schema, &receiver_schema, Some((&first, &second)))
        .expect("an enum that grew is one enum with its earlier revision");
    build_two_machines_holding(&sender_schema, &receiver_schema, Some((&second, &first)))
        .expect("an enum that grew is one enum with its earlier revision, either way");
}

#[test]
fn two_enums_under_one_field_are_refused_with_the_variant_they_part_on() {
    use sce_build::forge::schema_revision::{Divergence, EnumDivergence, Party};
    use sce_build::mesh::error::EventSchemaMismatchReason;

    let sender_schema = reading_schema_with_mode("schema_sender", "enum_sender.scxml");
    let receiver_schema = reading_schema_with_mode("schema_receiver", "enum_receiver.scxml");
    let first = mode_enum(1, &[SLOW, FAST]);

    // A variant of the first revision re-valued.
    let revalued = mode_enum(2, &[SLOW, r#"<sce:variant name="fast" value="5"/>"#, TURBO]);
    assert_eq!(
        mismatch_reason(build_two_machines_holding(
            &sender_schema,
            &receiver_schema,
            Some((&first, &revalued)),
        )),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 1,
            divergence: Box::new(Divergence::Enum {
                field: "mode".into(),
                first_revision: 1,
                second_revision: 2,
                divergence: EnumDivergence::Redeclared {
                    variant: "fast".into()
                },
            }),
        }
    );

    // A variant of the first revision removed (or renamed).
    let without_fast = mode_enum(2, &[SLOW, TURBO]);
    assert_eq!(
        mismatch_reason(build_two_machines_holding(
            &sender_schema,
            &receiver_schema,
            Some((&first, &without_fast)),
        )),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 1,
            divergence: Box::new(Divergence::Enum {
                field: "mode".into(),
                first_revision: 1,
                second_revision: 2,
                divergence: EnumDivergence::Missing {
                    variant: "fast".into(),
                    since: 1,
                    from: Party::Second,
                },
            }),
        }
    );
}

// ─── docs/adr/0086, section 10: a field that holds a record ─────
//
// A schema whose field holds a record is judged field by field over the
// whole type, each record read in the scope of the document that declares
// the field: the sender may import the request's schema alone, and the
// receiver the record's document besides, under the alias the schema names
// it by. Records of two record schemas still part, at the field.

/// A record of terms of the record schema of `event`, named `name`: a number
/// and a list, so the request that holds it holds a list at depth 2.
fn terms_schema(name: &str, event: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}"
       sce:event-name="{event}">
  <datamodel>
    <data id="seats" sce:type="uint32" sce:direction="in"/>
    <data id="features" sce:type="list&lt;string[8]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// A schema of `policy.update` named `name` that holds the record of
/// `terms_file`, which it imports itself as `Terms`.
fn update_schema(name: &str, terms_file: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}"
       sce:event-name="policy.update">
  <sce:import src="{terms_file}" kind="event-schema" as="Terms"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="terms" sce:type="record:Terms" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// `admin`, which imports the schema of `policy.update` in `update.scxml`
/// and nothing else, and relays the event whole to `policy`, which imports
/// the schema in `receiver_update` and the record's document
/// `receiver_terms` as `Terms`: two `sce-static` machines on one device,
/// built with the deploy that names them. `update.scxml` holds the record of
/// `terms.scxml` (`terms.held`), `update_other.scxml` that of
/// `other_terms.scxml` (`terms.other`).
fn build_policy_update(receiver_update: &str, receiver_terms: &str) -> Built {
    let dir = tempdir().expect("tempdir");
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
        path
    };
    let forge = [
        write("terms.scxml", &terms_schema("terms", "terms.held")),
        write(
            "other_terms.scxml",
            &terms_schema("other_terms", "terms.other"),
        ),
        write("update.scxml", &update_schema("update", "terms.scxml")),
        write(
            "update_other.scxml",
            &update_schema("update_other", "other_terms.scxml"),
        ),
    ];
    let admin = write(
        "admin.scxml",
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="relaying" datamodel="sce-static" name="admin">
  <sce:import src="update.scxml" kind="event-schema" as="Update"/>
  <state id="relaying">
    <transition event="policy.update" type="internal">
      <send target="#policy" event="policy.update">
        <content expr="_event.data"/>
      </send>
    </transition>
  </state>
</scxml>
"##,
    );
    let policy = write(
        "policy.scxml",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="policy">
  <sce:import src="{receiver_update}" kind="event-schema" as="Update"/>
  <sce:import src="{receiver_terms}" kind="event-schema" as="Terms"/>
  <datamodel>
    <data id="heard" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="waiting">
    <transition event="policy.update" type="internal">
      <assign location="heard" expr="heard + 1"/>
    </transition>
  </state>
</scxml>
"#
        ),
    );
    let deploy = write(
        "policy_deploy.yaml",
        "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      admin:\n        \
         source: admin.scxml\n      policy:\n        source: policy.scxml\n",
    );
    let deploy = sce_build::mesh::deploy::parse_deploy(&deploy).expect("parse deploy yaml");
    let forge: Vec<&Path> = forge.iter().map(|p| p.as_path()).collect();
    run_with_deploy(&[admin.as_path(), policy.as_path()], &forge, &deploy)
}

#[test]
fn a_record_a_schema_holds_is_judged_in_the_scope_of_that_schema() {
    build_policy_update("update.scxml", "terms.scxml").expect(
        "a sender that imports the request alone and a receiver that imports its record \
         besides hold one schema",
    );
}

#[test]
fn records_of_two_record_schemas_under_one_field_are_refused_at_the_field() {
    use sce_build::forge::schema_revision::{Divergence, Inside};
    use sce_build::mesh::error::EventSchemaMismatchReason;

    assert_eq!(
        mismatch_reason_on(
            build_policy_update("update_other.scxml", "other_terms.scxml"),
            "policy.update",
            ("admin", "policy"),
        ),
        EventSchemaMismatchReason::NotOneSchema {
            sender_revision: 1,
            receiver_revision: 1,
            divergence: Box::new(Divergence::Within {
                field: "terms".into(),
                inside: Box::new(Inside::Lineage {
                    first: "terms.held".into(),
                    second: "terms.other".into(),
                }),
            }),
        }
    );
}

// ─── DL-5' cross-doc Enum literal width narrowing ────────────────

/// Negative — `_event.data.<enum_field> === 256` against the schema's
/// `enum:Result` field whose underlying is `uint8`. The narrowing
/// layer in `enum_underlying_overflow` rejects with the reused
/// `validation/cross-kind-type-mismatch` wire code (Item 4 precedent —
/// no new code). The diagnostic message names the offending literal,
/// the underlying width, and the enum alias so authors can pinpoint
/// the overflow without re-deriving the cross-doc context.
#[test]
fn negative_enum_literal_overflow_receive_side_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "negative_statechart_enum_literal_overflow.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    let err = run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect_err("orchestrator should reject 256 against uint8-underlying enum");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field,
                found,
                expected,
                alias,
                ..
            } => {
                assert_eq!(field, "status");
                assert_eq!(expected, "uint8");
                assert!(
                    found.contains("256") && found.contains("uint8") && found.contains("Result"),
                    "expected message to name literal 256, underlying uint8, alias Result; got {found:?}"
                );
                assert_eq!(alias, "_event.data");
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Negative — `<send><param name="status" expr="0x1FFFF"/>` against
/// the same `enum:Result` (uint8) field. Mirrors the receive-side
/// narrowing diagnostic on the send-side branch of the validator.
#[test]
fn negative_enum_literal_overflow_send_side_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "negative_statechart_send_enum_literal_overflow.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    let err = run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect_err("orchestrator should reject 0x1FFFF send param against uint8-underlying enum");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field,
                found,
                expected,
                alias,
                observed,
                ..
            } => {
                assert_eq!(field, "status");
                assert_eq!(expected, "uint8");
                // 0x1FFFF = 131071 (decimal form in the diagnostic).
                assert!(
                    found.contains("131071") && found.contains("uint8") && found.contains("Result"),
                    "expected message to name 131071, uint8, Result; got {found:?}"
                );
                // The wire's `actual` is the literal as written, hex and
                // all — the decimal is the message's reading of it.
                assert_eq!(observed.as_deref(), Some("0x1FFFF"));
                assert!(
                    alias.contains("send") && alias.contains("job.completed"),
                    "expected alias to name the <send event=\"job.completed\"> site, got {alias:?}"
                );
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Negative — decimal-literal form of the send-side overflow. Locks
/// the decimal arm of `parse_int_literal_text` against future drift
/// toward "hex-only" narrowing.
#[test]
fn negative_enum_literal_overflow_send_side_decimal_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "negative_statechart_send_enum_literal_overflow_decimal.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    let err = run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect_err("orchestrator should reject decimal 256 send param against uint8-underlying enum");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CrossKindTypeMismatch {
                field,
                found,
                expected,
                ..
            } => {
                assert_eq!(field, "status");
                assert_eq!(expected, "uint8");
                assert!(
                    found.contains("256") && found.contains("uint8"),
                    "expected message to name 256 + uint8; got {found:?}"
                );
            }
            other => panic!("expected CrossKindTypeMismatch, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Positive — `_event.data.status === 255` and `=== 0xFF` and `=== 0`
/// all fit the uint8 carrier exactly. Locks the receive-side branch
/// of the narrowing layer against off-by-one drift at the boundary.
#[test]
fn positive_enum_literal_at_receive_side_boundary_accepts() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result_open.scxml",
            "schema_job_completed_with_open_enum.scxml",
            "positive_statechart_enum_literal_within_width.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect("255 / 0xFF / 0 must all fit uint8 underlying");
}

/// Positive — send-side mirror of the boundary fixture. Exercises
/// `<param expr="0xFF"/>` against the uint8 enum carrier.
#[test]
fn positive_enum_literal_at_send_side_boundary_accepts() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result_open.scxml",
            "schema_job_completed_with_open_enum.scxml",
            "positive_statechart_send_enum_literal_within_width.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect("0xFF send param must fit uint8 underlying");
}

// ─── Strict variant membership ──────────────────────────────────────

/// Negative — `_event.data.status === 7` against the `enum:Result`
/// (uint8 carrier, declared `{ok=0, error=1, timeout=2}`, default
/// strict). 7 fits the underlying width but is not declared, so the
/// strict-membership layer rejects with `validation/enum-value-not-declared`,
/// whose fix offers the declared values as the closed set they are
/// (SCE_ERROR_CONTRACT.md §3.2). It borrowed
/// `validation/cross-kind-type-mismatch` until 2026-11-16, with the set
/// as prose in the message.
#[test]
fn negative_enum_variant_not_declared_receive_side_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "negative_statechart_enum_variant_not_declared.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    let err = run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect_err("orchestrator should reject undeclared variant 7 against strict enum");
    let record = &err.error.to_diagnostics()[0];
    assert_eq!(
        serde_json::to_value(&record.fix).expect("a fix serialises"),
        serde_json::json!({"kind": "replace_one_of", "candidates": ["0", "1", "2"]}),
        "the declared values are the candidates, in declaration order"
    );
    assert!(record.expected.is_none(), "the set rides fix alone");
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::EnumValueNotDeclared {
                field,
                enum_alias,
                value,
                variants,
                alias,
                ..
            } => {
                assert_eq!(field, "status");
                assert_eq!(enum_alias, "Result");
                assert_eq!(value, 7);
                assert_eq!(
                    variants,
                    vec![
                        ("ok".to_string(), 0),
                        ("error".to_string(), 1),
                        ("timeout".to_string(), 2)
                    ]
                );
                assert_eq!(alias, "_event.data");
            }
            other => panic!("expected EnumValueNotDeclared, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Negative — send-side mirror: `<send><param name="status" expr="7"/>`
/// against the same strict `enum:Result` field. The strict-membership
/// check rejects on the send branch with the same diagnostic shape.
#[test]
fn negative_enum_variant_not_declared_send_side_rejects() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "result.scxml",
            "schema_job_completed_with_enum.scxml",
            "negative_statechart_send_enum_variant_not_declared.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    let err = run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect_err(
        "orchestrator should reject undeclared variant 7 on send param against strict enum",
    );
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::EnumValueNotDeclared {
                field,
                enum_alias,
                value,
                alias,
                observed,
                ..
            } => {
                assert_eq!(field, "status");
                assert_eq!(enum_alias, "Result");
                assert_eq!(value, 7);
                assert_eq!(observed.as_deref(), Some("7"));
                assert!(
                    alias.contains("send") && alias.contains("job.completed"),
                    "expected alias to name the <send event=\"job.completed\"> site, got {alias:?}"
                );
            }
            other => panic!("expected EnumValueNotDeclared, got {other:?}"),
        },
        other => panic!("expected Validation error, got {other:?}"),
    }
}

/// Positive — opt-out enum (`sce:strict-variants="false"`) accepts
/// values outside the declared variant set as long as they fit the
/// underlying carrier. Design lock #4: width narrowing remains
/// active, but the membership check silent-skips. Exercises both
/// the receive-side (`_event.data.code === 0x21`) and send-side
/// (`<param expr="0x80"/>`) branches in a single fixture to lock
/// the opt-out path against single-branch regressions.
#[test]
fn positive_enum_strict_opt_out_accepts_undeclared_within_width() {
    let dir = tempdir().expect("tempdir");
    let staged = stage_fixtures(
        dir.path(),
        &[
            "uds_nrc_open.scxml",
            "schema_uds_response_open.scxml",
            "positive_statechart_enum_strict_opt_out.scxml",
        ],
    );
    let enum_path = &staged[0];
    let schema_path = &staged[1];
    let scxml_path = &staged[2];
    run(
        &[scxml_path.as_path()],
        &[enum_path.as_path(), schema_path.as_path()],
    )
    .expect("0x21 / 0x80 must pass on opt-out enum (declared set is just {0x10, 0x11})");
}
