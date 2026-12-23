// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 to D3, at the library: a build that names where an imported document's
//! unit lives (`ForgeCompileOptions::externs`) has every import line of that document name the
//! path, holds the unit there to the document read by its digest, and refuses a document no
//! importer names by its path and a path the lane cannot spell.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sce_build::forge::document_digest;
use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};
use tempfile::TempDir;

const ENUM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       sce:kind="enum"
       name="what_am_i"
       sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="first" value="0"/>
      <sce:variant name="second" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

const ALGORITHM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm"
       name="is_first"
       version="1.0">
  <sce:import kind="enum" src="what_am_i.scxml" as="Kind"/>
  <sce:signature>
    <sce:param name="kind" type="enum:Kind"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="kind === Kind.first"/>
  </sce:body>
</scxml>
"#;

/// The two documents, written into `dir`: the enum and the algorithm over it.
fn documents(dir: &Path) -> (PathBuf, PathBuf) {
    let enum_path = dir.join("what_am_i.scxml");
    let algorithm_path = dir.join("is_first.scxml");
    std::fs::write(&enum_path, ENUM).expect("the enum is written");
    std::fs::write(&algorithm_path, ALGORITHM).expect("the algorithm is written");
    (enum_path, algorithm_path)
}

fn naming(document: &str, path: &str) -> ForgeCompileOptions {
    ForgeCompileOptions {
        externs: BTreeMap::from([(document.to_string(), path.to_string())]),
        ..ForgeCompileOptions::default()
    }
}

fn generated(path: &Path, lang: Language, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_file(path, lang, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn refusal(path: &Path, lang: Language, options: &ForgeCompileOptions) -> GenerateError {
    let refused = compile_forge_file(path, lang, &[], options)
        .err()
        .unwrap_or_else(|| panic!("{} generates though the build is refused", path.display()));
    match refused.error {
        ForgeError::Generate(boxed) => *boxed,
        other => panic!("the refusal is not a generation's: {other:?}"),
    }
}

#[test]
fn an_import_names_the_module_the_build_gives_and_writes_no_sibling() {
    let dir = TempDir::new().expect("a scratch directory");
    let (enum_path, algorithm_path) = documents(dir.path());
    let text = generated(
        &algorithm_path,
        Language::Rust,
        &naming("what_am_i", "::codecs::what_am_i"),
    );
    assert!(text.contains("use ::codecs::what_am_i;\n"), "{text}");
    assert!(!text.contains("use super::what_am_i;"), "{text}");
    let digest = document_digest::literal(document_digest::of(&enum_path, &[]).expect("read"));
    assert!(
        text.contains(&format!(
            "::codecs::what_am_i::SCE_DOCUMENT_DIGEST == {digest},"
        )),
        "the import does not hold the unit to the enum's digest {digest}:\n{text}"
    );
    assert!(
        text.contains("generate both from one revision of what_am_i"),
        "{text}"
    );
}

#[test]
fn a_module_of_another_name_is_brought_in_under_the_documents() {
    let dir = TempDir::new().expect("a scratch directory");
    let (_, algorithm_path) = documents(dir.path());
    let text = generated(
        &algorithm_path,
        Language::Rust,
        &naming("what_am_i", "crate::kinds"),
    );
    assert!(text.contains("use crate::kinds as what_am_i;\n"), "{text}");
}

#[test]
fn an_import_the_build_names_nothing_for_is_the_sibling_it_was() {
    let dir = TempDir::new().expect("a scratch directory");
    let (_, algorithm_path) = documents(dir.path());
    let text = generated(
        &algorithm_path,
        Language::Rust,
        &ForgeCompileOptions::default(),
    );
    assert!(text.contains("use super::what_am_i;"), "{text}");
    assert!(!text.contains("const _: ()"), "{text}");
}

#[test]
fn a_document_no_importer_names_by_its_path_is_refused_at_its_import() {
    let validator = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources/crossfile_validator_lookup.scxml");
    // The lookup is named both by its file's stem and by the name it declares, so the
    // refusal does not hang on which of the two its kind names its unit by.
    let options = ForgeCompileOptions {
        externs: BTreeMap::from([
            (
                "lookup_severity_default".to_string(),
                "::tables::severity".to_string(),
            ),
            (
                "severity_default".to_string(),
                "::tables::severity".to_string(),
            ),
        ]),
        ..ForgeCompileOptions::default()
    };
    let (document, kind) = match refusal(&validator, Language::Rust, &options) {
        GenerateError::ExternNotImportable { document, kind } => (document, kind),
        other => panic!("a lookup is taken as an extern unit: {other:?}"),
    };
    assert!(document.ends_with("severity_default"), "{document}");
    assert_eq!(kind, "lookup");
}

#[test]
fn each_lane_refuses_a_path_it_cannot_spell_by_its_own_rule() {
    let dir = TempDir::new().expect("a scratch directory");
    let (_, algorithm_path) = documents(dir.path());
    let options = ForgeCompileOptions {
        // A Go unit that imports a document is first given its own module, so the refusal
        // is the path's.
        go_module_prefix: Some("example.com/generated".to_string()),
        ..naming("what_am_i", "::codecs::what_am_i")
    };
    for (lang, wire) in [
        (Language::Go, "go"),
        (Language::Python, "python"),
        (Language::Kotlin, "kotlin"),
        (Language::Swift, "swift"),
    ] {
        match refusal(&algorithm_path, lang, &options) {
            GenerateError::ExternPathMalformed { language, .. } => assert_eq!(language, wire),
            other => panic!("the {lang:?} lane takes a Rust path: {other:?}"),
        }
    }
}

#[test]
fn a_path_rust_cannot_spell_is_refused() {
    let dir = TempDir::new().expect("a scratch directory");
    let (_, algorithm_path) = documents(dir.path());
    let refused = refusal(
        &algorithm_path,
        Language::Rust,
        &naming("what_am_i", "codecs/what_am_i.rs"),
    );
    assert!(
        matches!(refused, GenerateError::ExternPathMalformed { .. }),
        "{refused:?}"
    );
}

/// A record whose field holds a value of the enum, and a CBOR codec whose map holds a list
/// of the record: the codec imports the record alone and reaches the enum through it.
const RECORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       sce:kind="event-schema"
       name="tagged_entry"
       sce:event-name="tagged.entry">
  <sce:import kind="enum" src="what_am_i.scxml" as="Kind"/>
  <datamodel>
    <data id="seq" sce:type="uint64" sce:direction="in"/>
    <data id="kind" sce:type="enum:Kind" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

const CBOR_CODEC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="tagged_list" version="1.0">
  <sce:import kind="event-schema" src="tagged_entry.scxml" as="Entry"/>
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="seen" sce:type="list&lt;record:Entry&gt;[2]" sce:key="0" sce:direction="out"/>
  </datamodel>
</scxml>
"#;

/// The enum, the record over it and the CBOR codec over the record, written into `dir`;
/// the codec's document.
fn cbor_documents(dir: &Path) -> PathBuf {
    documents(dir);
    std::fs::write(dir.join("tagged_entry.scxml"), RECORD).expect("the record is written");
    let codec = dir.join("tagged_list.scxml");
    std::fs::write(&codec, CBOR_CODEC).expect("the codec is written");
    codec
}

#[test]
fn a_cbor_codec_names_an_enum_it_reaches_through_a_record_by_the_path_the_build_gives() {
    let dir = TempDir::new().expect("a scratch directory");
    let codec = cbor_documents(dir.path());
    let text = generated(
        &codec,
        Language::Rust,
        &naming("what_am_i", "::codecs::what_am_i"),
    );
    assert!(text.contains("use ::codecs::what_am_i;"), "{text}");
    assert!(!text.contains("use super::what_am_i;"), "{text}");
    // The record the codec imports itself is still its sibling.
    assert!(text.contains("use super::tagged_entry;"), "{text}");

    // With no mapping the enum is the sibling it was, so the line above is the mapping's.
    let sibling = generated(&codec, Language::Rust, &ForgeCompileOptions::default());
    assert!(sibling.contains("use super::what_am_i;"), "{sibling}");
}

#[test]
fn a_unit_of_the_test_profile_names_what_it_imports_by_the_path_the_build_gives() {
    // The lanes that refuse the mapping are held where the codecs of another crate are
    // (`a_codec_of_another_crate_is_named_by_its_path`).
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/runtime");
    let text = generated(
        &fixtures.join("any_request.scxml"),
        Language::Rust,
        &naming("job_request", "::records::job_request"),
    );
    assert!(
        text.contains("::records::job_request::JobRequest"),
        "{text}"
    );
    assert!(!text.contains("super::job_request"), "{text}");
    let record = fixtures.join("job_request.scxml");
    let digest = document_digest::literal(document_digest::of(&record, &[]).expect("read"));
    assert!(
        text.contains(&format!(
            "::records::job_request::SCE_DOCUMENT_DIGEST == {digest},"
        )),
        "the template does not hold the unit to the record's digest {digest}:\n{text}"
    );
}
