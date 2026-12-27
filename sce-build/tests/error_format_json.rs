// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// End-to-end contract test for `sce-codegen --error-format=json`.
//
// These tests launch the real CLI binary (the one cargo builds for
// integration tests and exposes via `CARGO_BIN_EXE_*`) on a forge
// document crafted to fail validation. The assertions pin the wire
// contract consumed by upstream consumers:
//
//   * stderr is NDJSON (one JSON object per line)
//   * each line carries a stable `code`, `stage`, and `id`
//   * the process exit code matches `ForgeError::exit_code()`
//   * stdout is not polluted by the diagnostic
//
// Human mode is covered by a negative assertion: its stderr must NOT
// start with `{`, so anything grepping for JSON in human output breaks
// loudly instead of silently mis-parsing.

use crate::common;

use sce_build::generator::LanguageTemplates;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Resolve the integration binary cargo built for this crate.
///
/// `CARGO_BIN_EXE_<bin>` is populated automatically for integration
/// tests so we can launch the CLI without hardcoding a path. This
/// requires the `cli` feature to be enabled when tests run — enforced
/// by the `required-features = ["cli"]` manifest entry on this test.
fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

/// Scoped scratch directory under `target/`. Dropping removes the
/// directory and any fixtures it held.
struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(label: &str) -> Self {
        let dir = common::scratch::directory(label);
        ScratchDir(dir)
    }
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Write a lookup-kind forge document with no `<datamodel>` child.
/// This reliably enters the forge pipeline (`sce:kind="lookup"` is an
/// XSD-accepted value) and fails semantic validation with
/// `ValidationError::MissingElement`, whose mapping (`code =
/// "validation/missing-element"`, `stage = "validation"`) is the
/// invariant these tests pin.
fn write_missing_datamodel_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("error-format");
    let path = dir.path().join("bad.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="lookup" name="bad_lookup">
</scxml>
"#;
    std::fs::write(&path, body).expect("write fixture");
    (dir, path)
}

fn run_generate(bin: &Path, scxml: &Path, error_format: &str) -> std::process::Output {
    Command::new(bin)
        .args([
            "--error-format",
            error_format,
            "generate",
            scxml.to_str().unwrap(),
            "--language",
            "rust",
            "--output-dir",
            scxml.parent().unwrap().to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn sce-codegen")
}

#[test]
fn json_mode_emits_single_ndjson_record_on_stderr() {
    let (_dir, scxml) = write_missing_datamodel_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(
        !out.status.success(),
        "process must fail on validation error"
    );
    // ValidationError maps to stage=3 per ForgeError::exit_code().
    assert_eq!(
        out.status.code(),
        Some(3),
        "exit code must equal ForgeError::exit_code()"
    );

    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let trimmed = stderr.trim_end();
    // NDJSON: exactly one line here (single error), each line a JSON object.
    assert!(
        !trimmed.is_empty(),
        "json mode must emit at least one diagnostic line"
    );
    for line in trimmed.lines() {
        assert!(line.starts_with('{'), "line must start with '{{': {line}");
        assert!(line.ends_with('}'), "line must end with '}}': {line}");
        let parsed: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("line is not valid JSON ({e}): {line}"));
        let obj = parsed.as_object().expect("root must be an object");
        // Required fields per the diagnostic contract.
        for key in ["v", "id", "code", "stage", "message"] {
            assert!(
                obj.contains_key(key),
                "missing required field '{key}' in: {line}"
            );
        }
        assert_eq!(
            obj["v"].as_u64(),
            Some(1),
            "schema version pinned at 1 for this release: {line}"
        );
        assert_eq!(
            obj["code"], "validation/missing-element",
            "unexpected code: {line}"
        );
        assert_eq!(obj["stage"], "validation", "unexpected stage: {line}");
        assert!(
            obj["id"].as_str().unwrap_or("").starts_with("fnv1a:"),
            "id must be content-hashed: {line}"
        );
    }
}

#[test]
fn json_mode_does_not_pollute_stdout_with_diagnostics() {
    let (_dir, scxml) = write_missing_datamodel_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    let stdout = String::from_utf8(out.stdout).expect("stdout utf8");
    // stdout is for artifact manifests / progress text; error payloads
    // must ride on stderr so consumers can split streams by fd without
    // parsing.
    assert!(
        !stdout.contains("validation/missing-element"),
        "diagnostic code leaked to stdout: {stdout}"
    );
    assert!(
        !stdout.contains("\"code\""),
        "JSON diagnostic shape leaked to stdout: {stdout}"
    );
}

/// CLI-boundary failure (unknown --language) must ride the same wire
/// contract as forge / mesh errors. Pins the "flag is universal"
/// guarantee — if a new subcommand path forgets to route through
/// `cli_exit`, this test fails.
#[test]
fn json_mode_covers_cli_boundary_errors() {
    // Any path works — the language check fires before I/O. Using a
    // bogus path explicitly avoids accidentally invoking the forge
    // pipeline on a real fixture.
    let out = Command::new(sce_codegen_bin())
        .args([
            "--error-format",
            "json",
            "generate",
            "/does-not-exist.scxml",
            "--language",
            "wasm", // deliberately unsupported
            "--output-dir",
            "/tmp",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn sce-codegen");
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let line = stderr.trim_end();
    assert!(
        line.starts_with('{') && line.ends_with('}'),
        "not NDJSON: {line}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(line).expect("CLI error line must be JSON");
    assert_eq!(parsed["code"], "cli/unknown-language");
    assert_eq!(parsed["stage"], "cli");
    assert_eq!(parsed["v"].as_u64(), Some(1));
    // Candidate list rides `fix` — repair signals live in one place
    // under the non-overlap rule (contract §3.2). `expected` must
    // stay absent, or upstream consumers would face two sources of
    // truth for the same data.
    assert!(
        parsed.get("expected").is_none(),
        "expected must not duplicate fix.candidates: {line}"
    );
    assert_eq!(parsed["fix"]["kind"], "replace_one_of");
    let candidates = parsed["fix"]["candidates"]
        .as_array()
        .expect("fix.candidates must be an array");
    assert!(
        candidates.iter().any(|v| v == "rust"),
        "fix.candidates must include 'rust': {line}"
    );
}

/// `<scxml initial="X">` where `X` is not declared. Pre-W5 this
/// reject was mis-classified as `validation/dynamic-features`
/// (the analyzer treated all three precondition failures as
/// "dynamic features"). §wire-W5 D3 splits the precondition channel:
/// "initial names undeclared state" is a hard semantic violation
/// (the Interpreter would also reject), and now correctly emits
/// `validation/invalid-reference` via
/// `ScxmlSemanticError::InitialStateUnknown`. The fold reuses an
/// existing forge wire code (W4 D4 fold precedent) — concept
/// identity: "name X did not resolve to declared symbol Y".
#[test]
fn json_mode_undeclared_initial_routes_through_invalid_reference() {
    let dir = ScratchDir::new("undeclared-initial");
    let path = dir.path().join("dyn.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0"
       initial="nope"
       name="bad_dyn">
    <state id="s1"/>
</scxml>
"#;
    std::fs::write(&path, body).expect("write fixture");
    let out = run_generate(&sce_codegen_bin(), &path, "json");
    assert!(!out.status.success(), "undeclared initial must fail");
    assert_eq!(
        out.status.code(),
        Some(3),
        "validation stage must exit 3 (W5 keeps validation exit code for SCXML semantic), not cli/20",
    );
    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let line = stderr
        .trim_end()
        .lines()
        .next()
        .expect("at least one ndjson line");
    let parsed: serde_json::Value =
        serde_json::from_str(line).expect("invalid-reference line must be JSON");
    assert_eq!(parsed["code"], "validation/invalid-reference");
    assert_eq!(parsed["stage"], "validation");
    assert_eq!(parsed["actual"], "nope");
    // The `fix.candidates` list should include the available state ids
    // so a repair tool can propose `nope → s1`.
    let fix = &parsed["fix"];
    assert_eq!(fix["kind"], "replace_one_of");
    let candidates = fix["candidates"]
        .as_array()
        .expect("fix.candidates must be an array");
    assert!(
        candidates.iter().any(|v| v == "s1"),
        "fix.candidates must include 's1' (the only declared state): {line}"
    );
}

// "No initial attribute" classification (genuine DynamicFeatures —
// runtime default resolution required) cannot be reached at the
// integration boundary because `parser.rs` auto-defaults
// `model.initial` to the first child state's id (W3C SCXML §3.3
// default applied at parse time). The classification is pinned at
// the analyzer-unit level instead — see
// `analyzer::tests::no_initial_attribute_keeps_dynamic_features`.
// W5 D3 invariant: the genuine DynamicFeatures path stays the
// fallback for codegen limitations, not for semantic violations.

/// Write a document with an `sce:kind` value outside the XSD enum.
///
/// Pre-fix, `is_forge_document()` returned false for unknown kinds
/// (the detector collapsed `Err(UnsupportedKind)` and "absent" into the
/// same boolean), so the document was misrouted through the SCXML
/// parser and reported with `stage="cli"` / `code="cli/scxml-parse"`.
/// The contract promises `stage` is the repair-routing key, so the bug
/// caused consumers to branch on the wrong arm.
///
/// The fixture locks in the post-fix routing: any `sce:kind` attribute
/// — known or unknown — dispatches through the forge pipeline, so the
/// bundled XSD emits `xml/schema-validation` with the enum of legal
/// values included in the message.
fn write_unknown_kind_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("error-format");
    let path = dir.path().join("bogus_kind.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bogus" name="bad_kind">
</scxml>
"#;
    std::fs::write(&path, body).expect("write fixture");
    (dir, path)
}

#[test]
fn json_mode_routes_unknown_sce_kind_through_forge_pipeline() {
    let (_dir, scxml) = write_unknown_kind_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(
        !out.status.success(),
        "process must fail on unknown sce:kind"
    );
    // `XmlError::SchemaValidation` → `ForgeError::Xml` → exit code 2.
    // If this becomes 1 (clap / ScxmlParse) again, the routing bug has
    // regressed: the document is re-flowing through the SCXML parser.
    assert_eq!(
        out.status.code(),
        Some(2),
        "unknown kind must produce ForgeError::Xml (exit 2), not cli/scxml-parse (exit 1)"
    );

    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let line = stderr.trim_end();
    assert!(
        line.starts_with('{') && line.ends_with('}'),
        "stderr must be a single NDJSON record: {line}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(line).expect("stderr line must parse as JSON");

    assert_eq!(
        parsed["code"], "xml/schema-validation",
        "unknown kind must surface the XSD violation, not cli/scxml-parse: {line}"
    );
    assert_eq!(
        parsed["stage"], "xml",
        "stage must reflect where the error was caught (XSD), not the CLI boundary: {line}"
    );
    assert_eq!(parsed["v"].as_u64(), Some(1));

    // Location pinning: XSD diagnostics MUST carry file + line from
    // libxml2. Consumers route repairs by `stage + location`, so a
    // missing line here reduces them to prose-parsing the message.
    // `file` is the document AS THE CALLER NAMED IT — the path handed
    // to `generate`, not its last segment (SCE_ERROR_CONTRACT.md §2.2).
    // A consumer opens it to apply a fix, and a bare name opens only
    // from the one directory the author happened to be standing in.
    let location = &parsed["location"];
    assert!(
        location.is_object(),
        "XSD diagnostic must carry location object: {line}"
    );
    assert_eq!(
        location["file"].as_str(),
        scxml.to_str(),
        "location.file must equal the path the caller passed: {line}"
    );
    assert!(
        location["line"].as_u64().is_some_and(|l| l > 0),
        "location.line must be populated and > 0: {line}"
    );

    // The `message` field quotes the XSD enumeration so a consumer can
    // repair without consulting SCE_ERROR_CONTRACT.md — pin this guarantee.
    let message = parsed["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("'bogus'"),
        "message must identify the offending value: {line}"
    );
    for legal_kind in ["statechart", "transform", "lookup"] {
        assert!(
            message.contains(&format!("'{legal_kind}'")),
            "message must enumerate legal kinds so consumers can repair: missing '{legal_kind}' in {line}"
        );
    }
}

/// Write a codec fixture that violates the XSD in three places so
/// `validate()` returns three diagnostics in one call. Used to pin
/// the multi-record emission path.
///
///   * `sce:default-endian="sideways"` — not in enum [little|big]
///   * two fields with `sce:bit-size="bad*"` — not xs:unsignedInt
fn write_multi_violation_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("xsd-multi");
    let path = dir.path().join("multi_violation.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="sideways" name="x">
  <datamodel>
    <data id="a" sce:type="uint8" sce:byte="0" sce:bit-size="bad1"/>
    <data id="b" sce:type="uint8" sce:byte="1" sce:bit-size="bad2"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write multi-violation fixture");
    (dir, path)
}

#[test]
fn json_mode_emits_one_ndjson_record_per_xsd_violation() {
    let (_dir, scxml) = write_multi_violation_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(!out.status.success(), "process must fail on XSD violations");
    assert_eq!(out.status.code(), Some(2), "XmlError exit code");

    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();

    // Each violation gets its own NDJSON line — merging them would hide
    // the per-line data libxml2 already carries. We expect exactly 3
    // for this fixture (endian enum + two bit-size values).
    assert_eq!(
        lines.len(),
        3,
        "expected one NDJSON record per XSD violation, got {}: {stderr}",
        lines.len()
    );

    let mut seen_lines = Vec::new();
    for line in &lines {
        let parsed: serde_json::Value =
            serde_json::from_str(line).expect("each line must parse as JSON");
        assert_eq!(parsed["code"], "xml/schema-validation");
        assert_eq!(parsed["stage"], "xml");
        let location = &parsed["location"];
        assert!(
            location.is_object(),
            "location object on every record: {line}"
        );
        // The path the caller passed, not its last segment — see
        // SCE_ERROR_CONTRACT.md §2.2 and the note at the XSD-location
        // assertion above.
        assert_eq!(
            location["file"].as_str(),
            scxml.to_str(),
            "file must be the path the caller passed: {line}"
        );
        let lineno = location["line"]
            .as_u64()
            .unwrap_or_else(|| panic!("line must be present: {line}"));
        assert!(lineno > 0, "line must be > 0: {line}");
        seen_lines.push(lineno);
    }

    // The three violations live on different source lines (scxml
    // element at top, two <data> children below). Identity per record
    // must include line, so `id`s must be distinct — prove it by
    // checking at least two different line numbers surface.
    let distinct: std::collections::HashSet<_> = seen_lines.iter().copied().collect();
    assert!(
        distinct.len() >= 2,
        "multi-violation diagnostics must span different lines, got {seen_lines:?}"
    );
}

/// Write a condition fixture that passes XSD but fails semantic
/// validation on a specific child element: the `<data direction="out">`
/// is missing the `expr` attribute the condition kind requires.
///
/// The root `<scxml>` is deliberately on line 2 and the offending
/// `<data id="y">` on line 6 so the assertion below can distinguish
/// root-level precision (every error would report line 2) from
/// leaf-level precision (the raise-site node's actual line).
fn write_condition_missing_expr_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("cond_missing_expr.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="condition" name="bad_cond">
  <datamodel>
    <data id="x" sce:type="int32" sce:direction="in"/>
    <data id="y" sce:type="bool" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write condition fixture");
    (dir, path)
}

/// Leaf-precision acceptance test for `parse_condition`.
///
/// Before per-leaf wiring this fixture reported `location.line` equal
/// to the `<scxml>` root line (2), so upstream consumers could not tell
/// which child element violated the contract. The expected behaviour
/// is that the diagnostic points at the offending `<data>` element's
/// own line — proving `located(&data, ...)` fires at the raise-site
/// rather than the wrapper collapsing everything to root.
#[test]
fn json_mode_condition_missing_expr_reports_leaf_line() {
    let (_dir, scxml) = write_condition_missing_expr_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(!out.status.success(), "must fail on missing expr");
    assert_eq!(out.status.code(), Some(3), "ValidationError exit code");

    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let line = stderr.trim_end();
    let parsed: serde_json::Value = serde_json::from_str(line).expect("stderr must be NDJSON");

    assert_eq!(parsed["code"], "validation/missing-attribute");
    assert_eq!(parsed["stage"], "validation");

    let location = &parsed["location"];
    assert!(location.is_object(), "location object required: {line}");
    // As the caller named it — SCE_ERROR_CONTRACT.md §2.2.
    assert_eq!(location["file"].as_str(), scxml.to_str());
    // The offending <data id="y"> sits on fixture line 7 (root is 2).
    // If leaf precision regressed to wrapper behaviour, this becomes 2.
    assert_eq!(
        location["line"].as_u64(),
        Some(7),
        "must point at the specific <data> element, not the <scxml> root: {line}"
    );
}

/// Write a transform fixture that passes XSD but fails the post-loop
/// `outputs.is_empty()` check inside `parse_transform`. XSD accepts a
/// lone input `<data>` with no output fields, so validation must run
/// against the `<datamodel>` container — the most specific node still
/// in scope at that raise-site (forge/parser.rs:530-535).
///
/// **Why transform, not codec**: this fixture used to ride parse_codec's
/// `fields.is_empty()` check, but RFC §synth-5-B deliberately accepts
/// zero-field codecs (Zenoh KeepAlive empty-body messages keyed by the
/// surrounding header byte) — parse_codec no longer raises
/// EmptyCollection on a fields-empty body. parse_transform still
/// container-anchors EmptyCollection on missing inputs/outputs (one of
/// the two raise paths still required by transform's two-direction
/// semantic), preserving the leaf-precision contract this test pins.
fn write_transform_no_outputs_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("transform_no_outputs.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="transform" name="bad_transform">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write transform fixture");
    (dir, path)
}

/// Leaf-precision acceptance test for `parse_transform`.
///
/// The `<scxml>` root is on line 2 and `<datamodel>` on line 5.
/// Post-loop validation reports at `<datamodel>` — the most specific
/// node still in scope — so `location.line == 5`, not `2`. This
/// pins the "most specific node still in scope" rule for the
/// template across container-level raises (not just per-`<data>`
/// raises exercised by the condition test above).
#[test]
fn json_mode_transform_no_outputs_reports_datamodel_line() {
    let (_dir, scxml) = write_transform_no_outputs_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(!out.status.success(), "must fail when no output fields");
    assert_eq!(out.status.code(), Some(3), "ValidationError exit code");

    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    let line = stderr.trim_end();
    let parsed: serde_json::Value = serde_json::from_str(line).expect("stderr must be NDJSON");

    assert_eq!(parsed["code"], "validation/empty-collection");
    let location = &parsed["location"];
    assert_eq!(
        location["line"].as_u64(),
        Some(5),
        "must point at <datamodel>, not the <scxml> root: {line}"
    );
}

// ── Leaf-precision regression coverage for remaining kinds ──────
//
// These tests pin the per-`<data>` raise sites that prior leaf-
// precision work introduced (parse_filter / parse_observer /
// parse_timer / parse_validator / parse_interpolation) plus the
// container-anchor case for parse_lookup. A future refactor that
// swaps `located(&data, ...)` → `located(&root, ...)` (or, for
// lookup, `&datamodel` → `&root`) regresses the contract; at
// minimum one of these assertions must trip.
//
// Lookup's per-entry leaf precision is added separately by the
// duplicate-key fixture (see Gap A): the post-loop raise sites
// in parse_lookup currently anchor at `<datamodel>`, and the
// `<sce:entry>` contract is XSD-enforced (`key` and `value` are
// `use="required"`), so the parser path tested here is the
// `entries.is_empty()` raise that legitimately points at the
// container.

/// Filter output `<data sce:direction="out">` with no `sce:filter`
/// must report at the output `<data>` line (not `<scxml>` root or
/// `<datamodel>`). Pins parse_filter L1248-1257.
fn write_filter_missing_filter_attr_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("filter_missing_filter.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="filter" name="bad_filter">
  <datamodel>
    <data id="i" sce:type="float64" sce:direction="in"/>
    <data id="o" sce:type="float64" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write filter fixture");
    (dir, path)
}

#[test]
fn json_mode_filter_missing_filter_attr_reports_output_data_line() {
    let (_dir, scxml) = write_filter_missing_filter_attr_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/missing-attribute");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the output <data>, not <scxml> root: {parsed}"
    );
}

/// Observer monitor `<data sce:monitor="threshold">` missing
/// `sce:enter` must report at the monitor `<data>` line. Pins
/// parse_observer L1850-1859.
fn write_observer_missing_enter_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("observer_missing_enter.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="observer" name="bad_observer">
  <datamodel>
    <data id="x" sce:type="float64" sce:direction="in"/>
    <data id="warn" sce:monitor="threshold" sce:on-enter="emit"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write observer fixture");
    (dir, path)
}

#[test]
fn json_mode_observer_missing_enter_reports_monitor_data_line() {
    let (_dir, scxml) = write_observer_missing_enter_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/missing-attribute");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the monitor <data>, not <scxml> root: {parsed}"
    );
}

/// Timer doc missing `<sce:period>` must report at the document
/// root (`<scxml>`) line — the validator anchors at the parent
/// node because the missing child has no source location of its
/// own. Pins parse_timer (SCE Protocol-Synthesis RFC §synth-5-D shape).
fn write_timer_missing_period_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("timer_missing_period.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="timer" name="bad_timer">
  <sce:fire-event>tick</sce:fire-event>
</scxml>
"#;
    std::fs::write(&path, body).expect("write timer fixture");
    (dir, path)
}

#[test]
fn json_mode_timer_missing_period_reports_root_line() {
    let (_dir, scxml) = write_timer_missing_period_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/missing-element");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(2),
        "must point at the <scxml> root (the missing <sce:period> has no own location): {parsed}"
    );
}

/// Validator input `<data>` whose `sce:sample-interval` passes the
/// XSD pattern (`\d+(\.\d+)?(ms|s|m|h)?`) but fails the parser's
/// stricter `ms`-or-`s` requirement must report at the input
/// `<data>` line. Pins parse_validator L622-623 wrapping
/// parse_time_interval.
fn write_validator_bad_sample_interval_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("validator_bad_sample.scxml");
    // `5h` passes the XSD `(ms|s|m|h)?` enum but parse_time_interval
    // only accepts `ms`/`s`, so the diagnostic comes from the parser
    // (validation/numeric-parse) rather than the schema validator.
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="validator" name="bad_validator">
  <datamodel>
    <data id="x" sce:type="int32" sce:direction="in"
          sce:max-delta="50" sce:sample-interval="5h"/>
    <data id="ok" sce:type="bool" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write validator fixture");
    (dir, path)
}

#[test]
fn json_mode_validator_bad_sample_interval_reports_input_data_line() {
    let (_dir, scxml) = write_validator_bad_sample_interval_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/numeric-parse");
    // The row holding `sce:sample-interval="5h"` — the value `actual`
    // names — rather than the `<data>` start tag one row up or the
    // `<scxml>` root: a consumer edits the row it is given
    // (SCE_ERROR_CONTRACT.md §3.1.1).
    assert_eq!(parsed["actual"], "5h");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the attribute's row, not the <data> start tag or the root: {parsed}"
    );
}

/// Interpolation output `<data sce:direction="out">` missing
/// `sce:interpolation` must report at the output `<data>` line.
/// Pins parse_interpolation L1402-1410.
fn write_interpolation_missing_method_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("interp_missing_method.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="interpolation" name="bad_interp">
  <datamodel>
    <data id="r" sce:type="uint16" sce:direction="in"/>
    <data id="o" sce:type="float64" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write interpolation fixture");
    (dir, path)
}

#[test]
fn json_mode_interpolation_missing_method_reports_output_data_line() {
    let (_dir, scxml) = write_interpolation_missing_method_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/missing-attribute");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the output <data>, not <scxml> root: {parsed}"
    );
}
fn write_procedure_bad_transition_target_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("proc_bad_target.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" name="bad_proc"
       initial="A">
  <state id="A">
    <transition target="NONEXISTENT"/>
  </state>
  <final id="end"/>
</scxml>
"#;
    std::fs::write(&path, body).expect("write procedure fixture");
    (dir, path)
}

#[test]
fn json_mode_procedure_bad_transition_target_reports_transition_line() {
    let (_dir, scxml) = write_procedure_bad_transition_target_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/invalid-reference");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the offending <transition>, not the parent <state>: {parsed}"
    );
}

/// Procedure non-final `<state>` containing zero `<transition>`
/// children must report at the `<state>` line, locking the
/// post-loop "non-final state with no transitions" check against
/// regression to root-level anchoring. Complements the transition-
/// target test above: together they prove ProcedureState.line and
/// ProcedureTransition.line both flow through to diagnostics.
fn write_procedure_state_without_transition_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("proc_no_transition.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" name="bad_proc2"
       initial="A">
  <state id="A">
  </state>
  <final id="end"/>
</scxml>
"#;
    std::fs::write(&path, body).expect("write procedure fixture");
    (dir, path)
}

#[test]
fn json_mode_procedure_state_without_transition_reports_state_line() {
    let (_dir, scxml) = write_procedure_state_without_transition_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/empty-collection");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(6),
        "must point at the offending <state>, not the <scxml> root: {parsed}"
    );
}

/// Lookup with two `<sce:entry>` sharing the same `key` must report
/// at the duplicate `<sce:entry>` line, not at the surrounding
/// `<datamodel>`. Pins parse_sce_entries' inline duplicate
/// detection (which replaced the post-loop check that collapsed to
/// the parent container).
fn write_lookup_duplicate_key_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("lookup_dup_key.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="lookup" name="bad_lookup">
  <datamodel>
    <data id="i" sce:type="uint8" sce:direction="in"/>
    <data id="o" sce:type="string" sce:direction="out"/>
    <data id="m">
      <sce:entry key="1" value="A"/>
      <sce:entry key="1" value="B"/>
    </data>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write lookup duplicate-key fixture");
    (dir, path)
}

#[test]
fn json_mode_lookup_duplicate_key_reports_duplicate_entry_line() {
    let (_dir, scxml) = write_lookup_duplicate_key_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/duplicate-id");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(10),
        "must point at the duplicating <sce:entry>, not <datamodel>: {parsed}"
    );
}

/// Lookup `<data sce:default="X" sce:on-miss="error">` declares both
/// an explicit default and an `error` miss policy — the two are
/// mutually exclusive. The diagnostic must anchor at the
/// declaring `<data>` element, not the surrounding `<datamodel>`,
/// so a consumer can edit the offending element directly.
fn write_lookup_default_with_error_policy_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("lookup_incompat.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="lookup" name="bad_lookup">
  <datamodel>
    <data id="i" sce:type="uint8" sce:direction="in"/>
    <data id="o" sce:type="string" sce:direction="out"/>
    <data id="m" sce:default="X" sce:on-miss="error">
      <sce:entry key="1" value="A"/>
    </data>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write lookup incompatible-attrs fixture");
    (dir, path)
}

#[test]
fn json_mode_lookup_default_with_error_policy_reports_data_line() {
    let (_dir, scxml) = write_lookup_default_with_error_policy_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/incompatible-attributes");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(8),
        "must point at the <data> declaring both attrs, not <datamodel>: {parsed}"
    );
}

/// Lookup `<data sce:on-miss="bogus">` must report at the declaring
/// `<data>` element — the consumer needs to edit *that* element to
/// repair, not the parent `<datamodel>`.
fn write_lookup_invalid_on_miss_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("lookup_bad_onmiss.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="lookup" name="bad_lookup">
  <datamodel>
    <data id="i" sce:type="uint8" sce:direction="in"/>
    <data id="o" sce:type="string" sce:direction="out"/>
    <data id="m" sce:on-miss="bogus">
      <sce:entry key="1" value="A"/>
    </data>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write lookup invalid-on-miss fixture");
    (dir, path)
}

#[test]
fn json_mode_lookup_invalid_on_miss_reports_data_line() {
    let (_dir, scxml) = write_lookup_invalid_on_miss_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/invalid-attribute");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(8),
        "must point at the <data> declaring sce:on-miss, not <datamodel>: {parsed}"
    );
}

/// Build a filter fixture where the output declares `sce:filter=ftype`
/// but omits the parameter required by that filter type. Used by the
/// three branch-coverage tests below.
fn write_filter_missing_param_fixture(
    label: &str,
    file_stem: &str,
    name: &str,
    filter_attr: &str,
) -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new(label);
    let path = dir.path().join(format!("{file_stem}.scxml"));
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="filter" name="{name}">
  <datamodel>
    <data id="i" sce:type="float64" sce:direction="in"/>
    <data id="o" sce:type="float64" sce:direction="out" sce:filter="{filter_attr}"/>
  </datamodel>
</scxml>
"#,
    );
    std::fs::write(&path, body).expect("write filter param fixture");
    (dir, path)
}

/// Assert that running sce-codegen on `scxml` yields a single NDJSON
/// `validation/missing-attribute` record whose `location.line` equals
/// the output `<data>` (line 7 in every fixture above). Used by the
/// three filter param tests so each branch — moving-average, debounce,
/// low-pass — gets its own regression assertion without copy-paste
/// drift.
fn assert_filter_param_anchored_at_output_data(scxml: &Path) {
    let out = run_generate(&sce_codegen_bin(), scxml, "json");
    assert!(
        !out.status.success(),
        "must fail when filter param is missing"
    );
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/missing-attribute");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(7),
        "must point at the output <data>, not <datamodel>: {parsed}"
    );
}

/// Moving-average filter without `sce:window`. Pins the
/// `FilterType::MovingAverage` arm of parse_filter's post-loop
/// param validation.
#[test]
fn json_mode_filter_moving_average_missing_window_reports_output_data_line() {
    let (_dir, scxml) = write_filter_missing_param_fixture(
        "leaf-precision",
        "filter_ma_no_window",
        "bad_ma",
        "moving-average",
    );
    assert_filter_param_anchored_at_output_data(&scxml);
}

/// Debounce filter without `sce:window`. Pins the
/// `FilterType::Debounce` arm — separate from moving-average so a
/// future refactor that splits the match arms cannot regress one
/// branch without tripping its own assertion.
#[test]
fn json_mode_filter_debounce_missing_window_reports_output_data_line() {
    let (_dir, scxml) = write_filter_missing_param_fixture(
        "leaf-precision",
        "filter_debounce_no_window",
        "bad_debounce",
        "debounce",
    );
    assert_filter_param_anchored_at_output_data(&scxml);
}

/// Low-pass filter without `sce:alpha`. Pins the
/// `FilterType::LowPass` arm.
#[test]
fn json_mode_filter_low_pass_missing_alpha_reports_output_data_line() {
    let (_dir, scxml) = write_filter_missing_param_fixture(
        "leaf-precision",
        "filter_lowpass_no_alpha",
        "bad_lowpass",
        "low-pass",
    );
    assert_filter_param_anchored_at_output_data(&scxml);
}

/// Lookup with no `<sce:entry>` children (empty entries collection)
/// must report at the `<datamodel>` container line, not the `<scxml>`
/// root. The `<sce:entry>` element's own attributes (`key`, `value`)
/// are XSD-required, so the per-entry leaf path is exercised by
/// parse_sce_entries' direct raises rather than this fixture; the
/// post-loop `entries.is_empty()` raise legitimately anchors at the
/// most specific node still in scope (`<datamodel>`). Pins
/// parse_lookup L272-281.
fn write_lookup_no_entries_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("leaf-precision");
    let path = dir.path().join("lookup_no_entries.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="lookup" name="bad_lookup">
  <datamodel>
    <data id="i" sce:type="uint8" sce:direction="in"/>
    <data id="o" sce:type="string" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    std::fs::write(&path, body).expect("write lookup fixture");
    (dir, path)
}

#[test]
fn json_mode_lookup_no_entries_reports_datamodel_line() {
    let (_dir, scxml) = write_lookup_no_entries_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let parsed: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stderr).unwrap().trim_end()).unwrap();
    assert_eq!(parsed["code"], "validation/empty-collection");
    assert_eq!(
        parsed["location"]["line"].as_u64(),
        Some(5),
        "must point at <datamodel>, not <scxml> root: {parsed}"
    );
}

#[test]
fn human_mode_remains_plain_text() {
    let (_dir, scxml) = write_missing_datamodel_fixture();
    let out = run_generate(&sce_codegen_bin(), &scxml, "human");
    assert!(!out.status.success());
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    // Human mode preserves the pre-existing banner exactly — any
    // change here is a user-visible regression.
    assert!(
        stderr.contains("Forge codegen error:"),
        "human banner missing: {stderr}"
    );
    // And it MUST NOT be JSON — anything grepping for `{` in human
    // output would otherwise silently mis-parse.
    assert!(
        !stderr.trim_start().starts_with('{'),
        "human mode must not emit JSON: {stderr}"
    );
}

/// Minimal but valid statechart the generator accepts without
/// requiring a script engine. Pins the shape of the success-path
/// stdout manifest.
fn write_trivial_statechart_fixture() -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new("stdout-manifest");
    let path = dir.path().join("trivial.scxml");
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="a" version="1.0" datamodel="ecmascript" name="trivial">
  <state id="a"><transition event="go" target="b"/></state>
  <state id="b"/>
</scxml>
"#;
    std::fs::write(&path, body).expect("write fixture");
    (dir, path)
}

#[test]
fn stdout_emits_single_json_manifest_on_success() {
    let (dir, scxml) = write_trivial_statechart_fixture();
    let out = Command::new(sce_codegen_bin())
        .args([
            "generate",
            scxml.to_str().unwrap(),
            "--language",
            "rust",
            "--output-dir",
            dir.path().to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn sce-codegen");

    assert!(out.status.success(), "generate must succeed on valid SCXML");

    // stderr holds no diagnostics for a clean run. Pinning this keeps
    // the streams orthogonal — warnings/deprecations in future must
    // either be structured on stderr or accepted as a contract change.
    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    assert!(
        stderr.trim().is_empty(),
        "stderr must be empty on clean generate: {stderr}"
    );

    // stdout is exactly one JSON line — the manifest.
    let stdout = String::from_utf8(out.stdout).expect("stdout utf8");
    let line = stdout.trim_end();
    assert!(
        !line.contains('\n'),
        "stdout must be a single line, got: {line}"
    );
    assert!(
        line.starts_with('{') && line.ends_with('}'),
        "stdout must be a JSON object: {line}"
    );

    let parsed: serde_json::Value =
        serde_json::from_str(line).expect("stdout manifest must parse as JSON");
    let obj = parsed.as_object().expect("root must be an object");

    // Required keys per SCE_ERROR_CONTRACT.md §10.
    for key in ["v", "kind", "generator", "artifacts", "needs_script_engine"] {
        assert!(obj.contains_key(key), "manifest missing '{key}': {line}");
    }
    assert_eq!(obj["v"].as_u64(), Some(1), "schema v pinned at 1: {line}");
    assert_eq!(obj["kind"], "generate", "kind pinned to subcommand: {line}");
    // Generator identity: the crate version is frozen pre-1.0, so this is
    // the only field that says which build produced the artifacts. A
    // consumer that commits generated output reads it here instead of
    // hand-maintaining a version sidecar. `unavailable` is the honest
    // answer on a build that could not read its sources, so both shapes
    // are legal — what is not legal is the field being absent or empty.
    let generator = obj["generator"]
        .as_str()
        .unwrap_or_else(|| panic!("generator must be a string: {line}"));
    assert!(
        !generator.is_empty(),
        "generator identity must not be blank: {line}"
    );
    assert_eq!(
        obj["needs_script_engine"].as_bool(),
        Some(false),
        "trivial machine has no scripts: {line}"
    );

    // Artifacts carry {path} objects, not bare strings — future fields
    // (size, hash, kind-of-artifact) must extend the object additively.
    let artifacts = obj["artifacts"]
        .as_array()
        .expect("artifacts must be an array");
    assert!(
        !artifacts.is_empty(),
        "rust backend must write at least one file: {line}"
    );
    for entry in artifacts {
        let e = entry
            .as_object()
            .expect("each artifact must be a JSON object, not a string");
        let p = e["path"]
            .as_str()
            .expect("artifact.path must be a string")
            .to_string();
        assert!(
            std::path::Path::new(&p).exists(),
            "manifest path must refer to a real file on disk: {p}"
        );
    }

    // `rejected` is absent on clean runs — consumers branch on presence.
    assert!(
        !obj.contains_key("rejected"),
        "rejected field must be omitted on clean generate: {line}"
    );
}

#[test]
fn stdout_does_not_emit_human_prose() {
    // Pins the removal of the legacy `Generated: X` / `Needs
    // ScriptEngine: Y` prose. Anything grep'ing those strings in
    // stdout must either migrate to reading the JSON manifest or
    // fail loudly here.
    let (dir, scxml) = write_trivial_statechart_fixture();
    let out = Command::new(sce_codegen_bin())
        .args([
            "generate",
            scxml.to_str().unwrap(),
            "--language",
            "rust",
            "--output-dir",
            dir.path().to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn sce-codegen");

    let stdout = String::from_utf8(out.stdout).expect("stdout utf8");
    assert!(
        !stdout.contains("Generated:"),
        "human-mode 'Generated:' line must not appear: {stdout}"
    );
    assert!(
        !stdout.contains("Needs ScriptEngine:"),
        "human-mode 'Needs ScriptEngine:' line must not appear: {stdout}"
    );
    assert!(
        !stdout.contains("Reason:"),
        "stale 'Reason:' prose must not appear: {stdout}"
    );
    assert!(
        !stdout.contains("Document rejected"),
        "human-mode 'Document rejected' line must not appear on clean generate: {stdout}"
    );
}

// ── sce:template preprocessing: end-to-end wire-contract coverage ──
//
// Exercises the full CLI path (read file → xinclude → template
// expansion → parse → validate → emit diagnostic) for `<sce:use>`
// failure modes. Each negative test confirms the `code`, `stage`,
// and `exit_code` an upstream consumer keys on. A positive test pins
// that a successfully-expanded template document produces clean
// codegen output (no diagnostic line on stderr).

/// Build a scratch directory populated with the given named
/// files. Returns the directory handle plus the primary file path
/// (the first entry, by convention the SCXML that sce-codegen
/// consumes).
fn write_template_fixture(label: &str, files: &[(&str, &str)]) -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new(label);
    let mut main_path: Option<PathBuf> = None;
    for (name, body) in files {
        let path = dir.path().join(name);
        std::fs::write(&path, body).expect("write fixture");
        if main_path.is_none() {
            main_path = Some(path);
        }
    }
    (
        dir,
        main_path.expect("fixtures must include at least one file"),
    )
}

/// Read the single NDJSON diagnostic line from stderr. Panics if
/// stderr doesn't contain exactly one JSON record.
fn single_diagnostic(stderr: &str) -> serde_json::Value {
    let trimmed = stderr.trim_end();
    let lines: Vec<&str> = trimmed.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "expected exactly one diagnostic line, got {}:\n{trimmed}",
        lines.len()
    );
    serde_json::from_str(lines[0])
        .unwrap_or_else(|e| panic!("stderr line is not valid JSON ({e}): {}", lines[0]))
}

#[test]
fn template_expansion_succeeds_on_well_formed_document() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="with_template">
  <state id="s1">
    <sce:use template="guard.sce-template.xml" port="80"/>
  </state>
</scxml>
"#;
    let tpl = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns:sce="http://sce.dev/ext" name="guard">
  <sce:param name="port" required="true"/>
  <transition cond="_event.data == {$port}" target="s1"/>
</sce:template>
"#;
    let (_dir, scxml) = write_template_fixture(
        "template-positive",
        &[("main.scxml", main_scxml), ("guard.sce-template.xml", tpl)],
    );
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(
        out.status.success(),
        "codegen must succeed on expanded document; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8(out.stderr).expect("stderr utf8");
    assert!(
        stderr.trim().is_empty(),
        "json mode emits no diagnostic line on success: {stderr}"
    );
}

#[test]
fn template_not_found_emits_xml_template_not_found() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="missing_template">
  <state id="s1">
    <sce:use template="missing.sce-template.xml" port="80"/>
  </state>
</scxml>
"#;
    let (_dir, scxml) = write_template_fixture("template-not-found", &[("main.scxml", main_scxml)]);
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success(), "missing template file must fail");
    assert_eq!(out.status.code(), Some(2), "XML stage exit code is 2");
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    assert_eq!(diag["code"], "xml/template-not-found");
    assert_eq!(diag["stage"], "xml");
    assert_eq!(diag["actual"], "missing.sce-template.xml");
}

#[test]
fn template_malformed_root_emits_xml_template_malformed() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="bad_template">
  <state id="s1">
    <sce:use template="bad.sce-template.xml"/>
  </state>
</scxml>
"#;
    // Root is not <sce:template> — expander rejects as Malformed.
    let bad_tpl = r#"<not-a-template><x/></not-a-template>"#;
    let (_dir, scxml) = write_template_fixture(
        "template-malformed",
        &[
            ("main.scxml", main_scxml),
            ("bad.sce-template.xml", bad_tpl),
        ],
    );
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    assert_eq!(diag["code"], "xml/template-malformed");
    assert_eq!(diag["stage"], "xml");
}

#[test]
fn template_missing_required_param_emits_add_attribute_fix() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="missing_param">
  <state id="s1">
    <sce:use template="guard.sce-template.xml"/>
  </state>
</scxml>
"#;
    let tpl = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns:sce="http://sce.dev/ext" name="guard">
  <sce:param name="port" required="true"/>
  <transition cond="_event.data == {$port}" target="s1"/>
</sce:template>
"#;
    let (_dir, scxml) = write_template_fixture(
        "template-missing-param",
        &[("main.scxml", main_scxml), ("guard.sce-template.xml", tpl)],
    );
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    assert_eq!(diag["code"], "xml/template-missing-param");
    // The param is missing, so the call site holds nothing of it to name
    // (SCE_ERROR_CONTRACT.md §2.1): `actual` is absent and the fix names it.
    assert!(diag.get("actual").is_none(), "{diag}");
    // Structured fix must name the missing attribute so repair bots
    // can patch without re-parsing the message.
    assert_eq!(diag["fix"]["kind"], "add_attribute");
    assert_eq!(diag["fix"]["element"], "sce:use");
    assert_eq!(diag["fix"]["attr"], "port");
}

#[test]
fn template_unknown_param_emits_xml_template_unknown_param() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="unknown_param">
  <state id="s1">
    <sce:use template="guard.sce-template.xml" port="80" typo="x"/>
  </state>
</scxml>
"#;
    let tpl = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns:sce="http://sce.dev/ext" name="guard">
  <sce:param name="port" required="true"/>
  <transition cond="_event.data == {$port}" target="s1"/>
</sce:template>
"#;
    let (_dir, scxml) = write_template_fixture(
        "template-unknown-param",
        &[("main.scxml", main_scxml), ("guard.sce-template.xml", tpl)],
    );
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    assert_eq!(diag["code"], "xml/template-unknown-param");
    assert_eq!(diag["actual"], "typo");
}

#[test]
fn template_missing_attribute_emits_add_attribute_fix() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="missing_attr">
  <state id="s1">
    <sce:use port="80"/>
  </state>
</scxml>
"#;
    let (_dir, scxml) =
        write_template_fixture("template-missing-attr", &[("main.scxml", main_scxml)]);
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(
        !out.status.success(),
        "missing template attribute must fail"
    );
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    // Deterministic fix points at the exact attribute to insert.
    assert_eq!(diag["code"], "xml/template-missing-attribute");
    assert_eq!(diag["stage"], "xml");
    assert_eq!(diag["fix"]["kind"], "add_attribute");
    assert_eq!(diag["fix"]["element"], "sce:use");
    assert_eq!(diag["fix"]["attr"], "template");
}

#[test]
fn template_cycle_emits_xml_template_cycle() {
    let main_scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s1" name="cycle">
  <state id="s1">
    <sce:use template="a.sce-template.xml"/>
  </state>
</scxml>
"#;
    // a uses b which uses a — chain detected when `a` reappears on
    // the expansion stack.
    let a_tpl = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns:sce="http://sce.dev/ext" name="a">
  <sce:use template="b.sce-template.xml"/>
</sce:template>
"#;
    let b_tpl = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns:sce="http://sce.dev/ext" name="b">
  <sce:use template="a.sce-template.xml"/>
</sce:template>
"#;
    let (_dir, scxml) = write_template_fixture(
        "template-cycle",
        &[
            ("main.scxml", main_scxml),
            ("a.sce-template.xml", a_tpl),
            ("b.sce-template.xml", b_tpl),
        ],
    );
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");
    assert!(!out.status.success());
    let diag = single_diagnostic(&String::from_utf8(out.stderr).unwrap());
    assert_eq!(diag["code"], "xml/template-cycle");
    assert_eq!(diag["stage"], "xml");
}

// ── Typed EventSchema guards: rejection vs. reported degradation ──────
//
// A transition guard reading `_event.data.<field>` from an imported
// EventSchema lowers to a native payload comparison and needs no script
// engine. These tests pin the two ways that can go wrong, and the
// boundary between them:
//
//   * the guard is not a Forge expression at all (`==` for `===`, an
//     undeclared field) → a rejection, on stderr, non-zero exit;
//   * the guard is legal but has no native form → generation succeeds
//     and the manifest names the fallback in `script_engine_causes`.
//
// The whole chain runs through `sce-codegen generate`, which parses a
// single document and never reaches the build orchestrator. Asserting at
// the CLI boundary is therefore load-bearing: a validator wired only into
// the orchestrator passes its own unit tests while this path emits
// unvalidated code.

/// Datamodel block for the fixtures whose `cond` reads a datamodel
/// identifier alongside the typed payload field.
const RETRY_DATAMODEL: &str = r#"<datamodel><data id="retry" expr="0"/></datamodel>"#;

/// A `flag: uint8` EventSchema for event `ping`, plus a machine that
/// guards on it with `cond`. Returns the machine's path.
///
/// `datamodel` is the machine's `<datamodel>` block, supplied per-test
/// rather than fixed: a `<data expr="…">` initializer is itself a
/// script-engine cause, so a fixture that always declared one could never
/// show a pure-static machine and would mask the very verdict under test.
fn write_typed_guard_fixture(label: &str, cond: &str, datamodel: &str) -> (ScratchDir, PathBuf) {
    let dir = ScratchDir::new(label);
    let schema = dir.path().join("schema.scxml");
    std::fs::write(
        &schema,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       name="schema" sce:kind="event-schema" sce:event-name="ping">
  <datamodel><data id="flag" sce:type="uint8" sce:direction="in"/></datamodel>
</scxml>
"#,
    )
    .expect("write schema fixture");

    let path = dir.path().join("m.scxml");
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       name="m" version="1.0" initial="idle" datamodel="ecmascript">
  <sce:import src="schema.scxml" kind="event-schema" as="FlagSchema"/>
  {datamodel}
  <state id="idle">
    <transition event="ping" cond="{cond}" target="hit"/>
    <transition event="ping" target="idle"/>
  </state>
  <state id="hit"/>
</scxml>
"#
    );
    std::fs::write(&path, body).expect("write machine fixture");
    (dir, path)
}

fn manifest_of(out: &std::process::Output) -> serde_json::Value {
    assert!(
        out.status.success(),
        "generate must succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout.clone()).expect("stdout utf8");
    serde_json::from_str(stdout.trim_end())
        .unwrap_or_else(|e| panic!("stdout is not a JSON manifest ({e}): {stdout}"))
}

/// Loose `==` on a typed guard is the build-time error SCE Forge §3.4
/// mandates — not a silent demotion to the script engine.
///
/// This is the regression: the receive-side typecheck used to swallow the
/// expression-parse failure on the premise that codegen would report it,
/// while codegen reduced the identical failure to "not natively
/// lowerable" and kept the script engine. Neither stage spoke, so a
/// one-character operator slip silently cost the machine its native
/// lowering, its `no_std` build, and its determinism.
#[test]
fn typed_guard_loose_equality_is_rejected() {
    let (_dir, scxml) = write_typed_guard_fixture("typed-loose-eq", "_event.data.flag == 1", "");
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(!out.status.success(), "loose == on a typed guard must fail");
    assert!(
        out.stdout.is_empty(),
        "no manifest on failure: {}",
        String::from_utf8_lossy(&out.stdout)
    );

    let diag = single_diagnostic(&String::from_utf8(out.stderr).expect("stderr utf8"));
    assert_eq!(diag["code"], "expression/strict-equality");
    assert_eq!(diag["stage"], "expression");
    assert_eq!(diag["spec"], "SCE Forge §3.4");
    // The author gets a one-step machine-applicable repair, which is what
    // makes the strictness affordable.
    assert_eq!(diag["fix"]["kind"], "replace_with");
    assert_eq!(diag["fix"]["to"], "===");
    // Anchored on the offending transition, and naming the document the
    // way the caller named it: `location.file` carries the path passed
    // to the CLI, not its basename, so a consumer can open it and the
    // `id` hash agrees with the other producer's
    // (SCE_ERROR_CONTRACT.md §2.2). Compared against the fixture path
    // rather than a literal, so the assertion states the contract
    // instead of restating one machine's spelling.
    assert_eq!(diag["location"]["file"], scxml.display().to_string());
}

/// An `_event.data.<field>` that the schema does not declare is a
/// rejection, with the declared field surface as the repair candidates.
///
/// Regression: `generate` parses one document and never reaches the build
/// orchestrator, where the receive-side typecheck used to be wired. The
/// field went unchecked and codegen lowered it anyway — emitting
/// `ev.nosuchfield` against a payload struct that has no such field, so
/// the defect surfaced as a compile error in the *generated* code with
/// nothing pointing back at the `cond`.
#[test]
fn typed_guard_unknown_field_is_rejected() {
    let (_dir, scxml) =
        write_typed_guard_fixture("typed-unknown-field", "_event.data.nosuchfield === 1", "");
    let out = run_generate(&sce_codegen_bin(), &scxml, "json");

    assert!(!out.status.success(), "unknown typed field must fail");
    let diag = single_diagnostic(&String::from_utf8(out.stderr).expect("stderr utf8"));
    assert_eq!(diag["code"], "validation/cross-kind-field-not-found");
    assert_eq!(diag["fix"]["kind"], "replace_one_of");
    assert_eq!(diag["fix"]["candidates"][0], "_event.data.flag");
}

/// The positive control: a well-formed typed guard lowers natively, and
/// the manifest says the machine is pure-static. `script_engine_causes`
/// is absent, not empty — a pure-static manifest carries no new bytes.
#[test]
fn typed_guard_strict_equality_lowers_native() {
    let (_dir, scxml) = write_typed_guard_fixture("typed-strict-eq", "_event.data.flag === 1", "");
    let manifest = manifest_of(&run_generate(&sce_codegen_bin(), &scxml, "json"));

    assert_eq!(manifest["needs_script_engine"], false);
    assert!(
        manifest.get("script_engine_causes").is_none(),
        "pure-static manifest must omit the key entirely: {manifest}"
    );
}

/// A guard that mixes a typed field with a datamodel identifier has no
/// native form — the bare identifier has no binding inside the generated
/// `matches!`. That is legal, so it generates; the point is that the
/// manifest now says *why* the engine came back.
#[test]
fn non_native_typed_guard_reports_its_cause() {
    let (_dir, scxml) = write_typed_guard_fixture(
        "typed-mixed-guard",
        "_event.data.flag === 1 &amp;&amp; retry &lt; 3",
        RETRY_DATAMODEL,
    );
    let manifest = manifest_of(&run_generate(&sce_codegen_bin(), &scxml, "json"));

    assert_eq!(manifest["needs_script_engine"], true);
    let causes = manifest["script_engine_causes"]
        .as_array()
        .unwrap_or_else(|| panic!("needs_script_engine=true must carry causes: {manifest}"));
    assert!(
        causes
            .iter()
            .any(|c| c["kind"] == "transition-guard" && c["state"] == "idle"),
        "the guard that lost its native lowering must be named: {manifest}"
    );
}

/// The rejection is scoped to the typed path. A `cond` that touches no
/// `_event.data` is plain ECMAScript bound for the script engine, even on
/// a schema-carrying event — `==` is legal there and stays legal. The
/// Forge expression language is a strict subset of ECMAScript, so
/// rejecting every cond it cannot parse would reject W3C-legal documents
/// that never asked for the typed path.
#[test]
fn loose_equality_outside_the_typed_path_still_generates() {
    let (_dir, scxml) =
        write_typed_guard_fixture("typed-untyped-cond", "retry == 1", RETRY_DATAMODEL);
    let manifest = manifest_of(&run_generate(&sce_codegen_bin(), &scxml, "json"));

    assert_eq!(manifest["needs_script_engine"], true);
}

/// `--version` must name the generator's sources, not just the frozen
/// crate version.
///
/// The reported failure downstream was a committed generated tree that no
/// single generator reproduced, kept undetected because the generator was
/// recorded by hand in a sidecar file. `0.1.0` alone cannot distinguish
/// two generators three months apart; the digest of their sources can,
/// and being able to ask the binary is what removes the hand-maintained
/// record that drifted.
#[test]
fn version_reports_the_generator_digest() {
    let out = Command::new(sce_codegen_bin())
        .arg("--version")
        .output()
        .expect("sce-codegen must be runnable");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let digest = text
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(c, _)| c)
        .unwrap_or_else(|| panic!("--version must carry a parenthesised digest, got: {text}"));
    // In this repo the build has its sources, so the fallback would mean
    // build.rs stopped reading them — the exact silent degradation that
    // makes a stamp untrustworthy.
    assert_ne!(
        digest,
        sce_build::generator_witness::DIGEST_UNAVAILABLE,
        "build.rs must read the generator's sources in this repository: {text}"
    );
    assert!(
        digest.len() == 64
            && digest
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "the digest must be a SHA-256 in lowercase hex: {text}"
    );
}

/// The generator `--version` reports, parsed once.
///
/// Every wire surface that stamps its producer has to agree with this
/// value, so the parse lives here rather than being spelled again per
/// surface — a second spelling is a second thing that can drift.
fn generator_from_version() -> String {
    let out = Command::new(sce_codegen_bin())
        .arg("--version")
        .output()
        .expect("sce-codegen must be runnable");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(c, _)| c.to_string())
        .unwrap_or_else(|| panic!("--version must carry a parenthesised digest, got: {text}"))
}

/// The manifest and `--version` must agree — two spellings of the same
/// fact that can disagree are worse than one.
#[test]
fn manifest_generator_matches_version_output() {
    let from_version = generator_from_version();

    let (dir, scxml) = write_trivial_statechart_fixture();
    let out = Command::new(sce_codegen_bin())
        .args([
            "generate",
            scxml.to_str().unwrap(),
            "--language",
            "rust",
            "--output-dir",
            dir.path().to_str().unwrap(),
        ])
        .output()
        .expect("spawn sce-codegen");
    let manifest = manifest_of(&out);
    assert_eq!(manifest["generator"], from_version);
}

/// A rejected run must name the generator that rejected the document.
///
/// `SCE_ERROR_CONTRACT.md` §8.1 tells consumers not to rely on `v1`
/// stability while the schema is `pre-release` and to pin a specific SCE
/// commit instead; `SCE_WIRE_CONTRACTS.md` policy 1 states the same rule
/// as a MUST. Honouring it requires the payload to name the generator it
/// came from, which is why the stdout manifest carries `generator`.
///
/// A rejected run writes no manifest at all — stdout is empty and the
/// exit code carries the failure — so on the path an authoring loop
/// actually iterates on, the diagnostic is the only record the consumer
/// receives. Without the stamp there, a consumer that chokes on a `fix`
/// shape cannot say which generator produced it, and attribution falls
/// back to the hand-maintained sidecar that
/// [`version_reports_the_generator_digest`] exists to remove.
#[test]
fn rejected_run_diagnostics_name_the_generator() {
    let from_version = generator_from_version();
    let (dir, scxml) = write_missing_datamodel_fixture();
    let out = Command::new(sce_codegen_bin())
        .args([
            "generate",
            scxml.to_str().unwrap(),
            "--language",
            "rust",
            "--output-dir",
            dir.path().to_str().unwrap(),
            "--error-format=json",
        ])
        .output()
        .expect("spawn sce-codegen");

    assert!(
        !out.status.success(),
        "fixture must be rejected for this to be the failure path"
    );
    assert!(
        out.stdout.is_empty(),
        "a rejected run writes no manifest, which is why the diagnostic \
         has to carry the stamp itself; stdout was: {}",
        String::from_utf8_lossy(&out.stdout)
    );

    let stderr = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    assert!(!lines.is_empty(), "rejection must emit at least one record");
    for line in lines {
        let record: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("NDJSON line must parse: {e}\n{line}"));
        assert_eq!(
            record["generator"], from_version,
            "every diagnostic record must name the generator: {line}"
        );
    }
}

/// The program `--version` reports, on its `program` line.
fn program_from_version() -> String {
    let out = Command::new(sce_codegen_bin())
        .arg("--version")
        .output()
        .expect("sce-codegen must be runnable");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines()
        .find_map(|line| line.strip_prefix("program "))
        .unwrap_or_else(|| panic!("--version must carry a program line, got: {text}"))
        .to_string()
}

/// `--version` names the program beside what generates, each by the digest the
/// library carries. They are two digests of two sets, so a change of a judge
/// moves the program's and leaves the one every generated file is named by.
#[test]
fn version_reports_the_programs_digest_beside_the_generations() {
    assert_eq!(generator_from_version(), sce_build::GENERATOR_SOURCE_DIGEST);
    assert_eq!(program_from_version(), sce_build::PROGRAM_SOURCE_DIGEST);
    assert_ne!(
        sce_build::GENERATOR_SOURCE_DIGEST,
        sce_build::PROGRAM_SOURCE_DIGEST
    );
}

/// A record names the sources that wrote it: that of a command that generates
/// names what generates, and that of one standing on a generation the program,
/// whose digest its own sources move.
#[test]
fn a_record_of_a_command_beside_the_generation_names_the_program() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let none = dir.path().join("none");
    let none = none.to_str().expect("a path of text");
    for (args, writer) in [
        (
            vec!["check", none, "--language", "rust"],
            sce_build::GENERATOR_SOURCE_DIGEST,
        ),
        (
            vec!["verify-generator", "--root", none],
            sce_build::PROGRAM_SOURCE_DIGEST,
        ),
    ] {
        let (code, record) = single_record(dir.path(), &args);
        assert_ne!(code, Some(0), "{args:?}");
        assert_eq!(record["generator"], writer, "{args:?}: {record}");
    }
}

/// The flags every command is offered and a judge's command has no use for are
/// refused of it by name, as they are of a command that generates nothing: the
/// commands of the program answer for the flags beside those of the generation.
#[test]
fn a_command_beside_the_generation_refuses_the_flags_of_a_generation() {
    let dir = tempfile::tempdir().expect("scratch dir");
    for (flags, said) in [
        (vec!["--plan"], "--plan applies only to the commands"),
        (
            vec!["--reads", "reads.txt"],
            "--reads applies only to the commands",
        ),
        (
            vec!["--type-arg", "T=int32"],
            "--type-arg names the instance of a generic document",
        ),
        (
            vec!["--assert-unchanged"],
            "--assert-unchanged applies only to the commands",
        ),
    ] {
        let mut args = flags.clone();
        args.push("verify-generator");
        let (code, record) = single_record(dir.path(), &args);
        assert_eq!(code, Some(20), "{args:?}: {record}");
        assert_eq!(record["code"], "cli/usage", "{args:?}: {record}");
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|text| text.contains(said)),
            "{args:?}: {record}"
        );
    }
}

/// Run `sce-codegen` from `cwd` in JSON mode and return the exit code and
/// the one record a single-fault input produces.
fn single_record(cwd: &Path, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let out = Command::new(sce_codegen_bin())
        .current_dir(cwd)
        .arg("--error-format=json")
        .args(args)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        out.stdout.is_empty(),
        "{args:?}: a refused run writes nothing to stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 1, "{args:?}: expected one record:\n{stderr}");
    let record = serde_json::from_str(lines[0])
        .unwrap_or_else(|e| panic!("{args:?}: NDJSON line must parse: {e}\n{stderr}"));
    (out.status.code(), record)
}

/// SCE_ERROR_CONTRACT.md §2.2: `location.file` is the path as the caller
/// named it, and it feeds the record's `id`. Every command that reads a
/// forge document therefore has to report one defect with one record —
/// `review-table`, `pseudo` and `coverage` used to report the basename,
/// which opens from one directory only and hashes to a different `id`
/// than `check` gives the same fault.
#[test]
fn every_command_reading_a_forge_document_names_it_as_the_caller_did() {
    let dir = ScratchDir::new("forge-diagnostic-path");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    std::fs::create_dir(root.join("nested")).expect("create nested dir");
    let path = root.join("nested/labels.scxml");
    std::fs::write(
        &path,
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" name="labels" version="1.0" sce:kind="enum" sce:underlying-type="invalid">
<sce:variant name="first" value="1"/>
</scxml>"#,
    )
    .expect("write fixture");

    let absolute = path.to_str().expect("utf-8 scratch path").to_string();
    for input in ["nested/labels.scxml".to_string(), absolute] {
        let mut reference_id: Option<serde_json::Value> = None;
        for command in ["check", "review-table", "pseudo", "coverage"] {
            let (code, record) = single_record(&root, &[command, input.as_str()]);
            assert_eq!(code, Some(2), "{command} {input}: {record}");
            assert_eq!(
                record["code"], "xml/schema-validation",
                "{command}: {record}"
            );
            assert_eq!(
                record["location"]["file"],
                input.as_str(),
                "{command}: {record}"
            );
            // The label is openable from where the caller stood.
            let named = record["location"]["file"].as_str().unwrap();
            assert_eq!(
                std::fs::read(root.join(named)).unwrap(),
                std::fs::read(&path).unwrap(),
                "{command}: location.file does not open the input"
            );
            match &reference_id {
                Some(id) => assert_eq!(&record["id"], id, "{command}: {record}"),
                None => reference_id = Some(record["id"].clone()),
            }
        }
    }
}

/// `pseudo` reads a statechart the way `check` does: the same label and
/// the same record, not a record naming the extension-free stem.
#[test]
fn pseudo_and_check_report_one_statechart_defect_with_one_record() {
    let dir = ScratchDir::new("pseudo-statechart-path");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    std::fs::create_dir(root.join("nested")).expect("create nested dir");
    let path = root.join("nested/machine.scxml");
    std::fs::write(
        &path,
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" name="machine" version="1.0">
<state id="waiting"><history id="saved" type="shallow"/></state>
</scxml>"#,
    )
    .expect("write fixture");

    let absolute = path.to_str().expect("utf-8 scratch path").to_string();
    for input in ["nested/machine.scxml".to_string(), absolute] {
        let (check_code, check) = single_record(&root, &["check", input.as_str()]);
        let (pseudo_code, pseudo) = single_record(&root, &["pseudo", input.as_str()]);
        assert_eq!(check["code"], "validation/missing-element", "{check}");
        assert_eq!(check["location"]["file"], input.as_str(), "{check}");
        assert_eq!(pseudo_code, check_code, "{pseudo}");
        assert_eq!(pseudo["id"], check["id"], "check={check}\npseudo={pseudo}");
        assert_eq!(
            pseudo["location"], check["location"],
            "check={check}\npseudo={pseudo}"
        );
    }
}

/// A document that cannot be read is a diagnostic in the run's error
/// format for every command, not prose and a bare exit status.
#[test]
fn an_unreadable_input_is_a_record_for_coverage_and_unresolved() {
    let dir = ScratchDir::new("unreadable-input");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    for command in ["check", "coverage", "unresolved"] {
        let (code, record) = single_record(&root, &[command, "absent/missing.scxml"]);
        assert_ne!(code, Some(0), "{command}: {record}");
        assert_eq!(record["code"], "cli/read-input", "{command}: {record}");
        assert_eq!(
            record["actual"], "absent/missing.scxml",
            "{command}: {record}"
        );
    }
}

/// Run `orchestrate` over `inputs` (flag, path pairs) from `root` and
/// return its one refusal.
///
/// `--input-root .` names a source root holding every input, so the
/// refusal is the one under test and not the source-hash coverage check,
/// which inputs in sibling directories would otherwise trip.
fn orchestrate_refusal(root: &Path, inputs: &[&str]) -> (Option<i32>, serde_json::Value) {
    let out = ScratchDir::new("orchestrate-refusal-out");
    let mut args = vec!["orchestrate", "--input-root", "."];
    args.extend_from_slice(inputs);
    args.extend_from_slice(&["-l", "rust", "--output-dir", out.path().to_str().unwrap()]);
    single_record(root, &args)
}

/// The documents of one build set share one namespace. Two inputs with
/// one name used to pass — the second document's artifacts overwrote the
/// first's and the run exited 0, its manifest listing one path twice.
/// The refusal names the later input as the caller spelled it, and the
/// earlier one as the conflicting site.
#[test]
fn two_documents_of_one_set_cannot_share_a_name() {
    let dir = ScratchDir::new("xdoc-duplicate-name");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    let lookup = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="lookup" name="quality">
  <datamodel>
    <data id="level" sce:type="uint8" sce:direction="in"/>
    <data id="grade" sce:type="string" sce:direction="out"/>
    <data id="mapping">
      <sce:entry key="0" value="NONE"/>
      <sce:entry key="1" value="LOW"/>
    </data>
  </datamodel>
</scxml>"#;
    for sub in ["first", "second"] {
        std::fs::create_dir(root.join(sub)).expect("create input dir");
        std::fs::write(root.join(sub).join("quality.scxml"), lookup).expect("write fixture");
    }
    let (code, record) = orchestrate_refusal(
        &root,
        &[
            "--forge",
            "first/quality.scxml",
            "--forge",
            "second/quality.scxml",
        ],
    );
    assert_ne!(code, Some(0), "{record}");
    assert_eq!(
        record["code"], "manifest/duplicate-document-name",
        "{record}"
    );
    assert_eq!(
        record["location"]["file"], "second/quality.scxml",
        "{record}"
    );
    assert_eq!(record["related"][0]["role"], "conflicting-use", "{record}");
    assert_eq!(
        record["related"][0]["location"]["file"], "first/quality.scxml",
        "{record}"
    );
}

/// Distinct names do not keep two documents' artifacts apart: each kind
/// derives its file names by its own rule, and the statechart `machine`
/// writes `machine_sm.rs` exactly as the forge document `machine_sm`
/// does. Refused rather than one overwriting the other.
#[test]
fn two_documents_of_one_set_cannot_write_one_artifact() {
    let dir = ScratchDir::new("xdoc-artifact-collision");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    std::fs::write(
        root.join("machine.scxml"),
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" name="machine" version="1.0" initial="idle"><state id="idle"/></scxml>"#,
    )
    .expect("write statechart");
    std::fs::write(
        root.join("machine_sm.scxml"),
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="lookup" name="machine_sm">
  <datamodel>
    <data id="level" sce:type="uint8" sce:direction="in"/>
    <data id="grade" sce:type="string" sce:direction="out"/>
    <data id="mapping">
      <sce:entry key="0" value="NONE"/>
    </data>
  </datamodel>
</scxml>"#,
    )
    .expect("write forge document");
    let (code, record) = orchestrate_refusal(
        &root,
        &["--scxml", "machine.scxml", "--forge", "machine_sm.scxml"],
    );
    assert_ne!(code, Some(0), "{record}");
    assert_eq!(
        record["code"], "manifest/artifact-path-collision",
        "{record}"
    );
    // Forge documents are generated first, so the statechart is the
    // second writer and the forge document the site it collides with.
    assert_eq!(record["location"]["file"], "machine.scxml", "{record}");
    assert_eq!(
        record["related"][0]["location"]["file"], "machine_sm.scxml",
        "{record}"
    );
}

/// A `--script-engine` refusal is a record in the run's error format, with
/// the engines that would work as its candidates. Both refusals used to be
/// prose on stderr and a bare exit 1, so a JSON consumer received nothing
/// to route on.
#[test]
fn a_script_engine_refusal_is_a_record_with_its_candidates() {
    use sce_build::generator::{Language, ScriptEngineTarget};

    let dir = ScratchDir::new("script-engine-refusal");
    let root = dir.path().canonicalize().expect("canonical scratch dir");
    std::fs::write(
        root.join("machine.scxml"),
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" name="machine" version="1.0" initial="idle"><state id="idle"/></scxml>"#,
    )
    .expect("write statechart");
    let out = ScratchDir::new("script-engine-refusal-out");
    let out_dir = out.path().to_str().unwrap();

    // Derived, not named: the pair a backend refuses moves as arms land.
    let (lang, engine) = Language::ALL
        .iter()
        .find_map(|lang| {
            ScriptEngineTarget::ALL
                .iter()
                .find(|target| !lang.supports_script_engine_target(**target))
                .map(|target| (*lang, *target))
        })
        .expect("some backend refuses some script-engine language");
    let supported: Vec<&str> = ScriptEngineTarget::ALL
        .iter()
        .filter(|target| lang.supports_script_engine_target(**target))
        .map(|target| target.wire_name())
        .collect();

    for command in [
        vec!["generate", "machine.scxml", "-o", out_dir],
        vec!["check", "machine.scxml"],
    ] {
        let mut unknown = command.clone();
        unknown.extend(["-l", lang.canonical_name(), "--script-engine", "quickjs"]);
        let (code, record) = single_record(&root, &unknown);
        assert_eq!(code, Some(20), "{unknown:?}: {record}");
        assert_eq!(record["code"], "cli/unknown-script-engine", "{record}");
        assert_eq!(record["actual"], "quickjs", "{record}");
        assert_eq!(
            record["fix"]["candidates"],
            serde_json::json!(sce_build::manifest::SCRIPT_ENGINE_LANGUAGES),
            "{record}"
        );

        let mut unsupported = command.clone();
        unsupported.extend([
            "-l",
            lang.canonical_name(),
            "--script-engine",
            engine.wire_name(),
        ]);
        let (code, record) = single_record(&root, &unsupported);
        assert_eq!(code, Some(20), "{unsupported:?}: {record}");
        assert_eq!(record["code"], "cli/unsupported-script-engine", "{record}");
        assert_eq!(record["actual"], engine.wire_name(), "{record}");
        assert_eq!(
            record["fix"]["candidates"],
            serde_json::json!(supported),
            "{record}"
        );
    }
}
