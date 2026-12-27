// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, at the command line and in the compiler: an enum generated into one crate
//! and an algorithm generated over it into another with `generate --extern` compile together,
//! with one type for the enum; the same algorithm generated against a changed enum document
//! does not compile against the crate generated from the first, and the compiler's message
//! names the document; a set generated `--with-imports` writes no copy of the unit named; and
//! each refusal of the mapping leaves the command by its own code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common;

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

/// The mapping every run below gives: the enum's unit is the module `what_am_i` of the crate
/// `codecs`.
const EXTERN: &str = "what_am_i=::codecs::what_am_i";

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The enum and the algorithm over it, written into `dir`.
fn documents(dir: &Path) -> (PathBuf, PathBuf) {
    let enum_path = dir.join("what_am_i.scxml");
    let algorithm_path = dir.join("is_first.scxml");
    std::fs::write(&enum_path, ENUM).expect("the enum is written");
    std::fs::write(&algorithm_path, ALGORITHM).expect("the algorithm is written");
    (enum_path, algorithm_path)
}

/// `sce-codegen --error-format json <command> <document> --language rust`, plus `extra`.
fn run(command: &str, document: &Path, extra: &[&str]) -> Output {
    Command::new(codegen())
        .args(["--error-format", "json", command])
        .arg(document)
        .args(["--language", "rust"])
        .args(extra)
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen")
}

/// `generate <document> -l rust --output-dir <out>`, plus `extra`.
fn generate(document: &Path, out: &Path, extra: &[&str]) -> Output {
    let out = out.to_string_lossy().into_owned();
    let mut args = vec!["--output-dir", out.as_str()];
    args.extend_from_slice(extra);
    run("generate", document, &args)
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

fn succeeded(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} failed (exit {:?}): {}",
        out.status.code(),
        said(out)
    );
}

/// The one NDJSON record a refused run leaves on stderr.
fn record(out: &Output) -> serde_json::Value {
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    let line = text
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no NDJSON record on stderr:\n{text}"));
    serde_json::from_str(line).unwrap_or_else(|e| panic!("record does not parse ({e}): {line}"))
}

fn refused_by(out: &Output, code: &str) -> serde_json::Value {
    assert_eq!(
        out.status.code(),
        Some(7),
        "a run refused by {code} exits as a generation's refusal: {}",
        said(out)
    );
    let refusal = record(out);
    assert_eq!(refusal["code"], code, "{refusal}");
    refusal
}

/// A library crate `name` of the modules `modules` generated into `generated`, compiled
/// by `rustc` into `root` against the runtime crates a generated unit names (`runtime`,
/// [`common::rust_runtime::rustc_flags`]) and the crates `deps`, each by the name its
/// modules use.
fn compile_crate(
    rustc: &Path,
    root: &Path,
    name: &str,
    generated: &Path,
    modules: &[&str],
    runtime: &[String],
    deps: &[(&str, &Path)],
) -> (Output, PathBuf) {
    let src = root.join(format!("{name}_src"));
    std::fs::create_dir_all(&src).expect("the crate's directory is made");
    let lib: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
    std::fs::write(src.join("lib.rs"), lib).expect("lib.rs is written");
    for module in modules {
        let file = format!("{module}.rs");
        std::fs::copy(generated.join(&file), src.join(&file))
            .unwrap_or_else(|e| panic!("{file} was generated into {}: {e}", generated.display()));
    }
    let rlib = root.join(format!("lib{name}.rlib"));
    let mut command = Command::new(rustc);
    command
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "rlib",
            "--crate-name",
            name,
        ])
        .arg(src.join("lib.rs"))
        .arg("-o")
        .arg(&rlib)
        .args(runtime)
        .arg("-L")
        .arg(format!("dependency={}", root.display()));
    for (dep, path) in deps {
        command
            .arg("--extern")
            .arg(format!("{dep}={}", path.display()));
    }
    (command.output().expect("rustc runs"), rlib)
}

#[test]
fn an_algorithm_over_an_enum_of_another_crate_compiles_with_one_type_for_it() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (enum_path, algorithm_path) = documents(tmp.path());
    let enum_out = tmp.path().join("enum_out");
    let algorithm_out = tmp.path().join("algorithm_out");
    let Some(rustc) =
        sce_build::toolchain::require_or_skip("rustc", "compile two crates of generated units")
    else {
        return;
    };
    let runtime = common::rust_runtime::rustc_flags(tmp.path());
    succeeded(
        &generate(&enum_path, &enum_out, &[]),
        "the enum's generation",
    );
    succeeded(
        &generate(&algorithm_path, &algorithm_out, &["--extern", EXTERN]),
        "the algorithm's generation over the extern enum",
    );
    assert!(
        !algorithm_out.join("what_am_i.rs").exists(),
        "the algorithm's run wrote a copy of the enum's unit"
    );
    let algorithm = std::fs::read_to_string(algorithm_out.join("is_first.rs"))
        .expect("the algorithm's unit is written");
    assert!(
        algorithm.contains("use ::codecs::what_am_i;"),
        "{algorithm}"
    );

    let (built, codecs) = compile_crate(
        &rustc,
        tmp.path(),
        "codecs",
        &enum_out,
        &["what_am_i"],
        &runtime,
        &[],
    );
    assert!(
        built.status.success(),
        "the enum's crate does not compile:\n{}",
        said(&built)
    );
    let (built, _) = compile_crate(
        &rustc,
        tmp.path(),
        "algorithms",
        &algorithm_out,
        &["is_first"],
        &runtime,
        &[("codecs", &codecs)],
    );
    assert!(
        built.status.success(),
        "the algorithm does not compile against the crate that holds the enum:\n{}",
        said(&built)
    );
}

#[test]
fn an_algorithm_generated_against_a_changed_enum_does_not_compile_against_the_old_crate() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (enum_path, algorithm_path) = documents(tmp.path());
    let enum_out = tmp.path().join("enum_out");
    let algorithm_out = tmp.path().join("algorithm_out");
    let Some(rustc) =
        sce_build::toolchain::require_or_skip("rustc", "compile two crates of generated units")
    else {
        return;
    };
    let runtime = common::rust_runtime::rustc_flags(tmp.path());
    succeeded(
        &generate(&enum_path, &enum_out, &[]),
        "the enum's generation",
    );
    let (built, codecs) = compile_crate(
        &rustc,
        tmp.path(),
        "codecs",
        &enum_out,
        &["what_am_i"],
        &runtime,
        &[],
    );
    assert!(
        built.status.success(),
        "the enum's crate does not compile:\n{}",
        said(&built)
    );

    // The document moves after its crate was generated; the algorithm is generated against
    // the moved one, and the crate is not generated again.
    std::fs::write(&enum_path, ENUM.replace("value=\"1\"", "value=\"2\""))
        .expect("the enum is rewritten");
    succeeded(
        &generate(&algorithm_path, &algorithm_out, &["--extern", EXTERN]),
        "the algorithm's generation over the moved enum",
    );
    let (built, _) = compile_crate(
        &rustc,
        tmp.path(),
        "algorithms",
        &algorithm_out,
        &["is_first"],
        &runtime,
        &[("codecs", &codecs)],
    );
    let message = said(&built);
    assert!(
        !built.status.success(),
        "the algorithm compiled against a crate generated from another revision of its enum"
    );
    let digest = sce_build::forge::document_digest::literal(
        sce_build::forge::document_digest::of(&enum_path, &[]).expect("the digest is read"),
    );
    assert!(
        message.contains("generate both from one revision of what_am_i")
            && message.contains(&digest)
            && message.contains("::codecs::what_am_i is not the unit of what_am_i"),
        "the compiler's refusal does not name the document and its digest {digest}:\n{message}"
    );
}

#[test]
fn a_set_generated_with_its_imports_writes_no_copy_of_the_unit_named() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, algorithm_path) = documents(tmp.path());
    let out = tmp.path().join("out");
    succeeded(
        &generate(
            &algorithm_path,
            &out,
            &["--with-imports", "--extern", EXTERN],
        ),
        "the set's generation",
    );
    assert!(
        out.join("is_first.rs").exists(),
        "the algorithm's unit is not written"
    );
    assert!(
        !out.join("what_am_i.rs").exists(),
        "the set wrote a copy of the unit the build names by its path"
    );

    // The same set with no mapping writes the enum beside the algorithm, so the absence
    // above is the mapping's.
    let beside = tmp.path().join("beside");
    succeeded(
        &generate(&algorithm_path, &beside, &["--with-imports"]),
        "the set",
    );
    assert!(beside.join("what_am_i.rs").exists());
}

#[test]
fn a_name_no_document_of_the_run_imports_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, algorithm_path) = documents(tmp.path());
    let out = tmp.path().join("out");
    let refusal = refused_by(
        &generate(
            &algorithm_path,
            &out,
            &["--extern", "who_am_i=::codecs::who_am_i"],
        ),
        "generate/extern-unused",
    );
    let message = refusal["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("'who_am_i'") && message.contains("what_am_i"),
        "the refusal names the mapping and what the run imports: {refusal}"
    );
    assert!(
        !out.join("is_first.rs").exists(),
        "a refused run wrote its unit"
    );
}

#[test]
fn a_path_rust_cannot_name_a_module_by_is_refused() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, algorithm_path) = documents(tmp.path());
    let out = tmp.path().join("out");
    refused_by(
        &generate(
            &algorithm_path,
            &out,
            &["--extern", "what_am_i=codecs/what_am_i.h"],
        ),
        "generate/extern-path-malformed",
    );
}

/// Every lane names a unit by a path of its own (docs/adr/0174, step 5): a Rust path given to
/// a lane that spells a package, a module or a header the Rust way is refused by that lane's
/// rule, before any document is generated. A header path is relative and holds no colon
/// rule, so the C lanes are not among them.
#[test]
fn each_lane_refuses_a_path_it_cannot_spell() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, algorithm_path) = documents(tmp.path());
    for language in ["go", "python", "kotlin", "swift"] {
        let out = tmp.path().join(language).to_string_lossy().into_owned();
        let refused = Command::new(codegen())
            .args(["--error-format", "json", "generate"])
            .arg(&algorithm_path)
            .args(["--language", language])
            .args(["--output-dir", out.as_str(), "--extern", EXTERN])
            .output()
            .expect("run sce-codegen");
        let refusal = refused_by(&refused, "generate/extern-path-malformed");
        let message = refusal["message"].as_str().unwrap_or_default();
        assert!(
            message.contains(&format!("the {language} lane")),
            "the {language} refusal does not name its lane: {refusal}"
        );
    }
}

/// A statechart takes the flag on the lanes whose lowering names an import by its path
/// (C++ and Rust, docs/adr/0174 as amended 2026-12-22) and refuses it by name on every
/// other, naming the lanes that take it and its own.
#[test]
fn a_statechart_past_the_lanes_that_take_the_flag_refuses_it_by_name() {
    let chart =
        repo_root().join("sce-build/tests/fixtures/static_datamodel/static_forge_calls.scxml");
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let out = tmp.path().join("out").to_string_lossy().into_owned();
    let refused = Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .arg(&chart)
        .args(["--language", "c11", "--output-dir", out.as_str()])
        .args(["--extern", "forge_call_status=codecs/forge_call_status.h"])
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen");
    let refusal = refused_by(&refused, "generate/unsupported-feature");
    let message = refusal["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("statechart")
            && message.contains("on the cpp and rust lanes alone")
            && message.contains("not yet on the c11 lane"),
        "{refusal}"
    );
}

#[test]
fn check_reaches_the_verdict_generate_reaches_under_the_flag() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, algorithm_path) = documents(tmp.path());
    succeeded(
        &run("check", &algorithm_path, &["--extern", EXTERN]),
        "check under a mapping generate takes",
    );
    refused_by(
        &run(
            "check",
            &algorithm_path,
            &["--extern", "who_am_i=::codecs::who_am_i"],
        ),
        "generate/extern-unused",
    );
}

/// A record whose field holds a value of the enum, and a CBOR codec whose map holds a list
/// of the record, so the codec reaches the enum only through the record.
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

#[test]
fn a_cbor_codec_over_a_record_of_the_named_enum_names_its_path_and_writes_no_copy() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    documents(tmp.path());
    std::fs::write(tmp.path().join("tagged_entry.scxml"), RECORD).expect("the record is written");
    let codec = tmp.path().join("tagged_list.scxml");
    std::fs::write(&codec, CBOR_CODEC).expect("the codec is written");
    let out = tmp.path().join("out");
    succeeded(
        &generate(&codec, &out, &["--with-imports", "--extern", EXTERN]),
        "the set of the codec, the record and the named enum",
    );
    assert!(
        !out.join("what_am_i.rs").exists(),
        "the set wrote a copy of the enum the build names by its path"
    );
    let read = |file: &str| {
        std::fs::read_to_string(out.join(file)).unwrap_or_else(|e| panic!("{file} is written: {e}"))
    };
    let codec_unit = read("tagged_list.rs");
    assert!(
        codec_unit.contains("use ::codecs::what_am_i;"),
        "{codec_unit}"
    );
    assert!(
        !codec_unit.contains("use super::what_am_i;"),
        "{codec_unit}"
    );
    let record_unit = read("tagged_entry.rs");
    assert!(
        record_unit.contains("use ::codecs::what_am_i;"),
        "{record_unit}"
    );
    assert!(
        record_unit.contains("::codecs::what_am_i::SCE_DOCUMENT_DIGEST =="),
        "the record that imports the enum does not hold it to its document:\n{record_unit}"
    );
}
