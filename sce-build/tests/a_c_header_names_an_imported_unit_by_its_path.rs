// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, D1 and D2, on the C11 and C++ lanes: a header generated with an imported
//! document named by its header (`ForgeCompileOptions::externs`, `generate --extern`) includes
//! that header in place of a sibling, keeps the types' generated names, and asserts the
//! header's `SCE_DOCUMENT_DIGEST_<NAME>` is the digest of the document it read. A program of
//! the two headers compiles; the same importer generated against a changed document does not,
//! and the compiler's message names the document.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::forge::document_digest;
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

/// The header the build names for the enum's unit, relative to an include directory.
const HEADER: &str = "codecs/what_am_i.h";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// What one lane asks of the program: its compilers, its standard, its runtime headers, its
/// driver's extension and the assertion it writes.
struct Lane {
    language: Language,
    compilers: &'static [&'static str],
    standard: &'static str,
    runtime: Vec<PathBuf>,
    driver: &'static str,
    assertion: &'static str,
}

fn c11() -> Lane {
    Lane {
        language: Language::C11,
        compilers: &["clang", "gcc", "cc"],
        standard: "-std=c11",
        runtime: vec![
            repo_root().join("backends/c/forge-runtime/include"),
            repo_root().join("backends/c/runtime/include"),
        ],
        driver: "drive.c",
        assertion: "_Static_assert",
    }
}

fn cpp() -> Lane {
    Lane {
        language: Language::Cpp,
        compilers: &["clang++", "g++"],
        standard: "-std=c++17",
        runtime: vec![repo_root().join("backends/cpp/forge-runtime/include")],
        driver: "drive.cpp",
        assertion: "static_assert",
    }
}

/// The text of the one header the generation of `path` for `lane` writes.
fn header(path: &Path, lane: &Lane, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_file(path, lane.language, &[], options)
        .unwrap_or_else(|refusal| panic!("{} generates: {refusal:?}", path.display()));
    let (_, text) = output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with(".h"))
        .expect("the generation writes a header");
    text
}

fn naming_the_enum() -> ForgeCompileOptions {
    ForgeCompileOptions {
        externs: BTreeMap::from([("what_am_i".to_string(), HEADER.to_string())]),
        ..ForgeCompileOptions::default()
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a file lies in a directory"))
        .expect("the directory is made");
    std::fs::write(path, text).expect("the file is written");
}

/// A program that includes the algorithm's header, compiled with the enum's header under
/// `include` and the algorithm's under `importer`.
fn compile(compiler: &Path, lane: &Lane, include: &Path, importer: &Path) -> Output {
    let driver = importer.join(lane.driver);
    write(
        &driver,
        "#include \"is_first.h\"\nint main(void) { return 0; }\n",
    );
    let mut command = Command::new(compiler);
    command.args([lane.standard, "-c", "-Wall", "-Wextra", "-Werror"]);
    for dir in &lane.runtime {
        command.arg("-I").arg(dir);
    }
    command
        .arg("-I")
        .arg(include)
        .arg("-I")
        .arg(importer)
        .arg("-o")
        .arg(importer.join("drive.o"))
        .arg(&driver)
        .output()
        .expect("the compiler runs")
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

/// The enum generated under `include/codecs`, the algorithm over it generated with the enum
/// named by its header, and the two compiled as one program; then the enum's document moved,
/// the algorithm alone generated again, and the program refused by the compiler.
fn holds(lane: Lane) {
    let Some(compiler) =
        sce_build::toolchain::require_any_or_skip(lane.compilers, "compile two generated headers")
    else {
        return;
    };
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let enum_path = tmp.path().join("what_am_i.scxml");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&enum_path, ENUM);
    write(&algorithm_path, ALGORITHM);
    let include = tmp.path().join("include");
    let importer = tmp.path().join("importer");

    write(
        &include.join(HEADER),
        &header(&enum_path, &lane, &ForgeCompileOptions::default()),
    );
    let algorithm = header(&algorithm_path, &lane, &naming_the_enum());
    let digest = document_digest::literal(document_digest::of(&enum_path, &[]).expect("read"));
    assert!(
        algorithm.contains(&format!("#include \"{HEADER}\"")),
        "the importer does not include the header the build names:\n{algorithm}"
    );
    assert!(
        algorithm.contains(&format!(
            "{}(SCE_DOCUMENT_DIGEST_WHAT_AM_I == {digest}ULL",
            lane.assertion
        )),
        "the importer does not hold the header to the enum's digest {digest}:\n{algorithm}"
    );
    assert!(
        !algorithm.contains("#include \"what_am_i.h\""),
        "{algorithm}"
    );
    write(&importer.join("is_first.h"), &algorithm);
    let built = compile(&compiler, &lane, &include, &importer);
    assert!(
        built.status.success(),
        "the program of the two headers does not compile:\n{}",
        said(&built)
    );

    write(&enum_path, &ENUM.replace("value=\"1\"", "value=\"2\""));
    write(
        &importer.join("is_first.h"),
        &header(&algorithm_path, &lane, &naming_the_enum()),
    );
    let refused = compile(&compiler, &lane, &include, &importer);
    let message = said(&refused);
    assert!(
        !refused.status.success(),
        "the importer compiled against a header generated from another revision of its enum"
    );
    assert!(
        message.contains("generate both from one revision of what_am_i"),
        "the compiler's refusal does not name the document:\n{message}"
    );
}

#[test]
fn a_c11_header_includes_the_enum_the_build_names_and_holds_it_to_its_document() {
    holds(c11());
}

#[test]
fn a_cpp_header_includes_the_enum_the_build_names_and_holds_it_to_its_document() {
    holds(cpp());
}

#[test]
fn a_header_path_that_is_not_relative_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let algorithm_path = tmp.path().join("is_first.scxml");
    write(&tmp.path().join("what_am_i.scxml"), ENUM);
    write(&algorithm_path, ALGORITHM);
    for lane in [c11(), cpp()] {
        let options = ForgeCompileOptions {
            externs: BTreeMap::from([(
                "what_am_i".to_string(),
                "/usr/include/codecs/what_am_i.h".to_string(),
            )]),
            ..ForgeCompileOptions::default()
        };
        let refused = compile_forge_file(&algorithm_path, lane.language, &[], &options)
            .err()
            .expect("an absolute header is refused");
        let text = format!("{refused:?}");
        assert!(text.contains("ExternPathMalformed"), "{text}");
    }
}
