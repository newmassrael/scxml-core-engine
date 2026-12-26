// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The default arm of a variant whose body takes its arm from bits of the tag
//! holds one pair, its tag and its body, and every lane makes the same pairs
//! (docs/adr/0100 §1.2, amendment of 2026-12-26).
//!
//! The tag of the arm a body holds is a byte its caller hands it, and the flag
//! inside the parent's tag has fewer bits. A body is the one those bits name
//! where its whole tag is their number: a body of the tag 7 beside a two-bit
//! flag of 3 has the bits of the flag for its low ones and is another value,
//! since the frame of the pair reads back as a body of the tag 3. C11, C++ and
//! Kotlin compared the low bits alone and wrote that frame, and Go did for an
//! arm the document names, where Rust and Python refused.
//!
//! [`VECTORS`] states each pair and what every lane answers for it: the frame
//! it is written as, which reads back as it, or none. Each lane compiles its
//! codecs as a consumer does and is held to the one table. Swift does not print
//! the construct, and answers the document with a refusal by name.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The module the Go codecs are generated into, and the run test's
/// `go.mod` declares.
const GO_MODULE: &str = "example.com/sce-default-pair";

/// The package the Python run puts the generated modules in; the driver
/// imports from it.
const PYTHON_PACKAGE: &str = "pairs";

/// The body a pair of [`VECTORS`] holds, by the arm of `pair_body`. The one
/// field of each is 9.
#[derive(Clone, Copy, Debug)]
enum Held {
    /// The arm of the tag 0.
    Near,
    /// The arm of the tag 1.
    Far,
    /// The arm of the tag 5, which has a bit no two-bit flag holds.
    Past,
    /// The catch-all, and the tag it holds.
    Other(u8),
}

/// A pair and what every lane answers for it.
struct Vector {
    /// The tag of the default arm; its bits 5 and 6 are the flag.
    tag: u8,
    /// The body beside it.
    body: Held,
    /// The frame the pair is written as and read back from, or `None` where
    /// the bits of the tag do not name the body's arm: no lane makes that pair.
    frame: Option<[u8; 2]>,
}

/// The pairs, by the number the flag has in the tag.
const VECTORS: [Vector; 9] = [
    // 0 names the arm of the tag 0.
    Vector {
        tag: 0x05,
        body: Held::Near,
        frame: Some([0x05, 9]),
    },
    // 1 names the arm of the tag 1, and not the one of the tag 5, whose low
    // bits are 1.
    Vector {
        tag: 0x25,
        body: Held::Far,
        frame: Some([0x25, 9]),
    },
    Vector {
        tag: 0x25,
        body: Held::Past,
        frame: None,
    },
    // 2 names no arm, so the catch-all that holds it: not another arm, and not
    // the catch-all of a tag whose low bits are 2.
    Vector {
        tag: 0x45,
        body: Held::Other(2),
        frame: Some([0x45, 9]),
    },
    Vector {
        tag: 0x45,
        body: Held::Far,
        frame: None,
    },
    Vector {
        tag: 0x45,
        body: Held::Other(0x82),
        frame: None,
    },
    // 3, the same.
    Vector {
        tag: 0x65,
        body: Held::Other(3),
        frame: Some([0x65, 9]),
    },
    Vector {
        tag: 0x65,
        body: Held::Other(7),
        frame: None,
    },
    Vector {
        tag: 0x65,
        body: Held::Other(0xff),
        frame: None,
    },
];

/// A codec `name` of `imports` and the elements `body`.
fn codec(name: &str, imports: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  {imports}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// The documents, each after those it imports: three codecs of one byte, the
/// variant of them whose tag its caller hands it, and the codec whose default
/// arm hands it the bits 5 and 6 of its tag.
fn documents() -> Vec<(&'static str, String)> {
    let leaf = |name: &str| {
        codec(
            name,
            "",
            r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        )
    };
    vec![
        ("pair_near", leaf("pair_near")),
        ("pair_far", leaf("pair_far")),
        ("pair_past", leaf("pair_past")),
        (
            "pair_body",
            codec(
                "pair_body",
                r#"<sce:import src="pair_near.scxml" kind="codec" as="pair_near"/>
  <sce:import src="pair_far.scxml" kind="codec" as="pair_far"/>
  <sce:import src="pair_past.scxml" kind="codec" as="pair_past"/>"#,
                r#"<sce:variant>
      <sce:arm value="0x00" type="pair_near" default="true"/>
      <sce:arm value="0x01" type="pair_far"/>
      <sce:arm value="0x05" type="pair_past"/>
      <sce:default type="pair_near"/>
    </sce:variant>"#,
            ),
        ),
        (
            "pair_frame",
            codec(
                "pair_frame",
                r#"<sce:import src="pair_near.scxml" kind="codec" as="pair_near"/>
  <sce:import src="pair_body.scxml" kind="codec" as="pair_body">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#,
                r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="id" bit="0" width="5"/>
      <sce:flag name="pick" bit="5" width="2"/>
      <sce:flag name="last" bit="7"/>
    </sce:flags>
    <sce:variant tag="head">
      <sce:arm value="0x21" type="pair_near" default="true"/>
      <sce:default type="pair_body"/>
    </sce:variant>"#,
            ),
        ),
    ]
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// What `language` generates for the document `name`, or what it says of it:
/// each file's path and its text.
fn compiled(language: Language, name: &str) -> Result<Vec<(String, String)>, String> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = documents();
    for (stem, text) in &set {
        write(dir.path(), &format!("{stem}.scxml"), text);
    }
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some(GO_MODULE.to_string());
    }
    let (_, text) = set
        .iter()
        .find(|(stem, _)| *stem == name)
        .expect("a document of the set");
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        language,
        dir.path(),
        &options,
    )
    .map(|output| output.files)
    .map_err(|refused| refused.to_string())
}

/// Every file of extension `ext` that `language` writes for the set, each once,
/// as the document it is generated for, its file name and its text.
fn generated(language: Language, ext: &str) -> Vec<(&'static str, String, String)> {
    let mut files: Vec<(&'static str, String, String)> = Vec::new();
    for (name, _) in documents() {
        let written = compiled(language, name)
            .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {refused}"));
        for (path, code) in written {
            let path = Path::new(&path);
            if path.extension().and_then(|e| e.to_str()) != Some(ext) {
                continue;
            }
            let file = path
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a generated file has a name")
                .to_string();
            if !files.iter().any(|(_, seen, _)| *seen == file) {
                files.push((name, file, code));
            }
        }
    }
    files
}

/// The lines of a driver that hold its lane to [`VECTORS`]: `line` of each
/// vector's tag, its body as `body` spells it, and the bytes of its frame,
/// separated by commas and none where no lane makes the pair.
fn held_to_the_vectors(
    body: impl Fn(Held) -> String,
    line: impl Fn(&str, &str, &str) -> String,
) -> String {
    VECTORS
        .iter()
        .map(|vector| {
            let frame: Vec<String> = vector
                .frame
                .iter()
                .flatten()
                .map(|byte| format!("0x{byte:02x}"))
                .collect();
            line(
                &format!("0x{:02x}", vector.tag),
                &body(vector.body),
                &frame.join(", "),
            ) + "\n"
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

/// Write `text` as `dir`/`name`.
fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().expect("a file lies in a folder"))
        .unwrap_or_else(|e| panic!("make the folder of {name}: {e}"));
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

/// Each lane that prints the pair reads the tag of the body's arm whole: the
/// catch-all's with no mask, and the arm of the tag 5 as 5.
///
/// Turns red with the run tests below, where no toolchain of a lane is here to
/// run it: where `body_arm_tag` of `c11_source.rs`, `body_arm_switch` of
/// `cpp_source.rs` or `body_arm_bits` of `kotlin_source.rs` is handed the
/// flag's mask by the pair, or where `arm_dispatches` of `encode_plan.rs` masks
/// the tag of an arm the tag's own bits name.
#[test]
fn each_lane_reads_the_tag_of_the_bodys_arm_whole() {
    let lanes: [(Language, &[&str]); 6] = [
        (
            Language::Rust,
            &["super::pair_body::PairBodyWire::tag_of(&body) == (tag.get() >> 5) & 0x3"],
        ),
        (
            Language::C11,
            &[
                "            _said |= 0x5ull;\n",
                "            _said |= (uint64_t)_v.default_tag;\n",
            ],
        ),
        (
            Language::Cpp,
            &[
                "case 2: _named |= 0x5ull; break;\n",
                "case 3: _named |= static_cast<std::uint64_t>(std::get_if<3>(&_v)->tag); break;\n",
            ],
        ),
        (
            Language::Go,
            &["\t\t_n |= 0x5\n", "\t\t_n |= uint64(_b.Tag().Value())\n"],
        ),
        (
            Language::Kotlin,
            &[
                "PairBodyVariant.PairPast -> 0x5uL\n",
                "PairBodyVariant.Default -> _v.tag.wide\n",
            ],
        ),
        (Language::Python, &["return sce_pair_body.tag(body)\n"]),
    ];
    for (language, needles) in lanes {
        let code: String = compiled(language, "pair_frame")
            .unwrap_or_else(|refused| panic!("pair_frame generates for {language:?}: {refused}"))
            .into_iter()
            .map(|(_, code)| code)
            .collect();
        for needle in needles {
            assert!(
                code.contains(needle),
                "{language:?} prints no `{needle}` in:\n{code}"
            );
        }
    }
}

/// Swift prints no body whose arm bits of the tag choose, and says so of the
/// document: it holds no such pair, so it writes none of the frames the others
/// refuse.
///
/// Turns red where `prints_identity_dispatch` of `generator.rs` answers for
/// Swift, which then owes [`VECTORS`] a run as every other lane.
#[test]
fn swift_refuses_the_document_by_name() {
    let refused = compiled(Language::Swift, "pair_frame")
        .expect_err("Swift prints no dispatch at a default arm");
    assert!(
        refused.contains(
            "the <sce:default> arm, whose import 'pair_body' carries a <sce:variant-dispatch>"
        ),
        "{refused}"
    );
}

// ── Rust ────────────────────────────────────────────────────────────────

const RUST_DRIVER: &str = r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};
use pair_body::{PairBody, PairBodyUnknownTag, PairBodyVariant};
use pair_far::PairFar;
use pair_frame::{PairFrame, PairFrameDefaultArm, PairFrameUnknownTag, PairFrameVariant};
use pair_near::PairNear;
use pair_past::PairPast;

/// The catch-all of the body, and the tag it holds.
fn other(tag: u8) -> PairBodyVariant {
    PairBodyVariant::Default {
        tag: PairBodyUnknownTag::new(tag).expect("no arm of the body names the tag"),
        body: PairNear { v: 9 },
    }
}

fn written(value: &PairFrame) -> Vec<u8> {
    let mut out = Vec::new();
    assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{value:?} encodes");
    out
}

/// The pair of `tag` and `body` is written as `frame` and read back from it,
/// or is no value where `frame` is empty.
fn pair(tag: u8, body: PairBodyVariant, frame: &[u8]) {
    let held = PairFrameUnknownTag::new(tag).expect("no arm of the frame names the tag");
    let made = PairFrameDefaultArm::new(held, PairBody { body: body.clone() });
    assert_eq!(made.is_some(), !frame.is_empty(), "the tag {tag:#04x} beside {body:?}");
    let Some(made) = made else { return };
    let value = PairFrame { head: 0, body: PairFrameVariant::Default(made) };
    assert_eq!(written(&value), frame, "the frame of the tag {tag:#04x}");
    let read = PairFrame::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
    assert_eq!(read.body, value.body, "the pair {frame:02x?} reads back");
    assert_eq!(written(&read), frame, "the encode writes back the frame it decoded");
}

fn main() {
"#;

/// The Rust pair is each vector's answer.
///
/// Turns red where `default_pair_item` of `rust_source.rs` masks the tag of the
/// body's arm.
#[test]
fn the_rust_pair_is_each_vectors_answer() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust pair of a tag and a body")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut program = String::new();
    for (name, _, code) in generated(Language::Rust, "rs") {
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += RUST_DRIVER;
    program += &held_to_the_vectors(
        |body| match body {
            Held::Near => "PairBodyVariant::PairNear(PairNear { v: 9 })".to_string(),
            Held::Far => "PairBodyVariant::PairFar(PairFar { v: 9 })".to_string(),
            Held::Past => "PairBodyVariant::PairPast(PairPast { v: 9 })".to_string(),
            Held::Other(tag) => format!("other({tag:#04x})"),
        },
        |tag, body, frame| format!("    pair({tag}, {body}, &[{frame}]);"),
    );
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

// ── C11 ─────────────────────────────────────────────────────────────────

const C_DRIVER: &str = r#"/* Hold the pair of a tag and a body to the frame it is written as, or to none. */
#include "pair_frame.h"
#include <stdio.h>
#include <string.h>

static int fail(const char *what, unsigned tag, int line) {
    printf("line %d: the tag 0x%02x: %s\n", line, tag, what);
    return 1;
}

#define HOLD(truth) failed |= (truth) ? 0 : fail(#truth, tag, __LINE__)

static pair_body_t near_body(void) {
    pair_body_t held;
    memset(&held, 0, sizeof held);
    held.body.kind = PAIR_BODY_BODY_KIND_PAIR_NEAR;
    held.body.arm.pair_near.v = 9;
    return held;
}

static pair_body_t far_body(void) {
    pair_body_t held;
    memset(&held, 0, sizeof held);
    held.body.kind = PAIR_BODY_BODY_KIND_PAIR_FAR;
    held.body.arm.pair_far.v = 9;
    return held;
}

static pair_body_t past_body(void) {
    pair_body_t held;
    memset(&held, 0, sizeof held);
    held.body.kind = PAIR_BODY_BODY_KIND_PAIR_PAST;
    held.body.arm.pair_past.v = 9;
    return held;
}

/* The catch-all of the body, and the tag it holds. */
static pair_body_t other_body(uint8_t tag) {
    pair_body_t held;
    memset(&held, 0, sizeof held);
    held.body.kind = PAIR_BODY_BODY_KIND_DEFAULT;
    held.body.default_tag = tag;
    held.body.arm.default_body.v = 9;
    return held;
}

/* The pair of `tag` and `body` is written as the `len` bytes of `frame` and read
 * back from them, or is no value where there are none: neither a source of one
 * nor a value that holds it, of which not a byte is written. */
static int pair(uint8_t tag, pair_body_t body, const uint8_t *frame, size_t len) {
    int failed = 0;
    const sce_forge_codec_status_t answer =
        len == 0 ? SCE_FORGE_CODEC_INCONSISTENT_SOURCE : SCE_FORGE_CODEC_OK;

    pair_frame_body_ref_t made;
    pair_body_source_ref_t source;
    source.table = pair_body_value_source();
    source.ctx = &body;
    HOLD(pair_frame_default_arm_make(&made, tag, source) == answer);

    pair_frame_t value;
    memset(&value, 0, sizeof value);
    value.body.kind = PAIR_FRAME_BODY_KIND_DEFAULT;
    value.body.default_tag = tag;
    value.body.arm.default_body = body;
    uint8_t buf[8];
    sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf);
    HOLD(pair_frame_encode(&value, &writer) == answer);
    HOLD(writer.pos == len);
    if (failed || len == 0) {
        return failed;
    }
    HOLD(memcmp(buf, frame, len) == 0);

    sce_forge_cursor_t cursor = sce_forge_cursor_init(frame, len);
    pair_frame_t read;
    memset(&read, 0, sizeof read);
    HOLD(pair_frame_decode(&cursor, &read) == SCE_FORGE_CODEC_OK);
    HOLD(read.body.kind == PAIR_FRAME_BODY_KIND_DEFAULT && read.body.default_tag == tag);
    HOLD(read.body.arm.default_body.body.kind == body.body.kind);
    HOLD(read.body.arm.default_body.body.default_tag == body.body.default_tag);
    writer = sce_forge_writer_init_buf(buf, sizeof buf);
    HOLD(pair_frame_encode(&read, &writer) == SCE_FORGE_CODEC_OK);
    HOLD(writer.pos == len && memcmp(buf, frame, len) == 0);
    return failed;
}

int main(void) {
    int failed = 0;
@VECTORS@
    return failed;
}
"#;

/// The C pair is each vector's answer, where a source presents it and where a
/// value holds it.
///
/// Turns red where `default_arm_maker` of `c11_source.rs` hands `body_arm_tag`
/// the flag's mask, or `arm_dispatches` of `encode_plan.rs` masks the tag of an
/// arm the tag's own bits name.
#[test]
fn the_c_pair_is_each_vectors_answer() {
    let Some(gcc) = require_or_skip("gcc", "compile and run the C pair of a tag and a body") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::C11, "h") {
        write(dir.path(), &file, &code);
    }
    let vectors = held_to_the_vectors(
        |body| match body {
            Held::Near => "near_body()".to_string(),
            Held::Far => "far_body()".to_string(),
            Held::Past => "past_body()".to_string(),
            Held::Other(tag) => format!("other_body({tag:#04x})"),
        },
        |tag, body, frame| {
            if frame.is_empty() {
                format!("    failed |= pair({tag}, {body}, NULL, 0);")
            } else {
                format!(
                    "    {{\n        const uint8_t frame[] = {{{frame}}};\n        \
                     failed |= pair({tag}, {body}, frame, sizeof frame);\n    }}"
                )
            }
        },
    );
    write(
        dir.path(),
        "driver.c",
        &C_DRIVER.replace("@VECTORS@", &vectors),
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

// ── C++ ─────────────────────────────────────────────────────────────────

const CPP_DRIVER: &str = r#"// Hold the pair of a tag and a body to the frame it is written as, or to none.
#include "pair_frame.h"

#include <cstdint>
#include <cstdio>
#include <utility>
#include <vector>

using ::SCE::Generated::PairBody::PairBody;
using ::SCE::Generated::PairBody::PairBodyDefault;
using ::SCE::Generated::PairBody::PairBodyVariant;
using ::SCE::Generated::PairFar::PairFar;
using ::SCE::Generated::PairFrame::PairFrame;
using ::SCE::Generated::PairFrame::PairFrameDefaultArm;
using ::SCE::Generated::PairFrame::PairFrameVariant;
using ::SCE::Generated::PairNear::PairNear;
using ::SCE::Generated::PairPast::PairPast;

namespace {

int failed = 0;

void hold(bool truth, unsigned tag, const char* what) {
    if (!truth) {
        std::printf("the tag 0x%02x: %s\n", tag, what);
        failed = 1;
    }
}

std::vector<std::uint8_t> written(const PairFrame& value, unsigned tag) {
    std::vector<std::uint8_t> out;
    ::SCE::Forge::VectorSink sink(out);
    hold(!value.encode(sink).has_value(), tag, "the value must encode");
    return out;
}

// The catch-all of the body, and the tag it holds.
PairBodyVariant other(std::uint8_t tag) {
    return PairBodyVariant(PairBodyDefault{tag, PairNear(9)});
}

// The pair of `tag` and `body` is written as `frame` and read back from it, or
// is no value where `frame` is empty.
void pair(std::uint8_t tag, PairBodyVariant body, const std::vector<std::uint8_t>& frame) {
    const std::size_t arm = body.index();
    const auto made = PairFrameDefaultArm<PairBody>::make(tag, PairBody(std::move(body)));
    hold(made.has_value() == !frame.empty(), tag, "the pair is a value where a frame holds it");
    if (!made.has_value() || frame.empty()) return;
    hold(written(PairFrame(PairFrameVariant(*made)), tag) == frame, tag, "the frame of the pair");
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<PairFrame> read = PairFrame::decode(cursor);
    if (!read.has_value()) {
        hold(false, tag, "the frame must decode");
        return;
    }
    const auto* back = std::get_if<PairFrameDefaultArm<PairBody>>(&read->body());
    hold(back != nullptr && back->tag() == tag && back->body().body().index() == arm &&
             back->body().tag() == made->body().tag(),
         tag, "the pair must read back");
    hold(written(*read, tag) == frame, tag, "the encode must write back the frame it decoded");
}

}  // namespace

int main() {
@VECTORS@
    return failed;
}
"#;

/// The C++ pair is each vector's answer.
///
/// Turns red where `default_pair` of `cpp_source.rs` hands `body_arm_switch` the
/// flag's mask, or `arm_dispatches` of `encode_plan.rs` masks the tag of an arm
/// the tag's own bits name.
#[test]
fn the_cpp_pair_is_each_vectors_answer() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ pair of a tag and a body")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::Cpp, "h") {
        write(dir.path(), &file, &code);
    }
    let vectors = held_to_the_vectors(
        |body| match body {
            Held::Near => "PairBodyVariant(PairNear(9))".to_string(),
            Held::Far => "PairBodyVariant(PairFar(9))".to_string(),
            Held::Past => "PairBodyVariant(PairPast(9))".to_string(),
            Held::Other(tag) => format!("other({tag:#04x})"),
        },
        |tag, body, frame| format!("    pair({tag}, {body}, {{{frame}}});"),
    );
    write(
        dir.path(),
        "driver.cpp",
        &CPP_DRIVER.replace("@VECTORS@", &vectors),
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

// ── Python ──────────────────────────────────────────────────────────────

const PYTHON_DRIVER: &str = r#"# Hold the pair of a tag and a body to the frame it is written as, or to none.
import sys

from sce_forge_runtime.codec import SceCursor

from pairs.pair_body import PairBody, PairBodyDefault
from pairs.pair_far import PairFar
from pairs.pair_frame import PairFrame, PairFrameDefault
from pairs.pair_near import PairNear
from pairs.pair_past import PairPast

failed = False


def hold(truth, what):
    global failed
    if not truth:
        print(what)
        failed = True


def other(tag):
    """The catch-all of the body, and the tag it holds."""
    return PairBodyDefault(tag=tag, body=PairNear(v=9))


def pair(tag, body, frame):
    """The pair of ``tag`` and ``body`` is written as ``frame`` and read back from
    it, or is no value where ``frame`` is empty."""
    what = f"the tag {tag:#04x} beside {body}"
    try:
        made = PairFrameDefault(tag, PairBody(body=body))
    except ValueError:
        made = None
    hold((made is not None) == bool(frame), what)
    if made is None or not frame:
        return
    hold(PairFrame(body=made).encode_to_bytes() == frame, f"{what}: its frame")
    read = PairFrame.decode(SceCursor(frame))
    hold(isinstance(read.body, PairFrameDefault), f"{what}: the default arm reads back")
    hold(read.body.tag == tag and read.body.body.body == body, f"{what}: the pair reads back")
    hold(read.encode_to_bytes() == frame, f"{what}: the frame written back")


@VECTORS@
sys.exit(1 if failed else 0)
"#;

/// The Python pair is each vector's answer.
///
/// Turns red where `DefaultPair` of the runtime's `bounded.py`, or the `arm_of`
/// `python_source.rs` prints for it, masks the tag of the body's arm.
#[test]
fn the_python_pair_is_each_vectors_answer() {
    let Some(python) = require_or_skip("python3", "run the Python pair of a tag and a body") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    write(dir.path(), &format!("{PYTHON_PACKAGE}/__init__.py"), "");
    for (_, file, code) in generated(Language::Python, "py") {
        write(dir.path(), &format!("{PYTHON_PACKAGE}/{file}"), &code);
    }
    let vectors = held_to_the_vectors(
        |body| match body {
            Held::Near => "PairNear(v=9)".to_string(),
            Held::Far => "PairFar(v=9)".to_string(),
            Held::Past => "PairPast(v=9)".to_string(),
            Held::Other(tag) => format!("other({tag:#04x})"),
        },
        |tag, body, frame| format!("pair({tag}, {body}, bytes([{frame}]))"),
    );
    write(
        dir.path(),
        "driver.py",
        &PYTHON_DRIVER.replace("@VECTORS@", &vectors),
    );
    let mut driver = Command::new(python);
    driver
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", repository("backends/python/forge-runtime"));
    run(driver, dir.path(), "the Python driver");
}

// ── Go ──────────────────────────────────────────────────────────────────

const GO_DRIVER: &str = r#"// Hold the pair of a tag and a body to the frame it is written as, or to none.
package main

import (
	"bytes"
	"fmt"
	"os"

	"github.com/newmassrael/sce-forge-runtime/codec"

	"example.com/sce-default-pair/pair_body"
	"example.com/sce-default-pair/pair_far"
	"example.com/sce-default-pair/pair_frame"
	"example.com/sce-default-pair/pair_near"
	"example.com/sce-default-pair/pair_past"
)

var failed bool

func hold(truth bool, what string) {
	if !truth {
		fmt.Println(what)
		failed = true
	}
}

func near() pair_body.PairBodyVariant {
	body := pair_near.MakePairNear(9)
	return pair_body.MakePairBodyVariantPairNear(&body)
}

func far() pair_body.PairBodyVariant {
	body := pair_far.MakePairFar(9)
	return pair_body.MakePairBodyVariantPairFar(&body)
}

func past() pair_body.PairBodyVariant {
	body := pair_past.MakePairPast(9)
	return pair_body.MakePairBodyVariantPairPast(&body)
}

// other is the catch-all of the body, and the tag it holds.
func other(tag byte) pair_body.PairBodyVariant {
	held, ok := pair_body.MakePairBodyUnknownTag(tag)
	hold(ok, "no arm of the body names the tag")
	body := pair_near.MakePairNear(9)
	return pair_body.MakePairBodyVariantDefault(held, &body)
}

// pair holds the pair of tag and arm to the frame it is written as and read
// back from, or to no value where frame is empty.
func pair(tag byte, arm pair_body.PairBodyVariant, frame []byte) {
	what := fmt.Sprintf("the tag 0x%02x beside %T", tag, arm)
	held, ok := pair_frame.MakePairFrameUnknownTag(tag)
	hold(ok, "no arm of the frame names the tag")
	body := pair_body.MakePairBody(arm)
	made, ok := pair_frame.MakePairFrameVariantDefault(held, &body)
	hold(ok == (len(frame) != 0), what)
	if !ok || len(frame) == 0 {
		return
	}
	value := pair_frame.MakePairFrame(made)
	out := value.EncodeToBytes()
	hold(bytes.Equal(out, frame), fmt.Sprintf("%s: written as %x", what, out))
	cursor := codec.NewSceCursor(frame)
	read, err := pair_frame.DecodePairFrame(&cursor)
	if err != nil {
		hold(false, fmt.Sprintf("%s: %x must decode: %v", what, frame, err))
		return
	}
	back, ok := read.Body().(pair_frame.PairFrameVariantDefault)
	hold(ok && back.Tag() == held, what+": the default arm reads back")
	if ok {
		read_arm := fmt.Sprintf("%T", back.Body().Body())
		hold(read_arm == fmt.Sprintf("%T", arm), what+": read back as "+read_arm)
	}
	out = read.EncodeToBytes()
	hold(bytes.Equal(out, frame), fmt.Sprintf("%s: written back as %x", what, out))
}

func main() {
@VECTORS@
	if failed {
		os.Exit(1)
	}
}
"#;

/// The Go pair is each vector's answer.
///
/// Turns red where `pair_maker` of `go_source.rs` hands `body_arm_tag` the
/// flag's mask, or `arm_dispatches` of `encode_plan.rs` masks the tag of an arm
/// the tag's own bits name.
#[test]
fn the_go_pair_is_each_vectors_answer() {
    let Some(go) = require_or_skip("go", "build and run the Go pair of a tag and a body") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::Go, "go") {
        let package = file.strip_suffix(".go").expect("a Go file");
        write(dir.path(), &format!("{package}/{file}"), &code);
    }
    write(
        dir.path(),
        "go.mod",
        &format!(
            "module {GO_MODULE}\n\n\
             go 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            repository("backends/go/forge-runtime").display()
        ),
    );
    let vectors = held_to_the_vectors(
        |body| match body {
            Held::Near => "near()".to_string(),
            Held::Far => "far()".to_string(),
            Held::Past => "past()".to_string(),
            Held::Other(tag) => format!("other({tag:#04x})"),
        },
        |tag, body, frame| format!("\tpair({tag}, {body}, []byte{{{frame}}})"),
    );
    write(
        dir.path(),
        "main.go",
        &GO_DRIVER.replace("@VECTORS@", &vectors),
    );
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    run(vet, dir.path(), "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    run(driver, dir.path(), "the Go driver");
}

// ── Kotlin ──────────────────────────────────────────────────────────────

const KOTLIN_DRIVER: &str = r#"// Hold the pair of a tag and a body to the frame it is written as, or to none.
import com.sce.forge.runtime.SceCursor
import com.sce.generated.pair_body.PairBody
import com.sce.generated.pair_body.PairBodyUnknownTag
import com.sce.generated.pair_body.PairBodyVariant
import com.sce.generated.pair_far.PairFar
import com.sce.generated.pair_frame.PairFrame
import com.sce.generated.pair_frame.PairFrameUnknownTag
import com.sce.generated.pair_frame.PairFrameVariant
import com.sce.generated.pair_near.PairNear
import com.sce.generated.pair_past.PairPast
import kotlin.system.exitProcess

var failed = false

fun hold(truth: Boolean, what: String) {
    if (!truth) {
        println(what)
        failed = true
    }
}

fun frame(vararg octets: Int): ByteArray = ByteArray(octets.size) { octets[it].toByte() }

fun near(): PairBodyVariant = PairBodyVariant.PairNear(PairNear(9u))

fun far(): PairBodyVariant = PairBodyVariant.PairFar(PairFar(9u))

fun past(): PairBodyVariant = PairBodyVariant.PairPast(PairPast(9u))

/** The catch-all of the body, and the tag it holds. */
fun other(tag: Int): PairBodyVariant {
    val held = PairBodyUnknownTag.of(tag.toUByte()) ?: error("no arm of the body names $tag")
    return PairBodyVariant.Default(held, PairNear(9u))
}

/**
 * The pair of `tag` and `arm` is written as `frame` and read back from it, or is
 * no value where `frame` is empty.
 */
fun pair(tag: Int, arm: PairBodyVariant, frame: ByteArray) {
    val what = "the tag $tag beside $arm"
    val held = PairFrameUnknownTag.of(tag.toUByte()) ?: error("no arm of the frame names $tag")
    val made = PairFrameVariant.Default.of(held, PairBody(arm))
    hold((made != null) == frame.isNotEmpty(), what)
    if (made == null || frame.isEmpty()) {
        return
    }
    val out = PairFrame(made).encodeToByteArray()
    hold(out.contentEquals(frame), "$what: written as ${out.toList()}")
    val read = PairFrame.decode(SceCursor(frame)).valueOrNull()
    hold(read?.body == made, "$what: read back as ${read?.body}")
    val back = read?.encodeToByteArray()
    hold(back != null && back.contentEquals(frame), "$what: written back as ${back?.toList()}")
}

fun main() {
@VECTORS@
    if (failed) {
        exitProcess(1)
    }
}
"#;

/// The Kotlin pair is each vector's answer.
///
/// Turns red where `default_pair_declaration` of `kotlin_source.rs` hands
/// `body_arm_bits` the flag's mask, or `arm_dispatches` of `encode_plan.rs` masks
/// the tag of an arm the tag's own bits name.
#[test]
fn the_kotlin_pair_is_each_vectors_answer() {
    let purpose = "compile and run the Kotlin pair of a tag and a body";
    let Some(kotlinc) = require_or_skip("kotlinc", purpose) else {
        return;
    };
    let Some(java) = require_or_skip("java", purpose) else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut sources = vec![PathBuf::from("Driver.kt")];
    for (_, file, code) in generated(Language::Kotlin, "kt") {
        write(dir.path(), &file, &code);
        sources.push(PathBuf::from(file));
    }
    sources.extend(common::kotlin::forge_runtime_sources());
    let vectors = held_to_the_vectors(
        |body| match body {
            Held::Near => "near()".to_string(),
            Held::Far => "far()".to_string(),
            Held::Past => "past()".to_string(),
            Held::Other(tag) => format!("other({tag:#04x})"),
        },
        |tag, body, frame| format!("    pair({tag}, {body}, frame({frame}))"),
    );
    write(
        dir.path(),
        "Driver.kt",
        &KOTLIN_DRIVER.replace("@VECTORS@", &vectors),
    );
    let mut build = common::kotlin::kotlinc(kotlinc);
    build
        .args(["-Werror", "-include-runtime", "-d", "driver.jar"])
        .args(sources);
    run(build, dir.path(), "kotlinc");
    let mut driver = Command::new(java);
    driver.args(["-cp", "driver.jar", "DriverKt"]);
    run(driver, dir.path(), "the Kotlin driver");
}
