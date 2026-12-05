// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A bound is an expression of a generic document's bound parameters
//! (docs/adr/0192): `string[(4 * $N + 2) / 3]`, the base64url text of `N`
//! bytes, is written where a type is written and in `<sce:bound-arg bound>`
//! (D1); the check of the generic decides two bounds by their normal forms and
//! refuses what they leave undecided (D2); and an instance writes each
//! expression as its value at its arguments, refused as a number where that is
//! 0 or past 2^32 - 1 (D4).
//!
//! The documents are judged where every reader reads one
//! (`parse_forge_with_imports`), an import's arguments where the importer's
//! imports are read for generation (`check_once::check_imports`), and an
//! instance where every reader of an imported document reads it
//! (`import_source::imported`), from documents written beside each other in a
//! directory of their own.

use std::path::{Path, PathBuf};

use sce_build::forge::check_once::check_imports;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::import_source::{imported, label_of, ImportFailure};
use sce_build::forge::model::{ForgeDocument, ForgeImport, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::pseudo::render;
use sce_build::forge::unpseudo;
use sce_build::forge::value_type::{bound_order, Bound, BoundOrder, TypeRefusal, WrittenType};
use sce_build::DocumentLabel;
use tempfile::tempdir;

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// An event schema `name` whose root holds `declarations` and whose
/// datamodel holds `fields`.
fn schema(name: &str, declarations: &str, fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="probe.{name}">
{declarations}
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
    )
}

/// An event schema `holder` that holds the document `src` as the record
/// `Held`, imported with `arguments`, with `declarations` at its root.
fn holder(declarations: &str, src: &str, arguments: &str) -> String {
    schema(
        "holder",
        &format!(
            r#"{declarations}
  <sce:import kind="event-schema" src="{src}" as="Held">
{arguments}
  </sce:import>"#
        ),
        r#"    <data id="inner" sce:type="record:Held" sce:direction="in"/>"#,
    )
}

fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the document parses: {e:?}\n{text}"))
        .expect("a forge document")
}

fn refused(text: &str) -> Located<ForgeError> {
    match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(refused) => refused,
    }
}

/// The wire code of a refusal, and the line it is placed on.
fn code_of(err: &Located<ForgeError>) -> (DiagnosticCode, Option<u32>) {
    (err.error.to_diagnostics()[0].code, err.location.line)
}

/// The row of `text` that first holds `needle`, counted from 1.
fn line_of(text: &str, needle: &str) -> Option<u32> {
    text.lines()
        .position(|line| line.contains(needle))
        .map(|at| u32::try_from(at + 1).expect("a short document"))
}

/// The column, counted from 1 in characters, at which `token` first stands
/// on the row of `text` that first holds `needle`.
fn col_of(text: &str, needle: &str, token: &str) -> Option<u32> {
    let row = text.lines().find(|line| line.contains(needle))?;
    let at = row.find(token)?;
    u32::try_from(row[..at].chars().count() + 1).ok()
}

/// The document `import` names, read from `dir` as every reader of an
/// imported document reads it: its parse, or the refusal of the document or
/// of the arguments the import passes.
fn read_import(dir: &Path, import: &ForgeImport) -> Result<ParsedForge, Located<ForgeError>> {
    match imported(dir, import) {
        Ok(read) => Ok(read.parsed.expect("an instance is a forge document")),
        Err(ImportFailure::Refused(refusal)) => Err(refusal),
        Err(ImportFailure::Unread(error)) => panic!("the document reads: {error}"),
    }
}

/// The type of the field `id` of the event schema `parsed`, as written.
fn field_type(parsed: &ParsedForge, id: &str) -> String {
    let ForgeDocument::EventSchema(model) = &parsed.document else {
        panic!("an event schema, got {:?}", parsed.document.kind());
    };
    model
        .fields
        .iter()
        .find(|field| field.id == id)
        .unwrap_or_else(|| panic!("the field {id}"))
        .sce_type
        .to_string()
}

/// The generic `text_of`: the text of `N` bytes in base64url, of
/// `(4 * N + 2) / 3` characters, and in hex, of `2 * N`.
fn text_of() -> String {
    schema(
        "text_of",
        r#"  <sce:bound-param name="N"/>"#,
        r#"    <data id="url" sce:type="string[(4 * $N + 2) / 3]" sce:direction="in"/>
    <data id="hex" sce:type="string[$N * 2]" sce:direction="in"/>"#,
    )
}

/// D1: an expression is read where a type is written, into its normal form,
/// which is how the document's type spells it and which parameters it names.
#[test]
fn an_expression_of_the_bound_parameters_is_read_into_its_normal_form() {
    let parsed = parse(&text_of());
    assert_eq!(field_type(&parsed, "url"), "string[(4 * $N + 2) / 3]");
    assert_eq!(field_type(&parsed, "hex"), "string[2 * $N]");
    let written = WrittenType::read("string[(4 * $N + 2) / 3]").expect("a type of the grammar");
    assert_eq!(written.bound_params(), vec!["N"]);
    // Equal normal forms are one bound, however each is written.
    assert_eq!(
        WrittenType::read("bytes[$N + $N]").expect("a type of the grammar"),
        WrittenType::read("bytes[2 * $N]").expect("a type of the grammar")
    );
}

/// D1: an expression names a parameter the document declares, in a document
/// that declares one, and a divisor is a positive natural; a lower count
/// stands beside a number, a limit or one parameter alone.
#[test]
fn an_expression_is_refused_where_it_names_no_parameter_or_one_undeclared() {
    // A document that declares no bound parameter.
    let text = schema(
        "plain",
        "",
        r#"    <data id="text" sce:type="string[2 * $N]" sce:direction="in"/>"#,
    );
    assert_eq!(
        code_of(&refused(&text)),
        (
            DiagnosticCode::BoundExprNoParameter,
            line_of(&text, r#"id="text""#)
        )
    );
    // An argument of an expression, in an importer that declares none.
    let text = holder(
        "",
        "text_of.scxml",
        r#"    <sce:bound-arg name="N" bound="2 * $N"/>"#,
    );
    assert_eq!(
        code_of(&refused(&text)),
        (
            DiagnosticCode::BoundExprNoParameter,
            line_of(&text, "<sce:bound-arg")
        )
    );
    // An expression of no parameter is a number, written as one.
    let text = schema(
        "generic",
        r#"  <sce:bound-param name="N"/>"#,
        r#"    <data id="label" sce:type="string[$N]" sce:direction="in"/>
    <data id="text" sce:type="string[2 * 3]" sce:direction="in"/>"#,
    );
    assert_eq!(
        code_of(&refused(&text)),
        (
            DiagnosticCode::BoundExprConstant,
            line_of(&text, r#"id="text""#)
        )
    );
    // A parameter the document does not declare.
    let text = schema(
        "generic",
        r#"  <sce:bound-param name="N"/>"#,
        r#"    <data id="text" sce:type="string[$N + $M]" sce:direction="in"/>"#,
    );
    assert_eq!(
        code_of(&refused(&text)),
        (
            DiagnosticCode::TypeParamUnknownParameter,
            line_of(&text, r#"id="text""#)
        )
    );
    // A divisor that is a parameter, and a lower count beside an expression.
    assert!(
        matches!(
            WrittenType::read("string[$N / $M]"),
            Err(TypeRefusal::BadDivisor { written, .. }) if written == "$M"
        ),
        "a divisor is a positive natural written in digits"
    );
    assert!(
        matches!(
            WrittenType::read("list<uint8>[2..2 * $N]"),
            Err(TypeRefusal::ExpressionBesideCount { .. })
        ),
        "a lower count stands beside one parameter alone"
    );
    WrittenType::read("list<uint8>[2..$N]").expect("a lower count beside one parameter");
}

/// D2: a value fits a place where the two normal forms are equal, where the
/// place's is the value's plus a natural, and where the value is a number at
/// most the place's least value; a value whose least is past a number is past
/// it; nothing else is decided.
#[test]
fn two_bounds_are_decided_by_their_normal_forms() {
    let bound = |text: &str| Bound::read(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let order = |value: &str, place: &str| bound_order(&bound(value), &bound(place), &|_| 1);
    assert_eq!(order("$N + $N", "2 * $N"), BoundOrder::Fits);
    assert_eq!(order("$N", "$N + 1"), BoundOrder::Fits);
    assert_eq!(order("2", "(4 * $N + 2) / 3"), BoundOrder::Fits);
    assert_eq!(order("2 * $N", "1"), BoundOrder::Past);
    assert_eq!(order("$N + 1", "$N"), BoundOrder::NotComparable);
    assert_eq!(order("3", "(4 * $N + 2) / 3"), BoundOrder::NotComparable);
    // One function of two forms: the form does not decide it.
    assert_eq!(order("(2 * $N) / 2", "$N"), BoundOrder::NotComparable);
}

/// A generic algorithm that builds the byte string it returns, of
/// `bytes[returned]`, in a buffer of `bytes[held]`, with `declarations`.
fn byte_builder(declarations: &str, returned: &str, held: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="builder">
{declarations}
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bytes[{returned}]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[{held}]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// D2 at the rule that the buffer a body builds is of the bound it returns:
/// two bounds of one normal form are one bound, and two forms the build cannot
/// decide are refused as not comparable, at the buffer's bound.
#[test]
fn a_buffer_and_its_return_are_one_bound_only_where_their_forms_are_equal() {
    parse(&byte_builder(
        r#"  <sce:bound-param name="N"/>"#,
        "2 * $N",
        "$N + $N",
    ));
    // Written without the spaces of its normal form, so the record's
    // `actual` is told apart from the form the message names.
    let text = byte_builder(r#"  <sce:bound-param name="N"/>"#, "$N", "(2*$N)/2");
    let err = refused(&text);
    assert_eq!(
        code_of(&err),
        (
            DiagnosticCode::BoundExprNotComparable,
            line_of(&text, r#"<sce:var name="out""#)
        )
    );
    // Placed at the bound inside the bracket of the `type` that states it,
    // the token the refusal is about, which the record reports as written
    // (SCE_ERROR_CONTRACT.md section 3.1.1); the message names the two
    // normal forms.
    assert_eq!(
        err.location.col,
        col_of(&text, r#"<sce:var name="out""#, "(2*$N)/2")
    );
    let diagnostic = &err.to_diagnostics()[0];
    assert_eq!(diagnostic.actual.as_deref(), Some("(2*$N)/2"));
    assert!(
        diagnostic.message.contains("(2 * $N) / 2"),
        "{}",
        diagnostic.message
    );
    // Two parameters, neither of which the build orders against the other.
    let text = byte_builder(
        r#"  <sce:bound-param name="N"/>
  <sce:bound-param name="M"/>"#,
        "$N",
        "$M",
    );
    assert_eq!(
        code_of(&refused(&text)).0,
        DiagnosticCode::BoundExprNotComparable
    );
}

/// The rule that a buffer is of the bound it returns, between two numbers
/// written in brackets, refuses the buffer's at the bound inside its
/// `type`, as the rule of two expressions does, and reports that number as
/// written.
#[test]
fn a_buffer_bound_in_its_type_is_refused_at_its_bracket() {
    let text = byte_builder("", "16", "8");
    let err = refused(&text);
    assert_eq!(
        code_of(&err),
        (
            DiagnosticCode::ValidationInvalidAttribute,
            line_of(&text, r#"<sce:var name="out""#)
        )
    );
    assert_eq!(
        err.location.col,
        col_of(&text, r#"<sce:var name="out""#, "8]")
    );
    assert_eq!(err.to_diagnostics()[0].actual.as_deref(), Some("8"));
}

/// D1 on the page: a bound of bound parameters has no number before its
/// instance, so the rendering writes it in its type's bracket, a local's and
/// a return's alike, and the reader reads it back into the same bound.
#[test]
fn a_rendering_writes_an_expression_in_its_bracket_and_reads_it_back() {
    let document = parse(&byte_builder(
        r#"  <sce:bound-param name="N"/>"#,
        "(4 * $N + 2) / 3",
        "(2 + $N * 4) / 3",
    ))
    .document;
    let rendered = render(&document).expect("the algorithm renders");
    assert!(
        rendered.contains("out: bytes[(4 * $N + 2) / 3]"),
        "{rendered}"
    );
    assert!(
        rendered.contains("-> bytes[(4 * $N + 2) / 3]"),
        "{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).expect("the rendering reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        unpseudo::ir_for_comparison(&document).expect("a model serialises")
    );
}

/// The fixtures of `sce-build/tests/fixtures/instance/`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/instance")
}

/// D2 at an import: an argument of the importer's own bound parameters is at
/// least its value where each is at its `min`, which the imported parameter's
/// `min` is held to. `counted.scxml` holds at least two elements.
#[test]
fn an_expression_handed_to_a_generic_is_held_to_its_parameters_min() {
    let dir = tempdir().expect("tempdir");
    std::fs::copy(
        fixtures().join("counted.scxml"),
        dir.path().join("counted.scxml"),
    )
    .expect("copy the fixture");
    let importer = |bound: &str| {
        parse(&holder(
            r#"  <sce:bound-param name="M"/>"#,
            "counted.scxml",
            &format!(r#"    <sce:bound-arg name="N" bound="{bound}"/>"#),
        ))
    };
    check_imports(&importer("2 * $M"), dir.path(), "probe.scxml")
        .expect("2 * M is at least 2 where M is at least 1");
    let err = check_imports(&importer("$M / 2"), dir.path(), "probe.scxml")
        .expect_err("M / 2 is 0 where M is 1");
    assert_eq!(
        code_of(&err).0,
        DiagnosticCode::TypeParamArgumentOutsideClass
    );
    assert!(
        err.to_string().contains("is at least 0, below the min 2"),
        "{err}"
    );
}

/// D4: an instance writes each expression as its value at its arguments, and
/// an expression a generic hands its own import as the number it is there.
#[test]
fn an_instance_writes_each_expression_as_its_value() {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("text_of.scxml"), text_of()).expect("write the generic");
    let importer = parse(&holder(
        "",
        "text_of.scxml",
        r#"    <sce:bound-arg name="N" bound="32"/>"#,
    ));
    let instance = read_import(dir.path(), &importer.imports[0])
        .unwrap_or_else(|refused| panic!("the instance is read: {refused:?}"));
    assert!(instance.parameters.is_empty());
    assert_eq!(field_type(&instance, "url"), "string[43]");
    assert_eq!(field_type(&instance, "hex"), "string[64]");

    // A generic that hands `2 * M` on: its instance at 16 imports the
    // instance at 32.
    std::fs::write(
        dir.path().join("relay.scxml"),
        holder(
            r#"  <sce:bound-param name="M"/>"#,
            "text_of.scxml",
            r#"    <sce:bound-arg name="N" bound="2 * $M"/>"#,
        ),
    )
    .expect("write the relay");
    let importer = parse(&schema(
        "outer",
        r#"  <sce:import kind="event-schema" src="relay.scxml" as="Relay">
    <sce:bound-arg name="M" bound="16"/>
  </sce:import>"#,
        r#"    <data id="inner" sce:type="record:Relay" sce:direction="in"/>"#,
    ));
    let relay = read_import(dir.path(), &importer.imports[0])
        .unwrap_or_else(|refused| panic!("the relay's instance is read: {refused:?}"));
    let held = relay
        .imports
        .iter()
        .find(|import| import.alias == "Held")
        .expect("the relay's import of the generic");
    let handed = &held.arguments.bounds[0].bound;
    assert_eq!((handed.max, handed.expr.is_none()), (32, true));
    let text = read_import(dir.path(), held)
        .unwrap_or_else(|refused| panic!("the instance it imports is read: {refused:?}"));
    assert_eq!(field_type(&text, "url"), "string[43]");
}

/// D4: an expression whose value at the arguments is no bound, 0 or past
/// 2^32 - 1, refuses the instance as a number, on the generic's line, in the
/// generic's file, naming the value.
#[test]
fn an_expression_whose_value_is_no_bound_refuses_the_instance_as_a_number() {
    let dir = tempdir().expect("tempdir");
    for (file, field, argument, value) in [
        (
            "wide.scxml",
            r#"    <data id="frame" sce:type="bytes[1024 * $N]" sce:direction="in"/>"#,
            "4194304",
            "4294967296",
        ),
        (
            "half.scxml",
            r#"    <data id="frame" sce:type="string[$N / 2]" sce:direction="in"/>"#,
            "1",
            "0",
        ),
    ] {
        let generic = schema(
            file.trim_end_matches(".scxml"),
            r#"  <sce:bound-param name="N"/>"#,
            field,
        );
        let path = dir.path().join(file);
        std::fs::write(&path, &generic).expect("write the generic");
        let importer = parse(&holder(
            "",
            file,
            &format!(r#"    <sce:bound-arg name="N" bound="{argument}"/>"#),
        ));
        let err = read_import(dir.path(), &importer.imports[0])
            .expect_err("the instance's bound is no bound");
        assert_eq!(
            code_of(&err),
            (
                DiagnosticCode::BoundExprValueOutOfRange,
                line_of(&generic, r#"id="frame""#)
            ),
            "{file}"
        );
        assert_eq!(
            err.location.file,
            label_of(&path).diagnostic_label,
            "{file}"
        );
        assert_eq!(
            err.error.to_diagnostics()[0].actual.as_deref(),
            Some(value),
            "{file}"
        );
    }
    // One less is a bound.
    let importer = parse(&holder(
        "",
        "half.scxml",
        r#"    <sce:bound-arg name="N" bound="2"/>"#,
    ));
    let instance = read_import(dir.path(), &importer.imports[0])
        .unwrap_or_else(|refused| panic!("the instance at 2 is read: {refused:?}"));
    assert_eq!(field_type(&instance, "frame"), "string[1]");
}
