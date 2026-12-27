// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0174, as amended 2026-12-22, at the command line and in the compiler: a codec
//! generated into one crate is named by its path (`generate --extern`) by a codec generated
//! into another, which embeds it, writes no copy of it and round-trips a value through it with
//! one type for it; the same codec generated against a changed document does not compile
//! against the crate generated from the first, and the compiler's message names the document;
//! a lane whose codecs name an imported codec by their sibling refuses the mapping by name; a
//! Rust statechart names each unit the build maps by its path and writes no copy of it; and a
//! Rust test configuration names a codec its door crosses by its path and holds the unit there
//! to its document.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::forge::document_digest;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

use crate::common;

/// The codec of the crate `codecs`: two numbers, one byte and two bytes big-endian.
const POINT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="point_pair">
  <datamodel>
    <sce:field id="x" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="y" sce:type="uint16" sce:byte="1" sce:bit-size="16"/>
  </datamodel>
</scxml>
"#;

/// The codec of the crate `frames`: a tag, then the point, embedded.
const FRAME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="framed_point">
  <sce:import src="point_pair.scxml" kind="codec" as="point_pair"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="point" type="point_pair" sce:byte="1"/>
  </datamodel>
</scxml>
"#;

/// The mapping every run below gives: the point's unit is the module `point_pair` of the
/// crate `codecs`.
const EXTERN: &str = "point_pair=::codecs::point_pair";

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The point and the frame over it, written into `dir`.
fn documents(dir: &Path) -> (PathBuf, PathBuf) {
    let point = dir.join("point_pair.scxml");
    let frame = dir.join("framed_point.scxml");
    std::fs::write(&point, POINT).expect("the point is written");
    std::fs::write(&frame, FRAME).expect("the frame is written");
    (point, frame)
}

/// `sce-codegen --error-format json generate <document> --language <language> --output-dir <out>`,
/// plus `extra`.
fn generate(document: &Path, language: &str, out: &Path, extra: &[&str]) -> Output {
    Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .arg(document)
        .args(["--language", language, "--output-dir"])
        .arg(out)
        .args(extra)
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen")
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

/// The Rust modules a run wrote into `out`, by name, in order: every unit, and no file that
/// declares modules of its own.
fn modules(out: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(out)
        .unwrap_or_else(|e| panic!("{} is written: {e}", out.display()))
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".rs").map(str::to_string)
        })
        .filter(|name| name != "lib" && name != "mod")
        .collect();
    names.sort();
    names
}

/// A library crate `name` of every module generated into `generated`, compiled by `rustc`
/// into `root` against the runtime crates a generated unit names (`runtime`,
/// [`common::rust_runtime::rustc_flags`]) and the crates `deps`, each by the name its
/// modules use.
fn compile_crate(
    rustc: &Path,
    root: &Path,
    name: &str,
    generated: &Path,
    runtime: &[String],
    deps: &[(&str, &Path)],
) -> (Output, PathBuf) {
    let src = root.join(format!("{name}_src"));
    std::fs::create_dir_all(&src).expect("the crate's directory is made");
    let modules = modules(generated);
    let lib: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
    std::fs::write(src.join("lib.rs"), lib).expect("lib.rs is written");
    for module in &modules {
        let file = format!("{module}.rs");
        std::fs::copy(generated.join(&file), src.join(&file))
            .unwrap_or_else(|e| panic!("{file} is copied: {e}"));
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

/// The program that decodes a frame by the frame's codec, holds the point it embeds as the
/// type of the crate `codecs`, and encodes the frame again: it exits 0 only where the bytes
/// it writes are the bytes it read and the point holds the numbers the bytes say.
const ROUND_TRIP: &str = r#"
use sce_forge_runtime::codec::SceCursor;

fn main() {
    let bytes = [7u8, 3, 1, 2];
    let Ok(frame) = frames::framed_point::FramedPoint::decode(&mut SceCursor::new(&bytes)) else {
        std::process::exit(2);
    };
    let point: codecs::point_pair::PointPair = frame.point.clone();
    if frame.tag != 7 || point.x != 3 || point.y != 0x0102 {
        std::process::exit(3);
    }
    if frame.encode_to_vec() != bytes {
        std::process::exit(4);
    }
}
"#;

#[test]
fn a_codec_that_embeds_a_codec_of_another_crate_round_trips_with_one_type_for_it() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (point, frame) = documents(tmp.path());
    let point_out = tmp.path().join("point_out");
    let frame_out = tmp.path().join("frame_out");
    succeeded(
        &generate(&point, "rust", &point_out, &[]),
        "the point's generation",
    );
    succeeded(
        &generate(
            &frame,
            "rust",
            &frame_out,
            &["--with-imports", "--extern", EXTERN],
        ),
        "the frame's generation over the extern point",
    );
    assert!(
        !frame_out.join("point_pair.rs").exists(),
        "the frame's run wrote a copy of the point's unit"
    );
    let unit = std::fs::read_to_string(frame_out.join("framed_point.rs"))
        .expect("the frame's unit is written");
    let digest = document_digest::literal(
        document_digest::of(&point, &[]).expect("the point's digest is read"),
    );
    assert!(unit.contains("::codecs::point_pair::"), "{unit}");
    assert!(
        !unit.contains("super::point_pair::"),
        "the frame names the sibling of the point:\n{unit}"
    );
    assert!(
        unit.contains(&format!(
            "::codecs::point_pair::SCE_DOCUMENT_DIGEST == {digest}"
        )),
        "the frame does not hold the point's unit to its digest {digest}:\n{unit}"
    );
    let point_unit = std::fs::read_to_string(point_out.join("point_pair.rs"))
        .expect("the point's unit is written");
    assert!(
        point_unit.contains(&format!("pub const SCE_DOCUMENT_DIGEST: u64 = {digest};")),
        "the point's unit does not carry its digest {digest}:\n{point_unit}"
    );

    let Some(rustc) =
        sce_build::toolchain::require_or_skip("rustc", "compile two crates of generated codecs")
    else {
        return;
    };
    let runtime = common::rust_runtime::rustc_flags(tmp.path());
    let (built, codecs) = compile_crate(&rustc, tmp.path(), "codecs", &point_out, &runtime, &[]);
    assert!(
        built.status.success(),
        "the point's crate does not compile:\n{}",
        said(&built)
    );
    let (built, frames) = compile_crate(
        &rustc,
        tmp.path(),
        "frames",
        &frame_out,
        &runtime,
        &[("codecs", &codecs)],
    );
    assert!(
        built.status.success(),
        "the frame does not compile against the crate that holds the point:\n{}",
        said(&built)
    );
    let main = tmp.path().join("round_trip.rs");
    std::fs::write(&main, ROUND_TRIP).expect("the program is written");
    let program = tmp.path().join("round_trip");
    let built = Command::new(&rustc)
        .args(["--edition", "2021", "--crate-type", "bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&runtime)
        .arg("-L")
        .arg(format!("dependency={}", tmp.path().display()))
        .arg("--extern")
        .arg(format!("codecs={}", codecs.display()))
        .arg("--extern")
        .arg(format!("frames={}", frames.display()))
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the round trip does not compile:\n{}",
        said(&built)
    );
    let ran = Command::new(&program)
        .output()
        .expect("the round trip runs");
    assert!(
        ran.status.success(),
        "the round trip exits {:?}: {}",
        ran.status.code(),
        said(&ran)
    );
}

#[test]
fn a_codec_generated_against_a_changed_codec_does_not_compile_against_the_old_crate() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (point, frame) = documents(tmp.path());
    let point_out = tmp.path().join("point_out");
    let frame_out = tmp.path().join("frame_out");
    let Some(rustc) =
        sce_build::toolchain::require_or_skip("rustc", "compile two crates of generated codecs")
    else {
        return;
    };
    let runtime = common::rust_runtime::rustc_flags(tmp.path());
    succeeded(
        &generate(&point, "rust", &point_out, &[]),
        "the point's generation",
    );
    let (built, codecs) = compile_crate(&rustc, tmp.path(), "codecs", &point_out, &runtime, &[]);
    assert!(
        built.status.success(),
        "the point's crate does not compile:\n{}",
        said(&built)
    );

    // The point's document moves after its crate was generated; the frame is generated
    // against the moved one, and the crate is not generated again.
    let moved = POINT.replace(
        r#"sce:default-endian="big""#,
        r#"sce:default-endian="little""#,
    );
    assert_ne!(moved, POINT, "the point's document did not move");
    std::fs::write(&point, moved).expect("the point is rewritten");
    succeeded(
        &generate(
            &frame,
            "rust",
            &frame_out,
            &["--with-imports", "--extern", EXTERN],
        ),
        "the frame's generation over the moved point",
    );
    let (built, _) = compile_crate(
        &rustc,
        tmp.path(),
        "frames",
        &frame_out,
        &runtime,
        &[("codecs", &codecs)],
    );
    assert!(
        !built.status.success(),
        "the frame compiled against a crate generated from another revision of its point"
    );
    let message = said(&built);
    let digest = document_digest::literal(
        document_digest::of(&point, &[]).expect("the moved point's digest is read"),
    );
    assert!(
        message.contains("::codecs::point_pair is not the unit of point_pair")
            && message.contains("generate both from one revision of point_pair")
            && message.contains(&digest),
        "the compiler's refusal does not name the document and its digest {digest}:\n{message}"
    );
}

/// The lanes whose codecs name an imported codec by the sibling they generate beside it
/// refuse the mapping of a codec by name, naming the lane (docs/adr/0174, as amended
/// 2026-12-22): a header path is one the C lanes spell, so the refusal is the lane's, not the
/// path's.
#[test]
fn a_lane_whose_codecs_name_their_sibling_refuses_the_mapping_of_a_codec_by_name() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let (_, frame) = documents(tmp.path());
    for language in ["cpp", "c11"] {
        let out = tmp.path().join(language);
        let refusal = refused_by(
            &generate(
                &frame,
                language,
                &out,
                &["--extern", "point_pair=codecs/point_pair.h"],
            ),
            "generate/unsupported-feature",
        );
        let message = refusal["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("the codec 'point_pair'")
                && message.contains(&format!("not yet on the {language} lane")),
            "the {language} refusal does not name the codec and its lane: {refusal}"
        );
        assert!(
            !out.join("framed_point.h").exists(),
            "a refused run wrote its unit"
        );
    }
}

/// The machine of [`a_rust_statechart_names_each_unit_named_by_its_path_and_writes_no_copy`]:
/// a record of an event schema and a value of an enum cross to the algorithms it calls.
const MACHINE: &str = "static_state_algorithm_enum";

/// Every document the machine reaches, copied beside it.
const MACHINE_DOCUMENTS: [&str; 7] = [
    MACHINE,
    "schema_item",
    "schema_item_move",
    "enum_item_status",
    "algorithm_item_status_set",
    "algorithm_item_status_count",
    "algorithm_item_status_of",
];

/// The documents the machine's build names by their module.
const MACHINE_NAMED: [(&str, &str); 2] = [
    ("schema_item", "::units::schema_item"),
    ("enum_item_status", "::units::enum_item_status"),
];

/// A Rust statechart takes the mapping as a C++ one does, through the one resolution of
/// the units it reaches (docs/adr/0174, as amended 2026-12-22): `--with-imports` writes no copy
/// of a unit named, the machine names each by its path, and holds each to the digest of the
/// document it read.
#[test]
fn a_rust_statechart_names_each_unit_named_by_its_path_and_writes_no_copy() {
    let tmp = tempfile::tempdir().expect("a scratch directory");
    let docs = tmp.path().join("docs");
    std::fs::create_dir_all(&docs).expect("the documents' directory is made");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    for document in MACHINE_DOCUMENTS {
        let file = format!("{document}.scxml");
        std::fs::copy(fixtures.join(&file), docs.join(&file))
            .unwrap_or_else(|e| panic!("copy {file}: {e}"));
    }
    let mapping: Vec<String> = MACHINE_NAMED
        .iter()
        .map(|(document, path)| format!("{document}={path}"))
        .collect();
    let mut extra = vec!["--with-imports"];
    for named in &mapping {
        extra.extend(["--extern", named.as_str()]);
    }
    let out = tmp.path().join("out");
    succeeded(
        &generate(&docs.join(format!("{MACHINE}.scxml")), "rust", &out, &extra),
        "the machine's generation with its units named",
    );
    let written = modules(&out);
    for (document, _) in MACHINE_NAMED {
        assert!(
            !written.contains(&document.to_string()),
            "the run wrote a copy of {document}, whose unit the build names: {written:?}"
        );
    }
    // The control: a unit the build does not name is written as before.
    assert!(
        written.contains(&"schema_item_move".to_string()),
        "the run wrote no unit of a document it does not name: {written:?}"
    );
    let machine = std::fs::read_to_string(out.join(format!("{MACHINE}_sm.rs")))
        .expect("the machine's module is written");
    for (document, path) in MACHINE_NAMED {
        assert!(
            !machine.contains(&format!("super::{document}::")),
            "the machine names the sibling of {document}:\n{machine}"
        );
        let digest = document_digest::literal(
            document_digest::of(&docs.join(format!("{document}.scxml")), &[])
                .expect("the document is read"),
        );
        assert!(
            machine.contains(&format!("{path}::SCE_DOCUMENT_DIGEST == {digest}")),
            "the machine does not hold {path} to the digest {digest} of {document}:\n{machine}"
        );
    }
    assert!(
        machine.contains("::units::schema_item"),
        "the machine does not name the record's unit by its path:\n{machine}"
    );
}

/// The codec-message fixtures of the test profile (docs/adr/0102, section 1.1).
fn codec_message() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/codec_message")
}

/// A build that names the unit of the frame the port type carries by its path.
fn naming_the_frame() -> ForgeCompileOptions {
    ForgeCompileOptions {
        externs: [(
            "codec_message_frame".to_string(),
            "::codecs::codec_message_frame".to_string(),
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    }
}

/// A Rust port type and configuration take the mapping of a codec they reach (docs/adr/0174,
/// as amended 2026-12-22): the configuration's door names the frame by its path, never by
/// its sibling, and the unit holds the frame's unit to the digest of the document it read;
/// the record view of the frame is the configuration's own and is still named beside it.
#[test]
fn a_rust_test_configuration_names_a_codec_of_another_crate_by_its_path() {
    let options = naming_the_frame();
    sce_build::compile_forge_file(
        &codec_message().join("codec_message_port.scxml"),
        Language::Rust,
        &[],
        &options,
    )
    .unwrap_or_else(|err| panic!("the port type takes the mapping on Rust: {err:?}"));
    let configuration = sce_build::compile_forge_file(
        &codec_message().join("codec_message_configuration.scxml"),
        Language::Rust,
        &[],
        &options,
    )
    .unwrap_or_else(|err| panic!("the configuration takes the mapping on Rust: {err:?}"));
    let text: String = configuration
        .files
        .iter()
        .map(|(_, content)| content.as_str())
        .collect();
    let digest = document_digest::literal(
        document_digest::of(&codec_message().join("codec_message_frame.scxml"), &[])
            .expect("the frame's digest is read"),
    );
    assert!(
        text.contains("::codecs::codec_message_frame::CodecMessageFrame"),
        "the door does not name the frame by its path:\n{text}"
    );
    assert!(
        !text.contains("super::codec_message_frame::"),
        "the door names the sibling of the frame:\n{text}"
    );
    assert!(
        text.contains(&format!(
            "::codecs::codec_message_frame::SCE_DOCUMENT_DIGEST == {digest}"
        )),
        "the configuration does not hold the frame's unit to its digest {digest}:\n{text}"
    );
    assert!(
        text.contains("super::codec_message_frame_message::"),
        "the record view of the frame is not named beside the configuration:\n{text}"
    );
    // A codec the build does not name is named by its sibling as before.
    assert!(
        text.contains("super::codec_message_ping::"),
        "the door does not name an unnamed codec by its sibling:\n{text}"
    );
}

/// A unit of the test profile on a lane whose units name what they import by the sibling
/// refuses the mapping by name, naming its lane.
#[test]
fn a_test_configuration_past_the_rust_lane_refuses_the_mapping_by_name() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        externs: [(
            "codec_message_frame".to_string(),
            "example.com/codecs/codec_message_frame".to_string(),
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    };
    let err = sce_build::compile_forge_file(
        &codec_message().join("codec_message_configuration.scxml"),
        Language::Go,
        &[],
        &options,
    )
    .expect_err("a Go configuration refuses the mapping");
    let text = format!("{:?}", err.error);
    assert!(
        text.contains("not yet on the go lane"),
        "the refusal does not name its lane: {text}"
    );
}
