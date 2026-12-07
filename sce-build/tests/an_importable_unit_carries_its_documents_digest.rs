// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D2: every generated unit of an importable document (an enum, an event
//! schema, a stateless algorithm) carries the digest of its document, on every lane, and the
//! number is the one `sce_build::forge::document_digest::of` computes, which an importer that
//! names the unit by its path asserts.

use std::path::{Path, PathBuf};

use sce_build::forge::document_digest;
use sce_build::generator::Language;
use sce_build::{
    compile_forge_file, compile_forge_with_imports, DocumentLabel, ForgeCompileOptions,
};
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

const SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="supply_set"
       sce:event-name="supply.set">
  <datamodel>
    <data id="value" sce:type="bool" sce:direction="in"/>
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

/// The `count` numbers from `first` on, built in a list the body appends to: the buffer is a
/// type the unit imports on Kotlin (the runtime's `SceListBuf`) and on Rust (the leaf
/// crate's `BoundedList`), so the unit carries an import, its digest and its code.
const LIST_ALGORITHM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm"
       name="count_from"
       version="1.0">
  <sce:signature>
    <sce:param name="first" type="uint8"/>
    <sce:param name="count" type="uint8"/>
    <sce:return type="list&lt;uint8&gt;[8]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint8&gt;[8]"/>
    <sce:var name="i" type="uint8" init="0"/>
    <sce:while cond="i &lt; count" max-iter="8">
      <sce:append target="out" expr="first + i"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

fn written(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(format!("{name}.scxml"));
    std::fs::write(&path, text).expect("the document is written");
    path
}

fn options() -> ForgeCompileOptions {
    ForgeCompileOptions {
        // A Go import names its package below a module.
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    }
}

/// The text of every file the generation of `path` for `lang` writes.
fn generated(path: &Path, lang: Language) -> String {
    let output = compile_forge_file(path, lang, &[], &options())
        .unwrap_or_else(|refusal| panic!("{} generates for {lang:?}: {refusal:?}", path.display()));
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name a lane gives the digest, and how its line ends: the constant of a Rust module,
/// a Go package, a Kotlin package and a Python module; a static member of the unit's type
/// in Swift, whose units share one module; and a macro named for the document in C and C++,
/// whose headers share one namespace of macros.
fn spelling(lang: Language, document: &str, literal: &str) -> (String, String) {
    match lang {
        Language::Rust => ("SCE_DOCUMENT_DIGEST: u64".into(), format!("= {literal};")),
        Language::Cpp | Language::C11 => (
            format!("#define {}", document_digest::c_macro(document)),
            format!("{literal}ULL"),
        ),
        Language::Go => ("SceDocumentDigest uint64".into(), format!("= {literal}")),
        Language::Kotlin => (
            "SCE_DOCUMENT_DIGEST: ULong".into(),
            format!("= {literal}uL"),
        ),
        Language::Python => ("SCE_DOCUMENT_DIGEST".into(), format!("= {literal}")),
        Language::Swift => ("sceDocumentDigest: UInt64".into(), format!("= {literal}")),
    }
}

#[test]
fn every_importable_unit_carries_its_documents_digest_on_every_lane() {
    let dir = TempDir::new().expect("a scratch directory");
    let documents = [
        ("what_am_i", written(dir.path(), "what_am_i", ENUM)),
        ("supply_set", written(dir.path(), "supply_set", SCHEMA)),
        ("is_first", written(dir.path(), "is_first", ALGORITHM)),
    ];
    for (document, path) in &documents {
        let digest = document_digest::of(path, &[]).expect("the digest is read");
        let literal = document_digest::literal(digest);
        for &lang in Language::ALL {
            let text = generated(path, lang);
            let (name, end) = spelling(lang, document, &literal);
            assert!(
                text.lines()
                    .any(|line| line.contains(&name) && line.trim_end().ends_with(&end)),
                "the {lang:?} unit of {document} does not carry its digest as `{name} ... {end}`:\n{text}"
            );
        }
    }
}

/// Kotlin and Swift compare no two constants as they compile, so a unit of either declares
/// its digest a second time by a name that carries it, which an importer that names the
/// unit by its path imports: a constant of the unit's package in Kotlin, a type of the
/// module in Swift, named for the document as well since a module's units share its names.
#[test]
fn a_kotlin_and_a_swift_unit_declare_their_digest_by_a_name_that_carries_it() {
    let dir = TempDir::new().expect("a scratch directory");
    let documents = [
        ("what_am_i", written(dir.path(), "what_am_i", ENUM)),
        ("supply_set", written(dir.path(), "supply_set", SCHEMA)),
        ("is_first", written(dir.path(), "is_first", ALGORITHM)),
    ];
    for (document, path) in &documents {
        let digest = document_digest::of(path, &[]).expect("the digest is read");
        let literal = document_digest::literal(digest);
        let kotlin = generated(path, Language::Kotlin);
        let declared = format!(
            "const val {}: ULong = {literal}uL",
            document_digest::kotlin_marker(digest)
        );
        assert!(
            kotlin.lines().any(|line| line == declared),
            "the Kotlin unit of {document} does not declare `{declared}`:\n{kotlin}"
        );
        let swift = generated(path, Language::Swift);
        let declared = format!(
            "public enum {} {{}}",
            document_digest::swift_marker(document, digest)
        );
        assert!(
            swift.lines().any(|line| line == declared),
            "the Swift unit of {document} does not declare `{declared}` at its top:\n{swift}"
        );
    }
}

/// How a lane whose list buffer is a type it imports writes the unit's top: the line that
/// imports the buffer's type, how every import line starts, and how each declaration at the
/// top of the unit starts.
fn import_spelling(lang: Language) -> (&'static str, &'static str, &'static [&'static str]) {
    match lang {
        Language::Kotlin => (
            "import com.sce.forge.runtime.SceListBuf",
            "import ",
            &["const val ", "val ", "fun "],
        ),
        // A `may-fail` algorithm names its error by path, so the list's type alone.
        Language::Rust => (
            "use sce_forge_runtime::portable::BoundedList;",
            "use ",
            &["pub const ", "pub static ", "pub fn ", "fn "],
        ),
        Language::Cpp | Language::C11 | Language::Go | Language::Python | Language::Swift => {
            panic!("{lang:?} imports no type for a list buffer")
        }
    }
}

#[test]
fn every_import_of_an_algorithm_unit_precedes_its_digest_and_its_code() {
    // Kotlin allows an import only at the beginning of a file, so an import printed after the
    // digest is a unit that does not compile; Rust keeps its `use` lines together at the top.
    let dir = TempDir::new().expect("a scratch directory");
    let path = written(dir.path(), "count_from", LIST_ALGORITHM);
    let literal =
        document_digest::literal(document_digest::of(&path, &[]).expect("the digest is read"));
    for lang in [Language::Kotlin, Language::Rust] {
        let (buffer_import, import, declarations) = import_spelling(lang);
        let output = compile_forge_file(&path, lang, &[], &options())
            .unwrap_or_else(|refusal| panic!("count_from generates for {lang:?}: {refusal:?}"));
        let texts: Vec<String> = output.files.into_iter().map(|(_, text)| text).collect();
        let all = texts.join("\n");
        assert!(
            all.lines().any(|line| line == buffer_import),
            "the {lang:?} unit does not import its list buffer as `{buffer_import}`:\n{all}"
        );
        assert!(
            all.contains(&literal),
            "the {lang:?} unit does not carry its digest {literal}:\n{all}"
        );
        for text in &texts {
            let lines: Vec<&str> = text.lines().collect();
            let Some(first_declaration) = lines
                .iter()
                .position(|line| declarations.iter().any(|d| line.starts_with(d)))
            else {
                continue;
            };
            if let Some(last_import) = lines.iter().rposition(|line| line.starts_with(import)) {
                assert!(
                    last_import < first_declaration,
                    "the {lang:?} unit imports `{}` (line {}) after its declaration `{}` \
                     (line {}):\n{text}",
                    lines[last_import],
                    last_import + 1,
                    lines[first_declaration],
                    first_declaration + 1
                );
            }
        }
    }
}

#[test]
fn a_unit_moves_its_digest_with_its_document() {
    let dir = TempDir::new().expect("a scratch directory");
    let path = written(dir.path(), "what_am_i", ENUM);
    let before = generated(&path, Language::Rust);
    written(
        dir.path(),
        "what_am_i",
        &ENUM.replace("value=\"1\"", "value=\"2\""),
    );
    let after = generated(&path, Language::Rust);
    let digest = document_digest::literal(document_digest::of(&path, &[]).expect("read"));
    assert!(after.contains(&format!("SCE_DOCUMENT_DIGEST: u64 = {digest};")));
    assert!(
        !before.contains(&digest),
        "the digest did not move with the document"
    );
}

#[test]
fn a_document_held_only_as_text_carries_no_digest() {
    // No file is named `what_am_i` where the test runs, so the label names no document the
    // generator can read, and the unit has no file for a digest to be of.
    let output = compile_forge_with_imports(
        ENUM,
        DocumentLabel::symmetric("what_am_i"),
        Language::Rust,
        Path::new("."),
        &ForgeCompileOptions::default(),
    )
    .expect("the enum generates");
    let text: String = output.files.into_iter().map(|(_, text)| text).collect();
    assert!(!text.contains("SCE_DOCUMENT_DIGEST"), "{text}");
}
