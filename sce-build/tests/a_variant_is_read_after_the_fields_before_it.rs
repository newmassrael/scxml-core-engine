// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0095, §2: the fields of a codec that lie at the bytes they name are
//! read there, and what follows them begins where the last of them ends. A
//! variant is what follows them, whether its tag is one of them or a byte peeked
//! after them, and whether the last of them is of fixed size or a byte string of
//! the length another states.
//!
//! Two documents of the conformance corpus hold one of those forms each. Each is
//! generated, compiled with every warning an error and run: every frame of
//! [`FRAMES`] is refused at each length short of its own as one more bytes
//! complete, is read with a byte of the next frame after it, which is left, and
//! is encoded to the same bytes.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// A codec of fields of fixed size before a peeked variant.
const PEEKED: &str = "codec_variant_peek_after_fixed";

/// A codec of a byte string whose length a field states before a variant a field
/// before it names the arm of.
const COUNTED: &str = "codec_variant_after_counted";

/// The codecs of the arms of both, and then both.
const DOCUMENTS: [&str; 4] = ["codec_peek_arm_a", "codec_peek_arm_b", PEEKED, COUNTED];

/// Each frame, by the codec that reads it.
const FRAMES: [(&str, &[u8]); 7] = [
    // The byte after the three of the codec's own names the arm, and the first
    // of its own, whose bit 0 says otherwise in the last two, does not.
    (PEEKED, &[0x00, 0x12, 0x34, 0x00, 0x05]),
    (PEEKED, &[0x80, 0x00, 0x01, 0x01, 0x56, 0x78]),
    (PEEKED, &[0x01, 0xFF, 0xFF, 0xFE, 0x00]),
    (PEEKED, &[0x00, 0x00, 0x00, 0xFF, 0x00, 0x00]),
    // No byte of the string, one, and as many as it holds.
    (COUNTED, &[0x00, 0x00, 0x00, 0x05]),
    (COUNTED, &[0x81, 0x01, 0xAA, 0x01, 0x12, 0x34]),
    (COUNTED, &[0x7E, 0x08, 1, 2, 3, 4, 5, 6, 7, 8, 0xFE, 0xFF]),
];

/// The Go module the generated packages are of, by which they import one
/// another.
const GO_MODULE: &str = "example.com/sce-prefix";

/// The Python package the generated modules are of.
const PYTHON_PACKAGE: &str = "prefix";

/// Every file of [`DOCUMENTS`] for `language`, written below `dir`: a Go file in
/// the folder of its package, a Python file in that of the package of them all.
fn generate(dir: &Path, language: Language) {
    let options = ForgeCompileOptions {
        go_module_prefix: matches!(language, Language::Go).then(|| GO_MODULE.to_string()),
        ..ForgeCompileOptions::default()
    };
    for (stem, name, code) in generated(language, &options) {
        let folder = match language {
            Language::Go => dir.join(stem),
            Language::Python => dir.join(PYTHON_PACKAGE),
            Language::C11 | Language::Cpp | Language::Rust | Language::Kotlin | Language::Swift => {
                dir.to_path_buf()
            }
        };
        std::fs::create_dir_all(&folder).expect("make the folder of a generated file");
        std::fs::write(folder.join(name), code).expect("write a generated file");
    }
}

/// Every file of [`DOCUMENTS`] for `language`: its document, its name and its
/// text.
fn generated(
    language: Language,
    options: &ForgeCompileOptions,
) -> Vec<(&'static str, String, String)> {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
    let mut files = Vec::new();
    for stem in DOCUMENTS {
        let path = resources.join(format!("{stem}.scxml"));
        let output = compile_forge_file(&path, language, &[], options)
            .unwrap_or_else(|e| panic!("{stem} generates for {language:?}: {:?}", e.error));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .expect("a generated file has a name")
                .to_string_lossy()
                .into_owned();
            files.push((stem, base, code));
        }
    }
    files
}

/// The lines a reader of the frames prints: of each frame, how many lengths short
/// of its own were refused, how many bytes the read left of the one after it, and
/// the bytes the value is encoded to.
fn expected() -> Vec<String> {
    FRAMES
        .iter()
        .enumerate()
        .map(|(at, (codec, frame))| {
            let bytes: String = frame.iter().map(|b| format!("{b:02x}")).collect();
            format!("{codec} {at}: {} short, 1 left, {bytes}", frame.len())
        })
        .collect()
}

/// `frame` and a byte of the next one, as the elements of an array, or of a list
/// in Go or Python.
fn listed(frame: &[u8]) -> String {
    let each: Vec<String> = frame
        .iter()
        .chain([&0xEE])
        .map(|b| format!("0x{b:02x}"))
        .collect();
    each.join(", ")
}

/// Run `command` in `dir`, which must succeed: the lines it printed.
fn lines_of(mut command: Command, dir: &Path, what: &str) -> Vec<String> {
    let run = command
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("{what} runs: {e}"));
    assert!(
        run.status.success(),
        "{what} fails:\n{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// A path of the tree's `backends`, whole.
fn backend(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Run `compiler` over `source` of `dir` with `arguments` and run what it makes:
/// the lines it printed.
fn compile_and_run(dir: &Path, compiler: &str, source: &str, arguments: &[&str]) -> Vec<String> {
    let binary = dir.join("driver");
    let compiled = Command::new(compiler)
        .args(["-Wall", "-Wextra", "-Wpedantic", "-Werror", "-I", "."])
        .args(arguments)
        .arg(source)
        .arg("-o")
        .arg(&binary)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("{compiler} runs: {e}"));
    assert!(
        compiled.status.success(),
        "{source} does not compile against the generated code:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    lines_of(Command::new(&binary), dir, source)
}

/// The Rust reader of the frames of [`FRAMES`], but for the calls: each frame read
/// by its codec's value, which is encoded again, and by its view, which is not.
const RUST_READER: &str = r#"
use ::sce_forge_runtime::codec::{CodecError, SceCursor, VecSink};

macro_rules! read {
    ($codec:ty, $view:ty, $name:expr, $at:expr, $frame:expr) => {{
        let frame: &[u8] = $frame;
        let short_of = (0..frame.len() - 1)
            .filter(|&cut| {
                let read = <$codec>::decode(&mut SceCursor::new(&frame[..cut]));
                matches!(read, Err(CodecError::NeedMoreBytes))
            })
            .count();
        let mut cursor = SceCursor::new(frame);
        match <$codec>::decode(&mut cursor) {
            Ok(value) => {
                let mut written = Vec::new();
                let encoded = value.encode(&mut VecSink::new(&mut written)).is_ok();
                let written: String = written.iter().map(|b| format!("{b:02x}")).collect();
                println!(
                    "{} {}: {short_of} short, {} left, {}",
                    $name,
                    $at,
                    cursor.remaining(),
                    if encoded { written } else { "not encoded".to_string() }
                );
            }
            Err(refused) => println!("{} {}: not read ({refused:?})", $name, $at),
        }
        let short_of = (0..frame.len() - 1)
            .filter(|&cut| {
                let read = <$view>::decode(&mut SceCursor::new(&frame[..cut]));
                matches!(read, Err(CodecError::NeedMoreBytes))
            })
            .count();
        let mut cursor = SceCursor::new(frame);
        let read = <$view>::decode(&mut cursor).map(|_| cursor.remaining());
        println!("{} {} view: {short_of} short, {read:?} left", $name, $at);
    }};
}

"#;

/// A Rust decode reads the fields before a variant and the arm after them, as its
/// value and as its view.
///
/// Turns red where `forge_rust_codec_decode_body.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, or
/// takes the bytes of the fields of fixed size alone, which refuses every frame
/// whose byte string holds a byte as short.
#[test]
fn a_rust_variant_is_read_after_the_fields_before_it() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust readers of a variant")
    else {
        return;
    };
    let options = ForgeCompileOptions {
        views: true,
        ..ForgeCompileOptions::default()
    };
    let mut driver = String::new();
    for (stem, _, code) in generated(Language::Rust, &options) {
        writeln!(driver, "#[allow(dead_code)]\npub mod {stem} {{\n{code}\n}}")
            .expect("write to a string");
    }
    driver.push_str(RUST_READER);
    driver.push_str("fn main() {\n");
    for (at, (codec, frame)) in FRAMES.iter().enumerate() {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(
            driver,
            "    read!({codec}::{class}, {codec}::{class}View, \"{codec}\", {at}, &[{}]);",
            listed(frame)
        )
        .expect("write to a string");
    }
    driver.push_str("}\n");
    let dir = tempfile::tempdir().expect("a scratch folder");
    std::fs::write(dir.path().join("driver.rs"), driver).expect("write the driver");
    let binary = dir.path().join("driver");
    let compiled = Command::new(rustc)
        .args(["--edition", "2021", "-D", "warnings", "driver.rs", "-o"])
        .arg(&binary)
        .args(common::rust_runtime::rustc_flags(
            &dir.path().join("runtime"),
        ))
        .current_dir(dir.path())
        .output()
        .expect("rustc runs");
    assert!(
        compiled.status.success(),
        "driver.rs does not compile against the generated code:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let both: Vec<String> = expected()
        .into_iter()
        .zip(FRAMES.iter().enumerate())
        .flat_map(|(value, (at, (codec, frame)))| {
            let view = format!("{codec} {at} view: {} short, Ok(1) left", frame.len());
            [value, view]
        })
        .collect();
    assert_eq!(
        lines_of(Command::new(&binary), dir.path(), "driver.rs"),
        both
    );
}

/// The C11 reader of each frame of [`FRAMES`] by its codec.
fn c11_driver() -> String {
    let mut out = String::from("#include <stdio.h>\n#include <string.h>\n\n");
    for codec in [PEEKED, COUNTED] {
        writeln!(out, "#include \"{codec}.h\"").expect("write to a string");
    }
    for codec in [PEEKED, COUNTED] {
        let upper = codec.to_uppercase();
        write!(
            out,
            r#"
static void read_{codec}(int at, const uint8_t *in, size_t len) {{
    static {codec}_t value;
    static uint8_t written[{upper}_MAX_BYTES];
    size_t short_of = 0;
    size_t n = 0;
    for (size_t cut = 0; cut + 1U < len; ++cut) {{
        sce_forge_cursor_t c = sce_forge_cursor_init(in, cut);
        if ({codec}_decode(&c, &value) == SCE_FORGE_CODEC_NEED_MORE_BYTES) {{
            ++short_of;
        }}
    }}
    sce_forge_cursor_t c = sce_forge_cursor_init(in, len);
    memset(&value, 0, sizeof value);
    const sce_forge_codec_status_t read = {codec}_decode(&c, &value);
    if (read != SCE_FORGE_CODEC_OK) {{
        printf("{codec} %d: not read (%d)\n", at, (int)read);
        return;
    }}
    printf("{codec} %d: %zu short, %zu left, ", at, short_of, sce_forge_cursor_remaining(&c));
    if ({codec}_encode_to_buf(&value, written, sizeof written, &n) != SCE_FORGE_CODEC_OK) {{
        printf("not encoded");
    }}
    for (size_t i = 0; i < n; ++i) {{
        printf("%02x", (unsigned)written[i]);
    }}
    printf("\n");
}}
"#
        )
        .expect("write to a string");
    }
    out.push_str("\nint main(void) {\n");
    for (at, (codec, frame)) in FRAMES.iter().enumerate() {
        writeln!(
            out,
            "    {{\n        static const uint8_t frame[] = {{{}}};\n        \
             read_{codec}({at}, frame, sizeof frame);\n    }}",
            listed(frame)
        )
        .expect("write to a string");
    }
    out.push_str("    return 0;\n}\n");
    out
}

/// A C11 decode holds the fields before a variant and reads the arm after them.
///
/// Turns red where the decode of `codec.h.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, which
/// are empty (the members keep what they held, and the tag is peeked off the
/// first of them), or moves its cursor past the fields of fixed size alone.
#[test]
fn a_c11_variant_is_read_after_the_fields_before_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    generate(dir.path(), Language::C11);
    std::fs::write(dir.path().join("driver.c"), c11_driver()).expect("write the driver");
    let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let includes = ["c/forge-runtime/include", "c/runtime/include"]
        .map(|folder| format!("-I{}", backend(folder).display()));
    let mut arguments = vec!["-std=c11", "-Wconversion", "-Wsign-conversion"];
    arguments.extend(includes.iter().map(String::as_str));
    assert_eq!(
        compile_and_run(dir.path(), &compiler, "driver.c", &arguments),
        expected()
    );
}

/// The C++ reader of the frames of [`FRAMES`], but for the includes and the
/// calls: a template over the codec.
const CPP_READER: &str = r#"
#include <cstdint>
#include <cstdio>
#include <vector>

template <class Codec> void read(const char* name, int at, const std::vector<std::uint8_t>& frame) {
    std::size_t short_of = 0;
    for (std::size_t cut = 0; cut + 1U < frame.size(); ++cut) {
        ::SCE::Forge::SceCursor cursor(frame.data(), cut);
        const auto value = Codec::decode(cursor);
        if (!value.has_value() && value.error() == ::SCE::Forge::CodecError::NeedMoreBytes) {
            ++short_of;
        }
    }
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const auto value = Codec::decode(cursor);
    if (!value.has_value()) {
        std::printf("%s %d: not read (%d)\n", name, at, static_cast<int>(value.error()));
        return;
    }
    std::printf("%s %d: %zu short, %zu left, ", name, at, short_of, cursor.remaining());
    std::vector<std::uint8_t> written;
    ::SCE::Forge::VectorSink sink(written);
    if (value->encode(sink).has_value()) {
        std::printf("not encoded");
    }
    for (const std::uint8_t byte : written) {
        std::printf("%02x", static_cast<unsigned>(byte));
    }
    std::printf("\n");
}

"#;

/// A C++ decode reads the fields before a variant and the arm after them.
///
/// Turns red where the decode of `codec.h.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, which
/// are empty (the value is made of locals declared nowhere), or by the bytes of
/// fixed size alone.
#[test]
fn a_cpp_variant_is_read_after_the_fields_before_it() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ readers of a variant") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    generate(dir.path(), Language::Cpp);
    let mut driver = String::new();
    for codec in [PEEKED, COUNTED] {
        writeln!(driver, "#include \"{codec}.h\"").expect("write to a string");
    }
    driver.push_str(CPP_READER);
    driver.push_str("int main() {\n");
    for (at, (codec, frame)) in FRAMES.iter().enumerate() {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(
            driver,
            "    read<::SCE::Generated::{class}::{class}>(\"{codec}\", {at}, {{{}}});",
            listed(frame)
        )
        .expect("write to a string");
    }
    driver.push_str("    return 0;\n}\n");
    std::fs::write(dir.path().join("driver.cpp"), driver).expect("write the driver");
    let runtime = backend("cpp/forge-runtime/include").display().to_string();
    assert_eq!(
        compile_and_run(
            dir.path(),
            &gxx.display().to_string(),
            "driver.cpp",
            &["-std=c++17", "-I", &runtime]
        ),
        expected()
    );
}

/// The Go reader of each frame of [`FRAMES`] by its codec.
fn go_driver() -> String {
    let mut out = String::from(
        "package main\n\nimport (\n\t\"errors\"\n\t\"fmt\"\n\n\
         \t\"github.com/newmassrael/sce-forge-runtime/codec\"\n\n",
    );
    for codec in [PEEKED, COUNTED] {
        writeln!(out, "\t\"{GO_MODULE}/{codec}\"").expect("write to a string");
    }
    out.push_str(")\n");
    for codec in [PEEKED, COUNTED] {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        write!(
            out,
            r#"
func read_{codec}(at int, frame []byte) {{
	short := 0
	for cut := 0; cut+1 < len(frame); cut++ {{
		cursor := codec.NewSceCursor(frame[:cut])
		if _, err := {codec}.Decode{class}(&cursor); errors.Is(err, codec.ErrNeedMoreBytes) {{
			short++
		}}
	}}
	cursor := codec.NewSceCursor(frame)
	value, err := {codec}.Decode{class}(&cursor)
	if err != nil {{
		fmt.Printf("{codec} %d: not read (%v)\n", at, err)
		return
	}}
	var written []byte
	if err := value.Encode(codec.NewBytesSink(&written)); err != nil {{
		fmt.Printf("{codec} %d: not encoded (%v)\n", at, err)
		return
	}}
	fmt.Printf("{codec} %d: %d short, %d left, %x\n", at, short, cursor.Remaining(), written)
}}
"#
        )
        .expect("write to a string");
    }
    out.push_str("\nfunc main() {\n");
    for (at, (codec, frame)) in FRAMES.iter().enumerate() {
        writeln!(out, "\tread_{codec}({at}, []byte{{{}}})", listed(frame))
            .expect("write to a string");
    }
    out.push_str("}\n");
    out
}

/// A Go decode reads the fields before a variant and the arm after them.
///
/// Turns red where the decode of `codec.go.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, which
/// are empty (the value is made of locals declared nowhere), or by the bytes of
/// fixed size alone.
#[test]
fn a_go_variant_is_read_after_the_fields_before_it() {
    let Some(go) = require_or_skip("go", "build and run the Go readers of a variant") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    generate(dir.path(), Language::Go);
    std::fs::write(
        dir.path().join("go.mod"),
        format!(
            "module {GO_MODULE}\n\n\
             go 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            backend("go/forge-runtime").display()
        ),
    )
    .expect("write go.mod");
    std::fs::write(dir.path().join("main.go"), go_driver()).expect("write the driver");
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    lines_of(vet, dir.path(), "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    assert_eq!(lines_of(driver, dir.path(), "the Go driver"), expected());
}

/// The Python reader of the frames of [`FRAMES`], but for the imports and the
/// calls.
const PYTHON_READER: &str = r#"

def read(name, codec, at, frame):
    short = 0
    for cut in range(len(frame) - 1):
        try:
            codec.decode(SceCursor(frame[:cut]))
        except NeedMoreBytes:
            short += 1
    cursor = SceCursor(frame)
    value = codec.decode(cursor)
    print(f"{name} {at}: {short} short, {cursor.remaining()} left, {value.encode_to_bytes().hex()}")


"#;

/// A Python decode reads the fields before a variant and the arm after them.
///
/// Turns red where the decode of `codec.py.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, which
/// are empty (the value is made of names bound nowhere), or by the bytes of fixed
/// size alone.
#[test]
fn a_python_variant_is_read_after_the_fields_before_it() {
    let Some(python) = require_or_skip("python3", "run the Python readers of a variant") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    generate(dir.path(), Language::Python);
    std::fs::write(dir.path().join(PYTHON_PACKAGE).join("__init__.py"), "")
        .expect("write __init__.py");
    let mut driver =
        String::from("from sce_forge_runtime.codec import NeedMoreBytes, SceCursor\n\n");
    for codec in [PEEKED, COUNTED] {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(driver, "from {PYTHON_PACKAGE}.{codec} import {class}")
            .expect("write to a string");
    }
    driver.push_str(PYTHON_READER);
    for (at, (codec, frame)) in FRAMES.iter().enumerate() {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(
            driver,
            "read(\"{codec}\", {class}, {at}, bytes([{}]))",
            listed(frame)
        )
        .expect("write to a string");
    }
    std::fs::write(dir.path().join("driver.py"), driver).expect("write the driver");
    let mut command = Command::new(python);
    command
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", backend("python/forge-runtime"));
    assert_eq!(
        lines_of(command, dir.path(), "the Python driver"),
        expected()
    );
}

/// A Kotlin decode reads each field before a variant into a local, moves its
/// cursor past them all and then reads the tag.
///
/// Turns red where the decode of `codec.kt.jinja2` reads the fields before a
/// variant by the statements of the path the codec's layout does not take, or
/// moves its cursor past the fields of fixed size alone. The conformance run of
/// the backend compiles both codecs and runs their cases.
#[test]
fn a_kotlin_variant_is_read_after_the_fields_before_it() {
    let files = generated(Language::Kotlin, &ForgeCompileOptions::default());
    let in_order = |codec: &str, statements: &[&str]| {
        let (_, _, text) = files
            .iter()
            .find(|(stem, _, _)| *stem == codec)
            .unwrap_or_else(|| panic!("{codec} has a Kotlin file"));
        let mut from = text
            .find("fun decode(cursor: SceCursor)")
            .unwrap_or_else(|| panic!("{codec} has a decode:\n{text}"));
        for statement in statements {
            from += text[from..].find(statement).unwrap_or_else(|| {
                panic!("the decode of {codec} has no `{statement}` in its place:\n{text}")
            });
        }
    };
    in_order(
        PEEKED,
        &[
            "val header = ",
            "val seq = ",
            "if (!cursor.advance(3))",
            "val _peekRaw = cursor.peekSlice(1)",
            "= when (",
        ],
    );
    in_order(
        COUNTED,
        &[
            "val header = ",
            "val len = ",
            "val label = ",
            "var _consumed = 2",
            "if (!cursor.advance(_consumed))",
            "= when (",
        ],
    );
}
