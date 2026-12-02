// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 and D2, on the Kotlin lane: a unit generated with an imported document
//! named by its package (`ForgeCompileOptions::externs`, `generate --extern`) imports that
//! package and writes no sibling of it, and holds the unit there to the document it read as it
//! compiles. Kotlin compares no two constants as it compiles, so the importer imports the name
//! the imported unit declares its digest by (`SCE_DOCUMENT_DIGEST_<digits>`), which a unit of
//! another revision of the document does not declare. A Kotlin forge unit's package is its
//! document's whatever the build, so the mapping names that package and no other. A program of
//! the two units compiles under `kotlinc -Werror`; the same importer generated against a
//! changed document does not, and the compiler names the digest it looked for.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use sce_build::forge::document_digest;
use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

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

/// The package every Kotlin unit of the enum is generated in.
const PACKAGE: &str = "com.sce.generated.what_am_i";

fn options(externs: &[(&str, &str)]) -> ForgeCompileOptions {
    ForgeCompileOptions {
        externs: externs
            .iter()
            .map(|(document, path)| (document.to_string(), path.to_string()))
            .collect::<BTreeMap<_, _>>(),
        ..ForgeCompileOptions::default()
    }
}

fn naming_the_enum() -> ForgeCompileOptions {
    options(&[("what_am_i", PACKAGE)])
}

/// The one Kotlin file the generation of `path` writes, as `(file name, text)`.
fn unit(path: &Path, options: &ForgeCompileOptions) -> (String, String) {
    let output = compile_forge_file(path, Language::Kotlin, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    let mut kt: Vec<(String, String)> = output
        .files
        .into_iter()
        .filter(|(name, _)| name.ends_with(".kt"))
        .collect();
    assert_eq!(
        kt.len(),
        1,
        "{}: one Kotlin unit, got {kt:?}",
        path.display()
    );
    let (name, text) = kt.remove(0);
    let name = Path::new(&name)
        .file_name()
        .expect("a unit is a file")
        .to_string_lossy()
        .into_owned();
    (name, text)
}

/// `text` written as `name` into `dir`.
fn written(dir: &Path, (name, text): &(String, String)) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("the unit is written");
    path
}

/// The units at `sources` compiled with every warning an error.
fn compiled(kotlinc: &Path, classes: &Path, sources: &[PathBuf]) -> Output {
    common::kotlin::kotlinc(kotlinc)
        .arg("-Werror")
        .arg("-d")
        .arg(classes)
        .args(sources)
        .output()
        .expect("kotlinc runs")
}

#[test]
fn a_kotlin_unit_imports_the_name_its_enum_declares_its_digest_by() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let enum_path = tmp.path().join("what_am_i.scxml");
    let algorithm_path = tmp.path().join("is_first.scxml");
    std::fs::write(&enum_path, ENUM).expect("the enum is written");
    std::fs::write(&algorithm_path, ALGORITHM).expect("the algorithm is written");

    let digest = document_digest::of(&enum_path, &[]).expect("read");
    let marker = document_digest::kotlin_marker(digest);
    let kinds = unit(&enum_path, &options(&[]));
    assert!(
        kinds.1.contains(&format!("const val {marker}: ULong = ")),
        "the enum does not declare its digest by {marker}:\n{}",
        kinds.1
    );
    let algorithm = unit(&algorithm_path, &naming_the_enum());
    assert!(
        algorithm.1.contains(&format!(
            "import {PACKAGE}.*\n// {PACKAGE} is the unit of what_am_i this unit was generated \
             against only while\n"
        )),
        "the importer does not import the package the build names:\n{}",
        algorithm.1
    );
    assert!(
        algorithm
            .1
            .contains(&format!("\nimport {PACKAGE}.{marker}\n")),
        "the importer does not import the enum's digest by its name {marker}:\n{}",
        algorithm.1
    );

    // Without the mapping the import is the sibling's it was, and nothing is checked.
    let sibling = unit(&algorithm_path, &options(&[]));
    assert!(
        sibling.1.contains(&format!("import {PACKAGE}.*\n")),
        "{}",
        sibling.1
    );
    // Every unit declares its own digest by name; the sibling imports none.
    assert!(
        !sibling
            .1
            .lines()
            .any(|line| line.starts_with("import ") && line.contains("SCE_DOCUMENT_DIGEST_")),
        "{}",
        sibling.1
    );

    let Some(kotlinc) = sce_build::toolchain::require_any_or_skip(
        &["kotlinc"],
        "compile two generated Kotlin units",
    ) else {
        return;
    };
    let program = tmp.path().join("program");
    std::fs::create_dir_all(&program).expect("the program's directory is made");
    let sources = [written(&program, &kinds), written(&program, &algorithm)];
    let built = compiled(&kotlinc, &tmp.path().join("classes"), &sources);
    assert!(
        built.status.success(),
        "the importer of the enum's package does not compile:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );

    // The enum's document moves and the algorithm alone is generated again: the unit in the
    // package is still the one of the old document.
    std::fs::write(&enum_path, ENUM.replace("value=\"1\"", "value=\"2\""))
        .expect("the enum is written again");
    let moved = document_digest::kotlin_marker(document_digest::of(&enum_path, &[]).expect("read"));
    assert_ne!(
        moved, marker,
        "the document's change does not move its digest"
    );
    let sources = [
        sources[0].clone(),
        written(&program, &unit(&algorithm_path, &naming_the_enum())),
    ];
    let refused = compiled(&kotlinc, &tmp.path().join("refused"), &sources);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "the importer compiled against a unit generated from another revision of its enum"
    );
    assert!(
        said.contains(&moved),
        "the compiler's refusal does not name the digest the importer looked for, {moved}:\n{said}"
    );
}

#[test]
fn a_kotlin_package_the_document_is_not_generated_in_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let algorithm_path = tmp.path().join("is_first.scxml");
    std::fs::write(tmp.path().join("what_am_i.scxml"), ENUM).expect("the enum is written");
    std::fs::write(&algorithm_path, ALGORITHM).expect("the algorithm is written");
    let refused = compile_forge_file(
        &algorithm_path,
        Language::Kotlin,
        &[],
        &options(&[("what_am_i", "com.example.kinds.what_am_i")]),
    )
    .err()
    .expect("a package the enum is not generated in is refused");
    let (language, why) = match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::ExternPathMalformed { language, why, .. } => (language, why),
            other => panic!("the refusal is not a malformed path's: {other:?}"),
        },
        other => panic!("the refusal is not a generation's: {other:?}"),
    };
    assert_eq!(language, "kotlin");
    assert!(
        why.contains(PACKAGE),
        "the refusal does not name the package: {why}"
    );
}
