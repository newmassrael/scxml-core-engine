// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 codec of a group the plan holds as two lists of one count
//! (docs/adr/0065 §6 R5) and of a group of a chain's memberships (§6 R6) reads
//! and writes the bytes the Rust codec writes, printed from the plan every
//! backend shares (docs/adr/0081).
//!
//! `codec_repeat_unconditional_count` holds the `links` and the `weights` of
//! one count where `options.H` holds; `codec_chain_has_marker` holds a bare
//! marker entry of its `extensions` chain as the place it stands among the
//! others, and the payload or the slices its membership selects. Each source
//! of the two codecs in `tests/forge/conformance/numerical_reference.json` is
//! a frame the Rust codec writes from that source; here the C11 tree of each
//! codec and every codec it holds is compiled with every warning an error and
//! run: each frame decodes, consumes its bytes and encodes to the same bytes.
//! The C conformance run states each source through the value's table as well
//! (`c11_source::source_case`).
//!
//! Also: with every build feature off, a variant whose arms a build crosses
//! holds each shape in an arm, and the codec that imports the variant, are
//! generated for C11 and compile in both builds.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};
use tempfile::tempdir;

/// The directory of the resources.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The options the C11 conformance run generates with: the capacities of
/// `tests/forge/conformance/deploy.yaml` (docs/adr/0077 §7), which bound the
/// zbuf of an extension entry.
fn options() -> ForgeCompileOptions {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/conformance/deploy.yaml");
    let deployment = sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ForgeCompileOptions {
        codec_capacities: deployment.codec_capacities(),
        ..ForgeCompileOptions::default()
    }
}

/// Write every C11 file of the documents `stems` of `dir` into `out`.
fn generate_into(dir: &Path, stems: &[&str], out: &Path) {
    for stem in stems {
        let path = dir.join(format!("{stem}.scxml"));
        let output = compile_forge_file(&path, Language::C11, &[], &options())
            .unwrap_or_else(|e| panic!("{stem} generates on C11: {:?}", e.error));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a generated file has a name")
                .to_string();
            std::fs::write(out.join(base), code).expect("write a generated file");
        }
    }
}

/// Compile `source` as C11 with every warning an error, with `defines`,
/// against the runtime and `dir`, and run it: what it printed.
fn compile_and_run(dir: &Path, source: &Path, defines: &[&str]) -> String {
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let binary = dir.join("driver");
    let compiled = Command::new(&cc)
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Wconversion",
            "-Wsign-conversion",
            "-Werror",
        ])
        .args(defines)
        .arg("-I")
        .arg(dir)
        .arg("-I")
        .arg(backends_c.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends_c.join("runtime/include"))
        .arg(source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C compiler runs");
    assert!(
        compiled.status.success(),
        "{} compiles against the generated C11:\n{}",
        source.display(),
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&binary).output().expect("the driver runs");
    assert!(
        run.status.success(),
        "{} runs:\n{}",
        source.display(),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout).into_owned()
}

/// The frames the Rust codec writes from each source of the codec `name`.
fn frames(name: &str) -> Vec<(String, Vec<u8>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/conformance/numerical_reference.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let all: serde_json::Value = serde_json::from_str(&text).expect("the corpus is JSON");
    all["codecs"][name]["sources"]
        .as_array()
        .unwrap_or_else(|| panic!("the corpus states sources of {name}"))
        .iter()
        .map(|source| {
            let note = source["note"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .map(|c| match c {
                    ' '..='~' if c != '"' && c != '\\' && c != '?' => c,
                    _ => '.',
                })
                .collect();
            let bytes = source["encoded"]
                .as_array()
                .expect("an encoding is an array of bytes")
                .iter()
                .map(|b| u8::try_from(b.as_u64().expect("a byte is a number")).expect("a byte"))
                .collect();
            (note, bytes)
        })
        .collect()
}

/// A driver that decodes each frame of the codec `name`, consumes its bytes
/// and encodes the value to the same bytes.
fn driver(name: &str, frames: &[(String, Vec<u8>)]) -> String {
    let upper = name.to_uppercase();
    let mut out = format!(
        "#include <stdio.h>\n#include <string.h>\n\n#include \"{name}.h\"\n\n\
         static int failures = 0;\n\n\
         static void round_trip(const char *why, const uint8_t *in, size_t len) {{\n    \
         static {name}_t value;\n    \
         static uint8_t written[{upper}_MAX_BYTES];\n    \
         size_t n = 0;\n    \
         sce_forge_cursor_t c = sce_forge_cursor_init(in, len);\n    \
         memset(&value, 0, sizeof value);\n    \
         if ({name}_decode(&c, &value) != SCE_FORGE_CODEC_OK || sce_forge_cursor_remaining(&c) != 0U) {{\n        \
         ++failures;\n        \
         fprintf(stderr, \"FAIL decode: %s\\n\", why);\n        \
         return;\n    \
         }}\n    \
         if ({name}_encode_to_buf(&value, written, sizeof written, &n) != SCE_FORGE_CODEC_OK \
         || n != len || memcmp(written, in, len) != 0) {{\n        \
         ++failures;\n        \
         fprintf(stderr, \"FAIL encode: %s\\n\", why);\n    \
         }}\n\
         }}\n\n"
    );
    for (at, (_, bytes)) in frames.iter().enumerate() {
        let each: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
        writeln!(
            out,
            "static const uint8_t frame_{at}[] = {{{}}};",
            each.join(", ")
        )
        .expect("write to a string");
    }
    out.push_str("\nint main(void) {\n");
    for (at, (note, bytes)) in frames.iter().enumerate() {
        writeln!(
            out,
            "    round_trip(\"{note}\", frame_{at}, {}U);",
            bytes.len()
        )
        .expect("write to a string");
    }
    write!(
        out,
        "    if (failures != 0) {{\n        return 1;\n    }}\n    \
         printf(\"%d frames\\n\", {});\n    return 0;\n}}\n",
        frames.len()
    )
    .expect("write to a string");
    out
}

/// Each frame the Rust codec writes of a codec of each shape decodes in C11,
/// consumes its bytes and encodes to the same bytes, the two codecs printed
/// from their plan (`codec_cbor_composed`'s test does the same for CBOR).
///
/// Turns red where `group::Group::chain_read` sets the place of the marker
/// past the first entry of its kind or keeps the marker among the others
/// (`chain_set`), where `slots_write` writes the named entry anywhere but at
/// its place or sets its `Z` from the count of the others alone, where
/// `named_entries` gives the marker another identifier or arm, or where the
/// pair of two lists of one count reads its second list from the first.
#[test]
fn each_frame_of_either_shape_is_read_and_written_as_rust_writes_it() {
    let dir = tempdir().expect("tempdir");
    for (name, stems) in [
        (
            "codec_repeat_unconditional_count",
            &["codec_repeat_elem", "codec_repeat_unconditional_count"][..],
        ),
        (
            "codec_chain_has_marker",
            &[
                "codec_zenoh_ext_unit",
                "codec_zenoh_ext_zint",
                "codec_zenoh_ext_zbuf",
                "codec_zenoh_ext_entry",
                "codec_chain_has_marker_slice",
                "codec_chain_has_marker",
            ][..],
        ),
    ] {
        generate_into(&resources(), stems, dir.path());
        let frames = frames(name);
        assert!(!frames.is_empty(), "the corpus states frames of {name}");
        let source = dir.path().join(format!("{name}_driver.c"));
        std::fs::write(&source, driver(name, &frames)).expect("write the driver");
        let printed = compile_and_run(dir.path(), &source, &[]);
        assert_eq!(printed.trim(), format!("{} frames", frames.len()), "{name}");
    }
}

/// The arm codecs, the variant that crosses them and the codec that imports
/// the variant, by file stem, each a document of the test's own directory.
const CROSSED: [(&str, &str); 4] = [
    (
        "codec_shapes_marker",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_shapes_marker">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <sce:import src="codec_chain_has_marker_slice.scxml" kind="codec" as="codec_chain_has_marker_slice"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x03"/>
      <sce:flag name="E"   bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="codec_zenoh_ext_entry" sce:byte="1"
                   max-depth="4" sce:present-if="header.E"
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"/>
    <sce:field id="payload_len" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
               sce:present-if="!extensions.has(0x12)"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="16"
               sce:present-if="!extensions.has(0x12)"/>
    <sce:field id="slice_count" sce:type="uint32" sce:byte="4" sce:bit-size="vle"
               sce:present-if="extensions.has(0x12)"/>
    <sce:repeat id="slices" type="codec_chain_has_marker_slice" sce:byte="5"
                count="slice_count" max-count="4"
                sce:present-if="extensions.has(0x12)"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "codec_shapes_links",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_shapes_links">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x04"/>
      <sce:flag name="H"   bit="5"/>
    </sce:flags>
    <sce:field id="links_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:repeat id="links" type="codec_repeat_elem" sce:byte="2"
                count="links_len" max-count="8"/>
    <sce:repeat id="weights" type="codec_repeat_elem" sce:byte="3"
                count="links_len" max-count="8"
                sce:present-if="header.H"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "codec_shapes_request",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_shapes_request">
  <sce:import src="codec_crossed_put.scxml" kind="codec" as="codec_crossed_put"/>
  <sce:import src="codec_shapes_marker.scxml" kind="codec" as="codec_shapes_marker"/>
  <sce:import src="codec_shapes_links.scxml" kind="codec" as="codec_shapes_links"/>
  <datamodel>
    <sce:variant tag="peek.mid">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="mid" bit="0" width="5"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="codec_crossed_put" default="true"/>
      <sce:arm value="0x03" type="codec_shapes_marker" feature="marker-arm" unbuilt="cross"/>
      <sce:arm value="0x04" type="codec_shapes_links" feature="links-arm" unbuilt="cross"/>
      <sce:default type="codec_crossed_put"/>
    </sce:variant>
  </datamodel>
</scxml>
"#,
    ),
    (
        "codec_shapes_frame",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_shapes_frame">
  <sce:import src="codec_shapes_request.scxml" kind="codec" as="codec_shapes_request"/>
  <datamodel>
    <sce:field id="seq" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="request" type="codec_shapes_request" sce:byte="1"/>
  </datamodel>
</scxml>
"#,
    ),
];

/// A variant whose arms a build without their features crosses (docs/adr/0072,
/// amendment of 2026-12-15), one arm holding a group of a chain's memberships
/// and one two lists of one count, is printed from its plan on C11, and so is
/// the codec that imports it: neither is refused, the printer names no form it
/// does not lower, and the import compiles with both features off and with
/// both on.
///
/// Turns red where `c11_source::positional_forms` names either group shape
/// again, which `crossed_arm_unprinted` then refuses the variant for and
/// `imported_construct_refusal` its importer.
#[test]
fn a_variant_that_crosses_an_arm_of_either_shape_and_its_importer_generate() {
    let dir = tempdir().expect("tempdir");
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/rust/forge-conformance/fixtures");
    for (from, stem) in [
        (resources(), "codec_zenoh_ext_unit"),
        (resources(), "codec_zenoh_ext_zint"),
        (resources(), "codec_zenoh_ext_zbuf"),
        (resources(), "codec_zenoh_ext_entry"),
        (resources(), "codec_chain_has_marker_slice"),
        (resources(), "codec_repeat_elem"),
        (fixtures, "codec_crossed_put"),
    ] {
        std::fs::copy(
            from.join(format!("{stem}.scxml")),
            dir.path().join(format!("{stem}.scxml")),
        )
        .unwrap_or_else(|e| panic!("copy {stem}: {e}"));
    }
    for (stem, text) in CROSSED {
        std::fs::write(dir.path().join(format!("{stem}.scxml")), text).expect("write a document");
    }
    for stem in ["codec_shapes_request", "codec_shapes_frame"] {
        let path = dir.path().join(format!("{stem}.scxml"));
        let forms = sce_build::c11_codec_unlowered_file(&path, &[], &options())
            .unwrap_or_else(|e| panic!("{stem} reads: {e:?}"))
            .expect("a codec");
        assert!(forms.is_empty(), "{stem}: every form is lowered: {forms:?}");
        let refused =
            sce_build::codec_construct_refusal_file(&path, &[], &options(), Language::C11)
                .unwrap_or_else(|e| panic!("{stem} reads: {e:?}"))
                .flatten();
        assert_eq!(refused, None, "{stem} is not refused on C11");
    }
    let out = dir.path().join("c11");
    std::fs::create_dir_all(&out).expect("make the output directory");
    generate_into(
        dir.path(),
        &[
            "codec_zenoh_ext_unit",
            "codec_zenoh_ext_zint",
            "codec_zenoh_ext_zbuf",
            "codec_zenoh_ext_entry",
            "codec_chain_has_marker_slice",
            "codec_repeat_elem",
            "codec_crossed_put",
            "codec_shapes_marker",
            "codec_shapes_links",
            "codec_shapes_request",
            "codec_shapes_frame",
        ],
        &out,
    );
    let request = std::fs::read_to_string(out.join("codec_shapes_request.h"))
        .expect("the variant generates its header");
    assert!(
        request.contains("#if SCE_FEATURE_MARKER_ARM")
            && request.contains("#if SCE_FEATURE_LINKS_ARM"),
        "the arms are under their features:\n{request}"
    );
    let source = out.join("frame_driver.c");
    std::fs::write(
        &source,
        "#include <stdio.h>\n\n#include \"codec_shapes_frame.h\"\n\n\
         int main(void) {\n    \
         printf(\"%u\\n\", (unsigned)CODEC_SHAPES_FRAME_MAX_BYTES);\n    \
         return 0;\n}\n",
    )
    .expect("write the driver");
    for defines in [
        &["-DSCE_FEATURE_MARKER_ARM=0", "-DSCE_FEATURE_LINKS_ARM=0"],
        &["-DSCE_FEATURE_MARKER_ARM=1", "-DSCE_FEATURE_LINKS_ARM=1"],
    ] {
        let printed = compile_and_run(&out, &source, defines);
        assert!(
            !printed.trim().is_empty(),
            "{defines:?}: the frame has a most"
        );
    }
}
