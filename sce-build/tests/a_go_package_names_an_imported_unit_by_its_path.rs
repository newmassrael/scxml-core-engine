// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 and D2, on the Go lane: a package generated with an imported document
//! named by its import path (`ForgeCompileOptions::externs`, `generate --extern`) imports
//! that path in place of the sibling below `go_module_prefix`, and holds the package there
//! to the document it read: after its import block, a blank function indexes a one-element
//! array by the exclusive or of the package's `SceDocumentDigest` and the digest it was
//! generated against, which the compiler refuses unless the two are one. A module of the two
//! packages builds; the same importer generated against a changed document does not, and the
//! compiler's message names the constant at the path.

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

/// The module the two packages are built in.
const MODULE: &str = "example.com/generated";

/// Where the build names the enum's package: below the module, but not at the sibling
/// `<module>/what_am_i` the importer would name without the mapping.
const PACKAGE: &str = "example.com/generated/kinds/what_am_i";

fn go_runtime() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/go/forge-runtime")
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a file lies in a directory"))
        .expect("the directory is made");
    std::fs::write(path, text).expect("the file is written");
}

fn options(externs: &[(&str, &str)]) -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: Some(MODULE.to_string()),
        externs: externs
            .iter()
            .map(|(document, path)| (document.to_string(), path.to_string()))
            .collect::<BTreeMap<_, _>>(),
        ..ForgeCompileOptions::default()
    }
}

/// The one Go file the generation of `path` writes.
fn unit(path: &Path, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_file(path, Language::Go, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    let (_, text) = output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with(".go"))
        .expect("the generation writes a Go file");
    text
}

fn naming_the_enum() -> ForgeCompileOptions {
    options(&[("what_am_i", PACKAGE)])
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

fn build(go: &Path, module: &Path) -> Output {
    Command::new(go)
        .args(["build", "./..."])
        .current_dir(module)
        .output()
        .expect("go runs")
}

#[test]
fn a_go_package_imports_the_enum_the_build_names_and_holds_it_to_its_document() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let enum_path = tmp.path().join("what_am_i.scxml");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&enum_path, ENUM);
    write(&algorithm_path, ALGORITHM);

    let algorithm = unit(&algorithm_path, &naming_the_enum());
    let digest = document_digest::literal(document_digest::of(&enum_path, &[]).expect("read"));
    assert!(
        algorithm.contains(&format!("\tsce_what_am_i \"{PACKAGE}\"\n")),
        "the importer does not import the package the build names:\n{algorithm}"
    );
    assert!(
        !algorithm.contains(&format!("\"{MODULE}/what_am_i\"")),
        "the importer still imports the sibling:\n{algorithm}"
    );
    assert!(
        algorithm.contains(&format!(
            "func _() {{\n\tvar x [1]struct{{}}\n\t_ = x[sce_what_am_i.SceDocumentDigest^{digest}]\n}}"
        )),
        "the importer does not hold the package to the enum's digest {digest}:\n{algorithm}"
    );
    let block_ends = algorithm
        .find("\n)\n")
        .expect("the importer has an import block");
    let check = algorithm.find("func _()").expect("held above");
    assert!(
        block_ends < check,
        "the check stands inside the import block:\n{algorithm}"
    );

    // Without the mapping the import is the sibling it was, and nothing is checked.
    let sibling = unit(&algorithm_path, &options(&[]));
    assert!(
        sibling.contains(&format!("\tsce_what_am_i \"{MODULE}/what_am_i\"\n")),
        "{sibling}"
    );
    assert!(!sibling.contains("func _()"), "{sibling}");

    let Some(go) = sce_build::toolchain::require_or_skip("go", "build two generated packages")
    else {
        return;
    };
    let module = tmp.path().join("module");
    write(
        &module.join("go.mod"),
        &format!(
            "module {MODULE}\n\ngo 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            go_runtime()
                .canonicalize()
                .expect("the Go forge runtime")
                .display()
        ),
    );
    write(
        &module.join("kinds/what_am_i/what_am_i.go"),
        &unit(&enum_path, &options(&[])),
    );
    write(&module.join("is_first/is_first.go"), &algorithm);
    let built = build(&go, &module);
    assert!(
        built.status.success(),
        "the module of the two packages does not build:\n{}",
        said(&built)
    );

    // The enum's document moves and the algorithm alone is generated again: the package
    // at the path is still the one of the old document.
    write(&enum_path, &ENUM.replace("value=\"1\"", "value=\"2\""));
    let moved = unit(&algorithm_path, &naming_the_enum());
    write(&module.join("is_first/is_first.go"), &moved);
    let refused = build(&go, &module);
    let message = said(&refused);
    assert!(
        !refused.status.success(),
        "the importer built against a package generated from another revision of its enum"
    );
    // The compiler names the line it refuses; how it spells the folded index differs
    // between Go releases, so the line of the check is what is held.
    let check_line = moved[..moved.find("\t_ = x[").expect("the check")]
        .matches('\n')
        .count()
        + 1;
    assert!(
        message.contains(&format!("is_first/is_first.go:{check_line}:")),
        "the compiler's refusal does not point at the check on line {check_line}:\n{message}"
    );
}

#[test]
fn a_go_import_path_with_an_empty_element_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&tmp.path().join("what_am_i.scxml"), ENUM);
    write(&algorithm_path, ALGORITHM);
    let refused = compile_forge_file(
        &algorithm_path,
        Language::Go,
        &[],
        &options(&[("what_am_i", "example.com//what_am_i")]),
    )
    .err()
    .expect("an import path with an empty element is refused");
    let language = match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::ExternPathMalformed { language, .. } => language,
            other => panic!("the refusal is not a malformed path's: {other:?}"),
        },
        other => panic!("the refusal is not a generation's: {other:?}"),
    };
    assert_eq!(language, "go");
}
