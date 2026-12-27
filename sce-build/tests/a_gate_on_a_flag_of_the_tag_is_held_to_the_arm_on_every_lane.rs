// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A variant that reads its tag off a whole field derives the flags of the
//! field with it (docs/adr/0100 §1.1, amendment of 2026-12-26): a field gated
//! on one of them is there where the arm's tag has the bit, and a value that
//! says otherwise is refused before its first byte.
//!
//! The roles took such a flag for one the value presents, so the gate derived
//! it a second time, into a carrier no value holds. A tag that leaves flags out
//! (`tag-except`) had the rule already.
//!
//! [`NOTED`] states the frames of a known arm and of the default arm with the
//! bit set and clear. Four lanes write each back as it was read and refuse it
//! with the gated field put in or left out; the rest are held to the text of
//! the check. [`BOUND`] states those of a body that says an input its parent
//! hands it from such a flag, [`PAIRED`] those of two fields one such flag
//! gates, which a value holds together, and [`MEASURED`] those of a byte string
//! and its length, which is there where the bytes are and is held to nothing of
//! its own. The C value has no member for the tag, so its decode reads the flag
//! of all four off the tag it read.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The package the Python run puts the generated modules in; the driver
/// imports from it.
const PYTHON_PACKAGE: &str = "tagged";

/// The frames of `noted`: its head, the note where bit 5 of the head is set,
/// and the body of the arm.
const NOTED: [&[u8]; 4] = [
    // The arm 0x01, whose tag has the bit clear, and 0x22, which has it set.
    &[0x01, 9],
    &[0x22, 7, 9],
    // The default arm with each.
    &[0x40, 9],
    &[0x60, 7, 9],
];

/// The frames of `bound`, whose arm 0x22 and default arm hand their body the bit
/// 5 of the head: the head and the body, two bytes where the bit is set.
const BOUND: [&[u8]; 3] = [&[0x22, 9, 8], &[0x40, 9], &[0x60, 9, 8]];

/// The frames of `paired`: its head, the note and the mark where bit 5 of the
/// head is set, and the body of the arm.
const PAIRED: [&[u8]; 4] = [&[0x01, 9], &[0x22, 7, 8, 9], &[0x40, 9], &[0x60, 7, 8, 9]];

/// The frames of `measured`: its head, the length of the note and the note
/// where bit 5 of the head is set, and the body of the arm.
const MEASURED: [&[u8]; 5] = [
    &[0x01, 9],
    &[0x22, 2, 7, 8, 9],
    // A note of no bytes is there, as its length is.
    &[0x22, 0, 9],
    &[0x40, 9],
    &[0x60, 1, 7, 9],
];

/// The flags of the head of each codec: the bit 5 is `noted`.
const HEAD: &str = r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="id" bit="0" width="5"/>
      <sce:flag name="noted" bit="5"/>
      <sce:flag name="kind" bit="6" width="2"/>
    </sce:flags>"#;

/// A codec `name` with the root attributes `root`, of `imports` and the
/// elements `body`.
fn codec(name: &str, root: &str, imports: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec"{root} sce:default-endian="big" name="{name}">
  {imports}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// The documents, each after those it imports. `noted` gates a field on a flag
/// of its tag, `paired` two and `measured` a byte string and its length, and
/// `bound` hands such a flag to the body of its arms, which says it by the field
/// it holds. Each states that its encode may
/// refuse, which the build holds it to: a codec that states it and has nothing
/// to refuse is refused itself.
fn documents() -> Vec<(&'static str, String)> {
    const MAY_FAIL: &str = r#" sce:encode-may-fail="true""#;
    const ONE: &str = r#"<sce:import src="one.scxml" kind="codec" as="one"/>"#;
    const TWO: &str = r#"<sce:import src="two.scxml" kind="codec" as="two"/>"#;
    const V: &str = r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
    vec![
        ("one", codec("one", "", "", V)),
        ("two", codec("two", "", "", V)),
        (
            "wide_body",
            codec(
                "wide_body",
                "",
                r#"<sce:flag-inputs><sce:flag-input name="wide" width="1"/></sce:flag-inputs>"#,
                r#"<sce:field id="low" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="high" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="wide"/>"#,
            ),
        ),
        (
            "noted",
            codec(
                "noted",
                MAY_FAIL,
                &format!("{ONE}\n  {TWO}"),
                &format!(
                    r#"{HEAD}
    <sce:field id="note" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="head.noted"/>
    <sce:variant tag="head">
      <sce:arm value="0x01" type="one" default="true"/>
      <sce:arm value="0x22" type="two"/>
      <sce:default type="one"/>
    </sce:variant>"#
                ),
            ),
        ),
        (
            "paired",
            codec(
                "paired",
                MAY_FAIL,
                &format!("{ONE}\n  {TWO}"),
                &format!(
                    r#"{HEAD}
    <sce:field id="note" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="head.noted"/>
    <sce:field id="mark" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="head.noted"/>
    <sce:variant tag="head">
      <sce:arm value="0x01" type="one" default="true"/>
      <sce:arm value="0x22" type="two"/>
      <sce:default type="one"/>
    </sce:variant>"#
                ),
            ),
        ),
        (
            "measured",
            codec(
                "measured",
                MAY_FAIL,
                &format!("{ONE}\n  {TWO}"),
                &format!(
                    r#"{HEAD}
    <sce:field id="note_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="head.noted"/>
    <sce:field id="note" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="note_len" sce:max-size="4" sce:present-if="head.noted"/>
    <sce:variant tag="head">
      <sce:arm value="0x01" type="one" default="true"/>
      <sce:arm value="0x22" type="two"/>
      <sce:default type="one"/>
    </sce:variant>"#
                ),
            ),
        ),
        (
            "bound",
            codec(
                "bound",
                MAY_FAIL,
                &format!(
                    r#"{ONE}
  <sce:import src="wide_body.scxml" kind="codec" as="wide_body">
    <sce:flag-bind input="wide" source="head.noted"/>
  </sce:import>"#
                ),
                &format!(
                    r#"{HEAD}
    <sce:variant tag="head">
      <sce:arm value="0x01" type="one" default="true"/>
      <sce:arm value="0x22" type="wide_body"/>
      <sce:default type="wide_body"/>
    </sce:variant>"#
                ),
            ),
        ),
    ]
}

/// Every file `language` writes for the document `name` and those it imports,
/// each once: its file name and its text.
fn generated(language: Language, name: &str) -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = documents();
    for (stem, text) in &set {
        write(dir.path(), &format!("{stem}.scxml"), text);
    }
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/sce-tagged".to_string());
    }
    let mut files: Vec<(String, String)> = Vec::new();
    let (_, own) = set
        .iter()
        .find(|(stem, _)| *stem == name)
        .expect("a document of the set");
    for (stem, text) in set
        .iter()
        .filter(|(stem, _)| *stem == name || own.contains(&format!("src=\"{stem}.scxml\"")))
    {
        let written = sce_build::compile_forge_with_imports(
            text,
            DocumentLabel::symmetric(stem),
            language,
            dir.path(),
            &options,
        )
        .unwrap_or_else(|refused| panic!("{stem} generates for {language:?}: {refused}"));
        for (path, code) in written.files {
            let file = Path::new(&path)
                .file_name()
                .and_then(|file| file.to_str())
                .expect("a generated file has a name")
                .to_string();
            if !files.iter().any(|(seen, _)| *seen == file) {
                files.push((file, code));
            }
        }
    }
    files
}

/// Write `text` as `dir`/`name`.
fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().expect("a file lies in a folder"))
        .unwrap_or_else(|e| panic!("make the folder of {name}: {e}"));
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The lines of a driver that hold its lane to `frames`: `line` of the bytes of
/// each, separated by commas.
fn held_to(frames: &[&[u8]], line: impl Fn(&str) -> String) -> String {
    frames
        .iter()
        .map(|frame| {
            let bytes: Vec<String> = frame.iter().map(|b| format!("0x{b:02x}")).collect();
            line(&bytes.join(", ")) + "\n"
        })
        .collect()
}

/// Run `command` in `dir` and fail with what it said when it fails.
fn run(mut command: Command, dir: &Path, what: &str) {
    let out = command
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The code `language` writes for the document `name` and those it imports.
fn text_of(language: Language, name: &str) -> String {
    generated(language, name)
        .into_iter()
        .map(|(_, code)| code)
        .collect()
}

/// Every lane holds each gated field a value presents to the bit of the tag the
/// encode writes: the one of `noted`, the two of `paired` that a group holds,
/// and of `measured` the bytes alone, whose length no value has. A lane may
/// print the encode more than once, as Rust does its write and its count, for
/// any body and for each arm: the statements that hold a field are counted once.
///
/// Turns red where `classify_with` of `codec_roles.rs` asks a tag that leaves
/// flags out alone whether it covers the flag of a gate, or where `derivations`
/// of `encode_plan.rs` hands a printer the flags of a whole tag beside the
/// field: the printers fold a derived flag into a member the value has not. The
/// count of `measured` does where `source_checks` of `codec_roles.rs` holds a
/// gate to a field the encode derives, and that of `paired` where
/// `positional_forms` of `c11_source.rs` leaves a gate a group is held to to the
/// template, whose check reads a head the value holds.
#[test]
fn each_lane_holds_the_field_to_the_tag_it_writes() {
    let mut wrong = String::new();
    for &language in Language::ALL {
        let test = match language {
            Language::Rust => "((_d_head & 0x20) != 0) != ",
            Language::C11 => "(((uint64_t)_d_head & 0x20ull) != 0)) != ",
            Language::Cpp => "((static_cast<std::uint64_t>(_d_head) & 0x20ull) != 0)) != ",
            Language::Go => "(((_dHead >> 5) & 1) != 0) != ",
            Language::Kotlin => "((_d_head.toUInt() shr 5) and 0x1u) != 0x0u) != ",
            Language::Python => "(((_d_head >> 5) & 1) != 0) != ",
            Language::Swift => "(((head_derived >> 5) & 1) != 0) != ",
        };
        for (name, held) in [("noted", 1), ("paired", 2), ("measured", 1)] {
            let code = text_of(language, name);
            let statements: BTreeSet<&str> = code
                .lines()
                .filter(|line| line.contains(test))
                .map(str::trim)
                .collect();
            if statements.len() != held {
                wrong += &format!(
                    "{language:?} holds {held} field(s) of `{name}` by `{test}`, and prints \
                     {statements:#?} in:\n{code}\n"
                );
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Every lane that holds the input a body says to what its parent hands it reads
/// a flag of the tag off the tag the encode writes. Go prints no such check.
///
/// Turns red with the test above, and where the `input_check` of a printer reads
/// the carrier off the source, which presents no tag: Swift's was handed a read
/// that knew the folded carriers alone.
#[test]
fn each_lane_hands_a_body_the_flag_of_the_tag_it_writes() {
    for &language in Language::ALL {
        let test = match language {
            Language::Rust => "(_d_head & 0x20) != 0",
            Language::C11 => "((((uint64_t)_d_head >> 5) & 1u) != 0)",
            Language::Cpp => "((static_cast<std::uint64_t>(_d_head) >> 5) & 1u) != 0",
            Language::Kotlin => "((_d_head.toUInt() shr 5) and 0x1u)",
            Language::Python => "((_d_head >> 5) & 1) != 0",
            Language::Swift => "((head_derived >> 5) & 1) != 0",
            Language::Go => continue,
        };
        let code = text_of(language, "bound");
        assert!(
            code.contains(test),
            "{language:?} prints no `{test}` in:\n{code}"
        );
    }
}

const RUST_DRIVER: &str = r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};
use bound::{Bound, BoundVariant};
use measured::Measured;
use noted::Noted;

/// The octet put in where none is `held`, and left out where one is.
fn otherwise(held: bool) -> Option<u8> {
    if held {
        None
    } else {
        Some(7)
    }
}

/// The frame decodes into a value whose encode writes it back, and that value
/// with its note put in or left out is refused with nothing written.
fn noted_reads_back(frame: &[u8]) {
    let mut value = Noted::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{value:?} encodes");
    assert_eq!(out, frame, "the encode writes back the frame it decoded");
    value.note = otherwise(value.note.is_some()).into();
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_err(), "{value:?} has no frame");
    assert!(out.is_empty(), "{value:?} is refused before its first byte");
}

/// The same of the field the arm's body says its input by.
fn bound_reads_back(frame: &[u8]) {
    let mut value = Bound::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{value:?} encodes");
    assert_eq!(out, frame, "the encode writes back the frame it decoded");
    match &mut value.body {
        BoundVariant::WideBody(body) | BoundVariant::Default { body, .. } => {
            body.high = otherwise(body.high.is_some()).into()
        }
        other => panic!("{frame:02x?} holds the wide body, not {other:?}"),
    }
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_err(), "{value:?} has no frame");
    assert!(out.is_empty(), "{value:?} is refused before its first byte");
}

/// The same of the byte string whose length the frame states before it: the
/// note another frame holds put in, or this one's left out.
fn measured_reads_back(frame: &[u8]) {
    let mut value = Measured::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{value:?} encodes");
    assert_eq!(out, frame, "the encode writes back the frame it decoded");
    let noted = Measured::decode(&mut SceCursor::new(&[0x22, 1, 7, 9])).expect("a note decodes");
    value.note = if value.note.is_some() {
        Default::default()
    } else {
        noted.note
    };
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_err(), "{value:?} has no frame");
    assert!(out.is_empty(), "{value:?} is refused before its first byte");
}

fn main() {
"#;

/// The Rust codecs write back each frame and refuse a value that disagrees with
/// its tag, in a gated field, in a gated byte string and in the input the body
/// of an arm says.
///
/// Turns red with the test above, and where `classify_with` leaves the input a
/// body says of a flag of the tag for a derivation of the flag.
#[test]
fn the_rust_codecs_refuse_a_value_that_disagrees_with_its_tag() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust codecs of a gated tag")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut modules: Vec<(String, String)> = generated(Language::Rust, "noted");
    modules.extend(generated(Language::Rust, "bound"));
    modules.extend(generated(Language::Rust, "measured"));
    modules.sort();
    modules.dedup();
    let mut program = String::new();
    for (file, code) in modules {
        let Some(name) = file.strip_suffix(".rs") else {
            continue;
        };
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += RUST_DRIVER;
    program += &held_to(&NOTED, |bytes| format!("    noted_reads_back(&[{bytes}]);"));
    program += &held_to(&BOUND, |bytes| format!("    bound_reads_back(&[{bytes}]);"));
    program += &held_to(&MEASURED, |bytes| {
        format!("    measured_reads_back(&[{bytes}]);")
    });
    program += "}\n";
    write(dir.path(), "main.rs", &program);
    let mut build = Command::new(rustc);
    build
        .args(["--edition", "2021", "main.rs", "-o", "driver"])
        .args(common::rust_runtime::rustc_flags(
            &dir.path().join("runtime"),
        ));
    run(build, dir.path(), "rustc");
    run(
        Command::new(dir.path().join("driver")),
        dir.path(),
        "the Rust driver",
    );
}

/// The driver of the C codec `@CODEC@`, whose decoded value the statements
/// `@UNMAKE@` make one of no frame.
const C_DRIVER: &str = r#"/* Hold what a flag of the tag decides to the tag of the arm, a frame at a time. */
#include "@CODEC@.h"
#include <stdio.h>
#include <string.h>

static int failed = 0;

static void hold(int truth, const char *what, unsigned first) {
    if (!truth) {
        printf("the frame of 0x%02x: %s\n", first, what);
        failed = 1;
    }
}

/* The frame decodes into a value whose encode writes it back, and that value
 * made to disagree with its tag is refused with nothing written. */
static void reads_back(const uint8_t *frame, size_t len) {
    @CODEC@_t value;
    uint8_t out[8];
    memset(&value, 0, sizeof value);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(frame, len);
    hold(@CODEC@_decode(&cursor, &value) == SCE_FORGE_CODEC_OK, "it decodes", frame[0]);
    sce_forge_writer_t writer = sce_forge_writer_init_buf(out, sizeof out);
    hold(@CODEC@_encode(&value, &writer) == SCE_FORGE_CODEC_OK, "it encodes", frame[0]);
    hold(writer.pos == len && memcmp(out, frame, len) == 0, "it is written back", frame[0]);
@UNMAKE@
    writer = sce_forge_writer_init_buf(out, sizeof out);
    hold(@CODEC@_encode(&value, &writer) == SCE_FORGE_CODEC_PRESENT_IF_MISMATCH,
         "it is refused where it disagrees with its tag", frame[0]);
    hold(writer.pos == 0, "the refused value writes nothing", frame[0]);
}

int main(void) {
@FRAMES@
    return failed;
}
"#;

/// Hold the C codec `name` to `frames`: each is written back as it was read,
/// and its value is refused once `unmake` has made it disagree with its tag.
fn the_c_codec_is_held_to_its_tag(name: &str, frames: &[&[u8]], unmake: &str) {
    let Some(gcc) = require_or_skip("gcc", "compile and run the C codec of a gated tag") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (file, code) in generated(Language::C11, name) {
        write(dir.path(), &file, &code);
    }
    let frames = held_to(frames, |bytes| {
        format!(
            "    {{\n        static const uint8_t frame[] = {{{bytes}}};\n        \
             reads_back(frame, sizeof frame);\n    }}"
        )
    });
    write(
        dir.path(),
        "driver.c",
        &C_DRIVER
            .replace("@CODEC@", name)
            .replace("@UNMAKE@", unmake)
            .replace("@FRAMES@", &frames),
    );
    let mut build = Command::new(gcc);
    build
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg("-I")
        .arg(repository("backends/c/forge-runtime/include"))
        .arg("-I")
        .arg(repository("backends/c/runtime/include"))
        .args(["-I.", "-o", "driver", "driver.c"]);
    run(build, dir.path(), "gcc");
    run(
        Command::new(dir.path().join("driver")),
        dir.path(),
        "the C driver",
    );
}

/// The C codec of a gated field, as the Rust one.
///
/// Turns red with the test above, and where `present_if_test_literal` reads the
/// tag the decode tests off the value.
#[test]
fn the_c_codec_refuses_a_value_that_disagrees_with_its_tag() {
    the_c_codec_is_held_to_its_tag(
        "noted",
        &NOTED,
        "    value.note = value.note.present ? sce_optional_uint8_none() : sce_optional_uint8_some(7);",
    );
}

/// The C codec of two fields one flag of the tag gates, whose value holds both
/// or neither: a value with another tag beside them has no frame.
///
/// Turns red where `decoded_test` of `c11_source/group.rs` reads the tag that
/// selects the group's arm off the value, and where `positional_forms` of
/// `c11_source.rs` leaves the codec to the template.
#[test]
fn the_c_codec_of_two_gated_fields_is_held_to_its_tag() {
    the_c_codec_is_held_to_its_tag(
        "paired",
        &PAIRED,
        "    value.body.kind = PAIRED_BODY_KIND_DEFAULT;
    value.body.default_tag = (uint8_t)(frame[0] ^ 0x20u);
    value.body.arm.default_body.v = 9;",
    );
}

/// The C codec of a gated byte string and its length, as the Rust one: the length
/// is no member of the value, and the encode holds the bytes alone to the tag.
///
/// Turns red where `present_if_decode_length_ref` reads the tag the decode tests
/// off the value.
#[test]
fn the_c_codec_of_a_gated_byte_string_is_held_to_its_tag() {
    the_c_codec_is_held_to_its_tag(
        "measured",
        &MEASURED,
        "    value.note.present = !value.note.present;",
    );
}

/// The C codec that hands the body of an arm a flag of the tag.
///
/// Turns red where `embed_flag_bind_thread_args_supplying` hands the decode of
/// the body a bit of the value's member.
#[test]
fn the_c_codec_hands_a_body_the_flag_of_the_tag_it_read() {
    the_c_codec_is_held_to_its_tag(
        "bound",
        &BOUND,
        "    wide_body_t *body = value.body.kind == BOUND_BODY_KIND_DEFAULT
                            ? &value.body.arm.default_body
                            : &value.body.arm.wide_body;
    body->high = body->high.present ? sce_optional_uint8_none() : sce_optional_uint8_some(7);",
    );
}

const CPP_DRIVER: &str = r#"// Hold a gated field to the tag of the arm, a frame at a time.
#include "noted.h"

#include <cstdint>
#include <cstdio>
#include <optional>
#include <vector>

using ::SCE::Generated::Noted::Noted;

namespace {

int failed = 0;

void hold(bool truth, const char* what, unsigned first) {
    if (!truth) {
        std::printf("the frame of 0x%02x: %s\n", first, what);
        failed = 1;
    }
}

// The frame decodes into a value whose encode writes it back, and that value
// with its note put in or left out is refused with nothing written.
void reads_back(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<Noted> read = Noted::decode(cursor);
    if (!read.has_value()) {
        hold(false, "it decodes", frame[0]);
        return;
    }
    std::vector<std::uint8_t> out;
    ::SCE::Forge::VectorSink sink(out);
    hold(!read->encode(sink).has_value(), "it encodes", frame[0]);
    hold(out == frame, "it is written back", frame[0]);
    std::optional<std::uint8_t> note;
    if (!read->note().has_value()) note = std::uint8_t{7};
    std::vector<std::uint8_t> none;
    ::SCE::Forge::VectorSink refused(none);
    hold(Noted(note, read->body()).encode(refused) ==
             std::optional<::SCE::Forge::CodecError>(::SCE::Forge::CodecError::PresentIfMismatch),
         "it is refused with its note put in or left out", frame[0]);
    hold(none.empty(), "the refused value writes nothing", frame[0]);
}

}  // namespace

int main() {
@FRAMES@
    return failed;
}
"#;

/// The C++ codec, as the Rust one.
#[test]
fn the_cpp_codec_refuses_a_value_that_disagrees_with_its_tag() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ codec of a gated tag") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (file, code) in generated(Language::Cpp, "noted") {
        write(dir.path(), &file, &code);
    }
    let frames = held_to(&NOTED, |bytes| format!("    reads_back({{{bytes}}});"));
    write(
        dir.path(),
        "driver.cpp",
        &CPP_DRIVER.replace("@FRAMES@", &frames),
    );
    let mut build = Command::new(gxx);
    build
        .args(["-std=c++17", "-Wall", "-Wextra", "-Werror"])
        .arg("-I")
        .arg(repository("backends/cpp/forge-runtime/include"))
        .args(["-I.", "-o", "driver", "driver.cpp"]);
    run(build, dir.path(), "g++");
    run(
        Command::new(dir.path().join("driver")),
        dir.path(),
        "the C++ driver",
    );
}

const PYTHON_DRIVER: &str = r#"# Hold a gated field to the tag of the arm, a frame at a time.
import sys

from sce_forge_runtime.codec import PresentIfMismatch, SceCursor

from tagged.noted import Noted

failed = False


def hold(truth, what):
    global failed
    if not truth:
        print(what)
        failed = True


def reads_back(frame):
    """The frame decodes into a value whose encode writes it back, and that value
    with its note put in or left out is refused."""
    value = Noted.decode(SceCursor(frame))
    hold(value.encode_to_bytes() == frame, f"{frame.hex()} is written back")
    value.note = 7 if value.note is None else None
    try:
        out = value.encode_to_bytes()
    except PresentIfMismatch:
        return
    hold(False, f"{frame.hex()} with the note {value.note} is written as {out.hex()}")


@FRAMES@
sys.exit(1 if failed else 0)
"#;

/// The Python codec, as the Rust one.
#[test]
fn the_python_codec_refuses_a_value_that_disagrees_with_its_tag() {
    let Some(python) = require_or_skip("python3", "run the Python codec of a gated tag") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    write(dir.path(), &format!("{PYTHON_PACKAGE}/__init__.py"), "");
    for (file, code) in generated(Language::Python, "noted") {
        write(dir.path(), &format!("{PYTHON_PACKAGE}/{file}"), &code);
    }
    let frames = held_to(&NOTED, |bytes| format!("reads_back(bytes([{bytes}]))"));
    write(
        dir.path(),
        "driver.py",
        &PYTHON_DRIVER.replace("@FRAMES@", &frames),
    );
    let mut driver = Command::new(python);
    driver
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", repository("backends/python/forge-runtime"));
    run(driver, dir.path(), "the Python driver");
}
