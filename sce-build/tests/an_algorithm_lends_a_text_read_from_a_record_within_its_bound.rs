// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text an algorithm reads from a field of a record it holds is held to the
//! bound the record's schema declares of the field (SCE_FORGE.md section 4.12;
//! docs/adr/0192, D3): lent to a parameter that states a bound, it stands
//! there where the field's bound fits the parameter's, and is refused naming
//! both where it may be longer.
//!
//! * `probe_reader` takes `record:Input`, whose `request_environment` is a
//!   `string[36]`, and lends the field to `probe_label`, in an expression and
//!   with `<sce:call>`.
//! * `probe_walker` walks a `list<record:Part>[4]` parameter, whose element's
//!   `component_id` is a `string[component_id_max=16]`, and lends the item's
//!   field; a refusal names the limit that moves the field's bound.
//! * `probe_nested` walks the list of records a record parameter holds
//!   (`a.components`), a record a Rust algorithm alone holds, and lends the
//!   item's field.
//! * `probe_scanner` walks a bounded collection of `probe_entry` codecs,
//!   whose `pattern` is a text of at most `pattern_max=24` bytes, and lends
//!   the item's field to a text parameter and, read as its bytes, to a byte
//!   string parameter.
//!
//! What was wrong: a field read from a record parameter, from a loop's item
//! over records or from a collection's item had no bound the build knew, so
//! every such call was refused as `a string of no bound the build knows`,
//! whatever the schema or the element declared; and a text read as its bytes
//! had none either, whatever bounded the text.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// A part: an identifier of at most 16 bytes, a bound the name
/// `component_id_max` moves.
const PART: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_part" sce:event-name="probe.part">
  <datamodel>
    <data id="component_id" sce:type="string[component_id_max=16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An input: an environment of at most 36 bytes.
const INPUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_input" sce:event-name="probe.input">
  <datamodel>
    <data id="request_environment" sce:type="string[36]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An order: an environment of at most 36 bytes and at most four parts, named
/// by the schema's own alias for them.
const ORDER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_order" sce:event-name="probe.order">
  <sce:import kind="event-schema" src="probe_part.scxml" as="Piece"/>
  <datamodel>
    <data id="request_environment" sce:type="string[36]" sce:direction="in"/>
    <data id="components" sce:type="list&lt;record:Piece&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An element of a collection: a pattern of at most 24 bytes, a bound the
/// name `pattern_max` moves, its length carried by a byte that could say more.
const ENTRY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="codec" name="probe_entry">
  <datamodel>
    <sce:field id="pattern_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="pattern" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="pattern_len" sce:max-size="pattern_max=24"/>
  </datamodel>
</scxml>
"#;

/// A collection of at most eight entries.
const TABLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="bounded-collection" name="probe_table">
  <sce:element-type>probe_entry</sce:element-type>
  <sce:capacity const="8"/>
</scxml>
"#;

/// An algorithm `probe_label` whose one parameter is `s` of `ty`: a text
/// it compares, or a byte string whose length it tests.
fn label(ty: &str) -> String {
    let test = if ty.starts_with("bytes") {
        "len(s) > 0"
    } else {
        "s === 'ok'"
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="probe_label">
  <sce:signature>
    <sce:param name="s" type="{ty}"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="{test}"/>
  </sce:body>
</scxml>
"#
    )
}

/// A document an algorithm imports: its kind, its file's stem and its alias.
type Imported = (&'static str, &'static str, &'static str);

/// An algorithm `name` that imports each document of `imported` (its kind,
/// its file's stem and its alias) and `probe_label` as `Label`, whose
/// signature holds `params` and whose body holds `body`.
fn caller(name: &str, imported: &[Imported], params: &str, body: &str) -> String {
    let mut imports = String::new();
    for (kind, stem, alias) in imported {
        imports.push_str(&format!(
            "  <sce:import kind=\"{kind}\" src=\"{stem}.scxml\" as=\"{alias}\"/>\n"
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="{name}">
{imports}  <sce:import kind="algorithm" src="probe_label.scxml" as="Label"/>
  <sce:signature>
{params}
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The caller `name` over `imported`, `params` and `body` written beside the
/// documents it imports and `probe_label` at `label_ty`, in a directory of
/// its own, and its path.
fn written(
    name: &str,
    (imported, params): (&[Imported], &str),
    body: &str,
    label_ty: &str,
) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let caller_file = format!("{name}.scxml");
    for (file, text) in [
        ("probe_part.scxml", PART.to_string()),
        ("probe_input.scxml", INPUT.to_string()),
        ("probe_order.scxml", ORDER.to_string()),
        ("probe_entry.scxml", ENTRY.to_string()),
        ("probe_table.scxml", TABLE.to_string()),
        ("probe_label.scxml", label(label_ty)),
        (caller_file.as_str(), caller(name, imported, params, body)),
    ] {
        std::fs::write(dir.path().join(file), text).unwrap_or_else(|e| panic!("write {file}: {e}"));
    }
    let path = dir.path().join(caller_file);
    (dir, path)
}

fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// The code and the text of the refusal Rust gives the document at `path`.
fn refused(path: &Path) -> (DiagnosticCode, String) {
    match generated(path, Language::Rust) {
        Ok(_) => panic!("Rust generated {}", path.display()),
        Err(refusal) => (
            refusal.error.to_diagnostics()[0].code,
            refusal.error.to_string(),
        ),
    }
}

/// The caller `name` over `signature` (the documents it imports and its
/// parameters) with each body of `bodies`, taken where `probe_label` takes
/// `fits` and refused where it takes `past`, the refusal holding each of
/// `pieces` beside the bound the parameter states.
fn held_to_the_field(
    name: &str,
    signature: (&[Imported], &str),
    bodies: &[&str],
    (fits, past): (&str, &str),
    pieces: &[&str],
) {
    for body in bodies {
        let (_dir, path) = written(name, signature, body, fits);
        generated(&path, Language::Rust).unwrap_or_else(|e| {
            panic!(
                "{name}: a field that fits {fits} is lent: {}\n{body}",
                e.error
            )
        });
        let (_dir, path) = written(name, signature, body, past);
        let (code, why) = refused(&path);
        assert!(
            matches!(code, DiagnosticCode::ExpressionTypeMismatch),
            "{name}: {code:?}: {why}\n{body}"
        );
        let taken = format!("{past}, the most the parameter of `Label` takes");
        for piece in pieces.iter().copied().chain([taken.as_str()]) {
            assert!(
                why.contains(piece),
                "{name}: the refusal holds {piece}: {why}"
            );
        }
    }
}

/// The schema `probe_reader` imports.
const INPUT_ONLY: &[Imported] = &[("event-schema", "probe_input", "Input")];

/// A record parameter's text field is lent within the bound its schema
/// declares, in both forms of the call, and refused where the parameter takes
/// less. Red where `AlgorithmTypes::type_ctx` holds no record parameter in
/// `TypeCtx::held_records` (`sce-build/crates/emit/src/forge/generator.rs`), or where
/// `text_bound::place_bound` reads a place by `TypeCtx::value_of` alone.
#[test]
fn a_record_parameters_text_field_is_lent_within_its_schemas_bound() {
    held_to_the_field(
        "probe_reader",
        (
            INPUT_ONLY,
            r#"    <sce:param name="a" type="record:Input"/>"#,
        ),
        &[
            r#"    <sce:return expr="Label(a.request_environment)"/>"#,
            r#"    <sce:call target="Label" args="a.request_environment"/>
    <sce:return expr="true"/>"#,
        ],
        ("string[36]", "string[32]"),
        &["`a.request_environment`, a string[36],"],
    );
}

/// The schema `probe_walker` imports.
const PART_ONLY: &[Imported] = &[("event-schema", "probe_part", "Part")];

/// The item of a loop over a list of records lends its text field within the
/// bound its schema declares, and a refusal names the limit that moves it.
/// Red where the item of a loop over records is not held in
/// `TypeCtx::held_records`, or where `text_bound::place_limit` reads a place
/// by `TypeCtx::value_of` alone.
#[test]
fn a_loop_items_text_field_is_lent_within_its_schemas_bound() {
    held_to_the_field(
        "probe_walker",
        (
            PART_ONLY,
            r#"    <sce:param name="cs" type="list&lt;record:Part&gt;[4]"/>"#,
        ),
        &[
            r#"    <sce:foreach item="c" in="cs">
      <sce:if cond="Label(c.component_id)">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>"#,
            r#"    <sce:foreach item="c" in="cs">
      <sce:call target="Label" args="c.component_id"/>
    </sce:foreach>
    <sce:return expr="false"/>"#,
        ],
        ("string[16]", "string[8]"),
        &[
            "`c.component_id`, a string[component_id_max=16] as this build bounds \
             `component_id_max` (`--limit component_id_max=N` gives it another number),",
        ],
    );
}

/// The schemas `probe_nested` imports: the order, and the part its list holds,
/// which it reads an element of the list as.
const ORDER_AND_PART: &[Imported] = &[
    ("event-schema", "probe_order", "Order"),
    ("event-schema", "probe_part", "Part"),
];

/// The item of a loop over the list of records a record parameter holds lends
/// its text field within the bound its own schema declares, and the record's
/// own text field is held to its schema's. Red as the loop's item over a list
/// parameter is, through the scope of the schema the list's element is named
/// in.
#[test]
fn a_nested_records_text_field_is_lent_within_its_schemas_bound() {
    held_to_the_field(
        "probe_nested",
        (
            ORDER_AND_PART,
            r#"    <sce:param name="a" type="record:Order"/>"#,
        ),
        &[r#"    <sce:foreach item="c" in="a.components">
      <sce:if cond="Label(c.component_id)">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>"#],
        ("string[16]", "string[8]"),
        &["`c.component_id`, a string[component_id_max=16]"],
    );
    held_to_the_field(
        "probe_nested",
        (
            ORDER_AND_PART,
            r#"    <sce:param name="a" type="record:Order"/>"#,
        ),
        &[r#"    <sce:return expr="Label(a.request_environment)"/>"#],
        ("string[36]", "string[16]"),
        &["`a.request_environment`, a string[36],"],
    );
}

/// The collection `probe_scanner` walks.
const TABLE_ONLY: &[Imported] = &[("bounded-collection", "probe_table", "entries")];

/// A body that lends the field `pattern` of each item of the collection to
/// `Label`.
const SCAN: &str = r#"    <sce:foreach item="entry" in="entries">
      <sce:if cond="Label(entry.pattern)">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>"#;

/// The refusal of the field `pattern`, read as `spelled`, past the bound of
/// the parameter it is lent to: the bound the element declares, under the
/// limit that moves it.
fn pattern_refused(spelled: &str) -> String {
    format!(
        "`entry.pattern`, a {spelled}[pattern_max=24] as this build bounds `pattern_max` \
         (`--limit pattern_max=N` gives it another number),"
    )
}

/// The item of a walk over a bounded collection lends its text field within
/// the bound the element's document declares, and a refusal names the limit
/// that moves it. Red where `AlgorithmTypes::type_ctx` holds no collection's
/// item in `TypeCtx::held_records`, where `AlgorithmTypes::collect` holds no
/// element in its `held_scope` (`sce-build/crates/emit/src/forge/generator.rs`), or where
/// `collection_element` gives the element no `bounds` (`sce-build/crates/emit/src/lib.rs`).
#[test]
fn a_collection_items_text_field_is_lent_within_its_elements_bound() {
    held_to_the_field(
        "probe_scanner",
        (TABLE_ONLY, ""),
        &[SCAN],
        ("string[24]", "string[16]"),
        &[pattern_refused("string").as_str()],
    );
}

/// The text field of a collection's item, handed to a byte string parameter,
/// is read as its bytes, as many as the text's bound: lent within the bound the
/// element declares, and refused past it naming its limit. Red where
/// `text_bound::byte_string_bound` gives a text read as its bytes
/// (`ExprKind::BytesView`) no bound, or where `text_bound::place_limit` does not
/// read the text's place through it.
#[test]
fn a_collection_items_text_read_as_bytes_is_lent_within_its_elements_bound() {
    held_to_the_field(
        "probe_scanner",
        (TABLE_ONLY, ""),
        &[SCAN],
        ("bytes[24]", "bytes[16]"),
        &[pattern_refused("bytes").as_str()],
    );
}
