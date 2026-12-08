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

/// The Rust the resource codec `name` generates under `options`, every file
/// of its unit joined. A codec it imports is no part of that unit: its own
/// document generates it.
fn rust_with(name: &str, options: &ForgeCompileOptions) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        options,
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// [`rust_with`] under the options a build has by default.
fn rust_of(name: &str) -> String {
    rust_with(name, &ForgeCompileOptions::default())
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

/// The constant size of `codec_zenoh_close`, one byte, as [`flat`] words.
const CLOSE_SIZE: &str = "pub fn size_of<S: CodecZenohCloseForm + ?Sized>(src: &S) -> usize { \
                          let _ = src; 1 }";

/// A codec whose one field is a byte has the size one, a constant the plan
/// states, which whatever measures it folds. A build that does not ask its
/// writes inlined marks no function so (docs/adr/0061), the size among them.
///
/// Turns red where `constant_size` of `rust_source.rs` stops folding a
/// codec every width of which is fixed, or `size_functions` stops printing
/// the constant it finds, or marks it inline whatever the build asks.
#[test]
fn a_codec_of_fixed_fields_has_a_constant_size() {
    let code = rust_of("codec_zenoh_close");
    let wire = wire_impl(&code, "CodecZenohCloseWire");
    let size = function(wire, "    pub fn size_of<");
    assert_eq!(
        flat(size),
        CLOSE_SIZE,
        "the size of codec_zenoh_close is not the constant 1:\n{size}"
    );
}

/// A constant size carries the attribute every function that writes carries
/// (docs/adr/0200, D3): `#[inline(always)]` where the build asks every write
/// inlined (`inline_encode`, docs/adr/0061), and the function is otherwise
/// the one a build that does not ask prints.
///
/// Turns red where the constant of `size_functions` in `rust_source.rs`
/// stops taking `write_attribute` of the build's `inline_encode`.
#[test]
fn a_constant_size_is_inlined_where_the_build_asks_every_write_inlined() {
    let options = ForgeCompileOptions {
        inline_encode: true,
        ..ForgeCompileOptions::default()
    };
    let code = rust_with("codec_zenoh_close", &options);
    let wire = wire_impl(&code, "CodecZenohCloseWire");
    let size = function(wire, "    pub fn size_of<");
    assert_eq!(
        flat(size),
        format!("#[inline(always)] {CLOSE_SIZE}"),
        "the constant size of codec_zenoh_close is not marked inline:\n{size}"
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
    // A codec a parent sets a flag of is sized by `size_of_in`, and
    // `size_of` is that with none set.
    let size = if size.contains("Self::size_of_in(") {
        function(wire, "    pub fn size_of_in<")
    } else {
        size
    };
    // A codec that writes its parts alone sizes them by one function.
    let body = if size.contains("Self::size_parts") {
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

/// Every size function of `code` (`size_of`, `size_of_in`, `size_parts`
/// and an arm's `count_`), each from its head to its closing brace.
fn size_functions(code: &str) -> Vec<&str> {
    let heads = [
        "pub fn size_of<",
        "pub fn size_of_in<",
        "fn size_parts(",
        "pub fn count_",
    ];
    let mut out = Vec::new();
    let mut at = 0;
    for line in code.split_inclusive('\n') {
        if line.starts_with("    ") && heads.iter().any(|head| line.trim_start().starts_with(head))
        {
            let rest = &code[at..];
            if let Some(end) = rest.find("\n    }\n") {
                out.push(&rest[..end + 6]);
            }
        }
        at += line.len();
    }
    out
}

/// A size reads the flags a parent sets only where it is handed them, as the
/// write reads them only in `write_printed_in`: the prologue the size shares
/// with the write folds them into the carrier, so a size that runs it takes
/// them (`size_of_in`), or binds none set (`size_of`, an arm's `count_`).
///
/// Turns red where `size_functions` of `rust_source.rs` prints the size's
/// prologue in a function that takes no `over`, or `arm_size_statements`
/// stops binding the flags none set.
#[test]
fn a_size_binds_the_flags_a_parent_sets_where_it_reads_them() {
    for name in [
        "codec_chain_prev_entry",
        "codec_zenoh_ext_entry",
        "codec_zenoh_msg_del",
        "codec_zenoh_request",
    ] {
        let code = rust_of(name);
        let sizes = size_functions(&code);
        assert!(!sizes.is_empty(), "{name} prints no size:\n{code}");
        for size in sizes {
            if size.contains(" over.") || size.contains(", over)") {
                assert!(
                    size.contains("over: &") || size.contains("let over = &"),
                    "a size of {name} reads the flags a parent sets and is not handed them:\n{size}"
                );
            }
        }
    }
}

/// A codec a parent sets a flag of has `size_of_in`, which takes the flags,
/// and `size_of` is it with none set; a chain that writes each entry with
/// the flag that says another follows sizes each entry with that flag. The
/// entry is printed by its own document and the chain by the carrier's.
///
/// Turns red where `size_functions` of `rust_source.rs` stops printing
/// `size_of_in`, or the list of `streamed` sizes a chain's entries by
/// `size_of` where the write hands them the flag.
#[test]
fn a_chain_sizes_each_entry_with_the_flag_it_writes_it_with() {
    let entry_code = rust_of("codec_chain_prev_entry");
    let entry = wire_impl(&entry_code, "CodecChainPrevEntryWire");
    let size = flat(function(entry, "    pub fn size_of<"));
    assert!(
        size.contains("Self::size_of_in(src, &CodecChainPrevEntryOverrides::default())"),
        "the entry's size_of is not its size_of_in with no flag set:\n{size}"
    );
    let sized_in = function(entry, "    pub fn size_of_in<");
    assert!(
        sized_in.contains("over: &CodecChainPrevEntryOverrides")
            && sized_in.contains("over.header_z"),
        "the entry's size_of_in does not take the flags its prologue folds:\n{sized_in}"
    );
    let code = rust_of("codec_chain_prev_carrier");
    let carrier = flat(wire_impl(&code, "CodecChainPrevCarrierWire"));
    assert!(
        carrier.contains("CodecChainPrevEntryWire::size_of_in(&_e, &")
            && carrier.contains("CodecChainPrevEntryOverrides::header_z(_i + 1 < "),
        "the chain does not size each entry with the flag it writes it with:\n{carrier}"
    );
}
