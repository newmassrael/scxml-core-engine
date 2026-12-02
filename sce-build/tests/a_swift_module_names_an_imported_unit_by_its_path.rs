// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 and D2, on the Swift lane: a unit generated with an imported document
//! named by its module (`ForgeCompileOptions::externs`, `generate --extern`) imports that
//! module, where the document's own unit is compiled, and writes no sibling of it; and holds
//! the unit there to the document it read as it compiles. Swift compares no two constants as
//! it compiles, so the importer imports the enum the imported unit declares its digest by
//! (`import enum <Module>.SceDocumentDigest_<Document>_<digits>`), which a unit of another
//! revision of the document does not declare. A unit of the module type-checks under
//! `swiftc -warnings-as-errors` against the module of the enum's unit; the same importer
//! generated against a changed document does not, and the compiler names the declaration it
//! looked for.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// The module the build names as where the enum's unit lives.
const MODULE: &str = "Kinds";

/// What a generated algorithm names of the forge runtime where it names any: a stand-in
/// module is enough to type-check against, as the runtime's own tests hold the real one.
const RUNTIME_STAND_IN: &str = "public enum AlgorithmError: Error {\n    case overflow\n}\n";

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
    options(&[("what_am_i", MODULE)])
}

/// The one Swift file the generation of `path` writes.
fn unit(path: &Path, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_file(path, Language::Swift, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    let mut swift: Vec<String> = output
        .files
        .into_iter()
        .filter(|(name, _)| name.ends_with(".swift"))
        .map(|(_, text)| text)
        .collect();
    assert_eq!(swift.len(), 1, "{}: one Swift unit", path.display());
    swift.remove(0)
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

/// The module `name` of the one source `source`, emitted into `modules`.
fn emit_module(swiftc: &Path, modules: &Path, name: &str, source: &Path) {
    let built = Command::new(swiftc)
        .args(["-emit-module", "-module-name", name, "-parse-as-library"])
        .arg("-emit-module-path")
        .arg(modules.join(format!("{name}.swiftmodule")))
        .arg(source)
        .output()
        .expect("swiftc runs");
    assert!(
        built.status.success(),
        "the module {name} does not build:\n{}",
        said(&built)
    );
}

/// The unit at `source`, a file of a module of its own, type-checked against the modules in
/// `modules` with every warning an error.
fn type_checked(swiftc: &Path, modules: &Path, source: &Path) -> Output {
    Command::new(swiftc)
        .args([
            "-typecheck",
            "-warnings-as-errors",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-module-name",
            "Program",
            "-I",
        ])
        .arg(modules)
        .arg(source)
        .output()
        .expect("swiftc runs")
}

fn written(path: PathBuf, text: &str) -> PathBuf {
    std::fs::write(&path, text).expect("the file is written");
    path
}

#[test]
fn a_swift_unit_imports_the_module_the_build_names_and_holds_it_to_its_document() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let enum_path = written(tmp.path().join("what_am_i.scxml"), ENUM);
    let algorithm_path = written(tmp.path().join("is_first.scxml"), ALGORITHM);

    let digest = document_digest::of(&enum_path, &[]).expect("read");
    let marker = document_digest::swift_marker("what_am_i", digest);
    let kinds = unit(&enum_path, &options(&[]));
    assert!(
        kinds.contains(&format!("public enum {marker} {{}}")),
        "the enum does not declare its digest by {marker}:\n{kinds}"
    );
    let algorithm = unit(&algorithm_path, &naming_the_enum());
    assert!(
        algorithm.contains(&format!("\nimport {MODULE}\n")),
        "the importer does not import the module the build names:\n{algorithm}"
    );
    assert!(
        algorithm.contains(&format!("\nimport enum {MODULE}.{marker}\n")),
        "the importer does not import the enum's digest by its name {marker}:\n{algorithm}"
    );

    // Without the mapping the enum is a file of the importer's own module: nothing is
    // imported, and nothing is checked.
    let sibling = unit(&algorithm_path, &options(&[]));
    assert!(!sibling.contains(&format!("import {MODULE}")), "{sibling}");
    assert!(!sibling.contains("import enum"), "{sibling}");

    let Some(swiftc) =
        sce_build::toolchain::require_any_or_skip(&["swiftc"], "type-check two generated modules")
    else {
        return;
    };
    let modules = tmp.path().join("modules");
    std::fs::create_dir(&modules).expect("a module directory");
    emit_module(
        &swiftc,
        &modules,
        "SceForgeRuntime",
        &written(tmp.path().join("SceForgeRuntime.swift"), RUNTIME_STAND_IN),
    );
    emit_module(
        &swiftc,
        &modules,
        MODULE,
        &written(tmp.path().join("WhatAmI.swift"), &kinds),
    );
    let importer = written(tmp.path().join("IsFirst.swift"), &algorithm);
    let checked = type_checked(&swiftc, &modules, &importer);
    assert!(
        checked.status.success(),
        "the importer of the enum's module does not type-check:\n{}",
        said(&checked)
    );

    // The enum's document moves and the algorithm alone is generated again: the module is
    // still the one of the old document.
    written(
        enum_path.clone(),
        &ENUM.replace("value=\"1\"", "value=\"2\""),
    );
    let moved = document_digest::swift_marker(
        "what_am_i",
        document_digest::of(&enum_path, &[]).expect("read"),
    );
    assert_ne!(
        moved, marker,
        "the document's change does not move its digest"
    );
    written(importer.clone(), &unit(&algorithm_path, &naming_the_enum()));
    let refused = type_checked(&swiftc, &modules, &importer);
    let message = said(&refused);
    assert!(
        !refused.status.success(),
        "the importer type-checked against a module generated from another revision of its enum"
    );
    assert!(
        message.contains(&moved),
        "the compiler's refusal does not name the declaration the importer looked for, \
         {moved}:\n{message}"
    );
}

#[test]
fn a_swift_module_path_of_two_names_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    written(tmp.path().join("what_am_i.scxml"), ENUM);
    let algorithm_path = written(tmp.path().join("is_first.scxml"), ALGORITHM);
    let refused = compile_forge_file(
        &algorithm_path,
        Language::Swift,
        &[],
        &options(&[("what_am_i", "Kinds.WhatAmI")]),
    )
    .err()
    .expect("a module path of two names is refused");
    let language = match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::ExternPathMalformed { language, .. } => language,
            other => panic!("the refusal is not a malformed path's: {other:?}"),
        },
        other => panic!("the refusal is not a generation's: {other:?}"),
    };
    assert_eq!(language, "swift");
}
