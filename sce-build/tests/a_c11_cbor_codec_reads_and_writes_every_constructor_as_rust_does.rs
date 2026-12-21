// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 CBOR codec of every constructor of the language reads and writes the
//! corpus's bytes (docs/adr/0101, Landing order step 4f).
//!
//! `codec_cbor_composed` holds an entry of every constructor at depth: a signed
//! integer, a float of each width, a closed and an open enum, lists of numbers,
//! of optional numbers and of lists, a record, an optional record, a union, a
//! list of unions, an optional union and a record of a later revision. Its cases
//! (`tests/forge/conformance/numerical_reference.json`) are the bytes the Rust
//! codec writes and reads (`backends/rust/forge-conformance/tests/
//! forge_cbor_composed.rs`) and the C++ one (`cbor_composed_generated`). Here
//! the C11 tree of the same documents is compiled with every warning an error
//! and run: each case decodes, consumes its bytes and encodes to the same bytes,
//! each variant encodes to its canonical bytes, each reject is refused by its
//! class with the cursor where it was, the values of the vectors of section 2.8
//! are the ones the decode holds, and a value its struct holds and no encoding
//! carries is refused before the first byte is written.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codec_failure::CodecFailure;
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};
use tempfile::tempdir;

/// The documents of the corpus's codec.
fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/conformance/codec_cbor_composed")
}

/// The codec and every document it reaches, each generated on C11.
const DOCUMENTS: [&str; 11] = [
    "cbor_composed_level",
    "cbor_composed_color",
    "cbor_composed_code",
    "cbor_composed_kind",
    "cbor_composed_point",
    "cbor_composed_card",
    "cbor_composed_batch",
    "cbor_composed_reading",
    "cbor_composed_revised",
    "cbor_composed_choice",
    "codec_cbor_composed",
];

/// The corpus's section of the codec.
fn reference() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/conformance/numerical_reference.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let all: serde_json::Value = serde_json::from_str(&text).expect("the corpus is JSON");
    all["codecs"]["codec_cbor_composed"].clone()
}

/// The bytes of `value`, an array of numbers.
fn bytes_of(value: &serde_json::Value) -> Vec<u8> {
    value
        .as_array()
        .expect("an encoding is an array of bytes")
        .iter()
        .map(|b| {
            u8::try_from(b.as_u64().expect("a byte is a number")).expect("a byte is below 256")
        })
        .collect()
}

/// `bytes` as a C array of `name`, one element past them so no array is empty.
fn c_array(out: &mut String, name: &str, bytes: &[u8]) {
    let each: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
    writeln!(
        out,
        "static const uint8_t {name}[] = {{{}{}0x00}};",
        each.join(", "),
        if each.is_empty() { "" } else { ", " }
    )
    .expect("write to a string");
}

/// What the driver says of a vector: its `why` or `note`, in printable ASCII.
fn said(vector: &serde_json::Value) -> String {
    let text = vector["why"]
        .as_str()
        .or_else(|| vector["note"].as_str())
        .unwrap_or_default();
    text.chars()
        .map(|c| match c {
            ' '..='~' if c != '"' && c != '\\' && c != '?' => c,
            _ => '.',
        })
        .collect()
}

/// The checks of the value the vectors of docs/adr/0101 section 2.8 decode to
/// (the case whose `wide` is -500): every constructor read into its place.
const VECTORS_CHECK: &str = r#"
static void the_vectors_are_held_where_they_stand(const codec_cbor_composed_t *v) {
    CHECK(v->small == -1, "small");
    CHECK(v->wide == -500, "wide");
    CHECK(v->ratio == 0.1f, "ratio");
    CHECK(v->precise == 1.5, "precise");
    CHECK(v->level == CBOR_COMPOSED_LEVEL_FAULT, "level");
    CHECK(v->color == CBOR_COMPOSED_COLOR_BLUE, "color");
    CHECK(cbor_composed_code_to_underlying(v->code) == 300, "code, undeclared by its open enum");
    CHECK(v->octets.len == 2U && v->octets.items[0] == 1 && v->octets.items[1] == 2, "octets");
    CHECK(v->sparse.len == 3U && v->sparse.items[0].present && v->sparse.items[0].value == 7, "sparse[0]");
    CHECK(!v->sparse.items[1].present, "sparse[1] is null");
    CHECK(v->sparse.items[2].present && v->sparse.items[2].value == 300, "sparse[2]");
    CHECK(v->grid.len == 2U && v->grid.items[0].len == 1U && v->grid.items[0].items[0] == 1, "grid[0]");
    CHECK(v->grid.items[1].len == 0U, "grid[1] is empty");
    CHECK(v->flags.len == 1U && v->flags.items[0], "flags");
    CHECK(v->reading.samples.len == 1U && v->reading.samples.items[0] == 9, "reading.samples");
    CHECK(v->reading.label.present && strcmp(v->reading.label.value.data, "ok") == 0, "reading.label");
    CHECK(v->reading.at.x == -1 && v->reading.at.y == 2, "reading.at");
    CHECK(v->reading.color == CBOR_COMPOSED_COLOR_GREEN, "reading.color");
    CHECK(!v->spare.present, "spare is absent");
    CHECK(v->choice.tag == CBOR_COMPOSED_KIND_CARD, "choice is a card");
    CHECK(v->choice.as.card.token.len == 4U && v->choice.as.card.token.data[3] == 4, "choice.card.token");
    CHECK(v->choice.as.card.amount == 500U, "choice.card.amount");
    CHECK(v->choices.len == 2U && v->choices.items[0].tag == CBOR_COMPOSED_KIND_IDLE, "choices[0] is idle");
    CHECK(v->choices.items[1].tag == CBOR_COMPOSED_KIND_BATCH, "choices[1] is a batch");
    CHECK(v->choices.items[1].as.batch.items.len == 2U && v->choices.items[1].as.batch.items.items[1] == 65535,
          "choices[1].batch.items");
    CHECK(v->maybe.present && v->maybe.value.tag == CBOR_COMPOSED_KIND_IDLE, "maybe is idle");
    CHECK(!v->note.present && !v->revised.present, "note and revised are absent");
}

/* What the struct holds and no encoding carries is refused before the first
 * byte: a list below its lower count, a list past its bound, a union whose tag
 * names no case, and a text with no terminator inside its bound. */
static void what_no_encoding_carries_is_refused_before_any_byte(codec_cbor_composed_t *v) {
    static uint8_t out[CODEC_CBOR_COMPOSED_MAX_BYTES];
    size_t n = 1;
    v->flags.len = 0;
    CHECK(codec_cbor_composed_encode_to_buf(v, out, sizeof out, &n) == SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE && n == 0U,
          "an empty flags, below its lower count");
    v->flags.len = 1;
    v->choices.len = 4;
    n = 1;
    CHECK(codec_cbor_composed_encode_to_buf(v, out, sizeof out, &n) == SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE && n == 0U,
          "four choices, past the bound of three");
    v->choices.len = 2;
    v->choice.tag = (CborComposedKind_t)9;
    n = 1;
    CHECK(codec_cbor_composed_encode_to_buf(v, out, sizeof out, &n) == SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE && n == 0U,
          "a union whose tag names no case");
    v->choice.tag = CBOR_COMPOSED_KIND_CARD;
    memset(v->reading.label.value.data, 'x', sizeof v->reading.label.value.data);
    n = 1;
    CHECK(codec_cbor_composed_encode_to_buf(v, out, sizeof out, &n) == SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE && n == 0U,
          "a label with no terminator inside its bound");
}
"#;

/// The driver: the corpus's vectors as arrays, and a run of each.
fn driver(reference: &serde_json::Value) -> String {
    let mut out = String::from(
        "#include <stdio.h>\n#include <string.h>\n\n#include \"codec_cbor_composed.h\"\n\n\
         static int failures = 0;\n\n\
         #define CHECK(cond, what)                                                      \\\n    \
         do {                                                                       \\\n        \
         if (!(cond)) {                                                         \\\n            \
         ++failures;                                                        \\\n            \
         fprintf(stderr, \"FAIL %s:%d %s\\n\", __FILE__, __LINE__, what);      \\\n        \
         }                                                                      \\\n    \
         } while (0)\n\n\
         typedef struct {\n    const char *why;\n    const uint8_t *in;\n    size_t in_len;\n    \
         const uint8_t *out;\n    size_t out_len;\n} round_t;\n\n\
         typedef struct {\n    const char *why;\n    const uint8_t *in;\n    size_t in_len;\n    \
         sce_forge_codec_status_t error;\n} reject_t;\n",
    );
    out.push_str(VECTORS_CHECK);
    let mut rounds = Vec::new();
    let mut vectors = None;
    let cases = reference["cases"].as_array().expect("cases");
    let variants = reference["variants"].as_array().expect("variants");
    for (at, vector) in cases.iter().chain(variants).enumerate() {
        let encoded = bytes_of(&vector["encoded"]);
        // A variant is written as its canonical bytes; a case as itself.
        let written = match vector.get("canonical") {
            Some(canonical) => bytes_of(canonical),
            None => encoded.clone(),
        };
        c_array(&mut out, &format!("round_in_{at}"), &encoded);
        c_array(&mut out, &format!("round_out_{at}"), &written);
        rounds.push(format!(
            "    {{\"{}\", round_in_{at}, {}, round_out_{at}, {}}},",
            said(vector),
            encoded.len(),
            written.len()
        ));
        if vector["decoded"]["wide"] == "-500" && at < cases.len() {
            vectors = Some(at);
        }
    }
    let vectors = vectors.expect("the corpus holds the vectors of section 2.8");
    let mut rejects = Vec::new();
    for (at, reject) in reference["rejects"]
        .as_array()
        .expect("rejects")
        .iter()
        .enumerate()
    {
        let encoded = bytes_of(&reject["encoded"]);
        let error =
            CodecFailure::parse(reject["error"].as_str().expect("an error names its class"))
                .unwrap_or_else(|e| panic!("{e}"));
        c_array(&mut out, &format!("reject_in_{at}"), &encoded);
        rejects.push(format!(
            "    {{\"{}\", reject_in_{at}, {}, {}}},",
            said(reject),
            encoded.len(),
            error.symbol(Language::C11)
        ));
    }
    write!(
        out,
        "\nstatic const round_t rounds[] = {{\n{}\n}};\n\nstatic const reject_t rejects[] = {{\n{}\n}};\n\n\
         int main(void) {{\n    \
         static codec_cbor_composed_t value;\n    \
         static uint8_t written[CODEC_CBOR_COMPOSED_MAX_BYTES];\n    \
         size_t i;\n    \
         for (i = 0; i < sizeof rounds / sizeof rounds[0]; ++i) {{\n        \
         size_t n = 0;\n        \
         sce_forge_cursor_t c = sce_forge_cursor_init(rounds[i].in, rounds[i].in_len);\n        \
         if (codec_cbor_composed_decode(&c, &value) != SCE_FORGE_CODEC_OK) {{\n            \
         CHECK(0, rounds[i].why);\n            \
         continue;\n        \
         }}\n        \
         CHECK(sce_forge_cursor_remaining(&c) == 0U, rounds[i].why);\n        \
         CHECK(codec_cbor_composed_encode_to_buf(&value, written, sizeof written, &n) == SCE_FORGE_CODEC_OK, \
         rounds[i].why);\n        \
         CHECK(n == rounds[i].out_len && memcmp(written, rounds[i].out, n) == 0, rounds[i].why);\n        \
         if (i == {vectors}U) {{\n            \
         the_vectors_are_held_where_they_stand(&value);\n            \
         what_no_encoding_carries_is_refused_before_any_byte(&value);\n        \
         }}\n    \
         }}\n    \
         for (i = 0; i < sizeof rejects / sizeof rejects[0]; ++i) {{\n        \
         sce_forge_cursor_t c = sce_forge_cursor_init(rejects[i].in, rejects[i].in_len);\n        \
         CHECK(codec_cbor_composed_decode(&c, &value) == rejects[i].error, rejects[i].why);\n        \
         CHECK(sce_forge_cursor_remaining(&c) == rejects[i].in_len, rejects[i].why);\n    \
         }}\n    \
         if (failures != 0) {{\n        \
         fprintf(stderr, \"%d check(s) failed\\n\", failures);\n        \
         return 1;\n    \
         }}\n    \
         printf(\"%u rounds, %u rejects\\n\", (unsigned)(sizeof rounds / sizeof rounds[0]), \
         (unsigned)(sizeof rejects / sizeof rejects[0]));\n    \
         return 0;\n}}\n",
        rounds.join("\n"),
        rejects.join("\n")
    )
    .expect("write to a string");
    out
}

/// Every case of the corpus decodes and encodes to its own bytes, every variant
/// to its canonical bytes, and every reject is refused by its class, by the C11
/// codec compiled under `-Wall -Wextra -Wpedantic -Wconversion
/// -Wsign-conversion -Werror`: the bytes the Rust codec writes and reads.
///
/// Turns red where `c11_source::cbor` reads or writes any constructor apart
/// from the Rust printer: a record's keys out of the order of their encoding
/// (`fields_by_key` in `record_fns`), a union's case written by another name
/// (`union_fns`), a list's count judged after its elements (`read_stmts`),
/// `null` not taken for an absent element, a field of a later revision not
/// read from its default, or a check run after the map's head is written.
#[test]
fn the_c11_codec_of_every_constructor_reads_and_writes_the_bytes_of_the_corpus() {
    let dir = tempdir().expect("tempdir");
    for name in DOCUMENTS {
        let path = corpus().join(format!("{name}.scxml"));
        let output = compile_forge_file(&path, Language::C11, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{name} generates on C11: {:?}", e.error));
        for (file, text) in output.files {
            std::fs::write(dir.path().join(file), text).expect("write a generated file");
        }
    }
    let reference = reference();
    let source = dir.path().join("driver.c");
    std::fs::write(&source, driver(&reference)).expect("write the driver");
    let binary = dir.path().join("driver");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let compiled = Command::new(&cc)
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Wconversion",
            "-Wsign-conversion",
            "-Werror",
            "-I",
        ])
        .arg(dir.path())
        .arg("-I")
        .arg(backends_c.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends_c.join("runtime/include"))
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C compiler runs");
    assert!(
        compiled.status.success(),
        "the driver compiles against the generated C11:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&binary).output().expect("the driver runs");
    assert!(
        run.status.success(),
        "the C11 codec reads and writes the corpus:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let rounds = reference["cases"].as_array().map_or(0, Vec::len)
        + reference["variants"].as_array().map_or(0, Vec::len);
    let rejects = reference["rejects"].as_array().map_or(0, Vec::len);
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        format!("{rounds} rounds, {rejects} rejects")
    );
}
