// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `bytes` field is presented as a run of slices (docs/adr/0171, decision
//! 7): the codec's source presents it as `Bounded<impl ByteRun, MAX, MIN>`, so
//! a consumer's type and every form of the codec's own lend whatever run they
//! hold, the parts hold it as a `Bounded<FrameRun>` (docs/adr/0180, D5) and the
//! value keeps `Bytes` as what it holds, and the encode reads the field's
//! length from the run and writes it one slice at a time. Where the build reads
//! the codec by its table, a consumer's source presents the run the parts hold,
//! the layout the table reads. A text is the same run of the texts a sender
//! gathers it from (docs/adr/0180, amendment of 2026-12-17): the source
//! presents `Bounded<impl TextRun>`, the parts hold `Bounded<FrameTextRun>`, its
//! length is the run's and its bytes are written by the write of a run.

use std::path::PathBuf;

use sce_build::forge::body_reads::InlineDecode;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the codec `name` generates under `options`, every file joined.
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

/// The query's parameters, a gated byte string of no bound, as a run.
const PARAMETERS_RUN: &str = "Option<::sce_forge_runtime::codec::Bounded<impl \
                              ::sce_forge_runtime::codec::ByteRun, { usize::MAX }>>";

/// The query's parameters as the parts hold them: a run of slices, borrowed
/// for `'a`.
fn parameters_frame_run(lifetime: &str) -> String {
    format!(
        "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<{lifetime}>, \
         {{ usize::MAX }}>"
    )
}

#[test]
fn a_bytes_field_is_presented_as_a_run_and_written_one_slice_at_a_time() {
    let query = rust_with("codec_zenoh_query", &ForgeCompileOptions::default());
    // The source presents a run; every form presents it as the source does.
    let declared = format!("    fn parameters(&self) -> {PARAMETERS_RUN};");
    assert!(
        query.contains(&declared),
        "the query's source does not present its parameters as a run:\n{query}"
    );
    let presented = format!("    fn parameters(&self) -> {PARAMETERS_RUN} {{");
    assert!(
        query.matches(&presented).count() >= 3,
        "a form of the query (`&T`, the parts, the owned value) presents its parameters \
         otherwise than the trait:\n{query}"
    );
    assert!(
        !query.contains("fn parameters(&self) -> Option<::sce_forge_runtime::codec::Bytes<'_"),
        "an accessor of the query still returns one slice:\n{query}"
    );
    // The parts hold a run of slices, in the runtime's `Maybe`.
    let held = format!(
        "pub parameters: ::sce_forge_runtime::codec::Maybe<{}>,",
        parameters_frame_run("'a")
    );
    assert!(
        query.contains(&held),
        "the query's parts do not hold their parameters as a run of slices:\n{query}"
    );
    // The length is the run's length, and the bytes are written slice by slice.
    assert!(
        query.contains("let _n_d_parameters_len_0: usize = match src.parameters() {\n            Some(_v) => _v.len(),"),
        "the query's parameters length is not read off the run:\n{query}"
    );
    assert!(
        query.contains(
            "if let Some(_v) = src.parameters() {\n            _v.write_to(w)?;\n        }"
        ),
        "the query's parameters are not written as the run its source presents:\n{query}"
    );
    assert!(
        !query.contains("w.write_bytes(_v.into_inner())"),
        "the query writes its parameters as one slice:\n{query}"
    );
}

/// The run every form of the ZBuf extension, and a consumer's type, presents
/// its bytes as, in a build that prints the codec; the parts hold a run of
/// slices.
///
/// Turns red where `accessor_type` of `rust_source.rs` presents a byte string
/// as the parts' run or as one slice, or `parts_value_type` holds it
/// otherwise.
#[test]
fn a_printed_codecs_source_presents_whatever_run_holds_its_bytes() {
    let zbuf = rust_with("codec_zenoh_ext_zbuf", &ForgeCompileOptions::default());
    assert!(
        zbuf.contains(
            "    fn value(&self) -> ::sce_forge_runtime::codec::Bounded<impl ::sce_forge_runtime::codec::ByteRun, 4294967295>;"
        ) && zbuf.contains(
            "    pub value: ::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, 4294967295>,"
        ),
        "the ZBuf extension's source and parts do not hold its bytes as a run:\n{zbuf}"
    );
    // The bytes a value holds are written where they lie, as a run, and lent
    // to no parts.
    assert!(
        zbuf.contains("src.value().write_to(w)?;"),
        "the ZBuf extension does not write its value as a run:\n{zbuf}"
    );
    assert!(
        !zbuf.contains("::sce_forge_runtime::codec::Bounded::lent(&"),
        "the ZBuf extension lends its value to its parts:\n{zbuf}"
    );
}

/// The Rust of the codec `name` in a build that reads every codec `document`
/// reaches by its table.
fn rust_by_table(document: &str, name: &str) -> String {
    let document = resource_dir()
        .join(format!("{document}.scxml"))
        .display()
        .to_string();
    let sites = sce_build::forge::body_reads::of_documents(&[document], &[], |_| true);
    let none_hot = sites
        .hot_codecs(core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
    rust_with(
        name,
        &ForgeCompileOptions {
            inline_decode: InlineDecode::Codecs(none_hot),
            body_reads: sites,
            ..ForgeCompileOptions::default()
        },
    )
}

/// Where the build reads a codec by its table, a consumer's source presents
/// the run the parts hold, which the parts are made of: of the slices of the
/// ZBuf extension's bytes, and of the texts of the locator's address.
///
/// Turns red where `source_definition` of `rust_source.rs` presents a byte
/// string or a text otherwise than `parts_value_type` holds it.
#[test]
fn a_table_codecs_source_presents_the_run_its_parts_hold() {
    let zbuf = rust_by_table("codec_zenoh_request", "codec_zenoh_ext_zbuf");
    let run = "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun";
    assert!(
        zbuf.contains("pub fn of<S: CodecZenohExtZbufSource + ?Sized>")
            && zbuf.contains(&format!("    fn value(&self) -> {run}<'_>, 4294967295>;"))
            && zbuf.contains(&format!("    pub value: {run}<'a>, 4294967295>,")),
        "the ZBuf extension's source and parts do not hold its bytes as one run:\n{zbuf}"
    );
    let locator = rust_by_table("codec_zenoh_locator", "codec_zenoh_locator");
    let run = "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun";
    assert!(
        locator.contains("pub fn of<S: CodecZenohLocatorSource + ?Sized>")
            && locator.contains(&format!("    fn locator(&self) -> {run}<'_>, 255>;"))
            && locator.contains(&format!("    pub locator: {run}<'a>, 255>,")),
        "the locator's source and parts do not hold its text as one run:\n{locator}"
    );
}

#[test]
fn a_text_is_presented_as_a_run_of_texts_and_written_one_piece_at_a_time() {
    let wireexpr = rust_with("codec_zenoh_wireexpr", &ForgeCompileOptions::default());
    // The source presents a run of UTF-8 bytes, which only a text is, and every
    // form presents it as the source does.
    let presented = "    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Bounded<impl \
                     ::sce_forge_runtime::codec::TextRun, 65535>>";
    assert!(
        wireexpr.contains(&format!("{presented};")),
        "the key expression's source does not present its suffix as a text run:\n{wireexpr}"
    );
    assert!(
        wireexpr.matches(&format!("{presented} {{")).count() >= 3,
        "a form of the key expression (`&T`, the parts, the owned value) presents its suffix \
         otherwise than the source:\n{wireexpr}"
    );
    // The parts hold the run of the texts it is gathered from, bounded by
    // their sum.
    let run = "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun";
    assert!(
        wireexpr.contains(&format!(
            "    pub suffix: ::sce_forge_runtime::codec::Maybe<{run}<'a>, 65535>>,"
        )),
        "the key expression's parts do not hold their suffix as a text run:\n{wireexpr}"
    );
    // The length is the run's, the bytes of its pieces together, and the
    // pieces are written by the write of a run.
    assert!(
        wireexpr.contains(
            "let _n_d_suffix_len_0: usize = match src.suffix() {\n            Some(_v) => _v.len(),"
        ),
        "the key expression's suffix length is not read off the run:\n{wireexpr}"
    );
    assert!(
        wireexpr
            .contains("if let Some(_v) = src.suffix() {\n            _v.write_to(w)?;\n        }"),
        "the key expression's suffix is not written as the run its source presents:\n{wireexpr}"
    );
    assert!(
        !wireexpr.contains("_v.into_inner().as_bytes()"),
        "the key expression writes its suffix as one text:\n{wireexpr}"
    );
}

#[test]
fn a_cold_codec_that_is_no_table_writes_a_run_one_slice_at_a_time() {
    // The query is cold beside the hot put and no table of its value's layout
    // (docs/adr/0180, D1), so a build that asks for tables prints its write,
    // which counts the run and writes it out of line by the one write of a
    // run, which takes it as the walk of its slices (docs/adr/0204).
    let document = resource_dir()
        .join("codec_zenoh_request.scxml")
        .display()
        .to_string();
    let sites = sce_build::forge::body_reads::of_documents(&[document], &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_zenoh_msg_put"])
        .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
    let cold = ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let query = rust_with("codec_zenoh_query", &cold);
    assert!(
        query.contains("`CodecZenohQuery` is not a table of its value's layout")
            && !query.contains("::sce_forge_runtime::table::write("),
        "the cold query is written by a table:\n{query}"
    );
    for printed in [
        "Some(_v) => _v.len(),",
        "::sce_forge_runtime::cold::put_run(w, _v.inner())?;",
    ] {
        assert!(
            query.contains(printed),
            "the cold query's write has no `{printed}`:\n{query}"
        );
    }
}
