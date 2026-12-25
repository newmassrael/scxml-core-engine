// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A flag is read, set and handed to a body where its carrier holds it,
//! whatever the carrier's type and however many of its bits a frame holds
//! (docs/adr/0102, amendment of 2026-12-25).
//!
//! A flag that says a length, a body's arm or an input of a body is shifted out
//! of the carrier the decode has just read. The carriers of most codecs are a
//! byte, and an expression written for a byte was wrong for a wider one: Rust
//! handed a body the carrier's own type where it takes a `u8`, Kotlin shifted
//! the thirty-two bits an `Int` holds, and C++ cleared a flag with the
//! complement of a literal of thirty-two bits. Every run test compiles each
//! codec as a consumer does, holds the encode of a decoded frame to the frame,
//! and reads and sets each flag of a value.
//!
//! The codecs are `codec_flags_wide` and `codec_flags_wide_tag` of the tree's
//! fixtures, whose carriers are of sixty-four bits, [`IN_A_BYTE`], whose carrier
//! is of sixteen and holds eight in a frame, and [`PAST_A_LONG`], whose tag is a
//! number of sixty-four bits and no flag of one.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The module the Go codecs are generated into, and the run test's
/// `go.mod` declares.
const GO_MODULE: &str = "example.com/sce-wide-flags";

/// The package the Python run puts the generated modules in; the driver
/// imports from it.
const PYTHON_PACKAGE: &str = "flags";

/// The fixtures of the tree the set holds, each after those it imports.
const FIXTURES: [&str; 7] = [
    "codec_every_arm_says_near",
    "codec_chain_handed_entry",
    "codec_variant_session_open",
    "codec_variant_session_close",
    "codec_source_leaf",
    "codec_flags_wide",
    "codec_flags_wide_tag",
];

/// A carrier of the type `uint16` of which a frame holds a byte: `deep` is an
/// input the entry's value does not say, which the encode of it is handed, and
/// `inner` the tag of the variant after it.
const IN_A_BYTE: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="flag_in_a_byte">
  <sce:import src="codec_chain_handed_entry.scxml" kind="codec" as="codec_chain_handed_entry">
    <sce:flag-bind input="after_marker" source="mark.deep"/>
  </sce:import>
  <sce:import src="codec_source_leaf.scxml" kind="codec" as="codec_source_leaf">
    <sce:variant-dispatch flag="mark.inner"/>
  </sce:import>
  <datamodel>
    <sce:flags id="mark" sce:type="uint16" sce:byte="0" sce:bit-size="8">
      <sce:flag name="deep" bit="3"/>
      <sce:flag name="inner" bit="4"/>
    </sce:flags>
    <sce:embed id="entry" type="codec_chain_handed_entry" sce:byte="1"/>
    <sce:embed id="near" type="codec_source_leaf" sce:byte="2"/>
  </datamodel>
</scxml>"#;

/// A variant whose tag is the whole of sixty-four bits, with two arms a signed
/// number of as many does not hold: a language that matches a tag as one, or
/// gives an unmarked constant that type, has no plain literal of either.
const PAST_A_LONG: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="tag_past_a_long">
  <sce:import src="codec_variant_session_open.scxml"
              kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml"
              kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint64" sce:byte="0" sce:bit-size="64"/>
    <sce:variant tag="kind">
      <sce:arm value="0x8000000000000000" type="codec_variant_session_open" default="true"/>
      <sce:arm value="0xFFFFFFFFFFFFFFFF" type="codec_variant_session_close"/>
      <sce:default type="codec_variant_session_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// A codec and a frame of it, in hexadecimal: the encode of the value a decode
/// reads from the frame writes the frame.
const FRAMES: [(&str, &str); 13] = [
    // No bit of either carrier.
    ("codec_flags_wide", "0000000000000000000000000000000007"),
    // Every bit of the first, and of the second every one no gate, length or
    // body of the frame decides.
    ("codec_flags_wide", "ffffffffffffffff7ffffef0ffffffff07"),
    // Fifteen bytes of payload, the suffix of the body and the note, each named
    // by a flag past the thirty-second bit.
    (
        "codec_flags_wide",
        "80000000000000008000010f80000000000102030405060708090a0b0c0d0e01026162ff",
    ),
    // One byte of payload, and an empty suffix that is there.
    (
        "codec_flags_wide",
        "0123456789abcdef800003010000000009020000",
    ),
    // The open arm of the body and of the codec, the close arm of each, and a
    // tag no arm names.
    ("codec_flags_wide_tag", "000001000000000000070102"),
    ("codec_flags_wide_tag", "00010202000000020405"),
    ("codec_flags_wide_tag", "80ffff0000000000000109"),
    // Neither flag; each of them; and the bits above them, with an entry whose
    // own flag has its value there.
    ("flag_in_a_byte", "00010102"),
    ("flag_in_a_byte", "18020905"),
    ("flag_in_a_byte", "e043070008"),
    // The first tag past the largest signed number, the last tag of all, and
    // that signed number, which no arm names.
    ("tag_past_a_long", "80000000000000000102"),
    ("tag_past_a_long", "ffffffffffffffff05"),
    ("tag_past_a_long", "7fffffffffffffff09"),
];

/// Every document of the set, by name, each after those it imports.
fn documents() -> Vec<(&'static str, String)> {
    let resources = repository("tests/forge/resources");
    let mut set: Vec<(&'static str, String)> = FIXTURES
        .iter()
        .map(|name| {
            let path = resources.join(format!("{name}.scxml"));
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (*name, text)
        })
        .collect();
    set.push(("flag_in_a_byte", IN_A_BYTE.to_string()));
    set.push(("tag_past_a_long", PAST_A_LONG.to_string()));
    set
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Every file of extension `ext` that `language` writes for the set, each once,
/// as the document it is generated for, its file name and its text.
fn generated(language: Language, ext: &str) -> Vec<(&'static str, String, String)> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = documents();
    for (name, text) in &set {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text)
            .unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some(GO_MODULE.to_string());
    }
    let mut files: Vec<(&'static str, String, String)> = Vec::new();
    for (name, text) in &set {
        let output = sce_build::compile_forge_with_imports(
            text,
            DocumentLabel::symmetric(name),
            language,
            dir.path(),
            &options,
        )
        .unwrap_or_else(|e| panic!("{name} generates for {language:?}: {e}"));
        for (path, code) in output.files {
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

/// The code `language` writes for the document `name`.
fn code_of(language: Language, ext: &str, name: &str) -> String {
    generated(language, ext)
        .into_iter()
        .find(|(document, _, _)| *document == name)
        .map(|(_, _, code)| code)
        .unwrap_or_else(|| panic!("{language:?} writes a file for {name}"))
}

/// What `line` answers for the codec and the bytes of each frame of
/// [`FRAMES`], one line each; the bytes are `0x..` separated by commas.
fn for_each_frame(line: impl Fn(&str, &str) -> String) -> String {
    FRAMES
        .iter()
        .map(|(codec, hex)| {
            let bytes: Vec<String> = hex
                .as_bytes()
                .chunks(2)
                .map(|byte| {
                    format!(
                        "0x{}",
                        std::str::from_utf8(byte).expect("hexadecimal is ASCII")
                    )
                })
                .collect();
            line(codec, &bytes.join(", ")) + "\n"
        })
        .collect()
}

/// The type a codec is generated as: its name in `PascalCase`.
fn type_name(codec: &str) -> String {
    codec
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + letters.as_str())
                .unwrap_or_default()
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

// ── Rust ────────────────────────────────────────────────────────────────

/// A body is handed a flag as the `u8` it takes, off a carrier of any type and
/// at each of the three places that hand one: the decode of a body whose input
/// or whose arm the carrier says, and the encode of a body whose value does not
/// say the input. The accessors of a carrier of sixty-four bits read and set
/// each flag, one as wide as the carrier among them.
///
/// Turns red where `thread_arg_list` of `rust_source.rs` chooses its cast by
/// the bits a frame holds, where `embed_flag_bind_thread_args_supplying` or
/// `caller_tag_arg_decode` states the carrier's type as `u8`, or where the
/// mask of a flag of sixty-four bits is none.
#[test]
fn a_rust_body_is_handed_a_flag_of_a_carrier_of_any_type() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust codecs of wide flags")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut program = String::new();
    for (name, _, code) in generated(Language::Rust, "rs") {
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};
use codec_flags_wide::CodecFlagsWide;

/// Decode `frame` and encode the value it decoded: the bytes must be the
/// frame's.
macro_rules! round_trip {
    ($codec:path, $frame:expr) => {{
        let frame: &[u8] = &$frame;
        let value = <$codec>::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
        let mut out = Vec::new();
        assert!(
            value.encode(&mut VecSink::new(&mut out)).is_ok(),
            "the value of {frame:02x?} encodes"
        );
        assert_eq!(out, frame, "the encode writes back the frame it decoded");
    }};
}

fn main() {
"#;
    program += &for_each_frame(|codec, bytes| {
        format!("    round_trip!({codec}::{}, [{bytes}]);", type_name(codec))
    });
    program += r#"
    let frame = [
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xfe, 0xf0, 0xff, 0xff, 0xff,
        0xff, 0x07,
    ];
    let mut value = CodecFlagsWide::decode(&mut SceCursor::new(&frame)).expect("a frame");
    assert_eq!(value.every(), u64::MAX);
    assert_eq!((value.low(), value.run()), (0x7fff_ffff, 0x3f_ffff));
    assert_eq!((value.edge(), value.hint(), value.last()), (true, false, false));
    value.set_every(0x0123_4567_89ab_cdef);
    assert_eq!(value.whole, 0x0123_4567_89ab_cdef);
    value.set_edge(false);
    assert_eq!(value.marks, 0x7fff_fef0_7fff_ffff);
    value.set_edge(true);
    value.set_low(0);
    value.set_run(1);
    value.set_last(true);
    assert_eq!(value.marks, 0x8000_02f0_8000_0000);
    value.set_last(false);
    assert_eq!(value.marks, 0x0000_02f0_8000_0000);
}
"#;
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

const C_DRIVER: &str = r#"/* Decode each frame and hold the encode of what it decoded to the frame. */
#include "codec_flags_wide.h"
#include "codec_flags_wide_tag.h"
#include "flag_in_a_byte.h"
#include "tag_past_a_long.h"
#include <stdio.h>
#include <string.h>

static int fail(const char *what, int line) {
    printf("line %d: %s\n", line, what);
    return 1;
}

#define HOLD(truth) failed |= (truth) ? 0 : fail(#truth, __LINE__)

#define ROUND_TRIP(codec)                                                   \
    static int codec##_round_trip(const uint8_t *frame, size_t len) {       \
        int failed = 0;                                                     \
        sce_forge_cursor_t cursor = sce_forge_cursor_init(frame, len);      \
        codec##_t value;                                                    \
        memset(&value, 0, sizeof value);                                    \
        HOLD(codec##_decode(&cursor, &value) == SCE_FORGE_CODEC_OK);        \
        uint8_t buf[64];                                                    \
        sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf); \
        HOLD(codec##_encode(&value, &writer) == SCE_FORGE_CODEC_OK);        \
        HOLD(writer.pos == len && memcmp(buf, frame, len) == 0);            \
        return failed;                                                      \
    }

ROUND_TRIP(codec_flags_wide)
ROUND_TRIP(codec_flags_wide_tag)
ROUND_TRIP(flag_in_a_byte)
ROUND_TRIP(tag_past_a_long)

int main(void) {
    int failed = 0;
@FRAMES@
    codec_flags_wide_t value;
    memset(&value, 0, sizeof value);
    value.whole = UINT64_MAX;
    value.marks = 0x7ffffef0ffffffffu;
    HOLD(codec_flags_wide_every(&value) == UINT64_MAX);
    HOLD(codec_flags_wide_low(&value) == 0x7fffffffu);
    HOLD(codec_flags_wide_run(&value) == 0x3fffffu);
    HOLD(codec_flags_wide_edge(&value));
    HOLD(!codec_flags_wide_hint(&value));
    HOLD(!codec_flags_wide_last(&value));
    codec_flags_wide_set_every(&value, 0x0123456789abcdefu);
    HOLD(value.whole == 0x0123456789abcdefu);
    codec_flags_wide_set_edge(&value, false);
    HOLD(value.marks == 0x7ffffef07fffffffu);
    codec_flags_wide_set_edge(&value, true);
    codec_flags_wide_set_low(&value, 0);
    codec_flags_wide_set_run(&value, 1);
    codec_flags_wide_set_last(&value, true);
    HOLD(value.marks == 0x800002f080000000u);
    codec_flags_wide_set_last(&value, false);
    HOLD(value.marks == 0x000002f080000000u);
    return failed;
}
"#;

/// The C codecs write back each frame, and read and set each flag.
///
/// Turns red where the mask of a flag of sixty-four bits is none, or where
/// `arm_tag_literal` writes a tag past the largest signed number without a
/// suffix, which the compiler warns of.
#[test]
fn the_c_flags_are_read_and_set_where_their_carrier_holds_them() {
    let Some(gcc) = require_or_skip("gcc", "compile and run the C codecs of wide flags") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::C11, "h") {
        write(dir.path(), &file, &code);
    }
    let frames = for_each_frame(|codec, bytes| {
        format!(
            "    {{\n        const uint8_t frame[] = {{{bytes}}};\n        \
             failed |= {codec}_round_trip(frame, sizeof frame);\n    }}"
        )
    });
    write(
        dir.path(),
        "driver.c",
        &C_DRIVER.replace("@FRAMES@", &frames),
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

const CPP_DRIVER: &str = r#"// Decode each frame and hold the encode of what it decoded to the frame.
#include "codec_flags_wide.h"
#include "codec_flags_wide_tag.h"
#include "flag_in_a_byte.h"
#include "tag_past_a_long.h"

#include <cstdint>
#include <cstdio>
#include <vector>

namespace {

int failed = 0;

void hold(bool truth, const char* what) {
    if (!truth) {
        std::printf("%s\n", what);
        failed = 1;
    }
}

template <typename Codec>
void round_trip(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<Codec> decoded = Codec::decode(cursor);
    if (!decoded.has_value()) {
        hold(false, "the frame must decode");
        return;
    }
    std::vector<std::uint8_t> written;
    ::SCE::Forge::VectorSink sink(written);
    hold(!decoded->encode(sink).has_value(), "the decoded value must encode");
    hold(written == frame, "the encode must write back the frame it decoded");
}

}  // namespace

int main() {
    using ::SCE::Generated::CodecFlagsWide::CodecFlagsWide;
@FRAMES@
    const std::vector<std::uint8_t> frame{0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
                                          0xff, 0xfe, 0xf0, 0xff, 0xff, 0xff, 0xff, 0x07};
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<CodecFlagsWide> decoded = CodecFlagsWide::decode(cursor);
    if (!decoded.has_value()) {
        hold(false, "the frame must decode");
        return failed;
    }
    CodecFlagsWide value = *decoded;
    hold(value.every() == 0xffffffffffffffffull, "every");
    hold(value.low() == 0x7fffffffu, "low");
    hold(value.run() == 0x3fffffu, "run");
    hold(value.edge() && !value.hint() && !value.last(), "edge, hint and last");
    value.set_edge(false);
    hold(value.edge() == false && value.run() == 0x3fffffu, "a cleared edge clears nothing else");
    value.set_last(true);
    value.set_run(1);
    value.set_low(0);
    hold(value.last() && !value.edge(), "last set and edge still clear");
    hold(value.run() == 1u && value.low() == 0u, "run and low set");
    value.set_last(false);
    hold(!value.last() && value.run() == 1u, "last cleared alone");
    value.set_every(0x0123456789abcdefull);
    hold(value.every() == 0x0123456789abcdefull, "every set");
    return failed;
}
"#;

/// The C++ codecs write back each frame, and read and set each flag: clearing
/// one at the thirty-second bit of a carrier of sixty-four leaves the bits above
/// it.
///
/// Turns red where `build_flag_ctx` writes the mask of such a flag as a literal
/// of thirty-two bits, whose complement has none of the upper ones.
#[test]
fn the_cpp_flags_are_read_and_set_where_their_carrier_holds_them() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ codecs of wide flags") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::Cpp, "h") {
        write(dir.path(), &file, &code);
    }
    let frames = for_each_frame(|codec, bytes| {
        let ty = type_name(codec);
        format!("    round_trip<::SCE::Generated::{ty}::{ty}>({{{bytes}}});")
    });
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

/// The setter of a flag complements a mask as wide as the carrier.
///
/// Turns red with the test above, where no C++ compiler is here to run it.
#[test]
fn a_cpp_mask_is_as_wide_as_its_carrier() {
    let code = code_of(Language::Cpp, "h", "codec_flags_wide");
    assert!(
        code.contains("~0x0000000080000000ull"),
        "the mask of the flag at bit 31 is not of sixty-four bits:\n{code}"
    );
}

// ── Python ──────────────────────────────────────────────────────────────

const PYTHON_DRIVER: &str = r#"# Decode each frame and hold the encode of what it decoded to the frame.
import sys

from sce_forge_runtime.codec import SceCursor

from flags.codec_flags_wide import CodecFlagsWide
from flags.codec_flags_wide_tag import CodecFlagsWideTag
from flags.flag_in_a_byte import FlagInAByte
from flags.tag_past_a_long import TagPastALong

failed = False


def hold(truth, what):
    global failed
    if not truth:
        print(what)
        failed = True


def round_trip(codec, frame):
    value = codec.decode(SceCursor(frame))
    if value is None:
        hold(False, f"{frame.hex()} must decode")
    else:
        hold(value.encode_to_bytes() == frame, f"the encode must write back {frame.hex()}")


@FRAMES@
value = CodecFlagsWide.decode(SceCursor(bytes.fromhex("ffffffffffffffff7ffffef0ffffffff07")))
hold(value.every() == 0xFFFFFFFFFFFFFFFF, "every")
hold((value.low(), value.run()) == (0x7FFFFFFF, 0x3FFFFF), "low and run")
hold((value.edge(), value.hint(), value.last()) == (True, False, False), "edge, hint and last")
value.set_every(0x0123456789ABCDEF)
hold(value.whole == 0x0123456789ABCDEF, "every set")
value.set_edge(False)
hold(value.marks == 0x7FFFFEF07FFFFFFF, "edge cleared")
value.set_edge(True)
value.set_low(0)
value.set_run(1)
value.set_last(True)
hold(value.marks == 0x800002F080000000, "low, run and last set")
value.set_last(False)
hold(value.marks == 0x000002F080000000, "last cleared")
sys.exit(1 if failed else 0)
"#;

/// The Python codecs write back each frame, and read and set each flag.
///
/// Turns red where the mask of a flag of sixty-four bits is none.
#[test]
fn the_python_flags_are_read_and_set_where_their_carrier_holds_them() {
    let Some(python) = require_or_skip("python3", "run the Python codecs of wide flags") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    write(dir.path(), &format!("{PYTHON_PACKAGE}/__init__.py"), "");
    for (_, file, code) in generated(Language::Python, "py") {
        write(dir.path(), &format!("{PYTHON_PACKAGE}/{file}"), &code);
    }
    let frames = for_each_frame(|codec, bytes| {
        format!("round_trip({}, bytes([{bytes}]))", type_name(codec))
    });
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

// ── Go ──────────────────────────────────────────────────────────────────

const GO_DRIVER: &str = r#"// Decode each frame and hold the encode of what it decoded to the frame.
package main

import (
	"bytes"
	"fmt"
	"math"
	"os"

	"github.com/newmassrael/sce-forge-runtime/codec"

	"example.com/sce-wide-flags/codec_flags_wide"
	"example.com/sce-wide-flags/codec_flags_wide_tag"
	"example.com/sce-wide-flags/flag_in_a_byte"
	"example.com/sce-wide-flags/tag_past_a_long"
)

var failed bool

func hold(truth bool, what string) {
	if !truth {
		fmt.Println(what)
		failed = true
	}
}

type encoder interface {
	Encode(w codec.SceSink) error
}

func roundTrip[T encoder](decode func(*codec.SceCursor) (T, error), frame []byte) {
	cursor := codec.NewSceCursor(frame)
	value, err := decode(&cursor)
	if err != nil {
		hold(false, fmt.Sprintf("%x must decode: %v", frame, err))
		return
	}
	var out []byte
	hold(value.Encode(codec.NewBytesSink(&out)) == nil, fmt.Sprintf("%x must encode", frame))
	hold(bytes.Equal(out, frame), fmt.Sprintf("the encode wrote %x for %x", out, frame))
}

func main() {
@FRAMES@
	value := codec_flags_wide.CodecFlagsWide{Whole: math.MaxUint64, Marks: 0x7ffffef0ffffffff}
	hold(value.Every() == math.MaxUint64, "every")
	hold(value.Low() == 0x7fffffff && value.Run() == 0x3fffff, "low and run")
	hold(value.Edge() && !value.Hint() && !value.Last(), "edge, hint and last")
	value.SetEvery(0x0123456789abcdef)
	hold(value.Whole == 0x0123456789abcdef, "every set")
	value.SetEdge(false)
	hold(value.Marks == 0x7ffffef07fffffff, "edge cleared")
	value.SetEdge(true)
	value.SetLow(0)
	value.SetRun(1)
	value.SetLast(true)
	hold(value.Marks == 0x800002f080000000, "low, run and last set")
	value.SetLast(false)
	hold(value.Marks == 0x000002f080000000, "last cleared")
	if failed {
		os.Exit(1)
	}
}
"#;

/// The Go codecs write back each frame, and read and set each flag.
///
/// Turns red where the mask of a flag of sixty-four bits is none.
#[test]
fn the_go_flags_are_read_and_set_where_their_carrier_holds_them() {
    let Some(go) = require_or_skip("go", "build and run the Go codecs of wide flags") else {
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
    let frames = for_each_frame(|codec, bytes| {
        format!(
            "\troundTrip({codec}.Decode{}, []byte{{{bytes}}})",
            type_name(codec)
        )
    });
    write(
        dir.path(),
        "main.go",
        &GO_DRIVER.replace("@FRAMES@", &frames),
    );
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    run(vet, dir.path(), "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    run(driver, dir.path(), "the Go driver");
}

// ── Kotlin ──────────────────────────────────────────────────────────────

const KOTLIN_DRIVER: &str = r#"// Decode each frame and hold the encode of what it decoded to the frame.
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_flags_wide.CodecFlagsWide
import com.sce.generated.codec_flags_wide_tag.CodecFlagsWideTag
import com.sce.generated.flag_in_a_byte.FlagInAByte
import com.sce.generated.tag_past_a_long.TagPastALong
import kotlin.system.exitProcess

var failed = false

fun hold(truth: Boolean, what: String) {
    if (!truth) {
        println(what)
        failed = true
    }
}

fun frame(vararg octets: Int): ByteArray = ByteArray(octets.size) { octets[it].toByte() }

fun <T : Any> roundTrip(
    frame: ByteArray,
    decode: (SceCursor) -> T?,
    encode: (T, SceSink) -> CodecError?,
) {
    val value = decode(SceCursor(frame))
    if (value == null) {
        hold(false, "${frame.toList()} must decode")
        return
    }
    val out = mutableListOf<Byte>()
    hold(encode(value, MutableListSink(out)) == null, "${frame.toList()} must encode")
    hold(out.toByteArray().contentEquals(frame), "the encode wrote $out for ${frame.toList()}")
}

fun main() {
@FRAMES@
    val value = CodecFlagsWide.decode(
        SceCursor(
            frame(
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xfe, 0xf0, 0xff, 0xff,
                0xff, 0xff, 0x07,
            )
        )
    ).valueOrNull()
    if (value == null) {
        println("the frame must decode")
        exitProcess(1)
    }
    hold(value.every() == ULong.MAX_VALUE, "every")
    hold(value.low() == 0x7fffffffu && value.run() == 0x3fffffu, "low and run")
    hold(value.edge() && !value.hint() && !value.last(), "edge, hint and last")
    value.setEvery(0x0123456789abcdefuL)
    hold(value.whole == 0x0123456789abcdefuL, "every set")
    value.setEdge(false)
    hold(value.marks == 0x7ffffef07fffffffuL, "edge cleared")
    value.setEdge(true)
    value.setLow(0u)
    value.setRun(1u)
    value.setLast(true)
    hold(value.marks == 0x800002f080000000uL, "low, run and last set")
    value.setLast(false)
    hold(value.marks == 0x000002f080000000uL, "last cleared")
    if (failed) {
        exitProcess(1)
    }
}
"#;

/// The Kotlin forge runtime jar, which Gradle builds into the runtime's
/// `build/libs`, if it has been built.
fn kotlin_runtime_jar() -> Option<PathBuf> {
    std::fs::read_dir(repository("backends/kotlin/forge-runtime").join("build/libs"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|path| {
            path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("sce-forge-runtime-kotlin-jvm") && n.ends_with(".jar")
            })
        })
}

/// The Kotlin codecs write back each frame, and read and set each flag, those
/// past the bits an `Int` holds and the one at the sign of a `Long` among them.
///
/// Turns red where a decode shifts a carrier of sixty-four bits as an `Int`,
/// where an accessor shifts or complements a mask that is one, or where
/// `arm_tag_literal` writes a tag past the largest `Long` as a literal of it.
#[test]
fn the_kotlin_flags_are_read_and_set_where_their_carrier_holds_them() {
    let purpose = "compile and run the Kotlin codecs of wide flags";
    let Some(kotlinc) = require_or_skip("kotlinc", purpose) else {
        return;
    };
    let Some(java) = require_or_skip("java", purpose) else {
        return;
    };
    let Some(jar) = kotlin_runtime_jar() else {
        sce_build::toolchain::skipped(
            "the Kotlin forge runtime jar is not built \
             (run `./gradlew :sce-forge-runtime-kotlin:jvmJar` from the workspace root)",
        );
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut sources = vec!["Driver.kt".to_string()];
    for (_, file, code) in generated(Language::Kotlin, "kt") {
        write(dir.path(), &file, &code);
        sources.push(file);
    }
    let frames = for_each_frame(|codec, bytes| {
        let ty = type_name(codec);
        format!(
            "    roundTrip(frame({bytes}), {{ {ty}.decode(it).valueOrNull() }}, \
             {{ value, sink -> value.encode(sink) }})"
        )
    });
    write(
        dir.path(),
        "Driver.kt",
        &KOTLIN_DRIVER.replace("@FRAMES@", &frames),
    );
    let mut build = common::kotlin::kotlinc(kotlinc);
    build
        .args(["-Werror", "-include-runtime", "-d", "driver.jar", "-cp"])
        .arg(&jar)
        .args(sources);
    run(build, dir.path(), "kotlinc");
    let mut driver = Command::new(java);
    driver
        .arg("-cp")
        .arg(format!("driver.jar:{}", jar.display()))
        .arg("DriverKt");
    run(driver, dir.path(), "the Kotlin driver");
}

/// A carrier of sixty-four bits is shifted as the number it is wherever the
/// decode reads a flag of it: a length, an input of a body, the arm of a body
/// and the arm of the codec itself.
///
/// Turns red with the test above, where no Kotlin compiler is here to run it.
#[test]
fn a_kotlin_decode_shifts_a_wide_carrier_in_its_own_type() {
    let wide = code_of(Language::Kotlin, "kt", "codec_flags_wide");
    for read in [
        "((marks shr 32) and 0xFuL)",
        "((marks shr 40) and 0x1uL).toUByte()",
    ] {
        assert!(wide.contains(read), "no `{read}` in:\n{wide}");
    }
    assert!(
        !wide.contains("marks.toInt()"),
        "the carrier is read as an Int:\n{wide}"
    );
    let tag = code_of(Language::Kotlin, "kt", "codec_flags_wide_tag");
    for read in [
        "((head shr 33) and 0x1uL).toUByte()",
        "((head shr 40) and 0xFFFFuL).toInt()",
        "((head shr 40) and 0xFFFFuL).toUShort()",
    ] {
        assert!(tag.contains(read), "no `{read}` in:\n{tag}");
    }
    assert!(
        !tag.contains("head.toInt()"),
        "the carrier is read as an Int:\n{tag}"
    );
}
