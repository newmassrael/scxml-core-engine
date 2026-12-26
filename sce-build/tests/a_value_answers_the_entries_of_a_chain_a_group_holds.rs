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
use sce_build::{compile_forge_file, ForgeCompileOptions};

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

/// The five documents and the entry codec's, written to `dir`, and every file
/// of each for `language`, written to `dir` beside them; answers the names of the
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
        let output = compile_forge_file(&path, language, &[], &options())
            .unwrap_or_else(|e| panic!("{stem} generates for {language:?}: {:?}", e.error));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .expect("a generated file has a name");
            std::fs::write(dir.join(base), code).expect("write a generated file");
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

/// `bytes` as the elements of a C or C++ array.
fn listed(bytes: &[u8]) -> String {
    let each: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
    each.join(", ")
}

/// Run `compiler` over `source` of `dir` with `arguments` and run what it makes:
/// the lines it printed.
fn compile_and_run(dir: &Path, compiler: &str, source: &str, arguments: &[&str]) -> Vec<String> {
    let binary = dir.join("driver");
    let compiled = Command::new(compiler)
        .args([
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Wconversion",
            "-Wsign-conversion",
            "-Werror",
            "-I",
            ".",
        ])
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
    let run = Command::new(&binary).output().expect("the driver runs");
    assert!(
        run.status.success(),
        "{source} fails:\n{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout)
        .lines()
        .map(str::to_string)
        .collect()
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
    let runtimes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let includes: Vec<String> = ["forge-runtime/include", "runtime/include"]
        .iter()
        .map(|folder| format!("-I{}", runtimes.join(folder).display()))
        .collect();
    let mut arguments = vec!["-std=c11"];
    arguments.extend(includes.iter().map(String::as_str));
    assert_eq!(
        compile_and_run(dir.path(), &compiler, "driver.c", &arguments),
        expected()
    );
}
