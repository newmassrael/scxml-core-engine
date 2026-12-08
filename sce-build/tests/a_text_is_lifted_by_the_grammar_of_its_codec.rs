// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `<sce:lift codec>` (docs/adr/0163, D12): a text a statechart holds read into a
// value by the grammar of a text codec it imports, or why not kept as a record of
// the standard refusal document. Each rule of the statement is refused on its own
// code and on the row of the element, the bound of the text read is held to
// check 4 of D2, and every lane whose runtime holds no reader of a text by a
// plan refuses the machine by name.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::standard_host::HostLane;
use sce_build::generator::Language;
use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Run `sce-codegen <args…> probe.scxml` with JSON diagnostics, `siblings` written
/// beside the document where its imports resolve, and return `(exit_ok, output)`.
fn run(args: &[&str], doc: &str, siblings: &[(String, String)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The documents of the version a text codec reads, as the fixtures of the
/// static data model hold them: the codec, the record it reads a text into,
/// and the union, the records and the enum the record holds.
const SEMVER_DOCUMENTS: [&str; 6] = [
    "codec_semver_text.scxml",
    "semver_version.scxml",
    "union_semver_identifier.scxml",
    "semver_numeric.scxml",
    "semver_alphanumeric.scxml",
    "enum_semver_identifier_kind.scxml",
];

/// The files every statechart below imports: the documents of the version and
/// `given.scxml`, the event `given` whose `text` of up to 64 bytes is lifted.
fn siblings() -> Vec<(String, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let mut files: Vec<(String, String)> = SEMVER_DOCUMENTS
        .iter()
        .map(|name| {
            let text = std::fs::read_to_string(fixtures.join(name))
                .unwrap_or_else(|e| panic!("read the fixture {name}: {e}"));
            ((*name).to_string(), text)
        })
        .collect();
    files.push((
        "given.scxml".to_string(),
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="given" sce:event-name="given">
  <datamodel>
    <data id="text" sce:type="string[64]" sce:direction="in"/>
  </datamodel>
</scxml>
"#
        .to_string(),
    ));
    files
}

/// A statechart whose transition on `given` holds `body`; `datamodel` its data
/// model. The statement a body holds stands on [`LIFT_LINE`].
fn statechart(datamodel: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}" name="probe">
  <sce:import kind="codec" src="codec_semver_text.scxml" as="VersionText"/>
  <sce:import kind="event-schema" src="given.scxml" as="Given"/>
  <sce:import kind="enum" src="enum_semver_identifier_kind.scxml" as="IdentifierKind"/>
  <sce:import kind="event-schema" src="semver_numeric.scxml" as="Numeric"/>
  <sce:import kind="event-schema" src="semver_alphanumeric.scxml" as="Alphanumeric"/>
  <sce:import kind="union" src="union_semver_identifier.scxml" as="Identifier"/>
  <sce:import kind="event-schema" src="semver_version.scxml" as="Version"/>
  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="LiftRefusal"/>
  <datamodel>
    <data id="version" sce:type="optional&lt;record:Version&gt;" expr="null"/>
    <data id="identifier" sce:type="optional&lt;union:Identifier&gt;" expr="null"/>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null"/>
  </datamodel>
  <state id="s">
    <transition event="given" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

const LIFT_LINE: u32 = 20;

/// A lift of the event's text by `attrs` (the codec or the schema it is read
/// by) into `location`, its refusal kept in `why`, on the line [`LIFT_LINE`].
fn lift(attrs: &str, location: &str) -> String {
    format!(
        r#"      <sce:lift text="_event.data.text" {attrs} location="{location}" refusal="why"/>"#
    )
}

/// The lift every test starts from: by the codec `VersionText` into `version`.
fn by_codec() -> String {
    lift(r#"codec="VersionText""#, "version")
}

/// `check` of a `sce-static` statechart whose transition holds `body`, under
/// `limits` (each `name=N`).
fn check(body: &str, limits: &[&str]) -> (bool, String) {
    let mut args: Vec<&str> = Vec::new();
    for &limit in limits {
        args.extend(["--limit", limit]);
    }
    args.push("check");
    run(&args, &statechart("sce-static", body), &siblings())
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

/// D12: a text of a bounded place read by an imported text codec into a
/// variable of the type its grammar reads, its refusal kept as a record of the
/// standard refusal document. Turns red if the judge refuses it.
#[test]
fn a_lift_by_a_text_codec_that_keeps_every_rule_is_accepted() {
    let (ok, out) = check(&by_codec(), &[]);
    assert!(ok, "a lift by a text codec keeps every rule:\n{out}");
}

/// Turns red if a lift may name a codec the document does not import, or one
/// that is no text codec, and the refusal does not name the codecs there are.
#[test]
fn a_codec_the_document_does_not_import_is_an_invalid_attribute() {
    let (ok, out) = check(&lift(r#"codec="VersionTxet""#, "version"), &[]);
    assert!(!ok);
    assert_refused_at(&out, "validation/invalid-attribute", LIFT_LINE);
    assert!(
        out.contains("VersionText"),
        "the candidates name the text codecs:\n{out}"
    );
}

/// Turns red if the parser lets a lift name both what reads JSON and what
/// reads a text by a grammar.
#[test]
fn a_lift_that_names_a_schema_and_a_codec_is_refused() {
    let (ok, out) = check(
        &lift(r#"schema="Version" codec="VersionText""#, "version"),
        &[],
    );
    assert!(!ok);
    assert_refused_at(&out, "validation/attribute-rule-violated", LIFT_LINE);
    assert!(
        out.contains("one of `schema` and `codec`"),
        "the refusal names the rule:\n{out}"
    );
}

/// A number, a union the record holds, and no variable. Turns red if a lift by
/// a codec may replace a variable of a type other than the one its grammar
/// reads.
#[test]
fn a_location_of_another_type_than_the_codec_reads_is_refused() {
    for location in ["count", "identifier", "nothing"] {
        let (ok, out) = check(&lift(r#"codec="VersionText""#, location), &[]);
        assert!(!ok, "location {location}");
        assert_refused_at(&out, "validation/lift-location", LIFT_LINE);
        assert!(
            out.contains("the type codec 'codec_semver_text' reads"),
            "the refusal names the type the codec reads:\n{out}"
        );
    }
}

/// Check 4 of D2 is judged at the bound of the text read: the version's
/// grammar holds points it reads with Reps's tables, a bit for each byte of
/// the text and each state of their scanners, so a bound of one bit refuses
/// the read of a text of 64 bytes. Turns red if the judge does not hold the
/// lift to the bound, or names another text or length.
#[test]
fn a_text_whose_tables_pass_the_bound_of_their_bits_is_refused() {
    let (ok, out) = check(&by_codec(), &[]);
    assert!(ok, "the tables fit the default bound:\n{out}");
    let (ok, out) = check(&by_codec(), &["grammar_scan_table_bits=1"]);
    assert!(!ok, "the tables pass a bound of one bit:\n{out}");
    assert_refused_at(&out, "grammar/scan-table-too-large", LIFT_LINE);
    assert!(
        out.contains("reads `_event.data.text`, a text of up to 64 bytes"),
        "the refusal names the text and its bound:\n{out}"
    );
}

#[test]
fn a_lift_by_a_codec_under_another_data_model_is_refused() {
    let (ok, out) = run(
        &["check"],
        &statechart("ecmascript", &by_codec()),
        &siblings(),
    );
    assert!(!ok);
    assert!(
        out.contains("\"code\":\"scxml/static-datamodel-rule\""),
        "a lift exists only under sce-static:\n{out}"
    );
}

/// D12: every lane whose runtime holds no reader of a text by a plan, and the
/// Interpreter, refuses a machine that lifts by a codec by name, on the
/// statement. Turns red if one writes the machine, or refuses it under another
/// code or for another construct.
#[test]
fn every_lane_but_rust_refuses_a_lift_by_a_codec_by_name() {
    let doc = statechart("sce-static", &by_codec());
    let siblings = siblings();
    let (ok, out) = run(&["check"], &doc, &siblings);
    assert!(ok, "the document keeps every rule:\n{out}");
    let construct = r#"<sce:lift codec=\"VersionText\">"#;
    for &language in Language::ALL.iter().filter(|l| **l != Language::Rust) {
        let lane = HostLane::Generated(language).wire_name();
        let (ok, out) = run(&["check", "-l", language.canonical_name()], &doc, &siblings);
        assert!(!ok, "{lane} holds no reader:\n{out}");
        assert_refused_at(&out, "codegen/text-codec-not-served", LIFT_LINE);
        assert!(
            out.contains(&format!(
                "which the {lane} lane does not serve: it is served on rust"
            )),
            "the refusal names the lane and the lanes that serve it:\n{out}"
        );
        assert!(
            out.contains(construct),
            "the refusal names the statement and its codec:\n{out}"
        );
    }
    let (ok, out) = run(&["lower"], &doc, &siblings);
    assert!(!ok, "the Interpreter holds no reader:\n{out}");
    assert_refused_at(&out, "codegen/text-codec-not-served", LIFT_LINE);
    assert!(
        out.contains("which the interpreter lane does not serve"),
        "the Interpreter refuses it by its own name:\n{out}"
    );
}

/// `generate -l rust` of the `sce-static` statechart whose transition holds
/// `body`: whether it passed, what it said, and every Rust file it wrote,
/// joined.
fn generate_rust(body: &str) -> (bool, String, String) {
    let out_dir = tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let (ok, said) = run(
        &["generate", "-l", "rust", "-o", out.as_str()],
        &statechart("sce-static", body),
        &siblings(),
    );
    let mut written = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("read the output") {
        let path = entry.expect("an output file").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            written.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
    (ok, said, written)
}

/// The reader's module in the runtime the Rust machine calls.
const TEXT: &str = "::sce_forge_runtime::grammar::text";

/// D6 and D12, docs/adr/0208: Rust writes the lift as a call of the entry
/// point the codec's unit prints, `read`, in a workspace of the statement the
/// unit sizes from the text's bound of 64 bytes, its value named in the
/// machine's storage; the value read is made the machine's at any depth, a list
/// of identifiers element by element and each identifier case by case from the
/// union the unit's types declare; the value replaces the location whole, and
/// a refusal is kept by each code of the reader, with the bound it broke and
/// the offset of the byte it refused. The machine prints no binder of its own:
/// the unit's is the only one. Turns red if the lowering calls another entry
/// point, sizes the workspace by another bound, prints a binder, leaves a code
/// without an arm, or drops the offset.
#[test]
fn rust_writes_a_lift_by_a_codec_as_a_read_by_its_plan() {
    let (ok, said, written) = generate_rust(&by_codec());
    assert!(ok, "Rust serves a lift by a codec:\n{said}");
    for needle in [
        "// docs/adr/0163: <sce:lift text=\"_event.data.text\" codec=\"VersionText\">".to_string(),
        "let mut sce_workspace = super::codec_semver_text::Workspace::<{ \
         super::codec_semver_text::workspace_bytes(64) }>::new();"
            .to_string(),
        "let sce_read: ::core::result::Result<super::codec_semver_text::Value::<SceStorage>, _> = \
         super::codec_semver_text::read(&"
            .to_string(),
        "Ok(sce_value) => ".to_string(),
        "::BoundedList::widened_map(&sce_value.pre, |v| ".to_string(),
        "union_semver_identifier::UnionSemverIdentifier::Numeric(v) => ".to_string(),
        format!("{TEXT}::Code::Unexpected => "),
        format!("{TEXT}::Code::NulInText => "),
        "sce_refusal.bound().and_then(|bound| u32::try_from(bound).ok())".to_string(),
        "u32::try_from(sce_refusal.offset()).ok()".to_string(),
    ] {
        assert!(
            written.contains(&needle),
            "expected `{needle}` in:\n{written}"
        );
    }
    assert!(
        !written.contains("::sce_forge_runtime::grammar::json"),
        "a lift by a codec reads no JSON:\n{written}"
    );
    for printed_by_the_unit in [
        format!("{TEXT}::Bind for"),
        format!("{TEXT}::decimal(lexeme)"),
        "codec_semver_text::PLAN".to_string(),
    ] {
        assert!(
            !written.contains(&printed_by_the_unit),
            "the machine names `{printed_by_the_unit}`, which only the codec's unit prints:\n{written}"
        );
    }
}
