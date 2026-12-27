// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parent writes the tag its body's crossed arm holds (docs/adr/0072, the
//! amendment of 2026-12-15, section C), wherever it dispatches the body
//! (docs/adr/0100 §1.2): the flag beside an embedded body, beside the body of
//! an arm and of the default arm, and the one inside the default arm's tag.
//!
//! A build without an arm's feature reads its frame past and holds the tag the
//! frame named, and the parent derives its flag from that tag as from any
//! other's. The C11 parent read it off an embedded body alone: beside an arm's
//! body it wrote 0 into the flag, a frame of another arm, and the default arm's
//! pair of a crossed body was refused by the check of the value the decode had
//! just made. Where the body's catch-all is under a feature, the parent named
//! its constant in the build that has none, which did not compile.
//!
//! [`FRAMES`] states the frames and how many bits of each the body is picked
//! by. The two lanes that print a crossing, C11 and Rust, each compile their
//! codecs with the feature on and with it off, and write every frame back as it
//! was read. C++ and Swift refuse a codec that crosses by name, and Go, Kotlin
//! and Python read every arm in every build.
//!
//! The body's catch-all holds any tag of the byte its caller hands it, read or
//! crossed, and a parent whose flag lies beside its own tag refuses one past the
//! flag's two bits in both builds (docs/adr/0100 §1.2), which it states
//! (`sce:encode-may-fail`).

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// Where a codec of the set holds `kept_body`.
#[derive(Clone, Copy)]
enum Held {
    /// `kept_embed` embeds it, the flag before it.
    Embedded,
    /// The arm 0x1 of `kept_arm`, the flag outside the tag.
    AtAnArm,
    /// The default arm of `kept_arm`, the same.
    AtTheDefault,
    /// The default arm of `kept_pair`, the flag inside its tag.
    InThePair,
}

/// A frame, where its codec holds the body, and the number the flag that picks
/// the body's arm has in it: 0 names the arm every build reads, 1 the arm a
/// build without the feature crosses, and any other the catch-all, which it
/// crosses too.
struct Frame {
    held: Held,
    pick: u8,
    bytes: &'static [u8],
}

/// The frame of `bytes`, the body where `held` says and its arm picked by `pick`.
const fn frame(held: Held, pick: u8, bytes: &'static [u8]) -> Frame {
    Frame { held, pick, bytes }
}

/// The frames. The flag is the bits 5 and 6 of the first byte, the body of the
/// arm 0 one byte and of the others two.
const FRAMES: [Frame; 14] = [
    frame(Held::Embedded, 0, &[0x00, 9]),
    frame(Held::Embedded, 1, &[0x20, 1, 2]),
    frame(Held::Embedded, 2, &[0x40, 1, 2]),
    frame(Held::Embedded, 3, &[0x60, 1, 2]),
    frame(Held::AtAnArm, 0, &[0x01, 9]),
    frame(Held::AtAnArm, 1, &[0x21, 1, 2]),
    frame(Held::AtAnArm, 2, &[0x41, 1, 2]),
    frame(Held::AtTheDefault, 0, &[0x02, 9]),
    frame(Held::AtTheDefault, 1, &[0x22, 1, 2]),
    frame(Held::AtTheDefault, 3, &[0x63, 1, 2]),
    frame(Held::InThePair, 0, &[0x05, 9]),
    frame(Held::InThePair, 1, &[0x25, 1, 2]),
    frame(Held::InThePair, 2, &[0xC5, 1, 2]),
    frame(Held::InThePair, 3, &[0x65, 1, 2]),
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

/// `parent`, stating that its encode refuses a value: a tag of its body past the
/// two bits of the flag beside its own tag.
fn stating_its_refusal(parent: String) -> String {
    parent.replace(
        r#"sce:kind="codec""#,
        r#"sce:kind="codec" sce:encode-may-fail="true""#,
    )
}

/// The documents, each after those it imports: a body of one byte and one of
/// two, the variant of them whose tag its caller hands it, whose arm 0x01 and
/// catch-all are under the feature `far-arm` and crossed without it, and the
/// codecs that dispatch it on two bits of their first byte.
fn documents() -> Vec<(&'static str, String)> {
    const NEAR: &str = r#"<sce:import src="kept_near.scxml" kind="codec" as="kept_near"/>"#;
    const BODY: &str = r#"<sce:import src="kept_body.scxml" kind="codec" as="kept_body">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#;
    let number = |name: &str, bits: u32| {
        let field = format!(
            r#"<sce:field id="v" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}"/>"#
        );
        codec(name, "", &field)
    };
    let head = |flags: &str| {
        format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      {flags}
      <sce:flag name="pick" bit="5" width="2"/>
      <sce:flag name="last" bit="7"/>
    </sce:flags>"#
        )
    };
    vec![
        ("kept_near", number("kept_near", 8)),
        ("kept_far", number("kept_far", 16)),
        (
            "kept_body",
            codec(
                "kept_body",
                &format!(
                    r#"{NEAR}
  <sce:import src="kept_far.scxml" kind="codec" as="kept_far"/>"#
                ),
                r#"<sce:variant>
      <sce:arm value="0x00" type="kept_near" default="true"/>
      <sce:arm value="0x01" type="kept_far" feature="far-arm" unbuilt="cross"/>
      <sce:default type="kept_far" feature="far-arm" unbuilt="cross"/>
    </sce:variant>"#,
            ),
        ),
        (
            "kept_embed",
            stating_its_refusal(codec(
                "kept_embed",
                BODY,
                &format!(
                    r#"{}
    <sce:embed id="held" type="kept_body" sce:byte="1"/>"#,
                    head(r#"<sce:flag name="id" bit="0" width="5"/>"#)
                ),
            )),
        ),
        (
            "kept_arm",
            stating_its_refusal(codec(
                "kept_arm",
                &format!("{NEAR}\n  {BODY}"),
                &format!(
                    r#"{}
    <sce:variant tag="head.sel">
      <sce:arm value="0x0" type="kept_near" default="true"/>
      <sce:arm value="0x1" type="kept_body"/>
      <sce:default type="kept_body"/>
    </sce:variant>"#,
                    head(r#"<sce:flag name="sel" bit="0" width="2"/>"#)
                ),
            )),
        ),
        (
            "kept_pair",
            codec(
                "kept_pair",
                &format!("{NEAR}\n  {BODY}"),
                &format!(
                    r#"{}
    <sce:variant tag="head">
      <sce:arm value="0x21" type="kept_near" default="true"/>
      <sce:default type="kept_body"/>
    </sce:variant>"#,
                    head(r#"<sce:flag name="id" bit="0" width="5"/>"#)
                ),
            ),
        ),
    ]
}

/// Every file of extension `ext` that `language` writes for the set, each once,
/// as the document it is generated for, its file name and its text.
fn generated(language: Language, ext: &str) -> Vec<(&'static str, String, String)> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = documents();
    for (name, text) in &set {
        write(dir.path(), &format!("{name}.scxml"), text);
    }
    let mut files: Vec<(&'static str, String, String)> = Vec::new();
    for (name, text) in &set {
        let written = sce_build::compile_forge_with_imports(
            text,
            DocumentLabel::symmetric(name),
            language,
            dir.path(),
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {refused}"));
        for (path, code) in written.files {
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
                files.push((*name, file, code));
            }
        }
    }
    files
}

/// Write `text` as `dir`/`name`.
fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The lines of a driver that hold its lane to [`FRAMES`]: `line` of each
/// frame's place of the body, the number that picks its arm, and its bytes,
/// separated by commas.
fn held_to_the_frames(line: impl Fn(Held, u8, &str) -> String) -> String {
    FRAMES
        .iter()
        .map(|frame| {
            let bytes: Vec<String> = frame.bytes.iter().map(|b| format!("0x{b:02x}")).collect();
            line(frame.held, frame.pick, &bytes.join(", ")) + "\n"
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

/// Every C11 parent reads the tag of a crossed arm off the arm, and the
/// catch-all only in the build that has it.
///
/// Turns red with the run test below, where no compiler is here to run it:
/// where `arm_dispatches` of `encode_plan.rs` says of a body neither the
/// feature of its catch-all nor that a build crosses an arm of it, or where
/// `arm_dispatch_tag` or `default_arm_maker` of `c11_source.rs` drops either.
#[test]
fn each_c_parent_reads_the_tag_a_crossed_arm_holds() {
    let files = generated(Language::C11, "h");
    // Each parent takes the whole tag: into the flag beside its own, whose
    // two bits the encode then holds it to, and in the pair, whose tag names the
    // arm. The two arms of `kept_arm` that hold the body each read it.
    for (name, reads) in [("kept_embed", 1), ("kept_arm", 2), ("kept_pair", 1)] {
        let code = files
            .iter()
            .find(|(_, file, _)| *file == format!("{name}.h"))
            .map(|(_, _, code)| code)
            .unwrap_or_else(|| panic!("{name} generates {name}.h"));
        let crossed = code
            .lines()
            .filter(|line| line.contains("|= (uint64_t)_v.arm.crossed.tag;"))
            .count();
        assert_eq!(crossed, reads, "{name} reads a crossed arm's tag:\n{code}");
        let lines: Vec<&str> = code.lines().map(str::trim).collect();
        let guarded = lines
            .windows(3)
            .filter(|read| {
                read[0] == "#if SCE_FEATURE_FAR_ARM"
                    && read[1] == "case KEPT_BODY_BODY_KIND_DEFAULT:"
                    && read[2].contains("|= (uint64_t)_v.default_tag;")
            })
            .count();
        assert_eq!(guarded, reads, "{name} guards the catch-all's:\n{code}");
    }
}

/// The C11 driver: each frame decodes into a value whose encode writes it back,
/// and which holds the body's arm the build has of the flag's number.
const C_DRIVER: &str = r#"/* Hold each codec to its frames, in the build this is compiled as. */
#include "kept_arm.h"
#include "kept_embed.h"
#include "kept_pair.h"
#include <stdio.h>
#include <string.h>

#if SCE_FEATURE_FAR_ARM
#define PICKED(pick) \
    ((pick) == 0 ? KEPT_BODY_BODY_KIND_KEPT_NEAR \
                 : (pick) == 1 ? KEPT_BODY_BODY_KIND_KEPT_FAR : KEPT_BODY_BODY_KIND_DEFAULT)
#else
#define PICKED(pick) ((pick) == 0 ? KEPT_BODY_BODY_KIND_KEPT_NEAR : KEPT_BODY_BODY_KIND_CROSSED)
#endif

static int failed = 0;

static void hold(int truth, const char *what, unsigned first) {
    if (!truth) {
        printf("the frame of 0x%02x: %s\n", first, what);
        failed = 1;
    }
}

/* The bytes decode into a value of `codec` whose encode writes them back;
 * `held` is the body in it. */
#define READS_BACK(codec, held, pick, ...) \
    do { \
        static const uint8_t frame[] = {__VA_ARGS__}; \
        codec##_t value; \
        uint8_t out[8]; \
        memset(&value, 0, sizeof value); \
        sce_forge_cursor_t cursor = sce_forge_cursor_init(frame, sizeof frame); \
        hold(codec##_decode(&cursor, &value) == SCE_FORGE_CODEC_OK, "it decodes", frame[0]); \
        hold(value.held.body.kind == PICKED(pick), "the arm the flag picks", frame[0]); \
        sce_forge_writer_t writer = sce_forge_writer_init_buf(out, sizeof out); \
        hold(codec##_encode(&value, &writer) == SCE_FORGE_CODEC_OK, "it encodes", frame[0]); \
        hold(writer.pos == sizeof frame && memcmp(out, frame, sizeof frame) == 0, \
             "it is written back", frame[0]); \
    } while (0)

int main(void) {
@FRAMES@
    return failed;
}
"#;

/// The C11 parents write back every frame they read, in the build that reads
/// the body's arms and in the one that crosses two of them.
///
/// Turns red where a parent of `c11_source.rs` reads no tag off a crossed arm
/// (`arm_dispatch_tag`, `default_arm_maker`), or names the catch-all outside
/// the guard of its feature, which the build without it does not compile.
#[test]
fn the_c_parents_write_back_a_crossed_arms_frame() {
    let Some(gcc) = require_or_skip("gcc", "compile and run the C parents of a crossed arm") else {
        return;
    };
    let frames = held_to_the_frames(|held, pick, bytes| {
        let (codec, body) = match held {
            Held::Embedded => ("kept_embed", "held"),
            Held::AtAnArm => ("kept_arm", "body.arm.kept_body"),
            Held::AtTheDefault => ("kept_arm", "body.arm.default_body"),
            Held::InThePair => ("kept_pair", "body.arm.default_body"),
        };
        format!("    READS_BACK({codec}, {body}, {pick}, {bytes});")
    });
    let builds: [(&[&str], &str); 2] = [
        (&[], "the C driver that reads the arms"),
        (
            &["-DSCE_FEATURE_FAR_ARM=0"],
            "the C driver that crosses them",
        ),
    ];
    for (defines, build) in builds {
        let dir = tempfile::tempdir().expect("a scratch folder");
        for (_, file, code) in generated(Language::C11, "h") {
            write(dir.path(), &file, &code);
        }
        write(
            dir.path(),
            "driver.c",
            &C_DRIVER.replace("@FRAMES@", &frames),
        );
        let mut gcc = Command::new(&gcc);
        gcc.args(["-std=c11", "-Wall", "-Wextra", "-Wpedantic", "-Werror"])
            .args(defines)
            .arg("-I")
            .arg(repository("backends/c/forge-runtime/include"))
            .arg("-I")
            .arg(repository("backends/c/runtime/include"))
            .args(["-I.", "-o", "driver", "driver.c"]);
        run(gcc, dir.path(), &format!("gcc of {build}"));
        run(Command::new(dir.path().join("driver")), dir.path(), build);
    }
}

/// The Rust driver, as the C11 one.
const RUST_DRIVER: &str = r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};
use kept_body::{KeptBody, KeptBodyVariant};

/// Whether `body` holds the arm the build has of the flag's number.
fn picked(body: &KeptBody, pick: u8) -> bool {
    match &body.body {
        KeptBodyVariant::KeptNear(_) => pick == 0,
        #[cfg(feature = "far-arm")]
        KeptBodyVariant::KeptFar(_) => pick == 1,
        #[cfg(feature = "far-arm")]
        KeptBodyVariant::Default { tag, .. } => tag.get() == pick && pick > 1,
        KeptBodyVariant::Crossed(crossed) => {
            cfg!(not(feature = "far-arm")) && crossed.tag() == pick && pick > 0
        }
    }
}

/// The bytes decode into a value of the codec whose encode writes them back, and
/// whose variant is the arm `$arm`, which binds `$body` to the body, whose own
/// arm is the one the flag picks.
macro_rules! reads_back {
    ($codec:ty, $member:ident, $arm:pat => $body:expr, $pick:expr, $frame:expr) => {{
        let frame: &[u8] = &$frame;
        let value = <$codec>::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
        #[allow(unreachable_patterns)]
        let body: &KeptBody = match &value.$member {
            $arm => $body,
            _ => panic!("{frame:02x?} holds the body"),
        };
        assert!(picked(body, $pick), "{frame:02x?} holds {body:?}");
        let mut out = Vec::new();
        assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{frame:02x?} encodes");
        assert_eq!(out, frame, "the encode writes back the frame it decoded");
    }};
}

fn main() {
"#;

/// The Rust parents write back every frame they read, in both builds.
///
/// Turns red where `derive_parent_tag` or `arm_dispatch_term` of
/// `rust_source.rs` reads no tag off a crossed arm, or where the pair
/// `default_pair_item` prints of one compares another number.
#[test]
fn the_rust_parents_write_back_a_crossed_arms_frame() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust parents of a crossed arm")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut program = String::new();
    for (name, _, code) in generated(Language::Rust, "rs") {
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += RUST_DRIVER;
    program += &held_to_the_frames(|held, pick, bytes| {
        let (codec, body) = match held {
            Held::Embedded => ("kept_embed::KeptEmbed", "held, body => body"),
            Held::AtAnArm => (
                "kept_arm::KeptArm",
                "body, kept_arm::KeptArmVariant::KeptBody(body) => body",
            ),
            Held::AtTheDefault => (
                "kept_arm::KeptArm",
                "body, kept_arm::KeptArmVariant::Default { body, .. } => body",
            ),
            Held::InThePair => (
                "kept_pair::KeptPair",
                "body, kept_pair::KeptPairVariant::Default(pair) => pair.body()",
            ),
        };
        format!("    reads_back!({codec}, {body}, {pick}, [{bytes}]);")
    });
    program += "}\n";
    write(dir.path(), "main.rs", &program);
    let runtime = common::rust_runtime::rustc_flags(&dir.path().join("runtime"));
    let builds: [(&[&str], &str); 2] = [
        (
            &["--cfg", r#"feature="far-arm""#],
            "the Rust driver that reads the arms",
        ),
        (&[], "the Rust driver that crosses them"),
    ];
    for (features, build) in builds {
        let mut rustc = Command::new(&rustc);
        rustc
            .args(["--edition", "2021", "main.rs", "-o", "driver"])
            .args(features)
            .args(&runtime);
        run(rustc, dir.path(), &format!("rustc of {build}"));
        run(Command::new(dir.path().join("driver")), dir.path(), build);
    }
}
