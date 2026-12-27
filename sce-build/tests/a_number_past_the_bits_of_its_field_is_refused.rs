// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A number the bits of its field do not hold is refused by the encode before
//! its first byte, on every backend (docs/adr/0095, amendment of 2026-12-25).
//!
//! A value holds a field in its type, which may have more bits than the field.
//! The low bits of a number past them are another number, which a decode reads
//! back, so an encode that wrote them sent a frame that says something else and
//! told nobody. The runs below take `codec_narrow_numbers` of the tree's
//! fixtures, whose nine numbers each have fewer bits than their types, and hold
//! each lane's encode to one answer for each number at each end of its bits and
//! one past it, and at the ends of its type: the frame [`frame`] lays out, or a
//! refusal with nothing written. Python refuses an integer where the value is
//! made and an open enum's number at the encode; every other lane refuses both
//! at the encode.
//!
//! The rest reads what is generated: the test under a gate and of a number the
//! value states, what no value presents, an enum's variant, a range beside the
//! bits, and the codec whose encode a backend keeps from its template.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The module the Go codecs are generated into, and the run test's
/// `go.mod` declares.
const GO_MODULE: &str = "example.com/sce-narrow-numbers";

/// The package the Python run puts the generated modules in; the driver
/// imports from it.
const PYTHON_PACKAGE: &str = "narrow";

/// The enum of the codec's first field, then the codec.
const FIXTURES: [&str; 2] = ["enum_uds_nrc", "codec_narrow_numbers"];

/// A number of `codec_narrow_numbers`: its name, whether it is signed, and the
/// bits of its field and of its type.
struct Number {
    name: &'static str,
    signed: bool,
    bits: u32,
    type_bits: u32,
}

impl Number {
    /// The least and the most number `bits` bits hold, two's complement where
    /// it is signed.
    fn ends(&self, bits: u32) -> (i128, i128) {
        if self.signed {
            (-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
        } else {
            (0, (1 << bits) - 1)
        }
    }
}

/// The numbers of `codec_narrow_numbers`, in the order of the document, which
/// is the order each lane's constructor takes them in.
const NUMBERS: [Number; 9] = [
    unsigned("code", 7, 8),
    unsigned("last", 1, 8),
    unsigned("reach", 12, 16),
    unsigned("step", 4, 32),
    unsigned("marks", 6, 8),
    unsigned("lane", 2, 8),
    signed("level", 8, 16),
    unsigned("serial", 24, 32),
    signed("drift", 40, 64),
];

const fn unsigned(name: &'static str, bits: u32, type_bits: u32) -> Number {
    Number {
        name,
        signed: false,
        bits,
        type_bits,
    }
}

const fn signed(name: &'static str, bits: u32, type_bits: u32) -> Number {
    Number {
        name,
        signed: true,
        bits,
        type_bits,
    }
}

/// A value of the codec, a number for each of [`NUMBERS`], and what its encode
/// answers.
struct Case {
    value: [i128; 9],
    /// The number of the value under test: every other is zero.
    of: &'static str,
    /// The frame, or `None` where the number is past its bits.
    frame: Option<Vec<u8>>,
}

/// Each number at the ends of its bits, which its field holds, and one past each
/// end and at each end of its type, which it does not. An unsigned number has no
/// value below its bits.
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (i, number) in NUMBERS.iter().enumerate() {
        let (least, most) = number.ends(number.bits);
        let (type_least, type_most) = number.ends(number.type_bits);
        for at in [type_least, least - 1, least, most, most + 1, type_most] {
            if at < type_least {
                continue;
            }
            let mut value = [0; 9];
            value[i] = at;
            cases.push(Case {
                value,
                of: number.name,
                frame: (least..=most).contains(&at).then(|| frame(&value)),
            });
        }
    }
    cases
}

/// The frame of `value`, by the layout the document states and not by the
/// generator's: a byte of `code` over `last`, two of `reach` over `step`, one of
/// `marks` over `lane`, one of `level`, three of `serial` low byte first and five
/// of `drift`.
fn frame(value: &[i128; 9]) -> Vec<u8> {
    let [code, last, reach, step, marks, lane, level, serial, drift] = *value;
    let mut bytes = vec![((code << 1) | last) as u8];
    bytes.extend((((reach << 4) | step) as u16).to_be_bytes());
    bytes.push(((marks << 2) | lane) as u8);
    bytes.push(level as u8);
    bytes.extend(&(serial as u32).to_le_bytes()[..3]);
    bytes.extend(&(drift as i64).to_be_bytes()[3..]);
    bytes
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// What generating `text`, the document `name`, answers on `language`.
fn compiled(
    name: &str,
    text: &str,
    language: Language,
) -> Result<sce_build::generator::GeneratedOutput, ForgeError> {
    let options = ForgeCompileOptions {
        go_module_prefix: matches!(language, Language::Go).then(|| GO_MODULE.to_string()),
        ..Default::default()
    };
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        language,
        &repository("tests/forge/resources"),
        &options,
    )
    .map_err(|located| located.error)
}

/// Every file of extension `ext` `language` writes for [`FIXTURES`], each once,
/// as the document it is generated for, its file name and its text.
fn generated(language: Language, ext: &str) -> Vec<(&'static str, String, String)> {
    let mut files: Vec<(&'static str, String, String)> = Vec::new();
    for name in FIXTURES {
        let path = repository("tests/forge/resources").join(format!("{name}.scxml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let output = compiled(name, &text, language)
            .unwrap_or_else(|e| panic!("{name} generates for {language:?}: {e:?}"));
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

/// What `line` answers for each of [`cases`]: its numbers as `number` spells
/// each, the name of the one under test, and the bytes of its frame, one line a
/// case.
fn for_each_case(
    number: impl Fn(&Number, i128) -> String,
    line: impl Fn(&str, &str, Option<&str>) -> String,
) -> String {
    cases()
        .iter()
        .map(|case| {
            let value: Vec<String> = NUMBERS
                .iter()
                .zip(case.value)
                .map(|(of, at)| number(of, at))
                .collect();
            let bytes = case.frame.as_ref().map(|frame| {
                frame
                    .iter()
                    .map(|byte| format!("0x{byte:02x}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            line(&value.join(", "), case.of, bytes.as_deref()) + "\n"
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

/// The cases hold what they are for: each number refused past each end its type
/// has a number past, and held at each end of its bits.
#[test]
fn each_number_has_a_case_at_each_end_of_its_bits_and_past_it() {
    for number in &NUMBERS {
        let of: Vec<Case> = cases()
            .into_iter()
            .filter(|case| case.of == number.name)
            .collect();
        let held = of.iter().filter(|case| case.frame.is_some()).count();
        let past = of.len() - held;
        let ends = if number.signed { 2 } else { 1 };
        // The least end of an unsigned number is its type's too.
        assert_eq!((held, past), (4 - ends, 2 * ends), "{}", number.name);
    }
}

// ── Rust ────────────────────────────────────────────────────────────────

/// Turns red where `value_checks` of `rust_source.rs` prints no test, or a test
/// of another end.
#[test]
fn a_rust_encode_refuses_a_number_past_its_bits() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust codec of narrow numbers")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut program = String::new();
    for (name, _, code) in generated(Language::Rust, "rs") {
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += r#"
use ::sce_forge_runtime::codec::{CodecError, VecSink};
use codec_narrow_numbers::CodecNarrowNumbers;
use enum_uds_nrc::EnumUdsNrc;

fn hold(value: CodecNarrowNumbers, of: &str, frame: Option<&[u8]>) {
    let mut out = Vec::new();
    let written = value.encode(&mut VecSink::new(&mut out));
    match frame {
        Some(frame) => assert_eq!((written, out.as_slice()), (Ok(()), frame), "{of}"),
        None => assert_eq!(
            (written, out.as_slice()),
            (Err(CodecError::ValueOutOfRange), [].as_slice()),
            "{of} past its bits"
        ),
    }
}

fn main() {
"#;
    program += &for_each_case(
        |of, at| match of.name {
            "code" => format!("code: EnumUdsNrc::from_underlying({at})"),
            name => format!("{name}: {at}"),
        },
        |value, of, frame| {
            let frame = frame.map_or("None".to_string(), |bytes| format!("Some(&[{bytes}])"));
            format!("    hold(CodecNarrowNumbers {{ {value} }}, {of:?}, {frame});")
        },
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

// ── C11 and C++ ─────────────────────────────────────────────────────────

/// A number as a constant of C and of C++, whose least signed one is no literal.
fn c_number(at: i128) -> String {
    if at < 0 {
        format!("(-{}ll - 1)", -(at + 1))
    } else {
        format!("{at}ll")
    }
}

const C_DRIVER: &str = r#"/* Hold each value to its frame, or to a refusal with nothing written. */
#include "codec_narrow_numbers.h"
#include <stdio.h>
#include <string.h>

static int hold(codec_narrow_numbers_t value, const char *of, const uint8_t *frame, size_t len) {
    uint8_t buf[32];
    sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf);
    const sce_forge_codec_status_t status = codec_narrow_numbers_encode(&value, &writer);
    const sce_forge_codec_status_t answer =
        frame == NULL ? SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE : SCE_FORGE_CODEC_OK;
    if (status == answer && writer.pos == len &&
        (frame == NULL || memcmp(buf, frame, len) == 0)) {
        return 0;
    }
    printf("%s: status %d after %zu bytes\n", of, (int)status, writer.pos);
    return 1;
}

int main(void) {
    int failed = 0;
@CASES@
    return failed;
}
"#;

/// Turns red where the C11 encode prints no test of `EncodePlan::value_checks`,
/// or a test of another end.
#[test]
fn a_c_encode_refuses_a_number_past_its_bits() {
    let Some(gcc) = require_or_skip("gcc", "compile and run the C codec of narrow numbers") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::C11, "h") {
        write(dir.path(), &file, &code);
    }
    let cases = for_each_case(
        |of, at| match of.name {
            "code" => format!(".code = enum_uds_nrc_from_underlying({at})"),
            name => format!(".{name} = {}", c_number(at)),
        },
        |value, of, frame| {
            let value = format!("(codec_narrow_numbers_t){{{value}}}");
            match frame {
                Some(bytes) => format!(
                    "    {{\n        const uint8_t frame[] = {{{bytes}}};\n        \
                     failed |= hold({value}, {of:?}, frame, sizeof frame);\n    }}"
                ),
                None => format!("    failed |= hold({value}, {of:?}, NULL, 0);"),
            }
        },
    );
    write(dir.path(), "driver.c", &C_DRIVER.replace("@CASES@", &cases));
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

const CPP_DRIVER: &str = r#"// Hold each value to its frame, or to a refusal with nothing written.
#include "codec_narrow_numbers.h"

#include <cstdint>
#include <cstdio>
#include <optional>
#include <vector>

using ::SCE::Forge::CodecError;
using ::SCE::Generated::CodecNarrowNumbers::CodecNarrowNumbers;
using ::SCE::Generated::EnumUdsNrc::from_underlying;

namespace {

int failed = 0;

void hold(const CodecNarrowNumbers& value, const char* of,
          const std::optional<std::vector<std::uint8_t>>& frame) {
    std::vector<std::uint8_t> written;
    ::SCE::Forge::VectorSink sink(written);
    const std::optional<CodecError> refused = value.encode(sink);
    const bool answered = frame.has_value()
                              ? !refused.has_value() && written == *frame
                              : refused == CodecError::ValueOutOfRange && written.empty();
    if (!answered) {
        std::printf("%s: refused %d after %zu bytes\n", of, refused ? 1 : 0, written.size());
        failed = 1;
    }
}

}  // namespace

int main() {
    using Frame = std::vector<std::uint8_t>;
@CASES@
    return failed;
}
"#;

/// Turns red where the C++ encode prints no test of `EncodePlan::value_checks`,
/// or a test of another end.
#[test]
fn a_cpp_encode_refuses_a_number_past_its_bits() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ codec of narrow numbers")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (_, file, code) in generated(Language::Cpp, "h") {
        write(dir.path(), &file, &code);
    }
    let cases = for_each_case(
        |of, at| match of.name {
            "code" => format!("from_underlying({at})"),
            _ => c_number(at),
        },
        |value, of, frame| {
            let frame = frame.map_or("std::nullopt".to_string(), |bytes| {
                format!("Frame{{{bytes}}}")
            });
            format!("    hold(CodecNarrowNumbers({value}), {of:?}, {frame});")
        },
    );
    write(
        dir.path(),
        "driver.cpp",
        &CPP_DRIVER.replace("@CASES@", &cases),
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

const PYTHON_DRIVER: &str = r#"# Hold each value to its frame, or to the refusal of its lane.
import sys

from sce_forge_runtime.codec import BytearraySink, ValueOutOfRange

from narrow.codec_narrow_numbers import CodecNarrowNumbers
from narrow.enum_uds_nrc import EnumUdsNrc

failed = False


def answer(numbers):
    """The frame of the value of ``numbers``, or the exception that refuses it."""
    try:
        value = CodecNarrowNumbers(*numbers)
    except OverflowError as refused:
        return type(refused)
    frame = bytearray()
    try:
        value.encode(BytearraySink(frame))
    except ValueOutOfRange as refused:
        return (type(refused), bytes(frame))
    return bytes(frame)


def hold(numbers, of, frame):
    global failed
    if frame is None:
        # The class of an integer holds it to its bits; an open enum's takes
        # every number of its carrier, so the encode tests it.
        expected = (ValueOutOfRange, b"") if of == "code" else OverflowError
    else:
        expected = frame
    answered = answer(numbers)
    if answered != expected:
        print(f"{of}: {answered!r}, not {expected!r}")
        failed = True


@CASES@
sys.exit(1 if failed else 0)
"#;

/// Turns red where the Python encode prints no test of an open enum's number,
/// or the class of an integer element takes a number past its bits.
#[test]
fn a_python_value_or_encode_refuses_a_number_past_its_bits() {
    let Some(python) = require_or_skip("python3", "run the Python codec of narrow numbers") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    write(dir.path(), &format!("{PYTHON_PACKAGE}/__init__.py"), "");
    for (_, file, code) in generated(Language::Python, "py") {
        write(dir.path(), &format!("{PYTHON_PACKAGE}/{file}"), &code);
    }
    let cases = for_each_case(
        |of, at| match of.name {
            "code" => format!("EnumUdsNrc.from_underlying({at})"),
            _ => at.to_string(),
        },
        |value, of, frame| {
            let frame = frame.map_or("None".to_string(), |bytes| format!("bytes([{bytes}])"));
            format!("hold(({value}), {of:?}, {frame})")
        },
    );
    write(
        dir.path(),
        "driver.py",
        &PYTHON_DRIVER.replace("@CASES@", &cases),
    );
    let mut driver = Command::new(python);
    driver
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", repository("backends/python/forge-runtime"));
    run(driver, dir.path(), "the Python driver");
}

// ── Go ──────────────────────────────────────────────────────────────────

const GO_DRIVER: &str = r#"// Hold each value to its frame, or to a refusal with nothing written.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"

	"github.com/newmassrael/sce-forge-runtime/codec"

	"example.com/sce-narrow-numbers/codec_narrow_numbers"
	"example.com/sce-narrow-numbers/enum_uds_nrc"
)

var failed bool

func hold(value codec_narrow_numbers.CodecNarrowNumbers, of string, frame []byte) {
	var out []byte
	refused := value.Encode(codec.NewBytesSink(&out))
	answered := refused == nil && bytes.Equal(out, frame)
	if frame == nil {
		answered = errors.Is(refused, codec.ErrValueOutOfRange) && len(out) == 0
	}
	if !answered {
		fmt.Printf("%s: wrote %x and answered %v\n", of, out, refused)
		failed = true
	}
}

func main() {
	made := codec_narrow_numbers.MakeCodecNarrowNumbers
	code := enum_uds_nrc.EnumUdsNrcFromUnderlying
@CASES@
	if failed {
		os.Exit(1)
	}
}
"#;

/// Turns red where the Go encode prints no test of `EncodePlan::value_checks`,
/// or a test of another end.
#[test]
fn a_go_encode_refuses_a_number_past_its_bits() {
    let Some(go) = require_or_skip("go", "build and run the Go codec of narrow numbers") else {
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
    let cases = for_each_case(
        |of, at| match of.name {
            "code" => format!("code({at})"),
            _ => at.to_string(),
        },
        |value, of, frame| {
            let frame = frame.map_or("nil".to_string(), |bytes| format!("[]byte{{{bytes}}}"));
            format!("\thold(made({value}), {of:?}, {frame})")
        },
    );
    write(dir.path(), "main.go", &GO_DRIVER.replace("@CASES@", &cases));
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    run(vet, dir.path(), "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    run(driver, dir.path(), "the Go driver");
}

// ── Kotlin ──────────────────────────────────────────────────────────────

const KOTLIN_DRIVER: &str = r#"// Hold each value to its frame, or to a refusal with nothing written.
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.MutableListSink
import com.sce.generated.codec_narrow_numbers.CodecNarrowNumbers
import com.sce.generated.enum_uds_nrc.EnumUdsNrc
import kotlin.system.exitProcess

var failed = false

fun frame(vararg octets: Int): List<Byte> = octets.map { it.toByte() }

fun hold(value: CodecNarrowNumbers, of: String, frame: List<Byte>?) {
    val out = mutableListOf<Byte>()
    val refused = value.encode(MutableListSink(out))
    val answered = if (frame == null) {
        refused == CodecError.ValueOutOfRange && out.isEmpty()
    } else {
        refused == null && out == frame
    }
    if (!answered) {
        println("$of: wrote $out and answered $refused")
        failed = true
    }
}

fun main() {
@CASES@
    if (failed) {
        exitProcess(1)
    }
}
"#;

/// Turns red where the Kotlin encode prints no test of
/// `EncodePlan::value_checks`, or a test of another end.
#[test]
fn a_kotlin_encode_refuses_a_number_past_its_bits() {
    let purpose = "compile and run the Kotlin codec of narrow numbers";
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
    let cases = for_each_case(
        |of, at| {
            let number = match (of.signed, at) {
                (false, _) => format!("{at}u"),
                // The least `Long` is no literal.
                (true, at) if at == i128::from(i64::MIN) => "Long.MIN_VALUE".to_string(),
                (true, _) => at.to_string(),
            };
            match of.name {
                "code" => format!("EnumUdsNrc.fromUnderlying({number})"),
                _ => number,
            }
        },
        |value, of, frame| {
            let frame = frame.map_or("null".to_string(), |bytes| format!("frame({bytes})"));
            format!("    hold(CodecNarrowNumbers({value}), {of:?}, {frame})")
        },
    );
    write(
        dir.path(),
        "Driver.kt",
        &KOTLIN_DRIVER.replace("@CASES@", &cases),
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

// ── What is generated ───────────────────────────────────────────────────

/// A codec named `narrow` that states `attributes` on its root and whose
/// datamodel is `fields`, with the enums a field may name.
fn codec(attributes: &str, fields: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="narrow" {attributes}>
  <sce:import src="enum_uds_nrc.scxml" kind="enum" as="nrc"/>
  <sce:import src="enum_task_phase.scxml" kind="enum" as="phase"/>
  <datamodel>
    {fields}
  </datamodel>
</scxml>"#
    )
}

const MAY_FAIL: &str = r#"sce:encode-may-fail="true""#;

/// The code `language` writes for [`codec`].
fn code(language: Language, attributes: &str, fields: &str) -> String {
    compiled("narrow", &codec(attributes, fields), language)
        .unwrap_or_else(|e| panic!("{language:?} generates {fields}: {e:?}"))
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The attribute rule `fields` break, as the element, the attribute and the
/// rule.
fn rule_broken(fields: &str) -> (String, String, String) {
    match compiled("narrow", &codec(MAY_FAIL, fields), Language::Rust) {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                rule,
                ..
            } => (element, attr, rule),
            other => panic!("expected attribute-rule-violated, got {other:?}"),
        },
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("{fields} is refused"),
    }
}

/// Turns red where `held_values` names no field of fewer bits than its type,
/// or the analysis of `codec_totality` stops asking it.
#[test]
fn a_codec_that_does_not_declare_the_refusal_is_refused_at_the_field() {
    for (what, field) in [
        (
            "an integer",
            r#"<sce:field id="n" sce:type="uint16" sce:byte="0" sce:bit-size="8"/>"#,
        ),
        (
            "a signed integer",
            r#"<sce:field id="n" sce:type="int32" sce:byte="0" sce:bit-size="16"/>"#,
        ),
        (
            "a carrier of flags",
            r#"<sce:flags id="n" sce:type="uint16" sce:byte="0" sce:bit-size="8"><sce:flag name="on" bit="0"/></sce:flags>"#,
        ),
        (
            "an open enum",
            r#"<sce:field id="n" sce:type="enum:nrc" sce:byte="0" sce:bit-size="7"/>"#,
        ),
    ] {
        match compiled("narrow", &codec("", field), Language::Rust) {
            Err(ForgeError::Validation(boxed)) => match *boxed {
                ValidationError::CodecUndeclaredEncodeRefusal { element, kind, .. } => {
                    assert_eq!(
                        (element.as_str(), kind.as_str()),
                        ("n", "ValueOutOfRange"),
                        "{what}"
                    );
                }
                other => panic!("{what}: expected undeclared-encode-refusal, got {other:?}"),
            },
            Err(other) => panic!("{what}: expected a validation refusal, got {other:?}"),
            Ok(_) => panic!("{what}: a codec that can refuse declares it"),
        }
    }
}

/// A field of its type's bits, one of a closed enum and a fixed one present no
/// number past their bits, so the encode is total and says nothing of them.
///
/// Turns red where `held_values` names one of them.
#[test]
fn a_field_that_presents_no_number_past_its_bits_owes_no_declaration() {
    let fields = r#"<sce:field id="whole" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
    <sce:field id="step" sce:type="enum:phase" sce:byte="2" sce:bit-size="4"/>
    <sce:field id="kind" sce:type="uint16" sce:byte="3" sce:bit-size="8" sce:fixed="7"/>"#;
    for language in [Language::Rust, Language::C11] {
        let code = code(language, "", fields);
        assert!(
            !code.contains("return Err(CodecError::ValueOutOfRange)"),
            "{language:?}:\n{code}"
        );
    }
}

/// Turns red where `parser::refuse_variant_past_its_bits` does not run, or
/// takes a variant its field cannot hold.
#[test]
fn a_variant_past_the_bits_of_its_field_is_refused_at_the_field() {
    let (element, attr, rule) =
        rule_broken(r#"<sce:field id="code" sce:type="enum:nrc" sce:byte="0" sce:bit-size="5"/>"#);
    assert_eq!(
        (element.as_str(), attr.as_str()),
        ("field 'code' in codec 'narrow'", "sce:bit-size")
    );
    assert!(
        rule.contains("5 bits hold 0..31 of a uint8, which leaves out `"),
        "{rule}"
    );
}

/// The encode makes one test of a field that has a range and fewer bits than
/// its type: an end the range leaves open is the bits' own, and one it states is
/// the range's.
///
/// Turns red where `held_values` prints the bits' end over a stated one, or
/// drops them where a range is stated.
#[test]
fn a_range_leaves_an_open_end_to_the_bits() {
    let from_one = r#"<sce:field id="n" sce:type="uint16" sce:byte="0" sce:bit-size="12" sce:bit-offset="4" sce:range="1.."/>"#;
    let to_ten = r#"<sce:field id="n" sce:type="uint16" sce:byte="0" sce:bit-size="12" sce:bit-offset="4" sce:range="..10"/>"#;
    let rust = code(Language::Rust, MAY_FAIL, from_one);
    assert!(
        rust.contains("if !(1..=4095).contains(&src.n()) {"),
        "{rust}"
    );
    // The decode reads twelve bits, so the document's end is its one test.
    assert!(rust.contains("if n < 1 {"), "{rust}");
    let rust = code(Language::Rust, MAY_FAIL, to_ten);
    assert!(rust.contains("if src.n() > 10 {"), "{rust}");
    let c = code(Language::C11, MAY_FAIL, from_one);
    assert!(c.contains("_e_n < 1 || _e_n > 4095"), "{c}");
}

/// Turns red where a signed field's domain is its type's and not its bits'
/// (`value_domain_of`).
#[test]
fn a_range_of_a_signed_field_lies_in_its_bits() {
    let (_, attr, rule) = rule_broken(
        r#"<sce:field id="n" sce:type="int16" sce:byte="0" sce:bit-size="8" sce:range="..128"/>"#,
    );
    assert_eq!(attr, "sce:range");
    assert!(
        rule.contains("the end 128 is outside the values the field holds (-128..127)"),
        "{rule}"
    );
}

/// C11, Go, Kotlin and Swift print the test in the encode they print from the
/// codec's plan alone. A codec a form keeps on the template's encode, here a
/// `float32`, is refused by name there, the field and the form named; Rust, C++
/// and Python never keep one.
///
/// Turns red where `narrow_number_unprinted` is not among the refusals of
/// `codec_construct_refusal`: the template's encode writes the low bits.
#[test]
fn a_template_encode_does_not_write_a_codec_that_owes_the_test() {
    let fields = r#"<sce:field id="n" sce:type="uint16" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="reading" sce:type="float32" sce:byte="1" sce:bit-size="32"/>"#;
    for language in [
        Language::C11,
        Language::Go,
        Language::Kotlin,
        Language::Swift,
    ] {
        let detail = match compiled("narrow", &codec(MAY_FAIL, fields), language) {
            Err(ForgeError::Generate(boxed)) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("{language:?}: expected unsupported-feature, got {other:?}"),
            },
            Err(other) => panic!("{language:?}: expected a generate refusal, got {other:?}"),
            Ok(_) => panic!("{language:?}: the template's encode makes no test"),
        };
        assert!(
            detail.starts_with(&format!(
                "codec 'narrow': the field 'n' has fewer bits than its type, and a number they \
                 do not hold (docs/adr/0095, amendment of 2026-12-25) is refused by {language:?} \
                 (value-out-of-range) only in the encode it prints from a codec's plan"
            )) && detail.contains("'reading'"),
            "{language:?}: {detail}"
        );
    }
}
