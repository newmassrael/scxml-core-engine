// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `bytes` field is presented as a run of slices (docs/adr/0171, decision
//! 7): a consumer's source and the parts hold it as a `Bounded<FrameRun>`
//! (docs/adr/0180, D5), every form of the codec's own presents it as
//! `Bounded<impl ByteRun, MAX, MIN>` and the value keeps `Bytes` as what it
//! holds, and the encode reads the field's length from the run and writes it
//! one slice at a time. A codec whose forms are read into its parts lends the
//! one slice a value holds as a run of one. A text is the same run of the
//! texts a sender gathers it from (docs/adr/0180, amendment of 2026-12-17): a
//! `Bounded<FrameTextRun>` in the source and the parts, `Bounded<impl
//! TextRun>` in the form trait, its length the run's and its bytes written by
//! the write of a run.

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

/// The query's parameters as a consumer's source and the parts hold them: a
/// run of slices, borrowed for `'_` or `'a`.
fn parameters_frame_run(lifetime: &str) -> String {
    format!(
        "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<{lifetime}>, \
         {{ usize::MAX }}>"
    )
}

#[test]
fn a_bytes_field_is_presented_as_a_run_and_written_one_slice_at_a_time() {
    let query = rust_with("codec_zenoh_query", &ForgeCompileOptions::default());
    // The form trait presents a run; every form presents it as the trait does.
    let declared = format!("    fn parameters(&self) -> {PARAMETERS_RUN};");
    assert!(
        query.contains(&declared),
        "the query's form trait does not present its parameters as a run:\n{query}"
    );
    // A consumer's source presents the run the parts hold.
    let source = format!(
        "    fn parameters(&self) -> Option<{}>;",
        parameters_frame_run("'_")
    );
    assert!(
        query.contains(&source),
        "the query's source does not present its parameters as a run of slices:\n{query}"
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

#[test]
fn a_codec_whose_forms_are_read_into_its_parts_lends_the_one_slice_a_value_holds() {
    let zbuf = rust_with("codec_zenoh_ext_zbuf", &ForgeCompileOptions::default());
    assert!(
        zbuf.contains("pub fn of<S: CodecZenohExtZbufSource + ?Sized>"),
        "the ZBuf extension's parts are no longer made from any source:\n{zbuf}"
    );
    let run = "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun";
    assert!(
        zbuf.contains(&format!("    fn value(&self) -> {run}<'_>, 4294967295>;"))
            && zbuf.contains(&format!("    pub value: {run}<'a>, 4294967295>,")),
        "the ZBuf extension's source and parts do not hold its bytes as a run:\n{zbuf}"
    );
    // A value that holds one slice lends it to the parts as a run of one.
    assert!(
        zbuf.contains("value: ::sce_forge_runtime::codec::Bounded::lent(&"),
        "the ZBuf extension's value is not lent to its parts as a run:\n{zbuf}"
    );
    // One slice is written as a run of one.
    assert!(
        zbuf.contains("src.value().write_to(w)?;"),
        "the ZBuf extension does not write its value as a run:\n{zbuf}"
    );
}

#[test]
fn a_text_is_presented_as_a_run_of_texts_and_written_one_piece_at_a_time() {
    let wireexpr = rust_with("codec_zenoh_wireexpr", &ForgeCompileOptions::default());
    // The form trait presents a run of UTF-8 bytes, which only a text is.
    assert!(
        wireexpr.contains(
            "    fn suffix(&self) -> Option<::sce_forge_runtime::codec::Bounded<impl \
             ::sce_forge_runtime::codec::TextRun, 65535>>;"
        ),
        "the key expression's form trait does not present its suffix as a text run:\n{wireexpr}"
    );
    // A consumer's source and the parts hold the run of the texts it is
    // gathered from, bounded by their sum.
    let run = "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun";
    assert!(
        wireexpr.contains(&format!(
            "    fn suffix(&self) -> Option<{run}<'_>, 65535>>;"
        )),
        "the key expression's source does not present its suffix as a text run:\n{wireexpr}"
    );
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
