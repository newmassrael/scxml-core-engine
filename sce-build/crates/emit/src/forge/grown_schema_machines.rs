// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a machine is generated with whose event schema, or whose enum, grew by a
//! revision: on every backend that lowers the static data model and for the
//! Interpreter, the defaults [`crate::forge::schema_revision`] says a value written
//! before the revision takes.

use crate::document_source::DocumentLabel;
use crate::forge::model::ForgeDocument;
use crate::forge::schema_revision::defaults_wire;

/// The model a payload builder is handed: the event schema of `fields` and
/// `revision` imported for `reading.revised`, whose channel the event itself opens
/// (as a host action reading a field of it would).
fn model_importing(revision: &str, fields: &str) -> crate::model::SCXMLModel {
    let xml = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                      version="1.0" sce:kind="event-schema" name="schema_revised"
                      sce:event-name="reading.revised" {revision}><datamodel>{fields}</datamodel></scxml>"#
    );
    let label = DocumentLabel {
        identifier: "schema_revised",
        diagnostic_label: "schema_revised.scxml",
    };
    let schema = match crate::forge::parser::parse_forge(&xml, label) {
        Ok(Some(ForgeDocument::EventSchema(schema))) => schema,
        Ok(_) => panic!("the fixture is no event schema"),
        Err(located) => panic!("the fixture does not parse: {:?}", located.error),
    };
    let mut model = crate::model::SCXMLModel {
        name: "revised".to_string(),
        ..Default::default()
    };
    model
        .imported_event_schemas
        .insert("reading.revised".to_string(), schema);
    model
}

fn fixtures() -> std::path::PathBuf {
    std::path::Path::new(crate::PACKAGE_DIR).join("tests/fixtures/static_datamodel")
}

#[test]
fn every_generated_lift_is_handed_the_defaults_of_a_schema_that_grew() {
    use crate::forge::generator::{
        build_c11_event_payload, build_cpp_event_payload, build_go_event_payload,
        build_kotlin_event_payload, build_python_event_payload, build_rust_event_payload,
    };
    let events: std::collections::BTreeSet<String> =
        std::iter::once("reading.revised".to_string()).collect();
    const LEVEL: &str = r#"<data id="level" sce:type="uint8" sce:direction="in"/>"#;
    const URGENT: &str = r#"<data id="urgent" sce:type="bool" sce:direction="in"
                                      sce:since="2" sce:default="true"/>"#;
    let model = model_importing(r#"sce:revision="2""#, &format!("{LEVEL}{URGENT}"));
    let defaults = r#""{\"urgent\":true}""#;

    let rust = build_rust_event_payload(&model, "Revised", &events, "", "", false, &[]).lift;
    assert!(
        rust.contains(&format!(
            "PayloadFields::decode_with_defaults(data, {defaults})?"
        )),
        "{rust}"
    );
    let c11 = build_c11_event_payload(&model, &events, "", &[]).lift_def;
    assert!(
        c11.contains(&format!(
            "sce_payload_decode_with_defaults(_data, {defaults}, &_fields)"
        )),
        "{c11}"
    );
    let go = build_go_event_payload(&model, &events, &[]).lift;
    assert!(
        go.contains(&format!(
            "sce.LiftPayloadWithDefaults(meta.Data, {defaults})"
        )),
        "{go}"
    );
    let cpp = build_cpp_event_payload(&model, &events, &[]).policy_members;
    assert!(
        cpp.contains(&format!(
            "EventPayloadFields::decode(meta.data, {defaults}, fields)"
        )),
        "{cpp}"
    );
    let kotlin = build_kotlin_event_payload(&model, &events, &[]).populate;
    assert!(
        kotlin.contains(&format!("EventPayload.decode(metadata.data, {defaults})")),
        "{kotlin}"
    );
    let python = build_python_event_payload(&model, &events, &[]).populate;
    assert!(python.contains(&format!("), {defaults}))")), "{python}");

    // A schema no later revision added a field to keeps the lift it had.
    let first = model_importing("", LEVEL);
    let rust = build_rust_event_payload(&first, "Revised", &events, "", "", false, &[]).lift;
    assert!(rust.contains("PayloadFields::decode(data)?"), "{rust}");
    assert!(!rust.contains("decode_with_defaults"), "{rust}");
    let python = build_python_event_payload(&first, &events, &[]).populate;
    assert!(python.contains("), )))"), "{python}");
}

/// The defaults of `schema_revised.scxml` as every backend's string
/// literal spells them.
const FIXTURE_DEFAULTS: &str = r#""{\"layout\":\"week\",\"urgent\":true}""#;

/// The defaults of `schema_due_widened.scxml` as every backend's string
/// literal spells them.
const WIDENED_DEFAULTS: &str = r#""{\"remind\":null}""#;

#[test]
fn the_committed_schema_that_grew_is_read_where_check_reads_it() {
    let statechart = fixtures().join("static_schema_revision.scxml");
    let model = crate::parser::SCXMLParser::new()
        .parse_file(statechart.to_str().expect("a UTF-8 path"))
        .unwrap_or_else(|e| panic!("the statechart parses: {e:?}"));
    let schema = model
        .imported_event_schemas
        .get("reading.revised")
        .expect("the statechart resolves the schema it imports");
    assert_eq!(schema.revision, Some(3));
    let added: Vec<(&str, Option<u32>, Option<&str>)> = schema
        .fields
        .iter()
        .map(|f| (f.id.as_str(), f.since, f.default.as_deref()))
        .collect();
    assert_eq!(
        added,
        vec![
            ("level", None, None),
            ("layout", Some(2), Some("week")),
            ("urgent", Some(3), Some("true")),
        ]
    );
    let entries = schema.entry_schema().expect("each field is one entry");
    assert_eq!(
        defaults_wire(&entries).map(|d| serde_json::to_string(&d).expect("JSON")),
        Some(FIXTURE_DEFAULTS.to_string())
    );

    let path = fixtures().join("schema_revised.scxml");
    let content = std::fs::read_to_string(&path).expect("the schema");
    let label = DocumentLabel {
        identifier: "schema_revised",
        diagnostic_label: "schema_revised.scxml",
    };
    let parsed = crate::forge::parser::parse_forge_with_imports(&content, label)
        .unwrap_or_else(|e| panic!("the schema parses as a forge document: {e:?}"))
        .expect("the schema is a forge document");
    crate::compile_forge_from_parsed(
        &parsed,
        label,
        crate::generator::Language::Rust,
        &fixtures(),
        &crate::compile_options::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the schema compiles as a document of its own: {e:?}"));
}

#[test]
fn the_committed_machine_is_generated_with_its_defaults_on_every_backend_that_lowers_it() {
    use crate::generator::Language;
    let statechart = fixtures().join("static_schema_revision.scxml");
    let schema = fixtures().join("schema_revised.scxml");
    let view_mode = fixtures().join("enum_view_mode.scxml");
    let mut generated = 0;
    for &language in Language::ALL {
        if !crate::generator::lowers_static_datamodel(language) {
            continue;
        }
        let lift = match language {
            Language::Rust => "PayloadFields::decode_with_defaults(data, ",
            Language::C11 => "sce_payload_decode_with_defaults(_data, ",
            Language::Go => "sce.LiftPayloadWithDefaults(meta.Data, ",
            Language::Cpp => "EventPayloadFields::decode(meta.data, ",
            Language::Kotlin => "EventPayload.decode(metadata.data, ",
            Language::Python => "_lift_typed_payload(",
            Language::Swift => {
                unreachable!("swift lowers no sce-static, so it is skipped above")
            }
        };
        // Go has no bare import form: it asks where the generated packages live.
        let options = crate::compile_options::ForgeCompileOptions {
            go_module_prefix: matches!(language, Language::Go)
                .then(|| "example.com/consumer/generated".to_string()),
            ..crate::compile_options::ForgeCompileOptions::default()
        };
        let outputs = crate::compile_scxml_with_imports(
            &[statechart.as_path()],
            &[schema.as_path(), view_mode.as_path()],
            &crate::find_template_dir_for(language),
            language,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("{language:?}: the machine generates: {e:?}"));
        let text: String = outputs
            .iter()
            .flat_map(|(_, output)| output.files.iter().map(|(_, content)| content.as_str()))
            .collect();
        assert!(text.contains(lift), "{language:?}: no lift `{lift}`");
        assert!(
            text.contains(FIXTURE_DEFAULTS),
            "{language:?}: the lift is not handed {FIXTURE_DEFAULTS}"
        );
        generated += 1;
    }
    assert!(
        generated >= 6,
        "only {generated} backends generated the machine"
    );
}

#[test]
fn the_committed_machine_is_lowered_for_the_interpreter_with_its_defaults() {
    let statechart = fixtures().join("static_schema_revision.scxml");
    let lowered = crate::forge::static_js::lower_file_set(
        statechart.to_str().expect("a UTF-8 path"),
        Vec::new(),
    )
    .unwrap_or_else(|e| panic!("the machine lowers for the Interpreter: {e:?}"));
    // The attributes as the Interpreter reads them, entities decoded.
    let mut expressions = String::new();
    for document in &lowered {
        let parsed = crate::nesting::document(&document.text).expect("lowered XML");
        for node in parsed.descendants().filter(|n| n.is_element()) {
            for attribute in node.attributes() {
                expressions.push_str(attribute.value());
                expressions.push('\n');
            }
        }
    }
    for read in [
        "$SceStatic.field(_event.data, 'layout', ['month', 'week', 'day', 'agenda_list'], \"week\")",
        "$SceStatic.field(_event.data, 'urgent', 'bool', true)",
        "$SceStatic.field(_event.data, 'level', 'uint8')",
    ] {
        assert!(expressions.contains(read), "no `{read}` in:\n{expressions}");
    }
}

#[test]
fn the_committed_widened_machine_is_generated_with_its_absent_default_on_every_backend() {
    use crate::generator::Language;
    let statechart = fixtures().join("static_optional_widened.scxml");
    let schema = fixtures().join("schema_due_widened.scxml");
    let mut generated = 0;
    for &language in Language::ALL {
        if !crate::generator::lowers_static_datamodel(language) {
            continue;
        }
        // Go has no bare import form: it asks where the generated packages live.
        let options = crate::compile_options::ForgeCompileOptions {
            go_module_prefix: matches!(language, Language::Go)
                .then(|| "example.com/consumer/generated".to_string()),
            ..crate::compile_options::ForgeCompileOptions::default()
        };
        let outputs = crate::compile_scxml_with_imports(
            &[statechart.as_path()],
            &[schema.as_path()],
            &crate::find_template_dir_for(language),
            language,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("{language:?}: the machine generates: {e:?}"));
        let text: String = outputs
            .iter()
            .flat_map(|(_, output)| output.files.iter().map(|(_, content)| content.as_str()))
            .collect();
        assert!(
            text.contains(WIDENED_DEFAULTS),
            "{language:?}: the lift is not handed {WIDENED_DEFAULTS}"
        );
        generated += 1;
    }
    assert!(
        generated >= 6,
        "only {generated} backends generated the machine"
    );
}

#[test]
fn the_committed_widened_machine_is_lowered_for_the_interpreter_with_its_absent_default() {
    let statechart = fixtures().join("static_optional_widened.scxml");
    let lowered = crate::forge::static_js::lower_file_set(
        statechart.to_str().expect("a UTF-8 path"),
        Vec::new(),
    )
    .unwrap_or_else(|e| panic!("the machine lowers for the Interpreter: {e:?}"));
    let mut expressions = String::new();
    for document in &lowered {
        let parsed = crate::nesting::document(&document.text).expect("lowered XML");
        for node in parsed.descendants().filter(|n| n.is_element()) {
            for attribute in node.attributes() {
                expressions.push_str(attribute.value());
                expressions.push('\n');
            }
        }
    }
    for read in [
        // A field of the first revision, widened: no default, so a delivery
        // that lacks it is refused.
        "$SceStatic.field(_event.data, 'due', {optional: 'int64'})",
        // A field the second revision added with no default: absent.
        "$SceStatic.field(_event.data, 'remind', {optional: 'int64'}, null)",
    ] {
        assert!(expressions.contains(read), "no `{read}` in:\n{expressions}");
    }
}

#[test]
fn the_committed_enum_that_grew_is_valid_where_the_grammar_is_checked() {
    let path = fixtures().join("enum_signal_level.scxml");
    let content = std::fs::read_to_string(&path).expect("the enum");
    // The grammar on its own, so a skipped validation cannot pass as one.
    #[cfg(feature = "xsd")]
    assert!(
        matches!(
            crate::forge::xsd_validator::validate_or_skip(&content, "enum_signal_level.scxml"),
            Ok(crate::forge::xsd_validator::XsdOutcome::Validated)
        ),
        "the grammar refused, or did not check, the enum that grew"
    );
    let label = DocumentLabel {
        identifier: "enum_signal_level",
        diagnostic_label: "enum_signal_level.scxml",
    };
    let parsed = crate::forge::parser::parse_forge_with_imports(&content, label)
        .unwrap_or_else(|e| panic!("the enum parses as a forge document: {e:?}"))
        .expect("the enum is a forge document");
    let ForgeDocument::Enum(model) = &parsed.document else {
        panic!("read as another kind: {:?}", parsed.document);
    };
    assert_eq!(model.revision, Some(2));
    let since: Vec<(&str, Option<u32>)> = model
        .variants
        .iter()
        .map(|v| (v.name.as_str(), v.since))
        .collect();
    assert_eq!(
        since,
        vec![("low", None), ("high", None), ("critical", Some(2))]
    );
    crate::compile_forge_from_parsed(
        &parsed,
        label,
        crate::generator::Language::Rust,
        &fixtures(),
        &crate::compile_options::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the enum compiles as a document of its own: {e:?}"));
}

#[test]
fn the_committed_machine_of_an_enum_that_grew_is_generated_on_every_backend_that_lowers_it() {
    use crate::generator::Language;
    let statechart = fixtures().join("static_schema_pending.scxml");
    // The statechart parse, which reads the imported schema and enum as
    // siblings, as `check` does.
    let model = crate::parser::SCXMLParser::new()
        .parse_file(statechart.to_str().expect("a UTF-8 path"))
        .unwrap_or_else(|e| panic!("the statechart parses: {e:?}"));
    let level = model
        .imported_enums
        .get("SignalLevel")
        .expect("the statechart resolves the enum it imports");
    assert_eq!(level.revision(), 2);
    let mut generated = 0;
    for &language in Language::ALL {
        if !crate::generator::lowers_static_datamodel(language) {
            continue;
        }
        // Go has no bare import form: it asks where the generated packages live.
        let options = crate::compile_options::ForgeCompileOptions {
            go_module_prefix: matches!(language, Language::Go)
                .then(|| "example.com/consumer/generated".to_string()),
            ..crate::compile_options::ForgeCompileOptions::default()
        };
        crate::compile_scxml_with_imports(
            &[statechart.as_path()],
            &[
                fixtures().join("schema_signal.scxml").as_path(),
                fixtures().join("enum_signal_level.scxml").as_path(),
            ],
            &crate::find_template_dir_for(language),
            language,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("{language:?}: the machine generates: {e:?}"));
        generated += 1;
    }
    assert!(
        generated >= 6,
        "only {generated} backends generated the machine"
    );
    // What a saved state of it names: the first revisions in the shape, the
    // later ones by the schema's event and the enum's key.
    let mut model = model;
    crate::analyzer::analyze(&mut model, "static_schema_pending.scxml");
    let shape = crate::forge::static_lowering::lower_rust(&mut model, "StaticSchemaPending")
        .expect("lowers")
        .saved_shape
        .expect("the machine saves");
    assert_eq!(
        shape.first, "f7e359f42783c9931d2c1dbf44f80fee16a403f0e56b70bbc26ff6874c901834",
        "the first shape the shared fixture `saved/format1/static_schema_pending_first.json` names"
    );
    let records: Vec<(&str, u32, usize)> = shape
        .records
        .iter()
        .map(|r| (r.event.as_str(), r.revision, r.revisions.len()))
        .collect();
    assert_eq!(records, [("signal.raised", 2, 1)]);
    let enums: Vec<(&str, u32, usize, Vec<&str>)> = shape
        .enums
        .iter()
        .map(|e| {
            (
                e.key.as_str(),
                e.revision,
                e.revisions.len(),
                e.added.iter().map(|v| v.name.as_str()).collect(),
            )
        })
        .collect();
    // The enum by its document, relative to the machine's own: the alias the
    // machine and the schema read it by plays no part.
    assert_eq!(
        enums,
        [("enum:enum_signal_level.scxml", 2, 1, vec!["critical"])]
    );
}

#[test]
fn every_backend_declares_the_one_format_2_shape_and_enum_keys_the_generator_computed() {
    use crate::generator::Language;
    let statechart = fixtures().join("static_schema_pending.scxml");
    let mut model = crate::parser::SCXMLParser::new()
        .parse_file(statechart.to_str().expect("a UTF-8 path"))
        .unwrap_or_else(|e| panic!("the statechart parses: {e:?}"));
    crate::analyzer::analyze(&mut model, "static_schema_pending.scxml");
    let shape = crate::forge::static_lowering::lower_rust(&mut model, "StaticSchemaPending")
        .expect("lowers")
        .saved_shape
        .expect("the machine saves");
    // The machine holds an enum, so its format-2 shape is not its format-1 one:
    // a backend that wrote the format-1 text under the format-2 name is seen.
    assert_ne!(shape.format2_first, shape.first);
    let expected = (
        shape.format2_first.clone(),
        shape.format2_revised.clone(),
        vec!["enum:enum_signal_level.scxml".to_string()],
    );

    // Per backend: what introduces the format-2 shape, the revised one, and
    // the list of enum keys, with what ends that list. Each marker is the
    // declaration, ` = ` included where the language writes one, so a doc
    // comment that names the constant is not read as the constant. A Rust
    // machine declares the four digests of its shape on one line, format 2's
    // the third and the fourth (docs/adr/0234): its first two markers are
    // where that line's list starts and ends.
    type Markers = (&'static str, &'static str, &'static str, &'static str);
    let markers = |language: Language| -> Markers {
        match language {
            Language::Rust => (
                "_SAVED_PRINTS: [&str; 4] = [",
                "];",
                "enums: &[",
                "const HISTORIES",
            ),
            Language::Kotlin => (
                "format2First = ",
                "format2Revised = ",
                "enums = listOf(",
                "fun save(",
            ),
            Language::Go => (
                "SavedShapeFormat2 = ",
                "SavedShapeFormat2Revised = ",
                "SavedEnumKeys = [...]string{",
                "}",
            ),
            Language::Python => (
                "SAVED_SHAPE_FORMAT2 = ",
                "SAVED_SHAPE_FORMAT2_REVISED = ",
                "SAVED_ENUM_KEYS = (",
                ")",
            ),
            Language::Cpp => (
                "SAVED_SHAPE_FORMAT2 = ",
                "SAVED_SHAPE_FORMAT2_REVISED = ",
                "SAVED_ENUM_KEYS = {",
                "};",
            ),
            Language::C11 => (
                "_SAVED_SHAPE_FORMAT2 ",
                "_SAVED_SHAPE_FORMAT2_REVISED ",
                "_SAVED_ENUM_KEY_COUNT",
                "\n\n",
            ),
            Language::Swift => {
                unreachable!("swift lowers no sce-static, so it is skipped below")
            }
        }
    };
    let mut declared = 0;
    for &language in Language::ALL {
        if !crate::generator::lowers_static_datamodel(language) {
            continue;
        }
        let name = format!("{language:?}");
        // Go has no bare import form: it asks where the generated packages live.
        let options = crate::compile_options::ForgeCompileOptions {
            go_module_prefix: matches!(language, Language::Go)
                .then(|| "example.com/consumer/generated".to_string()),
            ..crate::compile_options::ForgeCompileOptions::default()
        };
        let outputs = crate::compile_scxml_with_imports(
            &[statechart.as_path()],
            &[
                fixtures().join("schema_signal.scxml").as_path(),
                fixtures().join("enum_signal_level.scxml").as_path(),
            ],
            &crate::find_template_dir_for(language),
            language,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("{name}: the machine generates: {e:?}"));
        let text: String = outputs
            .iter()
            .flat_map(|(_, output)| output.files.iter().map(|(_, content)| content.as_str()))
            .collect();
        let (first, revised, keys_start, keys_end) = markers(language);
        let mut keys: Vec<String> = literals_between(&text, keys_start, keys_end, &name)
            .into_iter()
            .filter(|literal| literal.starts_with("enum:"))
            .collect();
        keys.dedup();
        let (format2_first, format2_revised) = if matches!(language, Language::Rust) {
            let prints = literals_between(&text, first, revised, &name);
            assert_eq!(prints.len(), 4, "{name}: the four digests of the shape");
            (prints[2].clone(), prints[3].clone())
        } else {
            (
                literal_after(&text, first, &name),
                literal_after(&text, revised, &name),
            )
        };
        let found = (format2_first, format2_revised, keys);
        assert_eq!(
            found, expected,
            "{name}: the format-2 shape and enum keys are not the generator's text"
        );
        declared += 1;
    }
    assert!(declared >= 6, "only {declared} backends declared the texts");
}

/// Every string literal in `text` between `start` and the first `end` after
/// it: the elements of a generated list constant.
fn literals_between(text: &str, start: &str, end: &str, language: &str) -> Vec<String> {
    let at = text
        .find(start)
        .unwrap_or_else(|| panic!("{language}: no `{start}` in the generated machine"));
    let rest = &text[at + start.len()..];
    let region = &rest[..rest.find(end).expect("the list ends")];
    region
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The text of the first string literal in `text` after `marker`, which
/// must occur: what a generated constant introduced by `marker` holds.
fn literal_after(text: &str, marker: &str, language: &str) -> String {
    let at = text
        .find(marker)
        .unwrap_or_else(|| panic!("{language}: no `{marker}` in the generated machine"));
    let rest = &text[at + marker.len()..];
    let open = rest.find('"').expect("a string literal follows") + 1;
    let close = open + rest[open..].find('"').expect("the literal closes");
    rest[open..close].to_string()
}
