// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 and D2, on the Python lane: a module generated with an imported document
//! named by its module path (`ForgeCompileOptions::externs`, `generate --extern`) imports that
//! module in place of the sibling `from . import` names, and holds the module there to the
//! document it read as it is imported: it reads the module's `SCE_DOCUMENT_DIGEST` and raises
//! `ImportError` where it is not the digest it was generated against. Python checks nothing as
//! it compiles a module, so the import is the earliest moment the two units meet. A program of
//! the two modules imports; the same importer generated against a changed document does not,
//! and the error names the document and both digests.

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

/// Where the build names the enum's module: a package of the program's own.
const MODULE: &str = "kinds.what_am_i";

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a file lies in a directory"))
        .expect("the directory is made");
    std::fs::write(path, text).expect("the file is written");
}

fn options(externs: &[(&str, &str)]) -> ForgeCompileOptions {
    ForgeCompileOptions {
        externs: externs
            .iter()
            .map(|(document, path)| (document.to_string(), path.to_string()))
            .collect::<BTreeMap<_, _>>(),
        ..ForgeCompileOptions::default()
    }
}

/// The one Python file the generation of `path` writes.
fn unit(path: &Path, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_file(path, Language::Python, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    let (_, text) = output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with(".py"))
        .expect("the generation writes a Python file");
    text
}

fn naming_the_enum() -> ForgeCompileOptions {
    options(&[("what_am_i", MODULE)])
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

/// The Python forge runtime, which a generated module may import.
fn python_runtime() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/python/forge-runtime")
}

/// The importer imported in a fresh interpreter whose first path is `program`, with the
/// forge runtime on its path.
fn import(python: &Path, program: &Path) -> Output {
    Command::new(python)
        .args(["-B", "-c", "import is_first"])
        .current_dir(program)
        .env("PYTHONPATH", python_runtime())
        .output()
        .expect("python3 runs")
}

#[test]
fn a_python_module_imports_the_enum_the_build_names_and_holds_it_to_its_document() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let enum_path = tmp.path().join("what_am_i.scxml");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&enum_path, ENUM);
    write(&algorithm_path, ALGORITHM);

    let algorithm = unit(&algorithm_path, &naming_the_enum());
    let digest = document_digest::literal(document_digest::of(&enum_path, &[]).expect("read"));
    assert!(
        algorithm.contains("from kinds import what_am_i as sce_what_am_i\n"),
        "the importer does not import the module the build names:\n{algorithm}"
    );
    assert!(
        !algorithm.contains("from . import what_am_i"),
        "the importer still imports the sibling:\n{algorithm}"
    );
    assert!(
        algorithm.contains(&format!(
            "from {MODULE} import SCE_DOCUMENT_DIGEST as _sce_document_digest_what_am_i\n\
             if _sce_document_digest_what_am_i != {digest}:\n    raise ImportError(\n"
        )),
        "the importer does not hold the module to the enum's digest {digest}:\n{algorithm}"
    );

    // Without the mapping the import is the sibling it was, and nothing is checked.
    let sibling = unit(&algorithm_path, &options(&[]));
    assert!(
        sibling.contains("from . import what_am_i as sce_what_am_i"),
        "{sibling}"
    );
    assert!(!sibling.contains("SCE_DOCUMENT_DIGEST as"), "{sibling}");

    let Some(python) =
        sce_build::toolchain::require_or_skip("python3", "import two generated modules")
    else {
        return;
    };
    let program = tmp.path().join("program");
    write(&program.join("kinds/__init__.py"), "");
    write(
        &program.join("kinds/what_am_i.py"),
        &unit(&enum_path, &options(&[])),
    );
    write(&program.join("is_first.py"), &algorithm);
    let imported = import(&python, &program);
    assert!(
        imported.status.success(),
        "the importer of the enum's module does not import:\n{}",
        said(&imported)
    );

    // The enum's document moves and the algorithm alone is generated again: the module at
    // the path is still the one of the old document.
    write(&enum_path, &ENUM.replace("value=\"1\"", "value=\"2\""));
    let moved = document_digest::literal(document_digest::of(&enum_path, &[]).expect("read"));
    write(
        &program.join("is_first.py"),
        &unit(&algorithm_path, &naming_the_enum()),
    );
    let refused = import(&python, &program);
    let message = said(&refused);
    assert!(
        !refused.status.success(),
        "the importer imported a module generated from another revision of its enum"
    );
    assert!(
        message.contains("ImportError")
            && message.contains(&format!("its SCE_DOCUMENT_DIGEST is {digest}, not {moved}"))
            && message.contains("generate both from one revision of what_am_i"),
        "the import's refusal does not name the document and both digests:\n{message}"
    );
}

#[test]
fn a_python_module_path_with_an_empty_segment_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&tmp.path().join("what_am_i.scxml"), ENUM);
    write(&algorithm_path, ALGORITHM);
    let refused = compile_forge_file(
        &algorithm_path,
        Language::Python,
        &[],
        &options(&[("what_am_i", "kinds..what_am_i")]),
    )
    .err()
    .expect("a module path with an empty segment is refused");
    let language = match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::ExternPathMalformed { language, .. } => language,
            other => panic!("the refusal is not a malformed path's: {other:?}"),
        },
        other => panic!("the refusal is not a generation's: {other:?}"),
    };
    assert_eq!(language, "python");
}
