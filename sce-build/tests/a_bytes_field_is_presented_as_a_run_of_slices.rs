// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A source presents a `bytes` field as a run of slices (docs/adr/0171,
//! decision 7): the accessor returns `Bounded<impl ByteRun, MAX, MIN>`, every
//! form presents it so and keeps `Bytes` as what it holds, and the encode reads
//! the field's length from the run and writes it one slice at a time. A codec
//! whose source is read into its parts presents the one slice its parts hold. A
//! text is written as before.

use std::path::PathBuf;

use sce_build::forge::body_reads::{BodyReadSites, InlineDecode};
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

#[test]
fn a_bytes_field_is_presented_as_a_run_and_written_one_slice_at_a_time() {
    let query = rust_with("codec_zenoh_query", &ForgeCompileOptions::default());
    // The trait presents a run; every form presents it as the trait does.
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
    // The parts hold one slice, which is a run of one.
    assert!(
        query.contains(
            "pub parameters: Option<::sce_forge_runtime::codec::Bytes<'a, { usize::MAX }>>,"
        ),
        "the query's parts no longer hold their parameters as one slice:\n{query}"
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

#[test]
fn a_codec_whose_source_is_read_into_its_parts_presents_the_one_slice_they_hold() {
    let zbuf = rust_with("codec_zenoh_ext_zbuf", &ForgeCompileOptions::default());
    assert!(
        zbuf.contains("pub fn of<S: CodecZenohExtZbufSource + ?Sized>"),
        "the ZBuf extension's parts are no longer made from any source:\n{zbuf}"
    );
    assert!(
        zbuf.contains("    fn value(&self) -> ::sce_forge_runtime::codec::Bytes<'_, 4294967295>;"),
        "a codec read into its parts presents its bytes otherwise than its parts hold them:\n{zbuf}"
    );
    assert!(
        !zbuf.contains("ByteRun"),
        "a codec read into its parts presents a run its parts cannot hold:\n{zbuf}"
    );
    // One slice is written as a run of one.
    assert!(
        zbuf.contains("src.value().write_to(w)?;"),
        "the ZBuf extension does not write its value as a run:\n{zbuf}"
    );
}

#[test]
fn a_text_is_written_as_its_utf8_bytes() {
    let wireexpr = rust_with("codec_zenoh_wireexpr", &ForgeCompileOptions::default());
    assert!(
        wireexpr.contains(
            "    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Text<'_, 65535>>;"
        ),
        "the key expression's suffix is no longer presented as a text:\n{wireexpr}"
    );
    assert!(
        wireexpr.contains("w.write_bytes(_v.into_inner().as_bytes())?;"),
        "the key expression's suffix is not written as its UTF-8 bytes:\n{wireexpr}"
    );
}

#[test]
fn the_table_writer_counts_a_run_and_writes_it_one_slice_at_a_time() {
    // The query is cold beside the hot put, and its encode refuses no value, so
    // it is written by the runtime's one writer over its table (docs/adr/0155).
    let document = resource_dir()
        .join("codec_zenoh_request.scxml")
        .display()
        .to_string();
    let sites = BodyReadSites::of_documents(&[document], &[], |_| false);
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
        query.contains("::sce_forge_runtime::codec::write_table("),
        "the cold query is not written by the table's writer:\n{query}"
    );
    for printed in [
        "fn byte_count(&self, row: usize) -> usize {",
        "self.0.parameters().map_or(0, |_v| _v.len())",
        "fn write_bytes(&self, row: usize, sink: &mut dyn \
         ::sce_forge_runtime::codec::SceSink<Error = E>) -> Result<(), E> {",
        "match self.0.parameters() {\n                    Some(_v) => _v.write_to(sink),",
    ] {
        assert!(
            query.contains(printed),
            "the cold query's adapter has no `{printed}`:\n{query}"
        );
    }
}
