// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generic document is checked once, under the classes of its parameters
//! (docs/adr/0166, D4, step 3 of its order of work): every rule of the
//! language that admits a type by a condition is met at a parameter only where
//! its declared classes entail the condition (`check_once::RULES`), an
//! operation on a value of a parameter only where a class grants it, a
//! literal written as a value of it only where a numeric class holds, and a
//! parameter of a numeric class is judged at each member of its class, several
//! at each combination of their members. The order of a map that is an
//! algorithm parameter is held to the signature the parameter declares
//! (docs/adr/0207, D1 and D2). What an import passes a generic is held to its
//! parameters' classes, `min`s and signatures.
//!
//! The documents are judged where every reader reads one
//! (`parse_forge_with_imports`); an import's arguments where the importer's
//! imports are read for generation (`check_once::check_imports`), from
//! documents written beside each other in a directory of their own. The
//! documents are those of `common::generic_documents`, which the condition
//! of data independence (D7) is read of too.

use crate::common;

use std::path::Path;

use common::generic_documents::{
    algorithm, codec, importer_of, parse, schema, union, write_record_and_codec, KIND, LABEL,
};
use sce_build::forge::check_once::{check_imports, entailed, rule, Site};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::model::ParsedForge;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::type_param::TypeClass;
use tempfile::tempdir;

fn refused(text: &str) -> Located<ForgeError> {
    match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("the generic is refused:\n{text}"),
        Err(refused) => refused,
    }
}

/// The wire code of a refusal.
fn code_of(err: &Located<ForgeError>) -> DiagnosticCode {
    err.error.to_diagnostics()[0].code
}

/// The rule and the parameter of a `type-param/class-not-held` refusal.
fn class_not_held(err: &Located<ForgeError>) -> (String, String) {
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::ClassNotHeld {
                rule, parameter, ..
            } => (rule.clone(), parameter.clone()),
            other => panic!("type-param/class-not-held, got {other:?}"),
        },
        other => panic!("type-param/class-not-held, got {other:?}"),
    }
}

/// The position the table of rules names `site` by.
fn position(site: Site) -> String {
    rule(site)
        .expect("the table of rules states the rule")
        .position
        .to_string()
}

/// Assert `text` is refused by the rule at `site`, at the parameter
/// `parameter`.
fn refused_by(text: &str, site: Site, parameter: &str) {
    let err = refused(text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamClassNotHeld),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(
        class_not_held(&err),
        (position(site), parameter.to_string())
    );
}

/// Assert `text` is refused for the operation `operation` on a value of
/// `parameter`.
fn refused_operation(text: &str, operation: &str, parameter: &str) {
    let err = refused(text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamClassNotHeld),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(
        class_not_held(&err),
        (operation.to_string(), parameter.to_string())
    );
}

/// The `actual` of each `reached-from` site of a refusal, in order.
fn members_named(err: &Located<ForgeError>) -> Vec<String> {
    err.related()
        .iter()
        .filter_map(|site| site.actual.clone())
        .collect()
}

/// An algorithm that returns the value its map holds at a key, its
/// signature returning its type parameter `T` of `classes`.
fn a_maps_value_returned(classes: &str) -> String {
    algorithm(
        &format!(r#"  <sce:type-param name="T" of="{classes}"/>"#),
        r#"    <sce:param name="m" type="map&lt;uint8, $T&gt;[64]"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="m[0]"/>"#,
    )
}

// ── An accepted case for each class ─────────────────────────────────────────

#[test]
fn each_class_admits_what_it_grants() {
    // present: the value of an optional; an algorithm's slot asks wire inside.
    parse(&algorithm(
        r#"  <sce:type-param name="T" of="present wire"/>"#,
        r#"    <sce:param name="x" type="optional&lt;$T&gt;"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="x !== null"/>"#,
    ));
    // wire: an event schema's field.
    parse(&schema(
        1,
        r#"  <sce:type-param name="E" of="wire"/>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
    ));
    // key: `===`, and a map's key.
    parse(&algorithm(
        r#"  <sce:type-param name="K" of="key"/>"#,
        r#"    <sce:param name="a" type="$K"/>
    <sce:param name="b" type="$K"/>
    <sce:param name="m" type="map&lt;$K, uint8&gt;[64]"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === b"/>"#,
    ));
    // scalar: a local initialised whole, and a list's element.
    parse(&algorithm(
        r#"  <sce:type-param name="T" of="scalar"/>"#,
        r#"    <sce:param name="x" type="$T"/>
    <sce:param name="xs" type="list&lt;$T&gt;[64]"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:var name="y" type="$T" init="x"/>
    <sce:return expr="y"/>"#,
    ));
    // fixed: a parameter's value returned where a value of its type is.
    parse(&algorithm(
        r#"  <sce:type-param name="T" of="fixed"/>"#,
        r#"    <sce:param name="x" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="x"/>"#,
    ));
    // fixed, entry and key: a value returned where the signature returns $T,
    // each of which says $T is no byte string and no list at its top.
    for classes in ["fixed", "entry", "key"] {
        parse(&a_maps_value_returned(classes));
    }
    // record: a union's case.
    parse(&union("record"));
    // cbor: a CBOR codec's entry, the codec saying its encode may refuse.
    parse(&codec("cbor", true));
    // integer, unsigned, signed and float: a number's operations, judged at
    // each member.
    for (classes, body) in [
        ("integer", r#"    <sce:return expr="x &amp; 1"/>"#),
        (
            "unsigned",
            r#"    <sce:if cond="x === _x.types.$W.min">
      <sce:return expr="x"/>
    </sce:if>
    <sce:return expr="x &amp; 1"/>"#,
        ),
        ("signed", r#"    <sce:return expr="x &amp; 1"/>"#),
        ("float", r#"    <sce:return expr="x * 2.0"/>"#),
    ] {
        let declarations = format!(r#"  <sce:type-param name="W" of="{classes}"/>"#);
        parse(&algorithm(
            &declarations,
            r#"    <sce:param name="x" type="$W"/>
    <sce:return type="$W"/>"#,
            body,
        ));
    }
}

#[test]
fn the_classes_an_import_needs_are_held_by_the_importers_parameter() {
    let dir = tempdir().expect("tempdir");
    write_record_and_codec(dir.path(), "entry", "cbor");
    // entry: a field of a record an algorithm names; cbor: the type a CBOR
    // codec is imported at.
    let importer = parse(&importer_of("entry cbor"));
    check_imports(&importer, dir.path(), "probe.scxml").expect("the imports are accepted");
}

// ── class-not-held at each rule of the table ────────────────────────────────

#[test]
fn each_rule_of_the_table_refuses_a_parameter_whose_classes_do_not_entail_it() {
    // The value of an optional, at a parameter that is wire and may be absent.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="T" of="wire"/>"#,
            r#"    <sce:param name="x" type="optional&lt;$T&gt;"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="x !== null"/>"#,
        ),
        Site::Optional,
        "T",
    );
    // A map's key.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="K" of="wire"/>"#,
            r#"    <sce:param name="m" type="map&lt;$K, uint8&gt;[64]"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="true"/>"#,
        ),
        Site::Key,
        "K",
    );
    // An event schema's field.
    refused_by(
        &schema(
            1,
            r#"  <sce:type-param name="E"/>"#,
            r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
        ),
        Site::SchemaField,
        "E",
    );
    // A CBOR codec's entry.
    refused_by(&codec("present", true), Site::CborEntry, "V");
    // A type inside another type of an algorithm's slot: a map's value.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="V"/>"#,
            r#"    <sce:param name="m" type="map&lt;uint8, $V&gt;[64]"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="true"/>"#,
        ),
        Site::Nested,
        "V",
    );
    // The return of an algorithm that does not declare may-fail.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="T"/>"#,
            r#"    <sce:param name="x" type="$T"/>
    <sce:return type="$T"/>"#,
            r#"    <sce:return expr="x"/>"#,
        ),
        Site::TotalReturn,
        "T",
    );
    // A list an algorithm holds, of a key alone: a text is a key and no list
    // element there.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="E" of="key"/>"#,
            r#"    <sce:param name="xs" type="list&lt;$E&gt;[64]"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="true"/>"#,
        ),
        Site::ListElement,
        "E",
    );
    // A local of $T initialised whole, without scalar.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>"#,
            r#"    <sce:param name="x" type="$T"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:var name="y" type="$T" init="x"/>
    <sce:return expr="y === x"/>"#,
        ),
        Site::WholeLocal,
        "T",
    );
    // id(x: $T) -> $T without fixed: a text's view is no text of its bound.
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>"#,
            r#"    <sce:param name="x" type="$T"/>
    <sce:return type="$T"/>"#,
            r#"    <sce:return expr="x"/>"#,
        ),
        Site::ViewInPlace,
        "T",
    );
    // A map's value returned where the signature returns $T, at a parameter
    // that may be a byte string or a list: a body returns one only as the
    // buffer it builds, and it builds none of $T. `wire`, `cbor` and
    // `present` hold of both, so none of them entails the condition.
    for classes in ["wire", "cbor", "present wire"] {
        refused_by(&a_maps_value_returned(classes), Site::ReturnedValue, "T");
    }
    // A union's case, at a parameter that is fixed and no record.
    refused_by(&union("fixed"), Site::UnionCase, "R");
    // A CBOR codec at a parameter, without sce:encode-may-fail.
    refused_by(&codec("cbor", false), Site::CborCodec, "V");
}

/// A conditional returns the value of one of its branches, so a parameter a
/// branch holds is returned as a parameter returned by name is. `key` meets
/// the rule of a value returned and not the rule of a view, so the refusal is
/// the walk into the branches alone.
#[test]
fn a_view_returned_through_a_branch_is_held_to_fixed() {
    refused_by(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>"#,
            r#"    <sce:param name="c" type="bool"/>
    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="$T"/>"#,
            r#"    <sce:return expr="c ? a : b"/>"#,
        ),
        Site::ViewInPlace,
        "T",
    );
}

#[test]
fn a_rule_an_import_puts_the_importers_parameter_under_is_held_there() {
    let dir = tempdir().expect("tempdir");
    // A field of a record an algorithm names, at a parameter that is wire.
    write_record_and_codec(dir.path(), "wire", "cbor");
    let importer = parse(&importer_of("wire cbor"));
    let err = check_imports(&importer, dir.path(), "probe.scxml").expect_err("refused");
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamClassNotHeld),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(
        class_not_held(&err),
        (position(Site::RecordField), "T".to_string())
    );
    // The type a CBOR codec is imported at, at a parameter that is entry and
    // has no one CBOR form declared.
    write_record_and_codec(dir.path(), "entry", "wire");
    let importer = parse(&importer_of("entry"));
    let err = check_imports(&importer, dir.path(), "probe.scxml").expect_err("refused");
    assert_eq!(
        class_not_held(&err),
        (position(Site::CborImport), "T".to_string())
    );
}

// ── The operations a class grants ───────────────────────────────────────────

#[test]
fn an_operation_no_class_of_the_parameter_grants_is_refused() {
    let compare = |classes: &str, expr: &str| {
        algorithm(
            &format!(r#"  <sce:type-param name="T"{classes}/>"#),
            r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>"#,
            &format!(r#"    <sce:return expr="{expr}"/>"#),
        )
    };
    // `===` at a parameter of no class, and of a class that is no key.
    refused_operation(&compare("", "a === b"), "`===`", "T");
    refused_operation(&compare(r#" of="wire""#, "a !== b"), "`!==`", "T");
    // A number's order at a key.
    refused_operation(&compare(r#" of="key""#, "a &lt; b"), "`<`", "T");
    // A field read, which no class grants.
    refused_operation(
        &compare(r#" of="key entry""#, "a.size === 0"),
        "a read of `.size`",
        "T",
    );
    // A condition.
    refused_operation(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>"#,
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:if cond="a">
      <sce:return expr="true"/>
    </sce:if>
    <sce:return expr="false"/>"#,
        ),
        "a condition",
        "T",
    );
    // A number's width at a parameter of no numeric class.
    refused_operation(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>"#,
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="uint32"/>"#,
            r#"    <sce:return expr="_x.types.$T.bits"/>"#,
        ),
        "`_x.types.$T.bits`",
        "T",
    );
    // The same comparison is accepted where key holds.
    parse(&compare(r#" of="key""#, "a === b"));
}

// ── A literal of a parameter's type ─────────────────────────────────────────

/// The rule a literal written as a value of `$T` is refused by.
const LITERAL: &str = "a literal of `$T`";

/// An algorithm of `$T` of `classes` whose signature takes `a` of `$T` and
/// returns `returned`, and whose body is `body`.
fn of_t(classes: &str, returned: &str, body: &str) -> String {
    algorithm(
        &format!(r#"  <sce:type-param name="T" of="{classes}"/>"#),
        &format!(
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="{returned}"/>"#
        ),
        body,
    )
}

#[test]
fn a_literal_where_a_value_of_a_parameter_of_no_numeric_class_stands_is_refused() {
    // A local's init.
    refused_operation(
        &of_t(
            "scalar",
            "bool",
            r#"    <sce:var name="y" type="$T" init="0"/>
    <sce:return expr="true"/>"#,
        ),
        LITERAL,
        "T",
    );
    // An assign.
    refused_operation(
        &of_t(
            "scalar",
            "bool",
            r#"    <sce:var name="y" type="$T" init="a"/>
    <sce:assign target="y" expr="0"/>
    <sce:return expr="true"/>"#,
        ),
        LITERAL,
        "T",
    );
    // A return, where a parameter's value would be accepted.
    refused_operation(
        &of_t("fixed", "$T", r#"    <sce:return expr="0"/>"#),
        LITERAL,
        "T",
    );
    // An operand compared with a value: key grants the comparison, and no
    // class but a numeric one the literal.
    refused_operation(
        &of_t("key", "bool", r#"    <sce:return expr="a === 0"/>"#),
        LITERAL,
        "T",
    );
    // An element appended to a list of $T, the buffer the algorithm returns.
    refused_operation(
        &algorithm(
            r#"  <sce:type-param name="T" of="scalar wire"/>"#,
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="list&lt;$T&gt;" returns-max-size="4"/>"#,
            r#"    <sce:var name="out" type="list&lt;$T&gt;" capacity="4"/>
    <sce:append target="out" expr="a"/>
    <sce:append target="out" expr="0"/>
    <sce:return expr="out"/>"#,
        ),
        LITERAL,
        "T",
    );
    // A key put into a map keyed by $T.
    refused_operation(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>"#,
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:var name="seen" type="map&lt;$T, uint8&gt;[4]"/>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="seen" key="0" expr="1" outcome="stored"/>
    <sce:return expr="true"/>"#,
        ),
        LITERAL,
        "T",
    );
    // An argument for a parameter of $T of an algorithm parameter.
    refused_operation(
        &algorithm(
            r#"  <sce:type-param name="T" of="key"/>
  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:param name="y" type="$T"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#,
            r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="before(a, 0)"/>"#,
        ),
        LITERAL,
        "T",
    );
    // A numeric parameter's literal is judged at each member instead: one
    // every member holds is accepted in a local and beside a value.
    parse(&algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="x" type="$W"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="y" type="$W" init="0"/>
    <sce:if cond="x === y">
      <sce:return expr="true"/>
    </sce:if>
    <sce:return expr="x === 0"/>"#,
    ));
}

/// A generic algorithm of `$T` of `key entry` whose body is `body`, and
/// which imports, from beside it, the record `Entry` and the algorithm
/// `same` at `$T`, the union `Choice` at `record:Entry` and the enum
/// `Kind` its tag is of.
fn importer_of_t(dir: &Path, body: &str) -> ParsedForge {
    write_record_and_codec(dir, "entry", "cbor");
    std::fs::write(dir.join("kind.scxml"), KIND).expect("write the enum");
    std::fs::write(dir.join("choice.scxml"), union("record")).expect("write the union");
    std::fs::write(
        dir.join("same.scxml"),
        algorithm(
            r#"  <sce:type-param name="K" of="key"/>"#,
            r#"    <sce:param name="a" type="$K"/>
    <sce:param name="b" type="$K"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="a === b"/>"#,
        ),
    )
    .expect("write the algorithm");
    parse(&algorithm(
        r#"  <sce:type-param name="T" of="key entry"/>
  <sce:import kind="enum" src="kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="$T"/>
  </sce:import>
  <sce:import kind="union" src="choice.scxml" as="Choice">
    <sce:type-arg name="R" type="record:Entry"/>
  </sce:import>
  <sce:import kind="algorithm" src="same.scxml" as="same">
    <sce:type-arg name="K" type="$T"/>
  </sce:import>"#,
        r#"    <sce:param name="x" type="$T"/>
    <sce:return type="bool"/>"#,
        body,
    ))
}

#[test]
fn a_literal_at_a_place_an_import_types_is_refused_where_the_imports_are_read() {
    let dir = tempdir().expect("tempdir");
    // Values of $T moved into the imported algorithm and the record, and
    // compared there and here, are accepted.
    let moved = importer_of_t(
        dir.path(),
        r#"    <sce:var name="r" type="record:Entry">
      <sce:set name="element" expr="x"/>
    </sce:var>
    <sce:if cond="r.element === x">
      <sce:return expr="same(x, x)"/>
    </sce:if>
    <sce:return expr="false"/>"#,
    );
    check_imports(&moved, dir.path(), "probe.scxml").expect("the moves are accepted");
    for body in [
        // An argument for a parameter the import gives $T.
        r#"    <sce:return expr="same(x, 0)"/>"#,
        // A field of a record the import gives $T, written by a literal.
        r#"    <sce:var name="r" type="record:Entry">
      <sce:set name="element" expr="0"/>
    </sce:var>
    <sce:return expr="true"/>"#,
        // The same field of the union's case its tag names.
        r#"    <sce:var name="c" type="union:Choice">
      <sce:set name="kind" expr="Kind.full"/>
      <sce:set name="element" expr="0"/>
    </sce:var>
    <sce:return expr="true"/>"#,
        // An operand compared with the field read.
        r#"    <sce:var name="r" type="record:Entry">
      <sce:set name="element" expr="x"/>
    </sce:var>
    <sce:return expr="r.element === 0"/>"#,
    ] {
        // The reader cannot tell the place's type, so it accepts the body.
        let importer = importer_of_t(dir.path(), body);
        let err = check_imports(&importer, dir.path(), "probe.scxml").expect_err(body);
        assert!(
            matches!(code_of(&err), DiagnosticCode::TypeParamClassNotHeld),
            "{}: {err}",
            code_of(&err).as_str()
        );
        assert_eq!(
            class_not_held(&err),
            (LITERAL.to_string(), "T".to_string()),
            "{body}"
        );
    }
}

// ── Numeric classes, at each member ─────────────────────────────────────────

/// An algorithm of a `$W` of `unsigned` that holds `literal` in a local of `$W`.
fn masked(literal: &str) -> String {
    algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="x" type="$W"/>
    <sce:return type="$W"/>"#,
        &format!(
            r#"    <sce:var name="mask" type="$W" init="{literal}"/>
    <sce:return expr="x &amp; mask"/>"#
        ),
    )
}

#[test]
fn a_numeric_parameter_is_judged_at_each_member_and_a_refusal_names_it() {
    // 0x1FF fits uint16, uint32 and uint64, and no uint8.
    let err = refused(&masked("0x1FF"));
    assert!(
        matches!(code_of(&err), DiagnosticCode::ExpressionLiteralOutOfRange),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(members_named(&err), ["$W = uint8"]);
    // Placed at the generic's own line, the local's.
    assert_eq!(err.location.line, Some(10));
    // A literal every member holds is accepted at each.
    parse(&masked("0xFF"));
}

/// An algorithm of `$A` of `unsigned` and `$B` of `signed` that holds
/// `_x.types.$B.bits * factor` in a local of `$A`.
fn scaled(factor: u32) -> String {
    algorithm(
        r#"  <sce:type-param name="A" of="unsigned"/>
  <sce:type-param name="B" of="signed"/>"#,
        r#"    <sce:param name="x" type="$A"/>
    <sce:param name="y" type="$B"/>
    <sce:return type="$A"/>"#,
        &format!(
            r#"    <sce:var name="d" type="$A" init="_x.types.$B.bits * {factor}"/>
    <sce:if cond="y &gt; 0">
      <sce:return expr="x"/>
    </sce:if>
    <sce:return expr="x &amp; d"/>"#
        ),
    )
}

#[test]
fn two_numeric_parameters_are_judged_at_each_combination_and_a_refusal_names_it() {
    // 64 * 4 = 256 is no uint8, and 32 * 4 = 128 is: the one combination
    // refused is uint8 with int64.
    let err = refused(&scaled(4));
    assert_eq!(members_named(&err), ["$A = uint8", "$B = int64"]);
    // 64 * 2 = 128 lands in every member of $A.
    parse(&scaled(2));
}

/// An algorithm of a `$W` of `unsigned` that returns the bytes of its
/// `value`, as many as the width has and the least significant first, in the
/// byte buffer its body builds: a serializer's writer of a fixed-width number.
fn width_bytes() -> String {
    algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="value" type="$W"/>
    <sce:return type="bytes[8]"/>"#,
        r#"    <sce:var name="out" type="bytes[8]"/>
    <sce:var name="k" type="uint32" init="0"/>
    <sce:while cond="k &lt; _x.types.$W.bits / 8" max-iter="8">
      <sce:var name="b" type="uint8" init="(value &gt;&gt; (8 * k)) &amp; 255"/>
      <sce:append target="out" expr="b"/>
      <sce:assign target="k" expr="k + 1"/>
    </sce:while>
    <sce:return expr="out"/>"#,
    )
}

/// An algorithm of a `$W` of `unsigned` that returns a letter its `value`
/// picks, in the text buffer its body builds.
fn width_letter() -> String {
    algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="value" type="$W"/>
    <sce:return type="string[8]"/>"#,
        r#"    <sce:var name="out" type="string[8]"/>
    <sce:var name="low" type="uint8" init="value &amp; 15"/>
    <sce:append target="out" expr="65 + (low % 16)"/>
    <sce:return expr="out"/>"#,
    )
}

/// The judgement at each member lands each returned value in the scalar the
/// signature returns, and a buffer the body builds is returned by its name,
/// which is no value (SCE_FORGE.md section 4.12): nothing of it lands, for a
/// byte buffer and a text buffer alike. Turns red where `land_values`
/// (`sce-build/src/forge/check_once.rs`) lands a return that names a buffer.
#[test]
fn a_buffer_the_body_builds_is_returned_by_name_at_each_member() {
    parse(&width_bytes());
    parse(&width_letter());
}

/// An algorithm of a `$W` of `unsigned` that returns `literal`.
fn capped(literal: &str) -> String {
    algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="x" type="$W"/>
    <sce:return type="$W"/>"#,
        &format!(r#"    <sce:return expr="{literal}"/>"#),
    )
}

/// A returned value that is no buffer is still judged at each member: 0x1FF
/// fits uint16, uint32 and uint64, and no uint8.
#[test]
fn a_returned_value_that_is_no_buffer_is_judged_at_each_member() {
    let err = refused(&capped("0x1FF"));
    assert_eq!(members_named(&err), ["$W = uint8"]);
    parse(&capped("0xFF"));
}

// ── Revisions of a generic schema ───────────────────────────────────────────

#[test]
fn a_revision_adds_a_field_of_a_parameter_only_where_a_reader_takes_it_without_a_literal() {
    let declares = r#"  <sce:type-param name="E" of="key entry"/>"#;
    let first = r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#;
    // A field of $E a later revision adds has no literal of every type.
    let err = refused(&schema(
        2,
        declares,
        &format!(
            r#"{first}
    <data id="extra" sce:type="$E" sce:direction="in" sce:since="2"/>"#
        ),
    ));
    assert!(
        matches!(
            code_of(&err),
            DiagnosticCode::TypeParamAddedFieldWithoutDefault
        ),
        "{}: {err}",
        code_of(&err).as_str()
    );
    // An optional one reads absent, and a list one reads empty.
    parse(&schema(
        2,
        declares,
        &format!(
            r#"{first}
    <data id="maybe" sce:type="optional&lt;$E&gt;" sce:direction="in" sce:since="2"/>
    <data id="many" sce:type="list&lt;$E&gt;[4]" sce:direction="in" sce:since="2"/>"#
        ),
    ));
    // A numeric parameter's literal default is accepted where every member
    // holds it, and refused, naming the member, where one does not.
    let numeric = |default: &str| {
        schema(
            2,
            r#"  <sce:type-param name="W" of="unsigned"/>"#,
            &format!(
                r#"    <data id="count" sce:type="$W" sce:direction="in"/>
    <data id="limit" sce:type="$W" sce:direction="in" sce:since="2" sce:default="{default}"/>"#
            ),
        )
    };
    parse(&numeric("7"));
    let err = refused(&numeric("300"));
    assert_eq!(members_named(&err), ["$W = uint8"]);
}

#[test]
fn a_revision_that_adds_a_parameter_is_refused() {
    let err = refused(&schema(
        2,
        r#"  <sce:type-param name="E" of="key entry"/>
  <sce:type-param name="F" of="key entry"/>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>
    <data id="other" sce:type="optional&lt;$F&gt;" sce:direction="in" sce:since="2"/>"#,
    ));
    assert!(
        matches!(
            code_of(&err),
            DiagnosticCode::TypeParamRevisionChangesParameters
        ),
        "{}: {err}",
        code_of(&err).as_str()
    );
}

// ── The order of a map (docs/adr/0207, D1 and D2) ───────────────────────────

/// The two parameters a comparison of `$K` takes, as an algorithm
/// parameter's signature writes them.
const TWO_KEYS: &str = r#"      <sce:param name="x" type="$K"/>
      <sce:param name="y" type="$K"/>"#;

/// A generic of `$K` of `key` whose algorithm parameter `before` declares
/// the signature `declared`, and whose parameter `xs` is a set of `$K`
/// walked in the order `order`. The body calls nothing: where `order` is
/// `before`, the order is the parameter's one use.
fn ordered_by(declared: &str, order: &str) -> String {
    algorithm(
        &format!(
            r#"  <sce:type-param name="K" of="key"/>
  <sce:algorithm-param name="before">
    <sce:signature>
{declared}
    </sce:signature>
  </sce:algorithm-param>"#
        ),
        &format!(
            r#"    <sce:param name="xs" type="set&lt;$K, order:{order}&gt;[64]"/>
    <sce:return type="bool"/>"#
        ),
        r#"    <sce:return expr="true"/>"#,
    )
}

/// The rule of the `validation/map-order-comparison` refusal of `text`.
fn order_refused(text: &str) -> String {
    let err = refused(text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::ValidationMapOrderComparison),
        "{}: {err}",
        code_of(&err).as_str()
    );
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::MapOrderComparison { rule, .. } => rule.clone(),
            other => panic!("validation/map-order-comparison, got {other:?}"),
        },
        other => panic!("validation/map-order-comparison, got {other:?}"),
    }
}

/// docs/adr/0207, D1 and D2, with docs/adr/0166, D2: in a generic the order
/// of a map or a set may be an algorithm parameter, which being named so
/// uses, and the check once holds the signature the parameter declares to a
/// comparison of the map's key: two parameters of the key's type, a `bool`
/// answered, no may-fail. An argument fits the signature, so the order of
/// every instance is then a comparison of its key.
#[test]
fn an_order_that_is_an_algorithm_parameter_is_held_to_its_declared_signature() {
    let answers = |returned: &str| format!("{TWO_KEYS}\n      <sce:return type=\"{returned}\"/>");
    parse(&ordered_by(&answers("bool"), "before"));
    let one_key = r#"      <sce:param name="x" type="$K"/>
      <sce:return type="bool"/>"#
        .to_string();
    let another_type = r#"      <sce:param name="x" type="$K"/>
      <sce:param name="y" type="uint16"/>
      <sce:return type="bool"/>"#
        .to_string();
    let may_fail = format!("{TWO_KEYS}\n      <sce:return type=\"bool\" may-fail=\"true\"/>");
    for (declared, why) in [
        (answers("uint8"), "it answers no bool"),
        (
            one_key,
            "it takes 1 parameters, and a comparison takes two keys",
        ),
        (another_type, "its parameter 2 takes no `$K`"),
        (may_fail, "it declares may-fail"),
    ] {
        let rule = order_refused(&ordered_by(&declared, "before"));
        assert!(
            rule.starts_with(
                "`before`, the order of `set<$K, order:before>[64]`, is no comparison of its key `$K`: "
            ) && rule.contains(why),
            "{why}: {rule}"
        );
    }
}

/// docs/adr/0207, D1: an order of a generic that names neither an algorithm
/// it imports nor an algorithm parameter it declares names no comparison in
/// any instance, and one that names an import of another kind names none
/// either; each is refused where the generic is read.
#[test]
fn an_order_that_names_nothing_of_a_generic_is_refused_where_it_is_read() {
    let of_k = |declarations: &str, order: &str| {
        algorithm(
            declarations,
            &format!(
                r#"    <sce:param name="xs" type="set&lt;$K, order:{order}&gt;[64]"/>
    <sce:return type="bool"/>"#
            ),
            r#"    <sce:return expr="true"/>"#,
        )
    };
    let rule = order_refused(&of_k(r#"  <sce:type-param name="K" of="key"/>"#, "missing"));
    assert!(
        rule.contains(
            "no algorithm the document imports goes by that alias, and it declares no algorithm \
             parameter of that name"
        ),
        "{rule}"
    );
    let rule = order_refused(&of_k(
        r#"  <sce:type-param name="K" of="key"/>
  <sce:import kind="enum" src="kind.scxml" as="Kind"/>"#,
        "Kind",
    ));
    assert!(
        rule.contains("it is imported as a enum, not an algorithm"),
        "{rule}"
    );
}

/// docs/adr/0207, D2, with docs/adr/0192, D2 and D3: a parameter of the
/// declared signature that states a bound takes only a text that fits it, so
/// it is a comparison of a text key only where the key's bound fits the
/// parameter's by the bounds' normal forms.
#[test]
fn an_order_of_a_text_key_holds_the_keys_bound_to_the_declared_parameters() {
    let of_text = |taken: &str| {
        algorithm(
            &format!(
                r#"  <sce:bound-param name="N"/>
  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:param name="x" type="{taken}"/>
      <sce:param name="y" type="{taken}"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#
            ),
            r#"    <sce:param name="xs" type="set&lt;string[$N], order:before&gt;[64]"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="true"/>"#,
        )
    };
    parse(&of_text("string[$N]"));
    let rule = order_refused(&of_text("string[4]"));
    assert!(
        rule.contains(
            "its parameter 1 holds at most 4 bytes, and a key of `string[$N]` may hold more"
        ),
        "{rule}"
    );
}

// ── An import's arguments ───────────────────────────────────────────────────

/// The fixtures of `sce-build/tests/fixtures/type_param/`, with
/// `ordered_first.scxml` rewritten by `rewrite`, written into `dir`; the
/// rewritten importer parsed.
fn ordered_first(dir: &Path, rewrite: impl Fn(String) -> String) -> ParsedForge {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/type_param");
    for name in ["first_of.scxml", "less_than.scxml", "generic_entry.scxml"] {
        std::fs::copy(fixtures.join(name), dir.join(name)).expect("copy the fixture");
    }
    let importer =
        std::fs::read_to_string(fixtures.join("ordered_first.scxml")).expect("read the importer");
    parse(&rewrite(importer))
}

/// The refusal of `importer`'s imports, read from `dir`.
fn imports_refused(importer: &ParsedForge, dir: &Path) -> Located<ForgeError> {
    check_imports(importer, dir, "ordered_first.scxml").expect_err("the import is refused")
}

#[test]
fn an_argument_outside_its_parameters_class_min_or_signature_is_refused() {
    let dir = tempdir().expect("tempdir");
    // Every argument holds its parameter: uint32 is a key, and less_than
    // takes two uint32 and returns a bool.
    let importer = ordered_first(dir.path(), |text| text);
    check_imports(&importer, dir.path(), "ordered_first.scxml").expect("the arguments fit");
    // A class: a float is no key.
    let importer = ordered_first(dir.path(), |text| {
        text.replace(
            r#"<sce:type-arg name="T" type="uint32"/>"#,
            r#"<sce:type-arg name="T" type="float32"/>"#,
        )
    });
    let err = imports_refused(&importer, dir.path());
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamArgumentOutsideClass),
        "{}: {err}",
        code_of(&err).as_str()
    );
    // A signature: less_than takes uint32 where the declared signature, at
    // uint64, takes uint64.
    let importer = ordered_first(dir.path(), |text| {
        text.replace(
            r#"<sce:type-arg name="T" type="uint32"/>"#,
            r#"<sce:type-arg name="T" type="uint64"/>"#,
        )
    });
    let err = imports_refused(&importer, dir.path());
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamArgumentOutsideClass),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert!(err.to_string().contains("less_than"), "{err}");
    // A min: the generic entry's bound parameter is at least 2.
    let holder = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="generic_entry.scxml" as="Entry">
    <sce:type-arg name="E" type="uint64"/>
    <sce:bound-arg name="N" bound="1"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Entry" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    );
    let err = imports_refused(&holder, dir.path());
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamArgumentOutsideClass),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert!(err.to_string().contains("min 2"), "{err}");
}

// ── The class of a record whose fields a generic walks ──────────────────────

/// `product` is `record`'s predicate under another grant (docs/adr/0209, D1).
/// Turns red where `implied` (`check_once.rs`) stops answering `record` for
/// it, and where `misfit` takes a type that is no record for one.
#[test]
fn product_holds_of_a_record_and_entails_what_record_does() {
    let held = entailed(&[TypeClass::Product]);
    for class in [
        TypeClass::Record,
        TypeClass::Fixed,
        TypeClass::Present,
        TypeClass::Wire,
    ] {
        assert!(held.contains(&class), "product entails {}", class.as_attr());
    }
    assert_eq!(TypeClass::from_attr("product"), Some(TypeClass::Product));
    // What `record` grants, `product` grants: a union's case.
    parse(&union("product"));
    // An argument that is no record is outside the class.
    let dir = tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("entry.scxml"),
        schema(
            1,
            r#"  <sce:type-param name="E" of="product"/>"#,
            r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
        ),
    )
    .expect("write the generic");
    let holder = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="uint64"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Entry" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    );
    let err = check_imports(&holder, dir.path(), "holder.scxml").expect_err("uint64 is no record");
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamArgumentOutsideClass),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert!(err.to_string().contains("no record"), "{err}");
}

// ── An instance is no event's schema ────────────────────────────────────────

#[test]
fn a_statechart_refuses_an_instance_as_an_events_schema() {
    let dir = tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("entry.scxml"),
        schema(
            1,
            r#"  <sce:type-param name="E" of="key entry"/>"#,
            r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
        ),
    )
    .expect("write the generic");
    let machine = dir.path().join("machine.scxml");
    std::fs::write(
        &machine,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="machine">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="uint64"/>
  </sce:import>
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle"/>
</scxml>
"#,
    )
    .expect("write the machine");
    let err = sce_build::parser::SCXMLParser::new()
        .parse_file(&machine.to_string_lossy())
        .expect_err("the instance is refused as an event's schema");
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamInstanceAsEvent),
        "{}: {err}",
        code_of(&err).as_str()
    );
}
