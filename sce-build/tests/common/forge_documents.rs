// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The forge documents under `tests/forge/resources/`, the options their Rust, C++, Kotlin, Go,
//! Python, C11 and Swift are generated under, and where the committed goldens of that text are.
//!
//! Two programs ask, and one answer serves both: `forge_goldens` of `sce-forge-goldens` compares
//! what each document generates with its golden, and `forge_conformance` beside this directory
//! compiles and runs it. The first is a package of its own, which a landing builds against the
//! library the generator's own program links, and it includes this file by its path
//! (docs/adr/0196, the amendment on the goldens).

#![allow(dead_code)]

use std::path::Path;

/// The checkout: a package that includes this file lies in a directory of its root.
pub fn project_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package lies in the checkout's root")
        .to_path_buf()
}

pub fn resource_dir() -> std::path::PathBuf {
    project_root().join("tests/forge/resources")
}

pub fn expected_dir() -> std::path::PathBuf {
    project_root().join("tests/forge/expected")
}

/// Placeholder Go module prefix used for every product-golden Go test.
/// Picked from the IANA-reserved `example.com` domain so generated
/// `import "example.com/sce-forge/..."` lines are unmistakably synthetic
/// and deterministic. Real consumers (the sce-forge-runtime Go harness)
/// pass their own module root via `--go-module-prefix`.
pub const GOLDEN_GO_MODULE_PREFIX: &str = "example.com/sce-forge";

/// Per-language defaults for product-golden forge codegen.
///
/// Each language gets its own branch here so that when
/// `ForgeCompileOptions` grows a new knob (e.g. a future
/// `rust_crate_prefix`), the only edit needed is one line in this
/// factory — individual test cases do not care about option
/// construction and never need to be touched.
pub fn golden_options(language: sce_build::generator::Language) -> sce_build::ForgeCompileOptions {
    let mut opts = sce_build::ForgeCompileOptions::default();
    if matches!(language, sce_build::generator::Language::Go) {
        opts.go_module_prefix = Some(GOLDEN_GO_MODULE_PREFIX.to_string());
    }
    opts
}

/// What the conformance run's storing forms hold
/// (`tests/forge/conformance/deploy.yaml`, docs/adr/0077 §7): a field the
/// protocol bounds by nothing, or by more than an array of the run could hold,
/// takes its capacity from there, in the C11 conformance build and here alike.
pub fn conformance_capacities() -> sce_build::forge::model::CodecCapacities {
    let path = resource_dir()
        .parent()
        .expect("the resources sit under tests/forge")
        .join("conformance/deploy.yaml");
    sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .codec_capacities()
}

/// A codec document by its canonical path, with the codec it declares.
pub type CodecDocument = (std::path::PathBuf, sce_build::forge::model::CodecModel);

/// Each codec of `documents` in `dir` and each codec they hold, by its file,
/// once: what a compile of the set reads.
pub fn codecs_of_set(
    dir: &std::path::Path,
    documents: &[&str],
) -> Vec<sce_build::forge::model::CodecModel> {
    codec_documents_of_set(dir, documents)
        .into_iter()
        .map(|(_, m)| m)
        .collect()
}

/// [`codecs_of_set`] with the canonical path of each codec's document. A
/// document comes after every codec it holds, so the last of a set of one is
/// the document itself.
pub fn codec_documents_of_set(dir: &std::path::Path, documents: &[&str]) -> Vec<CodecDocument> {
    fn walk(
        path: &std::path::Path,
        seen: &mut std::collections::BTreeSet<std::path::PathBuf>,
        out: &mut Vec<CodecDocument>,
    ) {
        let path =
            std::fs::canonicalize(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if !seen.insert(path.clone()) {
            return;
        }
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let Ok(Some(parsed)) = sce_build::forge::parser::parse_forge_with_imports(
            &text,
            sce_build::DocumentLabel::symmetric(stem),
        ) else {
            return;
        };
        let base = path.parent().unwrap_or(std::path::Path::new("."));
        // A standard document (`sce:std/...`) is the generator's own and
        // states no bound a test would set.
        for import in parsed.imports.iter().filter(|i| !i.src.starts_with("sce:")) {
            walk(&base.join(&import.src), seen, out);
        }
        if let sce_build::forge::model::ForgeDocument::Codec(m) = parsed.document {
            out.push((path, m));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for document in documents {
        walk(&dir.join(document), &mut seen, &mut out);
    }
    out
}

/// Whether a codec of the set `documents` has a list of its own the protocol
/// bounds by nothing (docs/adr/0077 §7): a Rust tree of it judges a frame past a
/// profile's capacity by the codec's view, so the set is generated with views,
/// as the generator requires.
pub fn holds_an_unbounded_list(dir: &std::path::Path, documents: &[&str]) -> bool {
    codecs_of_set(dir, documents)
        .iter()
        .any(states_an_unbounded_list)
}

/// Whether `m` has a list of its own the protocol bounds by nothing.
pub fn states_an_unbounded_list(m: &sce_build::forge::model::CodecModel) -> bool {
    m.fields
        .iter()
        .any(|f| (f.is_repeat() || f.is_tlv_chain()) && f.bound(&m.fields).is_none())
}

/// [`golden_options`] for a tree of the set `documents`: a C11 tree takes the
/// conformance run's capacities, and a Rust tree of a set that holds a list the
/// protocol bounds by nothing is generated with views (docs/adr/0077 §7).
pub fn golden_options_for(
    language: sce_build::generator::Language,
    dir: &std::path::Path,
    documents: &[&str],
) -> sce_build::ForgeCompileOptions {
    use sce_build::generator::Language;
    let mut opts = golden_options(language);
    match language {
        Language::C11 => opts.codec_capacities = conformance_capacities(),
        Language::Rust => opts.views = holds_an_unbounded_list(dir, documents),
        Language::Cpp | Language::Kotlin | Language::Go | Language::Python | Language::Swift => {}
    }
    opts
}

// ── Rust views (`generate --views`, docs/adr/0049)
// A view holds a decoded codec's bounded lists as the frame they were read
// from, so its size does not depend on a `max-count`. The goldens are the one
// place the output of the option is read as text: one per shape of list a view
// scans (a counted repeat, until-EOF, a gated repeat, a chain, a chain with a
// per-entry value, a gated chain), the embed and the variant, and the codec
// that gets no type of its own (its view is an alias).

pub fn views_options() -> sce_build::ForgeCompileOptions {
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.views = true;
    opts
}

/// The Rust text of the document `name` of `tests/forge/resources/` under
/// `options`.
pub fn render_rust_with(name: &str, options: &sce_build::ForgeCompileOptions) -> String {
    render_rust_in(&resource_dir(), name, options)
}

/// [`render_rust_with`] of the document `name` in the directory `dir`.
pub fn render_rust_in(
    dir: &std::path::Path,
    name: &str,
    options: &sce_build::ForgeCompileOptions,
) -> String {
    let scxml_path = dir.join(format!("{name}.scxml"));
    let content = std::fs::read_to_string(&scxml_path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", scxml_path.display()));
    sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric(name),
        sce_build::generator::Language::Rust,
        scxml_path.parent().unwrap(),
        options,
    )
    .unwrap_or_else(|e| panic!("Forge codegen failed for {name}: {e}"))
    .files
    .remove(0)
    .1
}
