// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229, D4: a value of a codec whose chain states which entries it
//! admits answers the entries of the chain, in the order the frame holds them,
//! and the entry each kept identity names, wherever the value holds the chain:
//! in a member of its own, or in the arm of the gate group that decides it with
//! another field (docs/adr/0065 §6 R4), whose arm may hold the entry a gate asks
//! for as its place among the others (R6a), hold the chain whole (R6b), or hold
//! none.
//!
//! Each document below holds one of those forms, and all of them one chain of
//! the tree's extension entry, which refuses an unknown entry that must be
//! understood and knows two identities: 0x12, whose identifier is all it is, and
//! 0x21, a number. Each is generated, compiled with every warning an error and
//! run: each frame of [`FRAMES`] is read by a participant, its entries and the two
//! kept entries are written out, and the value is encoded to the same bytes.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// The directory of the resources.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Go module the generated packages are of, by which they import one
/// another.
const GO_MODULE: &str = "example.com/sce-held";

/// The Python package the generated modules are of.
const PYTHON_PACKAGE: &str = "held";

/// The options the conformance run of `language` generates with: the capacities
/// of `tests/forge/conformance/deploy.yaml` (docs/adr/0077 §7), which bound the
/// zbuf of an extension entry, and the module a Go package is of.
fn options(language: Language) -> ForgeCompileOptions {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/conformance/deploy.yaml");
    let deployment = sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ForgeCompileOptions {
        codec_capacities: deployment.codec_capacities(),
        go_module_prefix: matches!(language, Language::Go).then(|| GO_MODULE.to_string()),
        ..ForgeCompileOptions::default()
    }
}

/// The entry codec of every chain and the arms of its body, documents of the
/// tree: `ext_id` at bits 0 to 3 of its header, the mark `M` at bit 4, the
/// encoding `enc` at bits 5 and 6, which selects its body (nothing, a number, a
/// byte string), and the flag `Z` that says another entry follows at bit 7.
const ENTRY: [&str; 4] = [
    "codec_zenoh_ext_unit",
    "codec_zenoh_ext_zint",
    "codec_zenoh_ext_zbuf",
    "codec_zenoh_ext_entry",
];

/// The chain in the arms of a group of its memberships, gated itself: the arm
/// with the entry 0x12 holds it as its place, and the other holds the chain
/// whole or none.
const PLACED: &str = "codec_held_as_its_place";

/// The chain in the arms of a group of its memberships, in every value: each
/// arm holds it whole, since the entry a gate asks for has a body.
const WHOLE: &str = "codec_held_whole";

/// The chain and a field one flag of the header decides together.
const FLAGGED: &str = "codec_held_with_a_field";

/// The chain in a member of its own, which a flag of the header decides.
const GATED: &str = "codec_held_where_a_flag_says";

/// The chain in a member of its own, in every value.
const ALONE: &str = "codec_held_alone";

/// The document of the codec named `name`, whose first byte is a header whose
/// flag `E` is at bit 7: the chain, present where `present_if` says, and the
/// fields `after`.
fn document(name: &str, present_if: &str, after: &str) -> (String, String) {
    (
        name.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="5"/>
      <sce:flag name="E" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="codec_zenoh_ext_entry" sce:byte="1"
                   max-depth="4"{present_if}
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">
      <sce:known id="0x02" mandatory="true" keep="marker"/>
      <sce:known id="0x21" mandatory="false" keep="number"/>
    </sce:tlv-chain>
{after}
  </datamodel>
</scxml>"#
        ),
    )
}

/// The five documents, by their codecs' names.
fn documents() -> [(String, String); 5] {
    let gated = "\n                   sce:present-if=\"header.E\"";
    let field = |id: &str, ty: &str, byte: u32, bits: u32, present_if: &str| {
        format!(
            r#"    <sce:field id="{id}" sce:type="{ty}" sce:byte="{byte}" sce:bit-size="{bits}"{present_if}/>"#
        )
    };
    let has = |id: &str| format!(" sce:present-if=\"extensions.has({id})\"");
    let lacks = |id: &str| format!(" sce:present-if=\"!extensions.has({id})\"");
    let told_apart = |id: &str| {
        [
            field("narrow", "uint8", 2, 8, &lacks(id)),
            field("wide", "uint16", 3, 16, &has(id)),
        ]
        .join("\n")
    };
    let trailer = field("trailer", "uint8", 2, 8, "");
    [
        document(PLACED, gated, &told_apart("0x12")),
        document(WHOLE, "", &told_apart("0x21")),
        document(
            FLAGGED,
            gated,
            &field("trailer", "uint8", 2, 8, " sce:present-if=\"header.E\""),
        ),
        document(GATED, gated, &trailer),
        document(ALONE, "", &trailer),
    ]
}

/// Each frame, by the codec that reads it, and what its reader answers: each
/// entry's identity, an `!` after one the read does not show, then the places of
/// the kept marker and the kept number, `-` where the value keeps none; or the
/// place of the entry the read refuses.
const FRAMES: [(&str, &[u8], &str); 20] = [
    // No chain, so neither identity.
    (PLACED, &[0x01, 0x07], "marker - number -"),
    // A chain without the marker, whole in the arm.
    (PLACED, &[0x81, 0x21, 0x05, 0x07], "21 marker - number 0"),
    // The marker alone, and first, amid and last of others.
    (PLACED, &[0x81, 0x12, 0x00, 0x09], "12 marker 0 number -"),
    (
        PLACED,
        &[0x81, 0x92, 0x21, 0x05, 0x00, 0x09],
        "12 21 marker 0 number 1",
    ),
    (
        PLACED,
        &[0x81, 0xA1, 0x05, 0x92, 0x21, 0x06, 0x00, 0x09],
        "21 12 21 marker 1 number 2",
    ),
    (
        PLACED,
        &[0x81, 0xA1, 0x05, 0x12, 0x00, 0x09],
        "21 12 marker 1 number 0",
    ),
    // The marker twice: the arm places the first, and the last is kept.
    (
        PLACED,
        &[0x81, 0x92, 0x12, 0x00, 0x09],
        "12 12 marker 1 number -",
    ),
    // An entry the chain does not know, which need not be understood.
    (
        PLACED,
        &[0x81, 0xA3, 0x05, 0x12, 0x00, 0x09],
        "23! 12 marker 1 number -",
    ),
    // One it does not know, which must be: the read refuses it where it stands.
    (PLACED, &[0x81, 0xA1, 0x05, 0x13, 0x07], "refused 1"),
    (WHOLE, &[0x01, 0x12, 0x07], "12 marker 0 number -"),
    (
        WHOLE,
        &[0x01, 0x21, 0x05, 0x00, 0x09],
        "21 marker - number 0",
    ),
    (
        WHOLE,
        &[0x01, 0xA1, 0x05, 0x92, 0x21, 0x06, 0x00, 0x09],
        "21 12 21 marker 1 number 2",
    ),
    (WHOLE, &[0x01, 0x13, 0x07], "refused 0"),
    (FLAGGED, &[0x01], "marker - number -"),
    (
        FLAGGED,
        &[0x81, 0xA1, 0x05, 0x12, 0x07],
        "21 12 marker 1 number 0",
    ),
    (FLAGGED, &[0x81, 0x92, 0x13, 0x07], "refused 1"),
    (GATED, &[0x01, 0x07], "marker - number -"),
    (
        GATED,
        &[0x81, 0xA1, 0x05, 0x12, 0x07],
        "21 12 marker 1 number 0",
    ),
    (
        ALONE,
        &[0x01, 0xA3, 0x05, 0x92, 0x21, 0x06, 0x07],
        "23! 12 21 marker 1 number 2",
    ),
    (ALONE, &[0x01, 0x13, 0x07], "refused 0"),
];

/// The folder of the project `dir` that a driver of `language` reads the
/// generated file `base` from: a Go file's is its package's, a Python file's
/// the package's of them all.
fn folder(dir: &Path, language: Language, base: &Path) -> PathBuf {
    match language {
        Language::Go => dir.join(base.file_stem().expect("a Go file has a stem")),
        Language::Python => dir.join(PYTHON_PACKAGE),
        Language::C11 | Language::Cpp | Language::Rust | Language::Kotlin | Language::Swift => {
            dir.to_path_buf()
        }
    }
}

/// The five documents and the entry codec's, written to `dir`, and every file
/// of each for `language`, written to its [`folder`]; answers the names of the
/// five codecs.
fn generate(dir: &Path, language: Language) -> Vec<String> {
    for stem in ENTRY {
        let file = format!("{stem}.scxml");
        std::fs::copy(resources().join(&file), dir.join(&file))
            .unwrap_or_else(|e| panic!("copy {stem}: {e}"));
    }
    let documents = documents();
    for (name, text) in &documents {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a document");
    }
    let names: Vec<String> = documents.into_iter().map(|(name, _)| name).collect();
    for stem in ENTRY.into_iter().chain(names.iter().map(String::as_str)) {
        let path = dir.join(format!("{stem}.scxml"));
        let output = compile_forge_file(&path, language, &[], &options(language))
            .unwrap_or_else(|e| panic!("{stem} generates for {language:?}: {:?}", e.error));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .expect("a generated file has a name");
            let folder = folder(dir, language, Path::new(base));
            std::fs::create_dir_all(&folder).expect("make the folder of a generated file");
            std::fs::write(folder.join(base), code).expect("write a generated file");
        }
    }
    names
}

/// The lines a reader of the frames prints: each frame's codec, its number and
/// what [`FRAMES`] says it answers.
fn expected() -> Vec<String> {
    FRAMES
        .iter()
        .enumerate()
        .map(|(at, (codec, _, said))| format!("{codec} {at}: {said}"))
        .collect()
}

/// `bytes` as the elements of an array, or of a list in Go or Python.
fn listed(bytes: &[u8]) -> String {
    let each: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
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

/// The C11 reader of each frame of [`FRAMES`] by its codec.
fn c11_driver(codecs: &[String]) -> String {
    let mut out = String::from("#include <stdio.h>\n#include <string.h>\n\n");
    for codec in codecs {
        writeln!(out, "#include \"{codec}.h\"").expect("write to a string");
    }
    out.push_str("\nstatic int failures = 0;\n");
    for codec in codecs {
        let upper = codec.to_uppercase();
        let entry = format!("{codec}_extensions_entry");
        write!(
            out,
            r#"
static void place_in_{codec}(const char *what, const {codec}_t *value, const {entry}_t *kept) {{
    if (kept == NULL) {{
        printf("%s -", what);
        return;
    }}
    for (size_t i = 0; i < {entry}_count(value); ++i) {{
        if ({entry}_at(value, i) == kept) {{
            printf("%s %zu", what, i);
            return;
        }}
    }}
    printf("%s is no entry of the chain", what);
}}

static void read_{codec}(int at, const uint8_t *in, size_t len) {{
    static {codec}_t value;
    static uint8_t written[{upper}_MAX_BYTES];
    size_t n = 0;
    sce_forge_refused_entry_t refused;
    sce_forge_cursor_t c = sce_forge_cursor_init(in, len);
    memset(&value, 0, sizeof value);
    memset(&refused, 0, sizeof refused);
    const sce_forge_codec_status_t read = {codec}_decode_admitting(&c, &value, NULL, &refused);
    printf("{codec} %d: ", at);
    if (read == SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED) {{
        printf("refused %zu\n", refused.entry);
        return;
    }}
    if (read != SCE_FORGE_CODEC_OK || sce_forge_cursor_remaining(&c) != 0U) {{
        printf("not read (%d)\n", (int)read);
        ++failures;
        return;
    }}
    for (size_t i = 0; i < {entry}_count(&value); ++i) {{
        const {entry}_t *entry = {entry}_at(&value, i);
        if (entry == NULL) {{
            printf("no entry at %zu ", i);
            ++failures;
            continue;
        }}
        printf("%02x%s ", (unsigned)(entry->header & 0x7Fu), {codec}_extensions_shows(entry) ? "" : "!");
    }}
    if ({entry}_at(&value, {entry}_count(&value)) != NULL) {{
        printf("an entry past the last ");
        ++failures;
    }}
    place_in_{codec}("marker", &value, {codec}_kept_marker(&value));
    printf(" ");
    place_in_{codec}("number", &value, {codec}_kept_number(&value));
    printf("\n");
    if ({codec}_encode_to_buf(&value, written, sizeof written, &n) != SCE_FORGE_CODEC_OK || n != len ||
        memcmp(written, in, len) != 0) {{
        printf("{codec} %d encodes otherwise\n", at);
        ++failures;
    }}
}}
"#
        )
        .expect("write to a string");
    }
    out.push_str("\nint main(void) {\n");
    for (at, (codec, frame, _)) in FRAMES.iter().enumerate() {
        writeln!(
            out,
            "    {{\n        static const uint8_t frame[] = {{{}}};\n        \
             read_{codec}({at}, frame, sizeof frame);\n    }}",
            listed(frame)
        )
        .expect("write to a string");
    }
    out.push_str("    return failures == 0 ? 0 : 1;\n}\n");
    out
}

/// A C11 value answers the entries of its chain by a count and by the entry at
/// a place, wherever it holds the chain, the entry it holds as its place among
/// them, and what it keeps is one of them.
///
/// Turns red where `held_entries` of `c11_source.rs` reads a chain a group holds
/// off a member of its own, which the value has none of; where
/// `Group::held_entries` reads an arm that places an entry as one that holds the
/// chain whole, or an arm that may hold none as one that always does; or where
/// `at_body` of `c11_admission.rs` leaves out the entry held as its place, or
/// answers another before or after it.
#[test]
fn a_c11_value_answers_the_entries_of_its_chain_wherever_it_holds_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codecs = generate(dir.path(), Language::C11);
    std::fs::write(dir.path().join("driver.c"), c11_driver(&codecs)).expect("write the driver");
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
/// calls: a template over the codec, whose class answers all it asks.
const CPP_READER: &str = r#"
#include <cstdint>
#include <cstdio>
#include <vector>

namespace {

int failures = 0;

template <class Entries, class Entry>
void place(const char* what, const Entries& entries, const Entry* kept) {
    if (kept == nullptr) {
        std::printf("%s -", what);
        return;
    }
    for (std::size_t i = 0; i < entries.size(); ++i) {
        if (&entries[i] == kept) {
            std::printf("%s %zu", what, i);
            return;
        }
    }
    std::printf("%s is no entry of the chain", what);
}

template <class Codec> void read(const char* name, int at, const std::vector<std::uint8_t>& frame) {
    std::printf("%s %d: ", name, at);
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    ::SCE::Forge::RefusedEntry refused{};
    const auto value = Codec::decode_admitting(cursor, nullptr, &refused);
    if (!value.has_value()) {
        if (value.error() == ::SCE::Forge::CodecError::ChainEntryRefused) {
            std::printf("refused %zu\n", refused.entry);
        } else {
            std::printf("not read (%d)\n", static_cast<int>(value.error()));
            ++failures;
        }
        return;
    }
    const auto entries = value->chain_entries_extensions();
    std::size_t walked = 0;
    for (const auto& entry : entries) {
        if (&entry != &entries[walked]) {
            std::printf("another entry at %zu ", walked);
            ++failures;
        }
        ++walked;
        std::printf("%02x%s ", static_cast<unsigned>(entry.header() & 0x7Fu),
                    Codec::chain_shows_extensions(entry) ? "" : "!");
    }
    if (walked != entries.size() || entries.empty() != (walked == 0) || cursor.remaining() != 0) {
        std::printf("%zu entries of %zu, %zu bytes left ", walked, entries.size(), cursor.remaining());
        ++failures;
    }
    place("marker", entries, value->kept_marker());
    std::printf(" ");
    place("number", entries, value->kept_number());
    std::printf("\n");
    std::vector<std::uint8_t> written;
    ::SCE::Forge::VectorSink sink(written);
    if (value->encode(sink).has_value() || written != frame) {
        std::printf("%s %d encodes otherwise\n", name, at);
        ++failures;
    }
}

}  // namespace

"#;

/// The C++ reader of each frame of [`FRAMES`] by its codec.
fn cpp_driver(codecs: &[String]) -> String {
    let mut out = String::new();
    for codec in codecs {
        writeln!(out, "#include \"{codec}.h\"").expect("write to a string");
    }
    out.push_str(CPP_READER);
    out.push_str("int main() {\n");
    for (at, (codec, frame, _)) in FRAMES.iter().enumerate() {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(
            out,
            "    read<::SCE::Generated::{class}::{class}>(\"{codec}\", {at}, {{{}}});",
            listed(frame)
        )
        .expect("write to a string");
    }
    out.push_str("    return failures == 0 ? 0 : 1;\n}\n");
    out
}

/// A C++ value answers the entries of its chain in one form wherever it holds
/// the chain, the entry it holds as its place among them, and what it keeps is
/// one of them.
///
/// Turns red where `entries_read` of `cpp_source.rs` reads a chain a group holds
/// by an accessor of its own, which the value has none of, or leaves out an arm
/// of the group that holds it; or where `ChainEntries` of
/// `sce/forge/membership.h` leaves out the entry held as its place, answers
/// another before or after it, or answers it at another address each time.
#[test]
fn a_cpp_value_answers_the_entries_of_its_chain_wherever_it_holds_it() {
    let Some(gxx) = require_or_skip("g++", "compile and run the C++ readers of a chain") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codecs = generate(dir.path(), Language::Cpp);
    std::fs::write(dir.path().join("driver.cpp"), cpp_driver(&codecs)).expect("write the driver");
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
fn go_driver(codecs: &[String]) -> String {
    let mut out = String::from(
        "package main\n\nimport (\n\t\"bytes\"\n\t\"errors\"\n\t\"fmt\"\n\t\"os\"\n\n\
         \t\"github.com/newmassrael/sce-forge-runtime/codec\"\n\n",
    );
    for codec in codecs {
        writeln!(out, "\t\"{GO_MODULE}/{codec}\"").expect("write to a string");
    }
    out.push_str(
        r#")

var failed bool

// place says which of count entries the one kept is, as is says it of each.
func place(count int, none bool, is func(int) bool) string {
	if none {
		return "-"
	}
	for i := 0; i < count; i++ {
		if is(i) {
			return fmt.Sprint(i)
		}
	}
	return "is no entry of the chain"
}
"#,
    );
    for codec in codecs {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        write!(
            out,
            r#"
func read_{codec}(at int, frame []byte) {{
	fmt.Printf("{codec} %d: ", at)
	cursor := codec.NewSceCursor(frame)
	var refused codec.RefusedEntry
	value, err := {codec}.Decode{class}Admitting(&cursor, nil, &refused)
	if errors.Is(err, codec.ErrChainEntryRefused) {{
		fmt.Printf("refused %d\n", refused.Entry)
		return
	}}
	if err != nil || cursor.Remaining() != 0 {{
		fmt.Printf("not read (%v)\n", err)
		failed = true
		return
	}}
	entries := value.ChainEntriesExtensions()
	for _, entry := range entries {{
		mark := "!"
		if {codec}.ChainShowsExtensions(entry) {{
			mark = ""
		}}
		fmt.Printf("%02x%s ", entry.Header()&0x7f, mark)
	}}
	marker, number := value.KeptMarker(), value.KeptNumber()
	fmt.Printf("marker %s number %s\n",
		place(len(entries), marker == nil, func(i int) bool {{ return entries[i] == marker }}),
		place(len(entries), number == nil, func(i int) bool {{ return entries[i] == number }}))
	var written []byte
	if err := value.Encode(codec.NewBytesSink(&written)); err != nil || !bytes.Equal(written, frame) {{
		fmt.Printf("{codec} %d encodes otherwise (%v)\n", at, err)
		failed = true
	}}
}}
"#
        )
        .expect("write to a string");
    }
    out.push_str("\nfunc main() {\n");
    for (at, (codec, frame, _)) in FRAMES.iter().enumerate() {
        writeln!(out, "\tread_{codec}({at}, []byte{{{}}})", listed(frame))
            .expect("write to a string");
    }
    out.push_str("\tif failed {\n\t\tos.Exit(1)\n\t}\n}\n");
    out
}

/// A Go value answers the entries of its chain wherever it holds it, and what it
/// keeps is one of them: off the arm of the group that decides the chain with
/// another field, where its value is printed from its plan, and off a field of
/// its own where a chain's entries decide a group, which the template's value
/// holds each member of apart.
///
/// Turns red where `chain_read` of `go_source.rs` reads a chain a group holds by a
/// method of its own, which the value has none of.
#[test]
fn a_go_value_answers_the_entries_of_its_chain_wherever_it_holds_it() {
    let Some(go) = require_or_skip("go", "build and run the Go readers of a chain") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codecs = generate(dir.path(), Language::Go);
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
    std::fs::write(dir.path().join("main.go"), go_driver(&codecs)).expect("write the driver");
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    lines_of(vet, dir.path(), "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    assert_eq!(lines_of(driver, dir.path(), "the Go driver"), expected());
}

/// The Python reader of the frames of [`FRAMES`], but for the imports and the
/// calls: a function over the module of a codec and its class.
const PYTHON_READER: &str = r#"
failed = False


def place(entries, kept):
    """Where the entry the value keeps stands among its entries, `-` where it keeps
    none. The entry is the last of its identity, so none after it equals it."""
    if kept is None:
        return "-"
    return str(max((i for i, entry in enumerate(entries) if entry == kept), default="no entry"))


def read(name, module, codec, at, frame):
    global failed
    cursor = SceCursor(frame)
    try:
        value = codec.decode_admitting(cursor)
    except ChainEntryRefused as refused:
        print(f"{name} {at}: refused {refused.entry.entry}")
        return
    entries = value.chain_entries_extensions()
    said = "".join(
        f"{entry.header & 0x7F:02x}{'' if module.chain_shows_extensions(entry) else '!'} "
        for entry in entries
    )
    said += f"marker {place(entries, value.kept_marker())} "
    said += f"number {place(entries, value.kept_number())}"
    print(f"{name} {at}: {said}")
    if cursor.remaining() != 0 or value.encode_to_bytes() != frame:
        print(f"{name} {at} encodes otherwise")
        failed = True


"#;

/// The Python reader of each frame of [`FRAMES`] by its codec.
fn python_driver(codecs: &[String]) -> String {
    let mut out = String::from(
        "import sys\n\nfrom sce_forge_runtime.codec import ChainEntryRefused, SceCursor\n\n",
    );
    for codec in codecs {
        writeln!(out, "from {PYTHON_PACKAGE} import {codec}").expect("write to a string");
    }
    out.push_str(PYTHON_READER);
    for (at, (codec, frame, _)) in FRAMES.iter().enumerate() {
        let class = sce_build::filters::to_pascal_case(codec.to_string());
        writeln!(
            out,
            "read(\"{codec}\", {codec}, {codec}.{class}, {at}, bytes([{}]))",
            listed(frame)
        )
        .expect("write to a string");
    }
    out.push_str("sys.exit(1 if failed else 0)\n");
    out
}

/// A Python value answers the entries of its chain wherever it holds it, and what
/// it keeps equals one of them: the entry it holds as its place is made anew each
/// time the entries are read.
///
/// Turns red where `chain_entries` of `python_source.rs` reads a chain a group
/// holds by an attribute of its own, or leaves out an arm of the group that holds
/// it.
#[test]
fn a_python_value_answers_the_entries_of_its_chain_wherever_it_holds_it() {
    let Some(python) = require_or_skip("python3", "run the Python readers of a chain") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codecs = generate(dir.path(), Language::Python);
    let package = dir.path().join(PYTHON_PACKAGE);
    std::fs::write(package.join("__init__.py"), "").expect("write __init__.py");
    std::fs::write(dir.path().join("driver.py"), python_driver(&codecs)).expect("write the driver");
    let mut driver = Command::new(python);
    driver
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", backend("python/forge-runtime"));
    assert_eq!(
        lines_of(driver, dir.path(), "the Python driver"),
        expected()
    );
}
