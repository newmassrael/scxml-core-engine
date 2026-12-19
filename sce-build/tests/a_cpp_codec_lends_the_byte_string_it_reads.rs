// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which C++ codecs have a value that borrows, and what its decode is
//! (docs/adr/0233, D9 step 2), as the C11 lane's
//! (`a_c11_codec_lends_the_byte_string_it_reads.rs`).
//!
//! A C++ codec's value owns its byte string, which its decode copies out of
//! the frame. A codec laid out by position whose last field is a byte string
//! has a second value beside it, `<Codec>Borrowed`: the same elements, presented
//! by the same accessors, but the byte string is held as the view of the frame
//! where the cursor read it. Its decode is the codec's own but for the
//! statement that reads the byte string and the type of the value it makes, so
//! the two refuse the same frames with the same error and move the cursor by the
//! same bytes. A link whose row decodes by such a codec, pumped over its receive
//! pool, hands the row on as the value that borrows, so the record a machine
//! lends on views the slot the frame lies in.
//!
//! The documents are resources of the forge conformance set; what the decode
//! does with bytes is run under `g++`, where the toolchain module finds it.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_forge_file, toolchain, ForgeCompileOptions};

/// The directory of the resources.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// Every file the resource `name` generates on C++, by name.
fn files(name: &str) -> Vec<(String, String)> {
    let path = resources().join(format!("{name}.scxml"));
    compile_forge_file(&path, Language::Cpp, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{name} generates on C++: {:?}", e.error))
        .files
}

/// Every file the resource `name` generates on C++, as one text.
fn generated(name: &str) -> String {
    files(name)
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of `text` from `head` to the line `close` that ends it.
fn between<'t>(text: &'t str, head: &str, close: &str) -> &'t str {
    let start = text
        .find(head)
        .unwrap_or_else(|| panic!("the header holds `{head}`:\n{text}"));
    let end = text[start..]
        .find(close)
        .unwrap_or_else(|| panic!("`{head}` ends at `{close}`:\n{text}"));
    &text[start..start + end + close.len()]
}

/// The decode of the codec's value `value`: its statements, from the first
/// that reads the cursor to the return of the value.
fn decode_of<'t>(text: &'t str, value: &str) -> &'t str {
    let head = format!("static ::SCE::Forge::Decoded<{value}> decode(");
    let signature = between(text, &head, "{\n");
    let start = text.find(signature).expect("the signature was found") + signature.len();
    between(
        &text[start..],
        "        std::size_t _frame_len",
        "return _decoded;",
    )
}

/// The line of `text` that begins `start`, its indentation included.
fn line_of<'t>(text: &'t str, start: &str) -> &'t str {
    text.lines()
        .find(|line| line.starts_with(start))
        .unwrap_or_else(|| panic!("a line begins `{start}`:\n{text}"))
}

fn assert_has(what: &str, text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "{what} holds `{needle}`:\n{text}");
    }
}

fn assert_lacks(what: &str, text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            !text.contains(needle),
            "{what} holds no `{needle}`:\n{text}"
        );
    }
}

/// A codec that ends in a tail declares the value that borrows beside its own:
/// the constructor of the same elements, the accessor that presents the byte
/// string as the view the codec's value presents it as, and the view held in
/// place of the bounded list the codec's value owns. Red if the value that
/// borrows holds the byte string in a list of its own.
#[test]
fn a_codec_that_ends_in_a_tail_declares_the_value_that_borrows() {
    let header = generated("codec_tail");
    let borrowed = between(&header, "struct CodecTailBorrowed {", "\n};\n");
    assert_has(
        "the value that borrows",
        borrowed,
        &[
            "    CodecTailBorrowed() = default;\n",
            "    CodecTailBorrowed(uint8_t msgId, uint8_t status, ::SCE::Forge::Bytes<32> payload)\n",
            "[[nodiscard]] ::SCE::Forge::Bytes<32> payload() const noexcept { return payload_; }",
            "    ::SCE::Forge::Bytes<32> payload_{};\n",
        ],
    );
    assert_lacks("the value that borrows", borrowed, &["std::vector"]);
    // The value that owns its bytes is as it was.
    let owned = between(&header, "struct CodecTail {", "\n};\n");
    assert_has(
        "the owning value",
        owned,
        &["    ::SCE::Forge::Bounded<std::vector<std::uint8_t>, 32> payload_{};\n"],
    );
}

/// The decode that borrows views a tail where the frame holds it, after the
/// same check of the tail against its bound. Red if it reads the byte string
/// into a vector, as the owning decode does.
#[test]
fn the_decode_that_borrows_views_a_tail_in_the_frame() {
    let header = generated("codec_tail");
    let lent = decode_of(&header, "CodecTailBorrowed");
    assert_has(
        "the decode that borrows",
        lent,
        &[
            "if (!::SCE::Forge::length_within_bound((_frame_len - 2), 32)) {",
            "const ::SCE::Forge::Span<const std::uint8_t> payload = \
             ::SCE::Forge::Span<const std::uint8_t>(raw + 2, _frame_len - 2);",
            "CodecTailBorrowed _decoded{",
        ],
    );
    assert_lacks("the decode that borrows", lent, &["std::vector"]);
    assert_has(
        "the owning decode",
        decode_of(&header, "CodecTail"),
        &["std::vector<uint8_t> payload = "],
    );
}

/// The two decodes of a codec are one text but for the statement that reads
/// the byte string and the type of the value made: every check, every other
/// field and the cursor's move are the same, so the frames one refuses the
/// other refuses, with the same error. Red if the template's decode of the
/// value that borrows drifts from the codec's own.
#[test]
fn the_two_decodes_differ_only_in_how_they_hold_the_byte_string() {
    for (name, value) in [
        ("codec_tail", "CodecTail"),
        ("codec_length_ref", "CodecLengthRef"),
        ("codec_length_ref_dotted_basic", "CodecLengthRefDottedBasic"),
    ] {
        let header = generated(name);
        let borrowed = format!("{value}Borrowed");
        let owned = decode_of(&header, value);
        let lent = decode_of(&header, &borrowed);
        let copied = line_of(owned, "        std::vector<uint8_t> payload = ");
        let viewed = line_of(
            lent,
            "        const ::SCE::Forge::Span<const std::uint8_t> payload = ",
        );
        assert_eq!(
            owned.replace(copied, viewed).replace(
                &format!("{value} _decoded{{"),
                &format!("{borrowed} _decoded{{")
            ),
            lent,
            "{name}: the decode that borrows is the owning decode but for the hold"
        );
    }
}

/// A codec with no byte string its decode finds at a constant offset has the
/// one value: fixed fields alone, a field after its payload, a gated tail, a
/// list, a body it embeds, and a variant.
#[test]
fn a_codec_with_no_byte_string_to_lend_has_the_one_value() {
    for name in [
        "codec_little_endian",
        "codec_fixed_after_lengthref",
        "codec_present_if_tail",
        "codec_repeat_basic",
        "codec_embed_basic",
        "codec_variant_dispatch",
    ] {
        let header = generated(name);
        assert!(
            header.contains("decode(::SCE::Forge::SceCursor& cursor"),
            "{name} generates a codec:\n{header}"
        );
        assert_lacks(name, &header, &["Borrowed"]);
    }
}

/// The program [`the_value_that_borrows_views_the_frame_it_was_decoded_from`]
/// compiles: a frame of `codec_tail` decoded by both values, each answered by
/// its exit status.
const VIEWS_THE_FRAME: &str = r#"#include <cstdint>
#include <cstdio>

#include "codec_tail.h"

namespace G = ::SCE::Generated::CodecTail;

int main() {
    const std::uint8_t frame[] = {1u, 2u, 0xAAu, 0xBBu, 0xCCu};
    ::SCE::Forge::SceCursor lending(frame, sizeof frame);
    const auto lent = G::CodecTailBorrowed::decode(lending);
    if (!lent.has_value()) {
        std::puts("the value that borrows does not decode the frame");
        return 1;
    }
    if (lent->msgId() != 1u || lent->status() != 2u) {
        std::puts("the value that borrows reads the fixed fields");
        return 2;
    }
    if (lent->payload().data() != frame + 2 || lent->payload().size() != 3u) {
        std::puts("the value that borrows views the tail where the frame holds it");
        return 3;
    }
    ::SCE::Forge::SceCursor owning(frame, sizeof frame);
    const auto owned = G::CodecTail::decode(owning);
    if (!owned.has_value() || owned->payload().data() == frame + 2 || owned->payload().size() != 3u ||
        owned->payload().data()[2] != 0xCCu) {
        std::puts("the owning value holds a copy of the tail");
        return 4;
    }
    if (lending.position() != owning.position()) {
        std::puts("both decodes move the cursor by the same bytes");
        return 5;
    }
    const std::uint8_t past[34 + 1] = {1u, 2u};
    ::SCE::Forge::SceCursor over(past, sizeof past);
    const auto refused = G::CodecTailBorrowed::decode(over);
    if (refused.has_value() || refused.error() != ::SCE::Forge::CodecError::LengthOutOfRange) {
        std::puts("a tail past its bound is refused as the owning decode refuses it");
        return 6;
    }
    return 0;
}
"#;

/// The value that borrows views the frame it was decoded from: its byte string
/// is the frame's bytes at their address, where the owning value's is a copy,
/// both decodes move the cursor alike, and a tail past its bound is refused.
/// Red if the decode that borrows copies, or reads the tail at another offset.
#[test]
fn the_value_that_borrows_views_the_frame_it_was_decoded_from() {
    runs_against(
        "the_value_that_borrows_views_the_frame_it_was_decoded_from",
        "codec_tail",
        VIEWS_THE_FRAME,
    );
}

/// A codec whose byte string holds at least one byte lends it to a value that
/// has no value made by default: a view holds no bytes of its own to start at,
/// so the value that borrows is made by its decode or of the views its
/// constructor is handed, and its view takes no initializer. The owning value
/// keeps its default, which holds the fewest bytes the bound admits. Red if the
/// value that borrows declares a default, which does not compile.
#[test]
fn a_value_that_borrows_bytes_its_bound_asks_of_has_no_default() {
    let header = generated("codec_scout_zid_body");
    let borrowed = between(&header, "struct CodecScoutZidBodyBorrowed {", "\n};\n");
    assert_has(
        "the value that borrows",
        borrowed,
        &[
            "    CodecScoutZidBodyBorrowed(::SCE::Forge::Bytes<16, 1> zid)\n",
            "    ::SCE::Forge::Bytes<16, 1> zid_;\n",
        ],
    );
    assert_lacks(
        "the value that borrows",
        borrowed,
        &["CodecScoutZidBodyBorrowed() = default;", "zid_{}"],
    );
    let owned = between(&header, "struct CodecScoutZidBody {", "\n};\n");
    assert_has(
        "the owning value",
        owned,
        &[
            "    CodecScoutZidBody() = default;\n",
            "    ::SCE::Forge::Bounded<std::vector<std::uint8_t>, 16, 1> zid_{};\n",
        ],
    );
}

/// The program [`a_value_that_borrows_bytes_its_bound_asks_of_compiles_and_views_them`]
/// compiles: the value that borrows the byte string of `codec_scout_zid_body`,
/// which holds at least one byte, has no default, and views the frame it was
/// decoded from; the owning value's default holds one zero byte.
const VIEWS_A_BOUNDED_FRAME: &str = r#"#include <cstdint>
#include <cstdio>
#include <type_traits>

#include "codec_scout_zid_body.h"

namespace G = ::SCE::Generated::CodecScoutZidBody;

static_assert(!std::is_default_constructible<G::CodecScoutZidBodyBorrowed>::value,
              "a value that views a byte string of one byte or more has no default");
static_assert(std::is_default_constructible<G::CodecScoutZidBody>::value,
              "the owning value holds the fewest bytes itself");

int main() {
    const std::uint8_t frame[] = {2u, 0x01u, 0x02u, 0x03u};
    ::SCE::Forge::SceCursor lending(frame, sizeof frame);
    const auto lent = G::CodecScoutZidBodyBorrowed::decode(lending);
    if (!lent.has_value()) {
        std::puts("the value that borrows does not decode the frame");
        return 1;
    }
    if (lent->zid().data() != frame + 1 || lent->zid().size() != 3u) {
        std::puts("the value that borrows views the byte string where the frame holds it");
        return 2;
    }
    if (lending.position() != sizeof frame) {
        std::puts("the decode that borrows moves the cursor past the frame");
        return 3;
    }
    const G::CodecScoutZidBody made{};
    if (made.zid().size() != 1u || made.zid().data()[0] != 0u) {
        std::puts("the owning value made by default holds one zero byte");
        return 4;
    }
    return 0;
}
"#;

/// The header of a codec whose lent byte string holds at least one byte
/// compiles alone, as the interface lane compiles each golden, and its value
/// that borrows views the frame. Red if the value that borrows initializes its
/// view by default, which no view of a lower bound has.
#[test]
fn a_value_that_borrows_bytes_its_bound_asks_of_compiles_and_views_them() {
    runs_against(
        "a_value_that_borrows_bytes_its_bound_asks_of_compiles_and_views_them",
        "codec_scout_zid_body",
        VIEWS_A_BOUNDED_FRAME,
    );
}

/// Compiles `program` under `g++` at C++17 with every warning an error,
/// against the files the resource `name` generates on C++, and runs it: the
/// test `test` passes where the program exits 0, and is skipped where no
/// `g++` is on the path.
fn runs_against(test: &str, name: &str, program: &str) {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped(&format!("{test}: g++ not on PATH"));
        return;
    };
    let out = tempfile::tempdir().expect("a directory to generate into");
    for (file, text) in files(name) {
        std::fs::write(out.path().join(&file), text).expect("write a generated file");
    }
    let unit = out.path().join("program.cpp");
    std::fs::write(&unit, program).expect("write the unit");
    let built_program = out.path().join("program");
    let built = Command::new(&compiler)
        .args(["-std=c++17", "-Wall", "-Wextra", "-Wpedantic", "-Werror"])
        .arg("-I")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/cpp/forge-runtime/include"))
        .arg("-I")
        .arg(out.path())
        .arg(&unit)
        .arg("-o")
        .arg(&built_program)
        .output()
        .expect("run the compiler");
    assert!(
        built.status.success(),
        "the unit compiles against the generated codec:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&built_program)
        .output()
        .expect("run the program");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}
