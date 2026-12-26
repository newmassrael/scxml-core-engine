// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parent whose carrier holds, in a flag, the tag of a variant it embeds
//! writes in that flag what the embedded body says: the tag of its arm, or for
//! a catch-all body the tag that body holds (ADR 0058: a catch-all presents
//! the tag it could not name). The flag is the body's, so bits the stored
//! carrier holds there are not written.
//!
//! The catch-all holds any tag of the byte its caller hands the body, and the
//! flag has two bits. A tag past them is in no frame, since the bits it would
//! leave are another arm's or another tag of the catch-all, and the encode
//! refuses it at the flag before the first byte (ADR 0100 §1.2), which the
//! document states (`sce:encode-may-fail`). A body that reads a tag of its own
//! says it whole in its own bytes, and the flag takes its low bits.
//!
//! The decode of the parent hands the embedded variant the flag's bits as its
//! tag, and a tag no arm names reaches the catch-all, which keeps it. Bits the
//! encode derives from anything else make a frame that decodes into another
//! arm, or into the catch-all with another tag. The Rust source interface
//! derives the flag from the body and writes it in place of the stored one
//! (`derive_parent_tag`). The other backends once differed: C and Go added
//! nothing for a catch-all body, C++ and Python the bits of the last arm,
//! Kotlin named no catch-all in an exhaustive `when`, and each added the
//! derived bits to the stored carrier, so stale bits there were written too.
//!
//! The render tests hold the term each backend writes and its carrier write;
//! the run tests compile each backend's codecs where its toolchain is
//! present, decode a frame, store stale bits in the flag, and hold the encode
//! to the frame: once for a catch-all body, once for an arm's. They then make
//! a catch-all of each tag of [`HELD_TAGS`], and hold the encode to the frame
//! of the one the flag has and to refusing the others with no byte written.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The module the Go codecs are generated into, and the run test's
/// `go.mod` declares.
const GO_MODULE: &str = "example.com/sce-catch-all";

/// The tags each driver makes a catch-all body of, separated by commas. `K` has
/// the first, whose frame is `0x7d 0x07`. The others are past it, and what `K`
/// would hold of each is another arm's tag (0 of 4, 1 of 5) or the first (3 of
/// 7 and of 255).
const HELD_TAGS: &str = "3, 4, 5, 7, 255";

/// What the parent's root states of its encode, which refuses a tag past `K`.
const MAY_FAIL: &str = r#" sce:encode-may-fail="true""#;

/// A parent that dispatches an embedded tag-less variant on two bits of its
/// header, written with its documents to a fresh directory the caller
/// removes. The variant's arms are 0x00 (one byte; under the feature
/// `local-arm` when `gated`) and 0x01 (two bytes, the default arm), and its
/// catch-all reads one byte.
fn catch_all_fixture(gated: bool) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_catch_all_parent_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the fixture directory");
    let local_feature = if gated { r#" feature="local-arm""# } else { "" };
    let body = |name: &str, ty: &str, bits: u32| {
        format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:field id="payload" sce:type="{ty}" sce:byte="0" sce:bit-size="{bits}"/>
  </datamodel>
</scxml>"#
        )
    };
    let documents = [
        (
            "ca_parent",
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="ca_parent">
  <sce:import src="ca_child.scxml" kind="codec" as="ca_child">
    <sce:variant-dispatch flag="header.K"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="K" bit="5" width="2"/>
    </sce:flags>
    <sce:embed id="key" type="ca_child" sce:byte="1"/>
  </datamodel>
</scxml>"#
                .to_string(),
        ),
        (
            "ca_child",
            format!(
                r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="ca_child">
  <sce:import src="ca_local.scxml" kind="codec" as="ca_local"/>
  <sce:import src="ca_wide.scxml" kind="codec" as="ca_wide"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="ca_local"{local_feature}/>
      <sce:arm value="0x01" type="ca_wide" default="true"/>
      <sce:default type="ca_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#
            ),
        ),
        ("ca_local", body("ca_local", "uint8", 8)),
        ("ca_wide", body("ca_wide", "uint16", 16)),
    ];
    for (name, text) in documents {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a fixture");
    }
    dir
}

/// The options `language` is generated with: Go names the module its
/// codecs import one another from.
fn options(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some(GO_MODULE.to_string());
    }
    options
}

/// Every file `language` writes for the fixture's documents, each once, by
/// its file name.
fn generate_all(dir: &Path, language: Language) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();
    for stem in ["ca_local", "ca_wide", "ca_child", "ca_parent"] {
        let text =
            std::fs::read_to_string(dir.join(format!("{stem}.scxml"))).expect("read a fixture");
        let output = sce_build::compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(stem),
            language,
            dir,
            &options(language),
        )
        .unwrap_or_else(|e| panic!("{stem} generates for {language:?}: {e}"));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a generated file has a name")
                .to_string();
            if !files.iter().any(|(seen, _)| *seen == base) {
                files.push((base, code));
            }
        }
    }
    files
}

/// The parent's generated file for `language`, which Kotlin names by the
/// parent's type and every other backend by its document.
fn parent_code(gated: bool, language: Language) -> String {
    parent_code_of(catch_all_fixture(gated), language)
}

/// The fixture whose child reads a tag of its own, the byte `kind` before its
/// arm, which holds any tag whole: the parent refuses none, and its text is
/// what `parent` makes of one that says so.
fn a_child_with_its_own_tag(parent: impl Fn(&str) -> String) -> PathBuf {
    let dir = catch_all_fixture(false);
    let rewrite = |name: &str, made: &dyn Fn(&str) -> String| {
        let path = dir.join(name);
        let text = std::fs::read_to_string(&path).expect("read a fixture");
        std::fs::write(&path, made(&text)).expect("write a fixture");
    };
    rewrite("ca_child.scxml", &|child| {
        with(
            child,
            "<sce:variant>",
            r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="kind">"#,
        )
    });
    rewrite("ca_parent.scxml", &|text| parent(&with(text, MAY_FAIL, "")));
    dir
}

/// `text` with its one `old` as `new`.
fn with(text: &str, old: &str, new: &str) -> String {
    assert_eq!(text.matches(old).count(), 1, "one {old} in:\n{text}");
    text.replace(old, new)
}

/// The parent `text` with a `float32` before its child: a form that C11, Go,
/// Kotlin and Swift keep the template's encode for.
fn with_a_reading(text: &str) -> String {
    with(
        text,
        r#"<sce:embed id="key" type="ca_child" sce:byte="1"/>"#,
        r#"<sce:field id="reading" sce:type="float32" sce:byte="1" sce:bit-size="32"/>
    <sce:embed id="key" type="ca_child" sce:byte="5"/>"#,
    )
}

/// The parent's file for `language` of the fixture in `dir`, which it removes.
fn parent_code_of(dir: PathBuf, language: Language) -> String {
    let files = generate_all(&dir, language);
    let _ = std::fs::remove_dir_all(&dir);
    files
        .into_iter()
        .find(|(name, _)| name.contains("ca_parent") || name.contains("CaParent"))
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("the parent's file for {language:?}"))
}

/// The C++ case of the catch-all, the alternative at `index` of the embedded
/// body's variant: the wrapper there fills `K` with the tag it holds, whole
/// (docs/adr/0081 step 4, the printed parent tag).
fn cpp_catch_all_case(index: &str) -> String {
    format!(
        "                case {index}: _p_header_k |= static_cast<std::uint64_t>(\
         std::get_if<{index}>(&_v)->tag); break;\n"
    )
}

/// Assert that `code` holds `wanted`, naming `what` when it does not.
fn assert_holds(code: &str, wanted: &str, what: &str) {
    assert!(
        code.contains(wanted),
        "{what}; wanted\n{wanted}\nin:\n{code}"
    );
}

// ── the term of a catch-all body ────────────────────────────────────────

/// The Rust source interface reads the tag a catch-all body holds; the other
/// backends' terms below are held to the same rule.
#[test]
fn the_rust_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Rust);
    assert_holds(
        &code,
        "CaChildVariantForm::Default { tag, .. } => tag.get() }",
        "the Rust parent does not derive K from the catch-all's tag",
    );
}

/// The Swift parent takes the tag the child's variant answers for the arm it
/// holds, the catch-all's the one it keeps.
#[test]
fn the_swift_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Swift);
    assert_holds(
        &code,
        "header_K_filled |= UInt64(source.key.body.tag)\n",
        "the Swift parent does not derive K from the catch-all's tag",
    );
}

/// The C parent, printed from its plan (docs/adr/0081 step 4), reads the arm
/// the embedded body holds off the source it presents the body as, and
/// switches on its kind: each arm fills `K` with its own tag, and the
/// catch-all with the tag it holds, before the `default` that adds nothing.
#[test]
fn the_c_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::C11);
    let switch = [
        "    uint64_t _p_header_k = 0;",
        "    {",
        "        const ca_child_body_ref_t _v = _e_key.table->body(_e_key.ctx);",
        "        switch (_v.kind) {",
        "            case CA_CHILD_BODY_KIND_CA_LOCAL:",
        "                _p_header_k |= 0x0ull;",
        "                break;",
        "            case CA_CHILD_BODY_KIND_CA_WIDE:",
        "                _p_header_k |= 0x1ull;",
        "                break;",
        "            case CA_CHILD_BODY_KIND_DEFAULT:",
        "                _p_header_k |= (uint64_t)_v.default_tag;",
        "                break;",
        "            default:",
        "                break;",
        "        }",
        "    }",
    ]
    .join("\n");
    assert_holds(
        &code,
        &switch,
        "the C parent does not derive K from the catch-all's tag",
    );
}

/// Over a variant with an arm under a build feature (docs/adr/0072) the C
/// parent's case of the gated arm is inside the guard of its macro, which the
/// embedded body's header defines, and the catch-all's is outside every
/// guard.
#[test]
fn the_c_parent_of_a_gated_variant_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(true, Language::C11);
    let derived = [
        "#if SCE_FEATURE_LOCAL_ARM",
        "            case CA_CHILD_BODY_KIND_CA_LOCAL:",
        "                _p_header_k |= 0x0ull;",
        "                break;",
        "#endif",
        "            case CA_CHILD_BODY_KIND_CA_WIDE:",
    ]
    .join("\n");
    assert_holds(
        &code,
        &derived,
        "the C parent of a gated variant does not guard the gated arm's case",
    );
}

/// The C++ parent, printed from its plan, switches on the alternative the
/// embedded body holds: each arm fills `K` with its own tag, and the catch-all,
/// the last alternative, with the tag it holds.
#[test]
fn the_cpp_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Cpp);
    let derived = format!(
        "                case 0: _p_header_k |= 0x0ull; break;\n\
         \x20               case 1: _p_header_k |= 0x1ull; break;\n{}",
        cpp_catch_all_case("2")
    );
    assert_holds(
        &code,
        &derived,
        "the C++ parent does not derive K from the catch-all's tag",
    );
}

/// Over a variant with an arm under a build feature (docs/adr/0072) the gated
/// arm's case is inside its guard, and the alternatives after it, the
/// catch-all's among them, count their index per build, outside every guard.
#[test]
fn the_cpp_parent_of_a_gated_variant_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(true, Language::Cpp);
    let derived = format!(
        "#if SCE_FEATURE_LOCAL_ARM\n\
         \x20               case 0: _p_header_k |= 0x0ull; break;\n\
         #endif\n\
         \x20               case (0 + SCE_FEATURE_LOCAL_ARM): _p_header_k |= 0x1ull; break;\n{}",
        cpp_catch_all_case("(1 + SCE_FEATURE_LOCAL_ARM)")
    );
    assert_holds(
        &code,
        &derived,
        "the C++ parent of a gated variant does not derive K from the catch-all's tag",
    );
}

/// The Python parent, printed from its plan (docs/adr/0081 step 4), reads the
/// tag of the arm the body holds through the body's codec's own `tag`, which
/// answers the tag the catch-all keeps.
#[test]
fn the_python_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Python);
    assert_holds(
        &code,
        "    _p_header_k = 0\n    _p_header_k |= sce_ca_child.tag(src.key)\n",
        "the Python parent does not derive K from the tag the body holds",
    );
    let dir = catch_all_fixture(false);
    let files = generate_all(&dir, Language::Python);
    let _ = std::fs::remove_dir_all(&dir);
    let child = files
        .into_iter()
        .find(|(name, _)| name == "ca_child.py")
        .map(|(_, text)| text)
        .expect("the child is generated");
    assert_holds(
        &child,
        "    if isinstance(_v, CaChildDefault):\n        return _v.tag\n",
        "the Python child does not answer the tag its catch-all keeps",
    );
}

/// The Go parent, printed from its plan (docs/adr/0081 step 4), switches on
/// the arm type the embedded body holds: each arm fills `K` with its own tag,
/// and the catch-all with the tag it holds.
///
/// Turns red where `go_source::parent_tag_bits` leaves out the catch-all's
/// case, or reads its tag other than through `Tag().Value()`.
#[test]
fn the_go_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Go);
    let switch = [
        "\tvar _pHeaderK uint64",
        "\tswitch _b := src.Key().Body().(type) {",
        "\tcase ca_child.CaChildVariantCaLocal:",
        "\t\t_pHeaderK |= 0x0",
        "\tcase ca_child.CaChildVariantCaWide:",
        "\t\t_pHeaderK |= 0x1",
        "\tcase ca_child.CaChildVariantDefault:",
        "\t\t_pHeaderK |= uint64(_b.Tag().Value())",
        "\t}",
    ]
    .join("\n");
    assert_holds(
        &code,
        &switch,
        "the Go parent does not derive K from the catch-all's tag",
    );
}

/// The Kotlin parent, printed from its plan, reads the arm the body holds
/// through the body's source in a `when` that names the catch-all, which makes
/// it exhaustive over the sealed variant, and reads the tag the catch-all
/// holds through the `when`'s own binding of the arm, as a `ULong`.
#[test]
fn the_kotlin_parent_writes_the_tag_its_catch_all_holds() {
    let code = parent_code(false, Language::Kotlin);
    assert_holds(
        &code,
        "            var _p_header_k: ULong = 0x0uL\n\
         \x20           _p_header_k = _p_header_k or when (val _v = _e_key.body) {\n\
         \x20               is CaChildVariant.CaLocal -> 0x0uL\n\
         \x20               is CaChildVariant.CaWide -> 0x1uL\n\
         \x20               is CaChildVariant.Default -> _v.tag.wide\n\
         \x20           }\n",
        "the Kotlin parent does not derive K from the catch-all's tag",
    );
}

/// The test of a tag `K` has no bits for, as the encode of the parent of a child
/// with no tag of its own prints it for `language`.
fn past_k(language: Language) -> &'static str {
    match language {
        Language::Rust => "if _d_header_k > 0x3 {",
        Language::C11 | Language::Cpp => "if (_p_header_k > 0x3ull)",
        Language::Go => "if _pHeaderK > 0x3 {",
        Language::Kotlin => "if (_p_header_k > 0x3uL) {",
        Language::Python => "if _p_header_k > 0x3:",
        Language::Swift => "if header_K_filled > 0x3 {",
    }
}

/// The flag beside a child that reads a tag of its own takes that tag's low
/// bits: the child's own bytes hold it whole, and no decode chooses the arm by
/// the flag. So the parent refuses nothing, and states nothing.
///
/// Turns red where `holds_tag_past` of `codec_roles.rs` asks a body with a tag
/// of its own, or a lane takes the tag whole where the plan gives it a mask.
#[test]
fn the_flag_beside_a_child_with_its_own_tag_takes_the_low_bits_of_it() {
    let lanes: [(Language, &str); 7] = [
        (Language::Rust, "Default { tag, .. } => tag.get() & 0x3 }"),
        (Language::C11, "|= (uint64_t)_v.default_tag & 0x3ull;\n"),
        (Language::Cpp, "(&_v)->tag) & 0x3ull; break;\n"),
        (Language::Go, "|= uint64(_b.Tag().Value()) & 0x3\n"),
        (Language::Kotlin, "Default -> _v.tag.wide and 0x3uL\n"),
        (Language::Python, "sce_ca_child.tag(src.key) & 0x3\n"),
        (Language::Swift, "UInt64(source.key.body.tag) & 0x3\n"),
    ];
    for (language, wanted) in lanes {
        let code = parent_code_of(a_child_with_its_own_tag(str::to_string), language);
        assert_holds(
            &code,
            wanted,
            &format!("{language:?} takes other than K's bits of the child's own tag"),
        );
        let refusal = past_k(language);
        assert!(
            parent_code(false, language).contains(refusal),
            "{language:?} tests a tag past K other than by `{refusal}`"
        );
        assert!(
            !code.contains(refusal),
            "{language:?} refuses a tag the child's own bytes hold:\n{code}"
        );
    }
}

/// So does the template's encode of it, which C11, Go and Kotlin keep for a
/// codec that holds a form their printer does not lower: the catch-all's low
/// bits at the flag's place, over the header with the flag cleared.
///
/// Turns red where `parent_tag_derivation_local_for_carrier` of `generator.rs`
/// leaves the catch-all out, masks or shifts its tag otherwise, or where
/// `parent_tag_carrier_value` keeps the stored flag.
#[test]
fn the_template_encode_takes_the_low_bits_of_a_childs_own_tag() {
    let lanes: [(Language, &str, &str); 3] = [
        (
            Language::C11,
            "_derived_header |= (uint8_t)((self->key.body.default_tag & 0x3u) << 5); break;\n",
            "(self->header & 0x9Fu) | _derived_header",
        ),
        (
            Language::Go,
            "_derivedHeader |= byte((_b.Tag().Value() & 0x3) << 5)\n",
            "(s.Header & 0x9F) | _derivedHeader",
        ),
        (
            Language::Kotlin,
            "; is CaChildVariant.Default -> ((_held.tag.toInt() and 0x3) shl 5) })",
            "((this.header and 0x9Fu.toUByte()) or _derivedHeader)",
        ),
    ];
    for (language, taken, written) in lanes {
        let code = parent_code_of(a_child_with_its_own_tag(with_a_reading), language);
        assert_holds(
            &code,
            taken,
            &format!("{language:?} takes other than K's bits of the child's own tag"),
        );
        assert_holds(
            &code,
            written,
            &format!("{language:?} writes the stored K bits with the derived ones"),
        );
    }
}

// ── the carrier: the stored flag cleared, the derived bits written ──────

/// The Rust parent refuses a tag past K's two bits, and then folds the rest in.
///
/// Turns red, with the test of each other lane below, where `derived` of
/// `codec_totality.rs` names no refusal at the flag, or where the encode plan
/// masks the tag (`held_mask`), which leaves nothing past K to refuse.
#[test]
fn the_rust_parent_refuses_a_tag_past_k() {
    let code = parent_code(false, Language::Rust);
    assert_holds(
        &code,
        "if _d_header_k > 0x3 {",
        "the Rust parent folds in a tag K has no bits for",
    );
}

/// The Swift parent refuses a tag past K's two bits, and then folds the rest in.
#[test]
fn the_swift_parent_refuses_a_tag_past_k() {
    let code = parent_code(false, Language::Swift);
    assert_holds(
        &code,
        "if header_K_filled > 0x3 { throw CodecError.lengthOutOfRange }\n",
        "the Swift parent folds in a tag K has no bits for",
    );
}

/// The C parent, printed from its plan, replaces K in the header the source
/// presents with the derived bits, a tag past them refused, and writes the
/// header it folded.
#[test]
fn the_c_parent_writes_k_from_the_body_alone() {
    let code = parent_code(false, Language::C11);
    assert_holds(
        &code,
        "    if (_p_header_k > 0x3ull) {\n        \
         return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;\n    }\n    \
         _f_header = (_f_header & ~0x60ull) | (_p_header_k << 5);\n    \
         const uint8_t _c_header = (uint8_t)_f_header;\n",
        "the C parent writes the stored K bits with the derived ones",
    );
}

/// The C++ parent refuses a tag past K, and clears K in the stored header
/// before it adds the derived bits.
#[test]
fn the_cpp_parent_writes_k_from_the_body_alone() {
    let code = parent_code(false, Language::Cpp);
    assert_holds(
        &code,
        "        if (_p_header_k > 0x3ull) \
         return ::SCE::Forge::CodecError::LengthOutOfRange;\n        \
         _f_header = (_f_header & ~0x60ull) | (_p_header_k << 5);\n",
        "the C++ parent writes the stored K bits with the derived ones",
    );
}

/// The Python parent refuses a tag past K, clears K in the header the source
/// presents before it adds the derived bits, and writes the header as it folded
/// it.
#[test]
fn the_python_parent_writes_k_from_the_body_alone() {
    let code = parent_code(false, Language::Python);
    assert_holds(
        &code,
        "    _c_header = src.header\n    \
         if _p_header_k > 0x3:\n        \
         raise LengthOutOfRange(\"header.K\")\n    \
         _c_header = (_c_header & ~0x60) | ((_p_header_k & 0x3) << 5)\n",
        "the Python parent writes the stored K bits with the derived ones",
    );
    assert!(
        code.lines()
            .any(|line| line.contains("w.write_u8(") && line.contains("_c_header")),
        "the Python parent writes the header it folded:\n{code}"
    );
}

/// The Go parent refuses a tag past K, and clears K in the header the source
/// presents before it folds in the derived bits.
///
/// Turns red where `go_source::fold_bits` keeps the presented K bits, or the
/// encode leaves `go_source::past_flag` out.
#[test]
fn the_go_parent_writes_k_from_the_body_alone() {
    let code = parent_code(false, Language::Go);
    assert_holds(
        &code,
        "\t_cHeader := src.Header()\n\
         \tif _pHeaderK > 0x3 {\n\t\treturn codec.ErrLengthOutOfRange\n\t}\n\
         \t_cHeader = (_cHeader &^ 0x60) | (uint8(_pHeaderK & 0x3) << 5)\n",
        "the Go parent writes the stored K bits with the derived ones",
    );
}

/// The Kotlin parent refuses a tag past K, clears K in the header the source
/// presents before it adds the derived bits, and writes the header as it folded
/// it.
#[test]
fn the_kotlin_parent_writes_k_from_the_body_alone() {
    let code = parent_code(false, Language::Kotlin);
    assert_holds(
        &code,
        "            if (_p_header_k > 0x3uL) {\n                \
         return CodecError.LengthOutOfRange\n            }\n            \
         _u_header = (_u_header and 0x60u.inv()) or \
         ((_p_header_k and 0x3uL).toUInt() shl 5)\n",
        "the Kotlin parent writes the stored K bits with the derived ones",
    );
}

// ── what a document states of it ────────────────────────────────────────

/// What `language` answers for the document `parent` beside the fixture's
/// codecs.
fn answer(parent: &str, language: Language) -> Result<(), ForgeError> {
    let dir = catch_all_fixture(false);
    let answered = answer_in(&dir, parent, language);
    let _ = std::fs::remove_dir_all(&dir);
    answered
}

/// What `language` answers for the document `text` beside those in `dir`.
fn answer_in(dir: &Path, text: &str, language: Language) -> Result<(), ForgeError> {
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric("parent"),
        language,
        dir,
        &options(language),
    )
    .map(|_| ())
    .map_err(|refused| refused.error)
}

/// The text of the fixture's parent.
fn parent_text() -> String {
    let dir = catch_all_fixture(false);
    let text = std::fs::read_to_string(dir.join("ca_parent.scxml")).expect("read a fixture");
    let _ = std::fs::remove_dir_all(&dir);
    text
}

/// A parent that states nothing of its encode is refused on every lane, at the
/// flag, by the arm that holds the tag, the flag's width and what to state.
///
/// Turns red where `derived` of `codec_totality.rs` names no refusal of the tag.
#[test]
fn a_parent_that_states_no_refusal_is_refused_at_the_flag() {
    let unstated = with(&parent_text(), MAY_FAIL, "");
    for &language in Language::ALL {
        let refused = answer(&unstated, language)
            .expect_err("the encode refuses a tag, and the document does not say so")
            .to_string();
        assert!(
            refused.contains(
                "codec 'parent': the encode refuses a value at `header.K`: the <sce:default> \
                 arm of `ca_child` at `key` may hold a tag past 3, the largest the 2 bits of the \
                 flag hold (LengthOutOfRange), and the codec does not declare \
                 sce:encode-may-fail=\"true\""
            ),
            "{language:?}: {refused}"
        );
    }
}

/// So is one that dispatches the body at an arm and at the default arm of its
/// own variant (docs/adr/0100 §1.2), by each of the two.
///
/// Turns red where `parent_tags` of `codec_roles.rs` asks an embedded body
/// alone.
#[test]
fn a_dispatch_at_an_arm_that_states_no_refusal_is_refused_by_each_arm() {
    let catalog = backend("tests/forge/resources");
    let stated = std::fs::read_to_string(catalog.join("codec_variant_dispatch_at_arm.scxml"))
        .expect("read the catalog's document");
    let refused = answer_in(&catalog, &with(&stated, MAY_FAIL, ""), Language::Rust)
        .expect_err("the encode refuses a tag, and the document does not say so")
        .to_string();
    assert!(
        refused.contains(
            "at `header.enc`: the <sce:default> arm of `codec_variant_tag_except_by_enc` at \
             `<arm 0x2>` and of `codec_variant_tag_except_by_enc` at `<default>` may hold a tag \
             past 3, the largest the 2 bits of the flag hold (LengthOutOfRange)"
        ),
        "{refused}"
    );
}

/// A flag of every bit of a tag refuses none, so a parent that states a refusal
/// of one is refused, and one that states nothing is written.
///
/// Turns red where `holds_tag_past` of `codec_roles.rs` does not hold the width
/// of the flag to the tag's.
#[test]
fn a_flag_of_a_whole_byte_holds_every_tag() {
    let wide = with(
        &with(
            &parent_text(),
            r#"sce:type="uint8" sce:byte="0" sce:bit-size="8">"#,
            r#"sce:type="uint16" sce:byte="0" sce:bit-size="16">"#,
        ),
        r#"<sce:flag name="K" bit="5" width="2"/>"#,
        r#"<sce:flag name="K" bit="5" width="8"/>"#,
    );
    let wide = with(&wide, r#"sce:byte="1"/>"#, r#"sce:byte="2"/>"#);
    let refused = answer(&wide, Language::Rust)
        .expect_err("the encode refuses nothing, and the document says it may")
        .to_string();
    assert!(refused.contains("its encode refuses no value"), "{refused}");
    for &language in Language::ALL {
        answer(&with(&wide, MAY_FAIL, ""), language)
            .unwrap_or_else(|refused| panic!("{language:?} writes the parent: {refused}"));
    }
}

/// C11, Go, Kotlin and Swift print the refusal in the encode they print from
/// the codec's plan alone. A codec a form keeps on the template's encode, here a
/// `float32`, is refused by name there, the arm, the flag and the form named;
/// Rust, C++ and Python never keep one.
///
/// Turns red where `tag_past_flag_unprinted` is not among the refusals of
/// `codec_construct_refusal`: the template's encode writes the low bits.
#[test]
fn a_template_encode_does_not_write_a_parent_that_owes_the_refusal() {
    let parent = with_a_reading(&parent_text());
    for language in [
        Language::C11,
        Language::Go,
        Language::Kotlin,
        Language::Swift,
    ] {
        let detail = match answer(&parent, language) {
            Err(ForgeError::Generate(boxed)) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("{language:?}: expected unsupported-feature, got {other:?}"),
            },
            Err(other) => panic!("{language:?}: expected a generate refusal, got {other:?}"),
            Ok(()) => panic!("{language:?}: the template's encode writes the tag's low bits"),
        };
        assert!(
            detail.starts_with(&format!(
                "codec 'parent': the <sce:default> arm of 'ca_child' at 'key' may hold a tag \
                 past the bits of the flag 'header.K' (docs/adr/0100 §1.2), which {language:?} \
                 refuses (length-out-of-range) only in the encode it prints from a codec's plan"
            )) && detail.contains("'reading'"),
            "{language:?}: {detail}"
        );
    }
}

// ── running what was generated ──────────────────────────────────────────
//
// Every driver runs the same two frames. The header holds mid (0x1d) and, in K
// (bits 5 and 6), the tag:
//   - 0x5d 0x07: tag 2, which no arm names, so the catch-all reads its one
//     byte; the decoded value's header is then given K = 1 (0x3d);
//   - 0x3d 0x12 0x34: tag 1, the two-byte arm; its header is given K = 2
//     (0x5d).
// Each encode must write the frame back: K from the body, not from the
// stored header, which would make 0x7d of either. A catch-all body of each of
// HELD_TAGS is then encoded: the first is the frame 0x7d 0x07, and each other
// is refused with no byte written.

/// A fresh directory for one run, holding every file of extension `ext` the
/// fixture generates for `language`; a Go file is in a directory of its own,
/// named by its package, and the Python modules are in the package
/// `PYTHON_PACKAGE`, since they import each other relatively.
fn project(language: Language, ext: &str, label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let fixture = catch_all_fixture(false);
    let files = generate_all(&fixture, language);
    let _ = std::fs::remove_dir_all(&fixture);
    let dir = std::env::temp_dir().join(format!(
        "sce_catch_all_{label}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the project directory");
    if matches!(language, Language::Python) {
        let package = dir.join(PYTHON_PACKAGE);
        std::fs::create_dir_all(&package).expect("make the Python package");
        std::fs::write(package.join("__init__.py"), "").expect("write __init__.py");
    }
    for (name, code) in files {
        let path = Path::new(&name);
        if path.extension().and_then(|e| e.to_str()) != Some(ext) {
            continue;
        }
        let target = if matches!(language, Language::Go) {
            let package = dir.join(path.file_stem().expect("a Go file has a stem"));
            std::fs::create_dir_all(&package).expect("make a package directory");
            package
        } else if matches!(language, Language::Python) {
            dir.join(PYTHON_PACKAGE)
        } else {
            dir.clone()
        };
        std::fs::write(target.join(name), code).expect("write a generated file");
    }
    dir
}

/// The text of `driver` with [`HELD_TAGS`] where it takes them.
fn over_the_tags(driver: &str) -> String {
    let made = driver.replace("@TAGS@", HELD_TAGS);
    assert_ne!(made, driver, "the driver takes the tags");
    made
}

/// A path of the repository.
fn backend(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Run `command` in `dir` and fail with what it said when it fails.
fn run(mut command: Command, dir: &Path, what: &str) {
    let out = command
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed in {}:\n{}{}",
        dir.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

const C_DRIVER: &str = r#"/* Decode each frame, store stale bits in K, and hold the encode to the
 * frame: K comes from the body, not from the stored header. */
#include "ca_parent.h"
#include <stdio.h>
#include <string.h>

static int fail(const char *what) {
    printf("%s\n", what);
    return 1;
}

/* Decode `frame` into `view`, store `stale` as its header, and encode: the
 * bytes must be the frame's. */
static int rewrite(const uint8_t *frame, size_t len, uint8_t stale, ca_parent_t *view) {
    sce_forge_cursor_t cursor = sce_forge_cursor_init(frame, len);
    memset(view, 0, sizeof *view);
    if (ca_parent_decode(&cursor, view) != SCE_FORGE_CODEC_OK) {
        return fail("the frame must decode");
    }
    view->header = stale;
    uint8_t buf[8];
    sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf);
    if (ca_parent_encode(view, &writer) != SCE_FORGE_CODEC_OK) {
        return fail("the decoded value must encode");
    }
    if (writer.pos != len || memcmp(buf, frame, len) != 0) {
        return fail("the encode must write K from the body");
    }
    return 0;
}

int main(void) {
    int failed = 0;
    ca_parent_t view;
    const uint8_t catch_all[2] = { 0x5du, 0x07u };
    failed |= rewrite(catch_all, sizeof catch_all, 0x3du, &view);
    if (view.key.body.kind != CA_CHILD_BODY_KIND_DEFAULT || view.key.body.default_tag != 2u
        || view.key.body.arm.default_body.payload != 0x07u) {
        failed |= fail("tag 2 must reach the catch-all, which keeps it");
    }
    /* The view holds the catch-all of the frame above, given each tag in turn. */
    const uint8_t tags[] = { @TAGS@ };
    for (size_t i = 0; i < sizeof tags; ++i) {
        view.key.body.default_tag = tags[i];
        uint8_t buf[8];
        sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf);
        const sce_forge_codec_status_t status = ca_parent_encode(&view, &writer);
        if (i == 0) {
            if (status != SCE_FORGE_CODEC_OK || writer.pos != 2 || buf[0] != 0x7du || buf[1] != 0x07u) {
                failed |= fail("a tag K has bits for is written into them");
            }
        } else if (status != SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE || writer.pos != 0) {
            failed |= fail("a tag past K is refused before a byte");
        }
    }
    const uint8_t wide[3] = { 0x3du, 0x12u, 0x34u };
    failed |= rewrite(wide, sizeof wide, 0x5du, &view);
    if (view.key.body.kind != CA_CHILD_BODY_KIND_CA_WIDE || view.key.body.arm.ca_wide.payload != 0x1234u) {
        failed |= fail("tag 1 must reach the two-byte arm");
    }
    return failed;
}
"#;

const CPP_DRIVER: &str = r#"// Decode each frame, store stale bits in K, and hold the encode to the
// frame: K comes from the body, not from the stored header.
#include "ca_parent.h"

#include <cstdint>
#include <cstdio>
#include <optional>
#include <variant>
#include <vector>

namespace {

using Parent = ::SCE::Generated::CaParent::CaParent;
using Child = ::SCE::Generated::CaChild::CaChild;
using ChildArm = ::SCE::Generated::CaChild::CaChildVariant;
using CatchAll = ::SCE::Generated::CaChild::CaChildDefault;
using Local = ::SCE::Generated::CaLocal::CaLocal;
using Wide = ::SCE::Generated::CaWide::CaWide;

int fail(const char* what) {
    std::printf("%s\n", what);
    return 1;
}

// Decode `frame`, make the value again with `stale` as its header, and encode:
// the bytes must be the frame's. The value is printed from its plan
// (docs/adr/0081 step 4), so it is made by its constructor and read by its
// accessors.
::SCE::Forge::Decoded<Parent> rewrite(const std::vector<std::uint8_t>& frame, std::uint8_t stale, int& failed) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    ::SCE::Forge::Decoded<Parent> decoded = Parent::decode(cursor);
    if (!decoded.has_value()) {
        failed |= fail("the frame must decode");
        return decoded;
    }
    const Parent restated(stale, decoded->key());
    std::vector<std::uint8_t> written;
    ::SCE::Forge::VectorSink sink(written);
    if (restated.encode(sink).has_value()) {
        failed |= fail("the decoded value must encode");
    } else if (written != frame) {
        failed |= fail("the encode must write K from the body");
    }
    return decoded;
}

}  // namespace

int main() {
    int failed = 0;
    const auto held = rewrite({0x5d, 0x07}, 0x3d, failed);
    const CatchAll* catch_all = held.has_value() ? std::get_if<CatchAll>(&held->key().body()) : nullptr;
    if (catch_all == nullptr || catch_all->tag != 2 || catch_all->body.payload() != 0x07) {
        failed |= fail("tag 2 must reach the catch-all, which keeps it");
    }
    bool first = true;
    for (const std::uint8_t tag : {@TAGS@}) {
        const Parent value(0x1d, Child(ChildArm(CatchAll{tag, Local(0x07)})));
        std::vector<std::uint8_t> written;
        ::SCE::Forge::VectorSink sink(written);
        const std::optional<::SCE::Forge::CodecError> refused = value.encode(sink);
        if (first) {
            if (refused.has_value() || written != std::vector<std::uint8_t>{0x7d, 0x07}) {
                failed |= fail("a tag K has bits for is written into them");
            }
        } else if (refused != ::SCE::Forge::CodecError::LengthOutOfRange || !written.empty()) {
            failed |= fail("a tag past K is refused before a byte");
        }
        first = false;
    }
    const auto named = rewrite({0x3d, 0x12, 0x34}, 0x5d, failed);
    const Wide* wide = named.has_value() ? std::get_if<Wide>(&named->key().body()) : nullptr;
    if (wide == nullptr || wide->payload() != 0x1234) {
        failed |= fail("tag 1 must reach the two-byte arm");
    }
    return failed;
}
"#;

/// The package the Python run puts the generated modules in; the driver
/// imports from it.
const PYTHON_PACKAGE: &str = "ca";

const PYTHON_DRIVER: &str = r#"# Decode each frame, store stale bits in K, and hold the encode to the
# frame: K comes from the body, not from the stored header.
import sys

from sce_forge_runtime.codec import BytearraySink, LengthOutOfRange, SceCursor

from ca.ca_child import CaChild, CaChildDefault
from ca.ca_local import CaLocal
from ca.ca_parent import CaParent
from ca.ca_wide import CaWide

failed = False


def fail(what):
    global failed
    print(what)
    failed = True


def rewrite(frame, stale):
    """Decode `frame`, store `stale` as its header, and encode: the bytes
    must be the frame's."""
    value = CaParent.decode(SceCursor(frame))
    if value is None:
        fail("the frame must decode")
        return None
    value.header = stale
    if value.encode_to_bytes() != frame:
        fail("the encode must write K from the body")
    return value


held = rewrite(bytes([0x5D, 0x07]), 0x3D)
if (
    held is None
    or not isinstance(held.key.body, CaChildDefault)
    or held.key.body.tag != 2
    or held.key.body.body.payload != 0x07
):
    fail("tag 2 must reach the catch-all, which keeps it")
for place, tag in enumerate([@TAGS@]):
    value = CaParent(header=0x1D, key=CaChild(body=CaChildDefault(tag=tag, body=CaLocal(payload=7))))
    written = bytearray()
    refused = False
    try:
        value.encode(BytearraySink(written))
    except LengthOutOfRange:
        refused = True
    if place == 0:
        if refused or written != bytes([0x7D, 0x07]):
            fail("a tag K has bits for is written into them")
    elif not refused or written:
        fail("a tag past K is refused before a byte")
named = rewrite(bytes([0x3D, 0x12, 0x34]), 0x5D)
if named is None or not isinstance(named.key.body, CaWide) or named.key.body.payload != 0x1234:
    fail("tag 1 must reach the two-byte arm")
sys.exit(1 if failed else 0)
"#;

const GO_DRIVER: &str = r#"// Decode each frame, store stale bits in K, and hold the encode to the
// frame: K comes from the body, not from the stored header.
package main

import (
	"bytes"
	"fmt"
	"os"

	"github.com/newmassrael/sce-forge-runtime/codec"

	"example.com/sce-catch-all/ca_child"
	"example.com/sce-catch-all/ca_local"
	"example.com/sce-catch-all/ca_parent"
)

var failed bool

func fail(what string) {
	fmt.Println(what)
	failed = true
}

// rewrite decodes frame, makes it again with stale as its header, and
// encodes: the bytes must be the frame's.
func rewrite(frame []byte, stale byte) *ca_parent.CaParent {
	cursor := codec.NewSceCursor(frame)
	value, err := ca_parent.DecodeCaParent(&cursor)
	if err != nil {
		fail("the frame must decode")
		return nil
	}
	restated := ca_parent.MakeCaParent(stale, value.Key())
	var out []byte
	if err := restated.Encode(codec.NewBytesSink(&out)); err != nil {
		fail("the decoded value must encode")
	} else if !bytes.Equal(out, frame) {
		fail("the encode must write K from the body")
	}
	return value
}

func main() {
	held := rewrite([]byte{0x5d, 0x07}, 0x3d)
	if held == nil {
		fail("tag 2 must reach the catch-all, which keeps it")
	} else if arm, ok := held.Key().Body().(ca_child.CaChildVariantDefault); !ok || arm.Tag().Value() != 2 || arm.Body().Payload() != 0x07 {
		fail("tag 2 must reach the catch-all, which keeps it")
	}
	for place, tag := range []uint8{@TAGS@} {
		held, ok := ca_child.MakeCaChildUnknownTag(tag)
		if !ok {
			fail("no arm of the child names the tag")
			continue
		}
		local := ca_local.MakeCaLocal(7)
		child := ca_child.MakeCaChild(ca_child.MakeCaChildVariantDefault(held, &local))
		value := ca_parent.MakeCaParent(0x1d, &child)
		var out []byte
		err := value.Encode(codec.NewBytesSink(&out))
		if place == 0 {
			if err != nil || !bytes.Equal(out, []byte{0x7d, 0x07}) {
				fail("a tag K has bits for is written into them")
			}
		} else if err != codec.ErrLengthOutOfRange || len(out) != 0 {
			fail("a tag past K is refused before a byte")
		}
	}
	named := rewrite([]byte{0x3d, 0x12, 0x34}, 0x5d)
	if named == nil {
		fail("tag 1 must reach the two-byte arm")
	} else if arm, ok := named.Key().Body().(ca_child.CaChildVariantCaWide); !ok || arm.Body().Payload() != 0x1234 {
		fail("tag 1 must reach the two-byte arm")
	}
	if failed {
		os.Exit(1)
	}
}
"#;

const KOTLIN_DRIVER: &str = r#"// Decode each frame, store stale bits in K, and hold the encode to the
// frame: K comes from the body, not from the stored header.
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.generated.ca_child.CaChild
import com.sce.generated.ca_child.CaChildUnknownTag
import com.sce.generated.ca_child.CaChildVariant
import com.sce.generated.ca_local.CaLocal
import com.sce.generated.ca_parent.CaParent
import kotlin.system.exitProcess

var failed = false

fun fail(what: String) {
    println(what)
    failed = true
}

// Decode `frame`, store `stale` as its header, and encode: the bytes must be
// the frame's.
fun rewrite(frame: ByteArray, stale: Int): CaParent? {
    val value = CaParent.decode(SceCursor(frame)).valueOrNull()
    if (value == null) {
        fail("the frame must decode")
        return null
    }
    value.header = stale.toUByte()
    val out = mutableListOf<Byte>()
    if (value.encode(MutableListSink(out)) != null) {
        fail("the decoded value must encode")
    } else if (!out.toByteArray().contentEquals(frame)) {
        fail("the encode must write K from the body")
    }
    return value
}

fun main() {
    val held = rewrite(byteArrayOf(0x5d, 0x07), 0x3d)?.key?.body as? CaChildVariant.Default
    if (held == null || held.tag.tag.toInt() != 2 || held.body.payload.toInt() != 0x07) {
        fail("tag 2 must reach the catch-all, which keeps it")
    }
    for ((place, tag) in listOf(@TAGS@).withIndex()) {
        val past = CaChildUnknownTag.of(tag.toUByte())
        if (past == null) {
            fail("no arm of the child names the tag")
            continue
        }
        val child = CaChild(body = CaChildVariant.Default(tag = past, body = CaLocal(payload = 7u)))
        val out = mutableListOf<Byte>()
        val refused = CaParent(header = 0x1du, key = child).encode(MutableListSink(out))
        if (place == 0) {
            if (refused != null || !out.toByteArray().contentEquals(byteArrayOf(0x7d, 0x07))) {
                fail("a tag K has bits for is written into them")
            }
        } else if (refused != CodecError.LengthOutOfRange || out.isNotEmpty()) {
            fail("a tag past K is refused before a byte")
        }
    }
    val wide = rewrite(byteArrayOf(0x3d, 0x12, 0x34), 0x5d)?.key?.body as? CaChildVariant.CaWide
    if (wide == null || wide.body.payload.toInt() != 0x1234) {
        fail("tag 1 must reach the two-byte arm")
    }
    if (failed) {
        exitProcess(1)
    }
}
"#;

/// The C parent writes back each frame it decoded, whatever its stored K, and
/// refuses a catch-all whose tag K has no bits for.
///
/// Turns red, as the run of each lane below, where the lane folds the tag's
/// low bits in, or refuses it after a byte.
#[test]
fn the_c_parent_writes_back_each_frame() {
    let Some(gcc) =
        sce_build::toolchain::require_or_skip("gcc", "compile and run the C parent of a catch-all")
    else {
        return;
    };
    let dir = project(Language::C11, "h", "c");
    std::fs::write(dir.join("driver.c"), over_the_tags(C_DRIVER)).expect("write the driver");
    let mut build = Command::new(gcc);
    build
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror"])
        .arg(format!(
            "-I{}",
            backend("backends/c/forge-runtime/include").display()
        ))
        .arg(format!(
            "-I{}",
            backend("backends/c/runtime/include").display()
        ))
        .arg(format!("-I{}", dir.display()))
        .args(["-o", "driver", "driver.c"]);
    run(build, &dir, "gcc");
    run(Command::new(dir.join("driver")), &dir, "the C driver");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The C++ parent writes back each frame it decoded, whatever its stored K.
#[test]
fn the_cpp_parent_writes_back_each_frame() {
    let Some(gxx) = sce_build::toolchain::require_or_skip(
        "g++",
        "compile and run the C++ parent of a catch-all",
    ) else {
        return;
    };
    let dir = project(Language::Cpp, "h", "cpp");
    std::fs::write(dir.join("driver.cpp"), over_the_tags(CPP_DRIVER)).expect("write the driver");
    let mut build = Command::new(gxx);
    build
        .args(["-std=c++17", "-Wall", "-Wextra", "-Werror"])
        .arg(format!(
            "-I{}",
            backend("backends/cpp/forge-runtime/include").display()
        ))
        .arg(format!("-I{}", dir.display()))
        .args(["-o", "driver", "driver.cpp"]);
    run(build, &dir, "g++");
    run(Command::new(dir.join("driver")), &dir, "the C++ driver");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Python parent writes back each frame it decoded, whatever its stored
/// K.
#[test]
fn the_python_parent_writes_back_each_frame() {
    let Some(python) =
        sce_build::toolchain::require_or_skip("python3", "run the Python parent of a catch-all")
    else {
        return;
    };
    let dir = project(Language::Python, "py", "py");
    std::fs::write(dir.join("driver.py"), over_the_tags(PYTHON_DRIVER)).expect("write the driver");
    let mut driver = Command::new(python);
    driver
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", backend("backends/python/forge-runtime"));
    run(driver, &dir, "the Python driver");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Go parent writes back each frame it decoded, whatever its stored K.
#[test]
fn the_go_parent_writes_back_each_frame() {
    let Some(go) =
        sce_build::toolchain::require_or_skip("go", "build and run the Go parent of a catch-all")
    else {
        return;
    };
    let dir = project(Language::Go, "go", "go");
    std::fs::write(
        dir.join("go.mod"),
        format!(
            "module {GO_MODULE}\n\n\
             go 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            backend("backends/go/forge-runtime").display()
        ),
    )
    .expect("write go.mod");
    std::fs::write(dir.join("main.go"), over_the_tags(GO_DRIVER)).expect("write the driver");
    let mut vet = Command::new(&go);
    vet.args(["vet", "./..."]);
    run(vet, &dir, "go vet");
    let mut driver = Command::new(go);
    driver.args(["run", "."]);
    run(driver, &dir, "the Go driver");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Kotlin forge runtime jar, which Gradle builds into the runtime's
/// `build/libs`, if it has been built.
fn kotlin_runtime_jar() -> Option<PathBuf> {
    std::fs::read_dir(backend("backends/kotlin/forge-runtime").join("build/libs"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|path| {
            path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("sce-forge-runtime-kotlin-jvm") && n.ends_with(".jar")
            })
        })
}

/// The Kotlin parent writes back each frame it decoded, whatever its stored
/// K. The parent's `when` over the embedded variant names the catch-all,
/// without which it does not compile.
#[test]
fn the_kotlin_parent_writes_back_each_frame() {
    let purpose = "compile and run the Kotlin parent of a catch-all";
    let Some(kotlinc) = sce_build::toolchain::require_or_skip("kotlinc", purpose) else {
        return;
    };
    let Some(java) = sce_build::toolchain::require_or_skip("java", purpose) else {
        return;
    };
    let Some(jar) = kotlin_runtime_jar() else {
        sce_build::toolchain::skipped(
            "the Kotlin forge runtime jar is not built \
             (run `./gradlew :sce-forge-runtime-kotlin:jvmJar` from the workspace root)",
        );
        return;
    };
    let dir = project(Language::Kotlin, "kt", "kt");
    std::fs::write(dir.join("Driver.kt"), over_the_tags(KOTLIN_DRIVER)).expect("write the driver");
    let sources: Vec<String> = std::fs::read_dir(&dir)
        .expect("read the project directory")
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(".kt"))
        .collect();
    let mut build = common::kotlin::kotlinc(kotlinc);
    build
        .args(["-Werror", "-include-runtime", "-d", "driver.jar", "-cp"])
        .arg(&jar)
        .args(sources);
    run(build, &dir, "kotlinc");
    let mut driver = Command::new(java);
    driver
        .arg("-cp")
        .arg(format!("driver.jar:{}", jar.display()))
        .arg("DriverKt");
    run(driver, &dir, "the Kotlin driver");
    let _ = std::fs::remove_dir_all(&dir);
}
