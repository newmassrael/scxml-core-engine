// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust positional codec's size is the sum of its fields' widths, found
//! without writing them (docs/adr/0200): `{Codec}Wire::size_of` is the program
//! the write runs with each write replaced by the width it adds, a VLE by the
//! runtime's one `vle_width` out of line, a codec the value holds by its own
//! `size_of`, a list by the sum of its entries' sizes. A codec every width of
//! which the plan states is a constant. A parent measures a body by it, the
//! encode's guard runs it, and so does the counted-source witness; no printed
//! codec writes into a sink that counts. What each size answers, byte for byte
//! against the encode, is held by the test-vector sidecars and by
//! `backends/rust/forge-conformance`.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the resource codec `name` generates, its imports among it, every
/// file joined.
fn rust_of(name: &str) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The words of `text`, each separated by one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The impl of the wire `wire` that holds its encode, to the brace that
/// closes it.
fn wire_impl<'c>(code: &'c str, wire: &str) -> &'c str {
    let head = format!("impl {wire} {{\n");
    let at = code
        .find(head.as_str())
        .unwrap_or_else(|| panic!("`{wire}` is printed:\n{code}"));
    let rest = &code[at..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("the impl of `{wire}` closes:\n{rest}"));
    &rest[..end + 3]
}

/// The function of `code` whose head is `head`, from it to its closing
/// brace, with the attributes on the lines before it.
fn function<'c>(code: &'c str, head: &str) -> &'c str {
    let at = code
        .find(head)
        .unwrap_or_else(|| panic!("`{head}` is printed:\n{code}"));
    let start = code[..at]
        .trim_end_matches(' ')
        .trim_end_matches('\n')
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("#["))
        .map(|line| line.len() + 1)
        .sum::<usize>();
    let rest = &code[at..];
    let end = rest
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("`{head}` closes:\n{rest}"));
    &code[at - start.min(at)..at + end + 6]
}

/// A codec whose one field is a byte has the size one, a constant the plan
/// states, inlined into whatever measures it.
///
/// Turns red where `constant_size` of `rust_source.rs` stops folding a
/// codec every width of which is fixed, or `size_functions` stops printing
/// the constant it finds.
#[test]
fn a_codec_of_fixed_fields_has_a_constant_size() {
    let code = rust_of("codec_zenoh_close");
    let wire = wire_impl(&code, "CodecZenohCloseWire");
    let size = function(wire, "    pub fn size_of<");
    assert_eq!(
        flat(size),
        "#[inline(always)] pub fn size_of<S: CodecZenohCloseForm + ?Sized>(src: &S) -> usize { \
         let _ = src; 1 }",
        "the size of codec_zenoh_close is not the constant 1:\n{size}"
    );
}

/// A VLE adds the width the runtime's one `vle_width` gives, called out of
/// line, and the size writes into no sink.
///
/// Turns red where `put_vle` of `rust_source.rs` stops adding the width in
/// a size, or the size counts a write again.
#[test]
fn a_vle_adds_the_runtimes_one_width() {
    let code = rust_of("codec_zenoh_ext_zint");
    let wire = wire_impl(&code, "CodecZenohExtZintWire");
    let size = function(wire, "    pub fn size_of<");
    // A codec that writes its parts alone sizes them by one function.
    let body = if size.contains("src.lowered(Self::size_parts)") {
        function(wire, "    fn size_parts(")
    } else {
        size
    };
    assert!(
        body.contains("_n += ::sce_forge_runtime::codec::vle_width("),
        "the size of codec_zenoh_ext_zint adds no VLE width:\n{wire}"
    );
    assert!(
        !wire.contains("CountSink") && !wire.contains("count_printed"),
        "codec_zenoh_ext_zint counts a write:\n{wire}"
    );
}

/// A parent sizes a body it holds by the body's own `size_of` and passes on
/// the refusal its encode can make; the parent's encode finds that refusal by
/// its own size before it writes, and its size answers it.
///
/// Turns red where the embed of `streamed` in `rust_source.rs` stops sizing a
/// body by its `size_of`, or `encode_impl` guards the write by anything but
/// the size.
#[test]
fn a_parent_sizes_a_body_by_the_bodys_size() {
    let code = rust_of("codec_encoded_length_checked");
    let wire = wire_impl(&code, "CodecEncodedLengthCheckedWire");
    let size = function(wire, "    pub fn size_of<");
    let flat_size = flat(size);
    assert!(
        flat_size.contains("-> Result<usize, CodecError>")
            && flat_size
                .contains("_n += super::codec_length_shared::CodecLengthSharedWire::size_of(")
            && flat_size.contains(")?;"),
        "codec_encoded_length_checked does not size its body by the body's size:\n{size}"
    );
    let encode = function(wire, "    pub fn encode_form<");
    assert!(
        encode.contains("Self::size_of(src)?;"),
        "codec_encoded_length_checked's encode is not guarded by its size:\n{encode}"
    );
    assert!(
        !wire.contains("CountSink") && !wire.contains("count_printed"),
        "codec_encoded_length_checked counts a write:\n{wire}"
    );
}

/// A list adds the size of each entry it holds, each by the entry codec's own
/// `size_of`.
///
/// Turns red where the list of `streamed` in `rust_source.rs` stops sizing
/// each entry by its `size_of`.
#[test]
fn a_list_adds_the_size_of_each_entry() {
    let code = rust_of("codec_repeat_basic");
    let wire = wire_impl(&code, "CodecRepeatBasicWire");
    assert!(
        flat(wire).contains("_n += super::codec_repeat_elem::CodecRepeatElemWire::size_of(&_e"),
        "codec_repeat_basic does not size each entry by its size:\n{wire}"
    );
    assert!(
        !wire.contains("CountSink"),
        "codec_repeat_basic counts a write:\n{wire}"
    );
}

/// The counted-source witness asks the codec its size: `SourceWrite::size`
/// answers `size_of`, so `measure` writes nothing to find it.
///
/// Turns red where `measure_impl_of` of `rust_source.rs` drops the size it
/// is handed.
#[test]
fn the_witness_asks_the_codec_its_size() {
    let code = rust_of("codec_zenoh_close");
    let head = "::sce_forge_runtime::codec::SourceWrite<S> for CodecZenohCloseWire {";
    let at = code
        .find(head)
        .unwrap_or_else(|| panic!("`{head}` is printed:\n{code}"));
    let rest = &code[at..];
    let end = rest.find("\n}\n").unwrap_or(rest.len());
    let impl_ = flat(&rest[..end]);
    assert!(
        impl_.contains(
            "fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> { \
             Ok(Self::size_of(src)) }"
        ),
        "the witness of codec_zenoh_close does not ask its size:\n{impl_}"
    );
}

/// The count of each arm's entry is the size of what the entry writes, found
/// without writing: no entry counts a write into a sink that counts.
///
/// Turns red where `arm_entry` of `rust_source.rs` counts the entry's write
/// again.
#[test]
fn an_arms_count_is_its_size() {
    let code = rust_of("codec_zenoh_request");
    let wire = wire_impl(&code, "CodecZenohRequestWire");
    for alias in [
        "codec_zenoh_msg_put",
        "codec_zenoh_msg_del",
        "codec_zenoh_query",
    ] {
        let count = function(wire, &format!("    pub fn count_{alias}("));
        assert!(
            !count.contains("CountSink") && !count.contains("write_"),
            "`count_{alias}` counts a write:\n{count}"
        );
        assert!(
            count.contains("::size_of(body") || count.contains("Self::size_parts(&"),
            "`count_{alias}` is not the size of its body:\n{count}"
        );
    }
}
