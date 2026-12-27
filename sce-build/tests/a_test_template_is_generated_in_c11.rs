// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 unit of a test template (docs/SCE_TEST_PROFILE.md §6, §11.4,
//! §11.9, §12.6 slice 6): the header of each accepted template, named by the
//! document's file, declares `<name>_value_t`, a `<name>_matches` that takes
//! the value by pointer and the template's formal parameters in order, and, for
//! a specific template alone, a `<name>_value`; each matching mechanism is
//! spelled over the record types the event schema's unit declares, a field in
//! the type that unit holds it in, and every record, enum and referenced
//! template is reached through the header of its own document, which the unit
//! includes. A text is compared by `strcmp` and its length counted in
//! characters by the profile's runtime; a value that may be absent is tested by
//! `present` and read by `value`; a value that may be absent a parameter gives
//! is compared by its two parts; a value is built as the initializer of its
//! variable. A byte string is held in the buffer of its bound beside its
//! length, of one entry as inside a list, so it is compared, counted, built and
//! written in the test log by its length and its octets. A union is told apart
//! by its `tag` and its case's record read as the case's member of `as`
//! (docs/adr/0092, `TEST_PROFILE_UNION_BACKENDS`).
//!
//! What the generated units do when they run is held by
//! `backends/c/tests/integration/test_a_test_template_matches_its_values.c`,
//! which compiles them.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located};
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The directory of the test profile's documents.
fn profile_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile")
}

/// The directory of the templates over imported records.
fn imports_dir() -> PathBuf {
    profile_dir().join("imports")
}

/// The kind's example, a template over the record of the event schema example.
fn kind_example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("kind-examples/test-template.scxml")
}

/// The header the template at `path` generates: its one file, `<name>.h`,
/// named by the document's file.
fn unit(path: &Path, name: &str) -> String {
    let output =
        sce_build::compile_forge_file(path, Language::C11, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{} generates on C11: {e:?}", path.display()));
    let names: Vec<&str> = output.files.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(names, [format!("{name}.h").as_str()], "{name}");
    output.files[0].1.clone()
}

/// The unit of the fixture `<name>.scxml` of `dir`, a template named `name`.
fn unit_of(dir: &Path, name: &str) -> String {
    unit(&dir.join(format!("{name}.scxml")), name)
}

/// Each fragment of `parts` is in `text`.
fn holds_each(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "`{part}` is not in:\n{text}");
    }
}

/// Every accepted template the profile's fixtures hold that C11 generates: its
/// document, its name, and whether it is specific (docs/SCE_TEST_PROFILE.md
/// §6.2). The two over a union are held apart
/// ([`a_template_that_reaches_a_union_is_generated_on_c11`]).
fn templates() -> Vec<(PathBuf, &'static str, bool)> {
    let at = |dir: PathBuf, name: &'static str| dir.join(format!("{name}.scxml"));
    vec![
        (
            at(profile_dir(), "elapsed_at_most"),
            "elapsed_at_most",
            false,
        ),
        (at(profile_dir(), "every_matcher"), "every_matcher", false),
        (at(profile_dir(), "job_report"), "job_report", true),
        (at(profile_dir(), "job_report_of"), "job_report_of", true),
        // Specific in itself, and no specific template through its reference.
        (at(profile_dir(), "report_within"), "report_within", false),
        (
            at(imports_dir(), "quantity_at_most"),
            "quantity_at_most",
            false,
        ),
        (at(imports_dir(), "quantity_two"), "quantity_two", true),
        (
            at(imports_dir(), "order_line_exact"),
            "order_line_exact",
            true,
        ),
        (
            at(imports_dir(), "order_line_bounded"),
            "order_line_bounded",
            false,
        ),
        (at(imports_dir(), "card_within"), "card_within", false),
        // A byte string of one entry, compared by its length and its octets.
        (at(imports_dir(), "voucher_is"), "voucher_is", true),
        // A unit is named by the document's file (`test-template.scxml`), as
        // every forge unit is (`DocumentLabel::for_input_path`), not by its
        // `name`.
        (kind_example(), "test_template", false),
    ]
}

/// Each template's unit declares its type and its `<name>_matches` over a
/// pointer to it, and a `<name>_value` exactly when the template is specific.
#[test]
fn each_template_declares_matches_and_a_value_exactly_when_specific() {
    for (path, name, specific) in templates() {
        let text = unit(&path, name);
        let guard = format!("#ifndef SCE_C_GENERATED_{}_H\n", name.to_uppercase());
        let value_type = format!(" {name}_value_t;\n");
        let type_name =
            format!("\nstatic inline const char *{name}_value_type(void) {{\n    return \"");
        let matches = format!("\nstatic inline bool {name}_matches(const {name}_value_t *value");
        holds_each(
            &text,
            &[
                guard.as_str(),
                "\ntypedef ",
                value_type.as_str(),
                type_name.as_str(),
                matches.as_str(),
            ],
        );
        assert_eq!(
            text.contains(&format!("\nstatic inline {name}_value_t {name}_value(")),
            specific,
            "{name}: a value is declared exactly for a specific template:\n{text}"
        );
    }
}

/// The template that writes every matcher a record holds: each mechanism as
/// its position's type spells it, the header of every document it names, and
/// the runtime's length of a text where a matcher counts one.
#[test]
fn every_matcher_is_spelled_over_the_schemas_record() {
    let text = unit_of(&profile_dir(), "every_matcher");
    holds_each(
        &text,
        &[
            "typedef JobStatusPayload_t every_matcher_value_t;\n",
            "static inline bool every_matcher_matches(const every_matcher_value_t *value, \
             uint32_t param_limit) {\n",
            "    (void)param_limit;\n",
            // value-list of a specific value and an inclusive range.
            "((*value).elapsed_ms == 1 || ((*value).elapsed_ms >= 10 && \
             (*value).elapsed_ms <= param_limit))",
            // any-value with ifpresent and a length on an optional text, its
            // characters counted through the profile's runtime where the text
            // is present.
            "(!(*value).note.present || ((*value).note.present && (!(*value).note.present || \
             sce_test_text_length((*value).note.value.data) <= 8u)))",
            // list-match: its count, its elements in order, a complement as
            // the comparison that does not hold, and its length.
            "(*value).codes.len == 3u && (*value).codes.items[0] == 3 && \
             (*value).codes.items[2] != 0",
            "(*value).codes.len >= 1u && (*value).codes.len <= 4u",
            // omit.
            "!(*value).retry.present",
            // A reference binds the template's own parameter, and names the
            // referenced unit by its document.
            "elapsed_at_most_matches(&(*value).count, param_limit)",
            // The headers of the documents it names, and the runtime's.
            "#include \"job_status.h\"\n",
            "#include \"elapsed_at_most.h\"\n",
            "#include \"sce/test/text_length.h\"\n",
        ],
    );
    // The match alone: the unit's `every_matcher_canonical` reads every field,
    // the matched ones and the others alike.
    let matches = text
        .split_once("static inline bool every_matcher_matches(")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .unwrap_or_else(|| panic!("no `every_matcher_matches` function:\n{text}"));
    // any-value-or-none holds whatever the field holds.
    assert!(!matches.contains("(*value).tag"), "{text}");
    // A matcher that reads no element (`any-value` in a list) compares none.
    assert!(!matches.contains("(*value).codes.items[1]"), "{text}");
    // Nothing the template holds of its own may be absent.
    assert!(!text.contains("sce/c/forge/optional.h"), "{text}");
}

/// A specific template's value: the initializer of its record, every field by
/// its designator, an omitted field absent and a present one present, a text
/// through the fill function of its buffer, and a parameter where the template
/// names one.
#[test]
fn a_specific_templates_value_is_its_records_initializer() {
    let report = unit_of(&profile_dir(), "job_report");
    holds_each(
        &report,
        &[
            "static inline job_report_value_t job_report_value(void) {\n",
            "    const job_report_value_t value = { .elapsed_ms = 0, .note = { .present = true, \
             .value = sce_static_string_32_of(\"started on time\") }, .codes = { .len = 1u, \
             .items = { 7 } }, .tag = { .present = false }, .retry = { .present = false }, \
             .count = 1 };\n",
            "    return value;\n",
            "(*value).note.present && strcmp((*value).note.value.data, \"started on time\") == 0",
            "(*value).codes.len == 1u && (*value).codes.items[0] == 7",
        ],
    );
    // No text is counted, so the runtime is not included.
    assert!(!report.contains("sce/test/text_length.h"), "{report}");

    let report_of = unit_of(&profile_dir(), "job_report_of");
    holds_each(
        &report_of,
        &[
            "static inline job_report_of_value_t job_report_of_value(uint32_t param_elapsed, \
             sce_static_string_32_t param_note, uint8_t param_code) {\n",
            "(*value).elapsed_ms == param_elapsed",
            "(*value).note.present && strcmp((*value).note.value.data, param_note.data) == 0",
            "(*value).codes.items[0] == param_code",
            "(*value).codes.items[1] == 255",
            "(*value).retry.present && (*value).retry.value == 2",
            "(*value).count == 4294967295",
            ".note = { .present = true, .value = sce_static_string_32_of(param_note.data) }",
            ".codes = { .len = 2u, .items = { param_code, 255 } }",
            ".retry = { .present = true, .value = 2 }",
            ".count = 4294967295 };",
            // The buffer the text parameter is held in, declared under the
            // guard every header of its bound shares.
            "#ifndef SCE_STATIC_STRING_32\n",
            "} sce_static_string_32_t;\n",
        ],
    );
}

/// docs/SCE_TEST_PROFILE.md §12.3: a message's value is known by the name of
/// its C type (`sce_host_value_t::type`), which the runtime compares by its
/// text, so every template of one record names the type the record's unit
/// declares, and none names its own alias of it: a value the sender of one
/// template writes is one the receiver of another takes.
#[test]
fn every_template_of_a_record_names_the_records_type_for_its_messages() {
    for name in ["job_report", "job_report_of", "every_matcher"] {
        let text = unit_of(&profile_dir(), name);
        holds_each(
            &text,
            &[
                &format!("typedef JobStatusPayload_t {name}_value_t;\n"),
                &format!(
                    "static inline const char *{name}_value_type(void) {{\n    return \
                     \"JobStatusPayload_t\";\n}}\n"
                ),
            ],
        );
    }
    // A template of a number names the number's type.
    let at_most = unit_of(&profile_dir(), "elapsed_at_most");
    assert!(
        at_most.contains(
            "static inline const char *elapsed_at_most_value_type(void) {\n    return \
             \"uint32_t\";\n}\n"
        ),
        "{at_most}"
    );
}

/// An enum literal is the constant the enum's document declares, which the
/// record's header brings in; a reference to a specific template builds with
/// its `<name>_value` and matches with its `<name>_matches`.
#[test]
fn an_enum_and_a_reference_are_spelled_by_their_units() {
    let exact = unit_of(&imports_dir(), "order_line_exact");
    holds_each(
        &exact,
        &[
            "strcmp((*value).sku.data, \"A-1\") == 0",
            "quantity_two_matches(&(*value).quantity)",
            "(*value).color == PAINT_COLOR_RED",
            "{ .sku = sce_static_string_16_of(\"A-1\"), .quantity = quantity_two_value(), \
             .color = PAINT_COLOR_RED }",
            "#include \"order_line.h\"\n",
            "#include \"quantity_two.h\"\n",
        ],
    );
    let two = unit_of(&imports_dir(), "quantity_two");
    holds_each(
        &two,
        &[
            "typedef uint16_t quantity_two_value_t;\n",
            "    return (*value) == 2;\n",
            "    const quantity_two_value_t value = 2;\n",
        ],
    );
}

/// A range's literal bound at its type's own limit is left out, since it
/// holds every value; a length counts a text's characters through the
/// profile's runtime; a template that names no other document includes no
/// header of one.
#[test]
fn a_range_bound_at_the_limit_is_left_out_and_a_text_length_counts_characters() {
    let example = unit(&kind_example(), "test_template");
    assert!(
        example.contains("    return (*value).elapsed_ms <= param_limit;\n"),
        "{example}"
    );
    let card = unit_of(&imports_dir(), "card_within");
    holds_each(
        &card,
        &[
            "sce_test_text_length((*value).last4.data) >= 2u \
             && sce_test_text_length((*value).last4.data) <= 3u",
            "(*value).amount >= 1 && (*value).amount <= param_most",
        ],
    );
    let at_most = unit_of(&profile_dir(), "elapsed_at_most");
    holds_each(
        &at_most,
        &[
            "typedef uint32_t elapsed_at_most_value_t;\n",
            "    return (*value) <= param_limit;\n",
        ],
    );
    assert!(!at_most.contains("#include \""), "{at_most}");
}

/// The detail of a `generate/unsupported-feature` refusal.
fn unsupported(name: &str, err: Located<ForgeError>) -> String {
    assert!(
        matches!(
            err.error.to_diagnostics()[0].code,
            DiagnosticCode::GenerateUnsupportedFeature
        ),
        "{name} on C11: {err:?}"
    );
    match err.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("{name} on C11: {other:?}"),
        },
        other => panic!("{name} on C11: {other:?}"),
    }
}

/// The refusal of the template at `path` on C11.
fn refused(path: &Path) -> String {
    let name = path.file_stem().and_then(|s| s.to_str()).expect("a stem");
    let Err(err) =
        sce_build::compile_forge_file(path, Language::C11, &[], &ForgeCompileOptions::default())
    else {
        panic!("{name} generated on C11");
    };
    unsupported(name, err)
}

/// docs/adr/0092, section 7: a template whose type reaches a union, in itself
/// or below a field, is generated on C11, whose test profile matches a union
/// (`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`): a case is told apart by the
/// union's `tag`, compared with the constant of the tag's enum, its record read
/// as the case's member of `as` only where `&&` has proved the tag; a value's
/// form is written through a pointer to the union by the branch its tag
/// chooses, a case that holds no record as the empty object, a tag that names
/// no case refused.
#[test]
fn a_template_that_reaches_a_union_is_generated_on_c11() {
    let circle = unit_of(&profile_dir(), "shape_is_circle");
    holds_each(
        &circle,
        &[
            "typedef union_shape_minimal_t shape_is_circle_value_t;",
            "(*value).tag == SHAPE_KIND_CIRCLE",
        ],
    );
    let order = unit_of(&imports_dir(), "order_placed_match");
    holds_each(
        &order,
        &[
            "((*value).payment.tag == PAYMENT_KIND_CARD && ",
            "sce_test_text_length((*value).payment.as.card.last4.data) >= 4u",
            "(*value).payment.as.card.amount >= ",
            "(*value).payment.tag == PAYMENT_KIND_CASH",
            "const order_payment_t *const sce_case_0 = &(*value).payment;",
            "if ((*sce_case_0).tag == PAYMENT_KIND_CARD) {",
            "sce_test_canonical_begin_union_case(jcs, \"card\");",
            "sce_test_canonical_text(jcs, (*sce_case_0).as.card.last4.data);",
            "sce_test_canonical_end_union_case(jcs);",
            "} else if ((*sce_case_0).tag == PAYMENT_KIND_CASH) {",
            "sce_test_canonical_empty_union_case(jcs, \"cash\");",
            "sce_test_canonical_caseless_union(jcs);",
        ],
    );
}

/// The schema of a record that holds a byte string of one entry and a list of
/// byte strings.
const BLOB_RECORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="blob_record"
       sce:event-name="blob.record">
  <datamodel>
    <data id="code" sce:type="bytes[4]" sce:direction="in"/>
    <data id="spares" sce:type="list&lt;bytes[2]&gt;[2]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A template over the blob record whose `code` matcher is `code` and whose
/// first spare is the byte string `00ff`.
fn blob_template(name: &str, code: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="{name}"
       sce:type="record:Blob">
  <sce:import kind="event-schema" src="blob_record.scxml" as="Blob"/>
  <sce:record-match>
    {code}
    <sce:list-match field="spares">
      <sce:specific value="00ff"/>
      <sce:any-value/>
    </sce:list-match>
  </sce:record-match>
</scxml>
"#
    )
}

/// A byte string of one entry is held by the C11 event schema unit in the
/// buffer of its bound beside its length (`sce_static_bytes_<N>_t`), and one
/// inside a list by the composition, which holds its length too: so each is
/// compared by its length and its octets, the other side read through the
/// runtime's view of bytes; counted by its length; built by the initializer of
/// its type, each designator in its member's order; and written in the test
/// log by its octets and their count (docs/SCE_TEST_PROFILE.md §12.5). A
/// template over a record that holds one is generated whatever its matcher
/// reads. The documents are a test's alone, written into a directory of their
/// own.
#[test]
fn a_byte_string_is_compared_counted_built_and_logged_by_its_length_and_octets() {
    let voucher = unit_of(&imports_dir(), "voucher_is");
    holds_each(
        &voucher,
        &[
            "((*value).voucher_code.len == (((sce_forge_bytes_view_t){ (const uint8_t \
             *)\"\\000\\377\\020\\240\", 4u })).len && memcmp((*value).voucher_code.data, \
             (((sce_forge_bytes_view_t){ (const uint8_t *)\"\\000\\377\\020\\240\", 4u })).data, \
             (*value).voucher_code.len) == 0)",
            ".voucher_code = { .data = { 0x00, 0xff, 0x10, 0xa0 }, .len = 4u }",
            "#include \"sce/c/forge/bytes.h\"",
            "    sce_jcs_key(jcs, \"voucher_code\");\n    sce_test_canonical_bytes(jcs, \
             (*value).voucher_code.data, (*value).voucher_code.len);\n",
        ],
    );

    let dir = tempfile::tempdir().expect("a directory for the documents");
    std::fs::write(dir.path().join("blob_record.scxml"), BLOB_RECORD).expect("the schema");
    let write = |name: &str, text: String| {
        let path = dir.path().join(format!("{name}.scxml"));
        std::fs::write(&path, text).expect("the template");
        path
    };

    // A field of one entry its matcher does not read is still written in the
    // test log, beside the list's byte strings.
    let any_code = write(
        "blob_spare",
        blob_template("blob_spare", r#"<sce:any-value field="code"/>"#),
    );
    let text = unit(&any_code, "blob_spare");
    holds_each(
        &text,
        &[
            "(*value).spares.len == 2u",
            "((*value).spares.items[0].len == (((sce_forge_bytes_view_t){ (const uint8_t \
             *)\"\\000\\377\", 2u })).len && memcmp((*value).spares.items[0].data, \
             (((sce_forge_bytes_view_t){ (const uint8_t *)\"\\000\\377\", 2u })).data, \
             (*value).spares.items[0].len) == 0)",
            "    sce_jcs_key(jcs, \"code\");\n    sce_test_canonical_bytes(jcs, \
             (*value).code.data, (*value).code.len);\n",
            "        sce_test_canonical_bytes(jcs, (*value).spares.items[sce_item_0].data, \
             (*value).spares.items[sce_item_0].len);\n",
            "    static const sce_test_record_type_t record_type = { \"blob_record\", \
             blob_spare_canonical_lent };\n",
        ],
    );

    let code_is = write(
        "blob_code_is",
        blob_template(
            "blob_code_is",
            r#"<sce:specific field="code" value="00ff10a0"/>"#,
        ),
    );
    assert!(
        unit(&code_is, "blob_code_is").contains(
            "((*value).code.len == (((sce_forge_bytes_view_t){ (const uint8_t \
             *)\"\\000\\377\\020\\240\", 4u })).len && memcmp((*value).code.data, \
             (((sce_forge_bytes_view_t){ (const uint8_t *)\"\\000\\377\\020\\240\", 4u })).data, \
             (*value).code.len) == 0)"
        ),
        "a literal of one entry is compared by its length and its octets"
    );
    let code_short = write(
        "blob_code_short",
        blob_template(
            "blob_code_short",
            r#"<sce:any-value field="code" length-max="2"/>"#,
        ),
    );
    let short = unit(&code_short, "blob_code_short");
    assert!(short.contains("(*value).code.len <= 2u"), "{short}");
}

/// A template over the profile's job status, named `name`, whose formal
/// parameters are `parameters` and whose matcher is `matcher`, importing the
/// schema at `schema`.
fn job_template(name: &str, schema: &Path, parameters: &str, matcher: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="{name}"
       sce:type="record:JobStatus">
  <sce:import kind="event-schema" src="{schema}" as="JobStatus"/>
  <datamodel>
    {parameters}
  </datamodel>
  {matcher}
</scxml>
"#,
        schema = schema.display()
    )
}

/// A specific value stands only where a value of one entry is matched
/// (docs/SCE_TEST_PROFILE.md §11.4, `test_profile::matcher_admitted`), so no
/// parameter of a list or a record is ever compared: the profile's check
/// refuses one with `test-profile/matcher-type` before C11, or any backend,
/// spells it, and C11 has no comparison of two lists or two records to write.
/// The documents are a test's alone, written into a directory of their own.
#[test]
fn a_parameter_of_a_list_or_a_record_stands_at_no_specific_value() {
    let dir = tempfile::tempdir().expect("a directory for the documents");
    let schema = profile_dir().join("job_status.scxml");
    for (name, ty, parameters, matcher) in [
        (
            "job_codes_are",
            "list<uint8>[4]",
            r#"<data id="codes" sce:type="list&lt;uint8&gt;[4]" sce:direction="in"/>"#,
            r#"<sce:record-match>
    <sce:any-value field="elapsed_ms"/>
    <sce:any-value-or-none field="note"/>
    <sce:specific field="codes" param="codes"/>
    <sce:any-value-or-none field="tag"/>
    <sce:any-value-or-none field="retry"/>
    <sce:any-value field="count"/>
  </sce:record-match>"#,
        ),
        (
            "job_is",
            "record:JobStatus",
            r#"<data id="expected" sce:type="record:JobStatus" sce:direction="in"/>"#,
            r#"<sce:specific param="expected"/>"#,
        ),
    ] {
        let path = dir.path().join(format!("{name}.scxml"));
        std::fs::write(&path, job_template(name, &schema, parameters, matcher))
            .expect("the template");
        let Err(err) = sce_build::compile_forge_file(
            &path,
            Language::C11,
            &[],
            &ForgeCompileOptions::default(),
        ) else {
            panic!("{name} generated on C11");
        };
        let diagnostic = &err.error.to_diagnostics()[0];
        assert_eq!(
            diagnostic.code.as_str(),
            DiagnosticCode::TestProfileMatcherType.as_str(),
            "{name}: {err:?}"
        );
        assert_eq!(diagnostic.actual.as_deref(), Some("specific"), "{name}");
        assert!(
            format!("{err:?}").contains(&format!("stands where a value of {ty} is matched")),
            "{name}: {err:?}"
        );
    }
}

/// The schema of a record that holds a list of values that may be absent.
const TAG_RECORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="tag_record"
       sce:event-name="tag.record">
  <datamodel>
    <data id="tags" sce:type="list&lt;optional&lt;uint8&gt;&gt;[2]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A value that may be absent is the one composed value a parameter compared by
/// a specific value gives (`test_profile::matcher_admitted`): it is compared by
/// its two parts, since C compares no two structs, at a field of a record and
/// inside a list, and a specific template holds it as given at a field, and
/// built from its two parts inside a list, whose optional type is the list's
/// own. The documents are a test's alone, written into a directory of their
/// own.
#[test]
fn a_parameter_that_may_be_absent_is_compared_by_its_two_parts() {
    let dir = tempfile::tempdir().expect("a directory for the documents");
    let schema = profile_dir().join("job_status.scxml");
    let tag = r#"<data id="tag" sce:type="optional&lt;uint8&gt;" sce:direction="in"/>"#;
    let field = dir.path().join("job_tagged.scxml");
    std::fs::write(
        &field,
        job_template(
            "job_tagged",
            &schema,
            tag,
            r#"<sce:record-match>
    <sce:specific field="elapsed_ms" value="0"/>
    <sce:omit field="note"/>
    <sce:list-match field="codes">
      <sce:specific value="7"/>
    </sce:list-match>
    <sce:specific field="tag" param="tag"/>
    <sce:omit field="retry"/>
    <sce:specific field="count" value="1"/>
  </sce:record-match>"#,
        ),
    )
    .expect("the template");
    let text = unit(&field, "job_tagged");
    holds_each(
        &text,
        &[
            "static inline bool job_tagged_matches(const job_tagged_value_t *value, \
             sce_optional_uint8_t param_tag) {\n",
            "((*value).tag.present == param_tag.present && (!(*value).tag.present || \
             (*value).tag.value == param_tag.value))",
            ".tag = param_tag,",
            "#include \"sce/c/forge/optional.h\"",
        ],
    );
    assert!(!text.contains("(*value).tag == "), "{text}");

    std::fs::write(dir.path().join("tag_record.scxml"), TAG_RECORD).expect("the schema");
    let listed = dir.path().join("tags_of.scxml");
    std::fs::write(
        &listed,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="tags_of"
       sce:type="record:Tags">
  <sce:import kind="event-schema" src="tag_record.scxml" as="Tags"/>
  <datamodel>
    {tag}
  </datamodel>
  <sce:record-match>
    <sce:list-match field="tags">
      <sce:specific param="tag"/>
      <sce:specific param="tag"/>
    </sce:list-match>
  </sce:record-match>
</scxml>
"#
        ),
    )
    .expect("the template");
    let text = unit(&listed, "tags_of");
    holds_each(
        &text,
        &[
            "((*value).tags.items[0].present == param_tag.present && \
             (!(*value).tags.items[0].present || (*value).tags.items[0].value == param_tag.value))",
            "((*value).tags.items[1].present == param_tag.present && \
             (!(*value).tags.items[1].present || (*value).tags.items[1].value == param_tag.value))",
            "{ .tags = { .len = 2u, .items = { { .present = param_tag.present, \
             .value = param_tag.value }, { .present = param_tag.present, \
             .value = param_tag.value } } } }",
            // An element of the list is written in the test log behind its
            // `present` as a field is, and `null` in its place where it holds
            // no value, since the array names it by its position.
            "    sce_jcs_key(jcs, \"tags\");\n    sce_jcs_begin_array(jcs);\n    \
             for (uint32_t sce_item_0 = 0u; sce_item_0 < (*value).tags.len; ++sce_item_0) {\n        \
             if ((*value).tags.items[sce_item_0].present) {\n            \
             SCE_TEST_CANONICAL_INTEGER(jcs, (*value).tags.items[sce_item_0].value);\n        \
             } else {\n            sce_test_canonical_absent_element(jcs);\n        }\n    }\n    \
             sce_jcs_end_array(jcs);\n",
        ],
    );
}

/// A list holds a value that may be absent in its composition's own optional
/// type, not in the runtime's one a template of that type takes, so a
/// reference to such a template inside a list is refused by name. The
/// documents are a test's alone, written into a directory of their own.
#[test]
fn a_reference_inside_a_list_to_a_template_of_an_optional_type_is_refused() {
    let dir = tempfile::tempdir().expect("a directory for the documents");
    std::fs::write(dir.path().join("tag_record.scxml"), TAG_RECORD).expect("the schema");
    std::fs::write(
        dir.path().join("no_tag.scxml"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="no_tag"
       sce:type="optional&lt;uint8&gt;">
  <sce:omit/>
</scxml>
"#,
    )
    .expect("the referenced template");
    let path = dir.path().join("tags_absent.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="tags_absent"
       sce:type="record:Tags">
  <sce:import kind="event-schema" src="tag_record.scxml" as="Tags"/>
  <sce:import kind="test-template" src="no_tag.scxml" as="NoTag"/>
  <sce:record-match>
    <sce:list-match field="tags">
      <sce:template-ref template="NoTag"/>
      <sce:template-ref template="NoTag"/>
    </sce:list-match>
  </sce:record-match>
</scxml>
"#,
    )
    .expect("the template");
    let detail = refused(&path);
    assert!(
        detail.starts_with(
            "test-template 'tags_absent': <sce:template-ref template=\"NoTag\"> of \
             `optional<uint8>` stands inside a list"
        ),
        "{detail}"
    );
    // The referenced template itself is generated, over the runtime's optional.
    let referenced = unit(&dir.path().join("no_tag.scxml"), "no_tag");
    holds_each(
        &referenced,
        &[
            "typedef sce_optional_uint8_t no_tag_value_t;\n",
            "    return !(*value).present;\n",
            "#include \"sce/c/forge/optional.h\"",
        ],
    );
}

/// docs/SCE_TEST_PROFILE.md §12.5: a template over a record, the type of a
/// message, writes its value's canonical form (`<name>_canonical`) and the
/// record type a send carries it by (`<name>_record_type`), named as the TTCN-3
/// export's types module names the record, the unit name of its event schema's
/// file, and includes the runtime's writers; a template over another type
/// writes neither and includes nothing more. The unit names the SCE runtime
/// exactly where it writes them, and its header says so.
#[test]
fn a_template_over_a_record_writes_its_values_canonical_form() {
    for (path, name, _) in templates() {
        let text = unit(&path, name);
        let record = match name {
            "every_matcher" | "job_report" | "job_report_of" | "report_within" => {
                Some("job_status")
            }
            "order_line_exact" | "order_line_bounded" => Some("order_line"),
            "card_within" => Some("card_payment"),
            "voucher_is" => Some("voucher_payment"),
            // The kind example's schema is the file `event-schema.scxml`.
            "test_template" => Some("event_schema"),
            _ => None,
        };
        let over_record = record.is_some();
        let canonical = format!(
            "static inline void {name}_canonical(sce_jcs_t *jcs, const {name}_value_t *value) \
             {{\n    (void)value;\n    sce_jcs_begin_object(jcs);\n"
        );
        assert_eq!(
            text.contains(&canonical),
            over_record,
            "{name}: the canonical form is written exactly for a template over a record:\n{text}"
        );
        assert_eq!(
            text.contains("#include \"sce/test/canonical.h\"\n"),
            over_record,
            "{name}: the writers are included exactly where the form is written:\n{text}"
        );
        let runtime = if over_record { "sce_runtime" } else { "none" };
        assert!(
            text.contains(&format!("/* Runtime: {runtime} */\n")),
            "{name}: the header states the runtime the unit names:\n{text}"
        );
        if let Some(record) = record {
            let declared = format!(
                "    static const sce_test_record_type_t record_type = {{ \"{record}\", \
                 {name}_canonical_lent }};\n"
            );
            assert!(text.contains(&declared), "{name}: `{declared}`:\n{text}");
        }
    }
    // Each field by its declared id before its value, in the order the schema
    // declares them; an optional one's value behind its `present`, a list's
    // elements in a loop over its length, every integer through the runtime's
    // macro.
    let report = unit_of(&profile_dir(), "job_report");
    holds_each(
        &report,
        &[
            "    sce_jcs_begin_object(jcs);\n    sce_jcs_key(jcs, \"elapsed_ms\");\n    \
             SCE_TEST_CANONICAL_INTEGER(jcs, (*value).elapsed_ms);\n    \
             sce_jcs_key(jcs, \"note\");\n",
            "    sce_jcs_key(jcs, \"note\");\n    if ((*value).note.present) {\n        \
             sce_test_canonical_text(jcs, (*value).note.value.data);\n    }\n",
            "    sce_jcs_key(jcs, \"codes\");\n    sce_jcs_begin_array(jcs);\n    \
             for (uint32_t sce_item_0 = 0u; sce_item_0 < (*value).codes.len; ++sce_item_0) {\n        \
             SCE_TEST_CANONICAL_INTEGER(jcs, (*value).codes.items[sce_item_0]);\n    }\n    \
             sce_jcs_end_array(jcs);\n",
            "    sce_jcs_key(jcs, \"tag\");\n    if ((*value).tag.present) {\n        \
             SCE_TEST_CANONICAL_INTEGER(jcs, (*value).tag.value);\n    }\n",
            "    sce_jcs_key(jcs, \"count\");\n    SCE_TEST_CANONICAL_INTEGER(jcs, (*value).count);\n    \
             sce_jcs_end_object(jcs);\n}\n",
            "static inline void job_report_canonical_lent(sce_jcs_t *jcs, const void *value) {\n    \
             job_report_canonical(jcs, (const job_report_value_t *)value);\n}\n",
            "static inline const sce_test_record_type_t *job_report_record_type(void) {\n",
        ],
    );
}

/// A record's canonical form reaches a text through its buffer and a value of a
/// closed enum through the name its enum's unit declares for it
/// (`<enum>_declared_name`), since a C enumerator names neither its variant nor
/// its number.
#[test]
fn a_records_canonical_form_reaches_a_text_and_an_enum_through_their_units() {
    let exact = unit_of(&imports_dir(), "order_line_exact");
    holds_each(
        &exact,
        &[
            "    sce_jcs_key(jcs, \"sku\");\n    sce_test_canonical_text(jcs, (*value).sku.data);\n",
            "    sce_jcs_key(jcs, \"quantity\");\n    \
             SCE_TEST_CANONICAL_INTEGER(jcs, (*value).quantity);\n",
            "    sce_jcs_key(jcs, \"color\");\n    \
             sce_test_canonical_enumerated(jcs, paint_color_declared_name((*value).color));\n",
        ],
    );
}

/// An enum of an open set whose variants do not name every number.
const OPEN_LEVEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="signal_level" sce:underlying-type="uint8"
       sce:strict-variants="false">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A record that holds a value of the open enum.
const LEVEL_READING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="level_reading"
       sce:event-name="level.reading">
  <sce:import kind="enum" src="signal_level.scxml" as="Level"/>
  <datamodel>
    <data id="level" sce:type="enum:Level" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A template over the reading, of any level.
const ANY_READING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="any_reading"
       sce:type="record:Reading">
  <sce:import kind="event-schema" src="level_reading.scxml" as="Reading"/>
  <sce:record-match>
    <sce:any-value field="level"/>
  </sce:record-match>
</scxml>
"#;

/// A value of an enum of an open set is written by its declared name, or by
/// its number where no variant declares it, which the runtime's macro decides
/// from the two it is handed. The documents are a test's alone, written into a
/// directory of their own.
#[test]
fn a_value_of_an_open_enum_is_written_by_its_name_or_its_number() {
    let dir = tempfile::tempdir().expect("a directory for the documents");
    for (file, text) in [
        ("signal_level.scxml", OPEN_LEVEL),
        ("level_reading.scxml", LEVEL_READING),
        ("any_reading.scxml", ANY_READING),
    ] {
        std::fs::write(dir.path().join(file), text).expect("the document");
    }
    let reading = unit(&dir.path().join("any_reading.scxml"), "any_reading");
    holds_each(
        &reading,
        &[
            "    sce_jcs_key(jcs, \"level\");\n    SCE_TEST_CANONICAL_OPEN_ENUMERATED(jcs, \
             signal_level_declared_name((*value).level), (*value).level);\n",
            "    static const sce_test_record_type_t record_type = { \"level_reading\", \
             any_reading_canonical_lent };\n",
        ],
    );
}

/// ES 201 873-1 Annex C; docs/SCE_TEST_PROFILE.md §11.4: a template that
/// replaces the octet at the index 1 of its parameter builds its value from the
/// parameter with that octet written: the C11 unit writes the octet in its
/// place among the parameter's other octets, and compares with a view of them
/// that a C++ unit which includes the header can make too
/// (`c11_cxx_consumption` compiles and runs it as both). Turns red if the
/// `replaced` spelling writes the octet at another index, leaves the
/// parameter's octets out, or writes the array the view is over itself.
#[test]
fn a_replacement_writes_its_octet_into_the_parameters_value() {
    let dir = profile_dir().join("../ttcn3_export");
    let unit = unit_of(&dir, "echo_changed");
    holds_each(
        &unit,
        &[
            "SCE_FORGE_BYTES_WRITTEN(4, param_cookie.len, param_cookie.data[0], 0xff, \
             param_cookie.data[2], param_cookie.data[3])",
        ],
    );
}
