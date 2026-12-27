// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The text the generator writes for a forge document is the one committed under
//! `tests/forge/expected/`, for every golden of that directory and in every language.
//!
//! What a landing judges of the forge is this comparison, so it is a package of its own, which
//! links the library that the build of the generator's program compiles and compiles nothing the
//! generator writes (docs/adr/0196, the amendment on the goldens). Whether a golden compiles is
//! asked by `forge_conformance` (`sce-build/tests/forge_conformance.rs`), which a hosted lane
//! runs, and an author who changes a printer before the change is handed over.
//!
//! A golden is a row of [`goldens`]: which document, how it is generated, and its file. A file
//! of the directory that no row names, and a row whose file is gone, are refused by
//! `every_golden_of_the_directory_is_compared_once`.

use std::path::Path;

use sce_build::generator::Language;

// The documents and the options they are generated under, which the target that compiles what
// they generate asks as well.
#[path = "../../sce-build/tests/common/forge_documents.rs"]
mod forge_documents;

use forge_documents::{
    codec_documents_of_set, expected_dir, golden_options, golden_options_for, project_root,
    render_rust_with, resource_dir, states_an_unbounded_list, views_options,
};

/// What a golden that no longer matches asks of its author. The goldens are the
/// oracles of this test, committed with the change that moves them and read in
/// review, and the landing queue writes none of them (docs/adr/0097, section 8
/// and the amendment of 2026-12-17). It names the target that compiles them too,
/// since a landing asks no compiler (docs/adr/0196).
const REFRESH_THE_GOLDENS: &str = "if the change is meant, write the goldens again with \
     `UPDATE_GOLDEN=1 cargo test --profile dev -p sce-forge-goldens \
     --test forge_goldens` \
     (on a build machine: `bx --action regen-forge-goldens`), read the diff of \
     tests/forge/expected/ and commit it with the change: the landing queue does not \
     write the goldens. A landing compares them and compiles none: \
     `cargo test -p sce-build --features cli --test forge_conformance` does";

/// The command the message names is the one the action runs, profile and all:
/// a command that named another would compile the generator again.
#[test]
fn a_moved_golden_names_the_command_that_writes_it() {
    let named = REFRESH_THE_GOLDENS
        .split('`')
        .find(|text| text.starts_with("UPDATE_GOLDEN=1 "))
        .expect("the message names the command");
    let script = project_root().join("scripts/regen_all_committed_trees.sh");
    let text = std::fs::read_to_string(&script).expect("the regeneration script is read");
    assert!(
        text.lines().any(|line| {
            line.trim_start()
                .strip_prefix(named)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        }),
        "`{named}` is no command of {}",
        script.display()
    );
}

/// Whether this run judges the goldens on disk. An `UPDATE_GOLDEN` run writes
/// them while its tests run in parallel, so a test that reads the whole
/// directory would read a mix of the goldens before and after the change; it
/// judges them on the next run, as the goldens a run adds are read from the next
/// on.
fn goldens_on_disk_are_settled() -> bool {
    std::env::var_os("UPDATE_GOLDEN").is_none()
}

/// How the text of a golden is generated.
#[derive(Clone, Copy, Debug)]
enum How {
    /// The document's own unit, as every codec beside it in the directory needs
    /// it ([`golden_options_of_document`]).
    Document,
    /// The sidecar beside that unit, which replays the document's test vectors
    /// (RFC §synth-5-B).
    Vectors,
    /// The unit with the views of a tree of its own, `expected/views/`: a
    /// parent's view names the view of each codec it lists, embeds or
    /// dispatches to, so the family is generated with the option on together,
    /// and the goldens beside it take the option only where their own tree needs
    /// it ([`rust_goldens_with_views`]). The directory is linted as a crate of
    /// its own (`scripts/check_clippy_codec.sh`).
    Views,
    /// The unit whose owned values say where they came from. It is a module of
    /// the ordinary goldens' crate, so it takes views as they do.
    Origin,
}

/// A file of `tests/forge/expected/`, and what is generated to equal it.
struct Golden {
    how: How,
    language: Language,
    /// The document, a file of `tests/forge/resources/` without its ending.
    document: &'static str,
    /// The golden, from `tests/forge/expected/`.
    file: &'static str,
}

/// The text of `golden` is the one committed.
fn compare(golden: &Golden) {
    let &Golden {
        how,
        language,
        document,
        file,
    } = golden;
    let scxml = format!("{document}.scxml");
    let (options, written) = match how {
        How::Document => (golden_options_of_document(language, &scxml), 0),
        How::Vectors => (golden_options(language), 1),
        How::Views => (view_golden_options(), 0),
        How::Origin => {
            let mut options = golden_options_of_document(language, &scxml);
            options.owned_origin = true;
            (options, 0)
        }
    };
    let path = resource_dir().join(&scxml);
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric(document),
        language,
        &resource_dir(),
        &options,
    )
    .unwrap_or_else(|e| panic!("Forge codegen failed for {document} ({language:?}): {e}"));
    let (_, generated) = output.files.get(written).unwrap_or_else(|| {
        panic!(
            "{document} ({language:?}, {how:?}) writes {} file(s), and the golden is of number {}",
            output.files.len(),
            written + 1
        )
    });
    hold(&expected_dir().join(file), generated);
}

/// `generated` is the golden at `path`, or is written there where the run writes
/// the goldens anew.
fn hold(path: &Path, generated: &str) {
    if !goldens_on_disk_are_settled() {
        std::fs::write(path, generated.trim().to_string() + "\n")
            .unwrap_or_else(|e| panic!("Cannot write {}: {e}", path.display()));
        return;
    }
    let expected = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
    assert_eq!(
        generated.trim(),
        expected.trim(),
        "the text differs from its golden; {REFRESH_THE_GOLDENS}\n\
         --- expected: {}\n+++ generated",
        path.display()
    );
}

/// A test of each golden, by the name before the colon, and [`GOLDENS`], the
/// goldens those tests compare.
macro_rules! goldens {
    ($($(#[$about:meta])* $test:ident: $how:ident $language:ident $document:literal => $file:literal,)*) => {
        $(
            $(#[$about])*
            #[test]
            fn $test() {
                compare(&Golden {
                    how: How::$how,
                    language: Language::$language,
                    document: $document,
                    file: $file,
                });
            }
        )*

        /// Every golden a test above compares.
        const GOLDENS: &[&str] = &[$($file),*];
    };
}

/// Each file under `tests/forge/expected/` is the golden of one test, and each
/// test's golden is there. The two modules of shared bodies are the goldens of
/// the two tests below. Turns red where a golden is committed that nothing
/// compares, where two tests compare one file, and where a file a test names is
/// gone.
#[test]
fn every_golden_of_the_directory_is_compared_once() {
    let mut compared: Vec<String> = GOLDENS.iter().map(|file| file.to_string()).collect();
    compared.extend(["shared_bodies.rs", "views/shared_bodies.rs"].map(String::from));
    compared.sort();
    let twice: Vec<&String> = compared
        .windows(2)
        .filter(|pair| pair[0] == pair[1])
        .map(|pair| &pair[0])
        .collect();
    assert!(twice.is_empty(), "compared by two tests: {twice:?}");

    if !goldens_on_disk_are_settled() {
        return;
    }
    let root = expected_dir();
    let mut committed = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("Cannot read {}: {e}", dir.display()));
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let file = path.strip_prefix(&root).expect("below the directory");
                committed.push(file.to_string_lossy().into_owned());
            }
        }
    }
    committed.sort();
    let uncompared: Vec<&String> = committed.iter().filter(|f| !compared.contains(f)).collect();
    let gone: Vec<&String> = compared.iter().filter(|f| !committed.contains(f)).collect();
    assert!(
        uncompared.is_empty() && gone.is_empty(),
        "no test compares {uncompared:?}, and no such golden is there as {gone:?}"
    );
}

/// The goldens share bodies, which no golden of a codec holds (docs/adr/0225,
/// D6): the module they name them in is a golden of its own, beside them.
#[test]
fn the_shared_bodies_of_the_rust_codec_goldens_match_their_golden() {
    let (file, generated) = rust_golden_shared_bodies();
    hold(&expected_dir().join(file), &generated);
}

/// The goldens of `expected/views/` are a tree of their own, so the bodies they
/// share are a module of that tree, beside them (docs/adr/0225, D6): the two
/// carrying chains state one rule alike, which each names in it.
#[test]
fn the_shared_bodies_of_the_rust_view_goldens_match_their_golden() {
    let (file, generated) = rust_view_golden_shared_bodies();
    hold(&expected_dir().join("views").join(file), &generated);
}

/// The documents of the Rust goldens `tests/forge/expected/` holds, by file
/// name: every `codec_*.rs` but a round-trip sidecar (`*_test.rs`), as
/// `scripts/check_clippy_codec.sh` gathers them into one crate. A golden is
/// named after its document.
fn rust_golden_documents() -> Vec<String> {
    let dir = expected_dir();
    let mut documents: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let name = entry.expect("dir entry").file_name().into_string().ok()?;
            let stem = name.strip_suffix(".rs")?;
            (stem.starts_with("codec_") && !stem.ends_with("_test"))
                .then(|| format!("{stem}.scxml"))
        })
        .collect();
    documents.sort();
    documents
}

/// The documents whose Rust golden is generated with views, by canonical path
/// (docs/adr/0077 §7). The goldens of `tests/forge/expected/` are one crate, so
/// they are one tree: a golden whose document holds a list the protocol bounds
/// by nothing, itself or through a codec it holds, is generated with views, as
/// the generator requires, and so is the golden of each codec it holds, since a
/// parent's view names the view of each codec it holds. Read once per run; a
/// golden an `UPDATE_GOLDEN` run adds is read from the next run on.
fn rust_goldens_with_views() -> &'static std::collections::BTreeSet<std::path::PathBuf> {
    static WITH_VIEWS: std::sync::OnceLock<std::collections::BTreeSet<std::path::PathBuf>> =
        std::sync::OnceLock::new();
    WITH_VIEWS.get_or_init(|| {
        let mut with_views = std::collections::BTreeSet::new();
        for document in rust_golden_documents() {
            let reach = codec_documents_of_set(&resource_dir(), &[document.as_str()]);
            if reach.iter().any(|(_, m)| states_an_unbounded_list(m)) {
                with_views.extend(reach.into_iter().map(|(path, _)| path));
            }
        }
        with_views
    })
}

/// What the goldens of `tests/forge/expected/` read of each codec's body, as one
/// set (docs/adr/0137): the goldens are one crate, so one tree, and a body two
/// sites of it read is kept out of line in its golden as `generate
/// --with-imports` keeps it out of line in the tree of a set. Each golden's
/// view is the one [`rust_goldens_with_views`] gives it. Read once per run.
fn rust_golden_body_reads() -> &'static sce_build::forge::body_reads::BodyReadSites {
    static READS: std::sync::OnceLock<sce_build::forge::body_reads::BodyReadSites> =
        std::sync::OnceLock::new();
    READS.get_or_init(|| {
        let documents: Vec<String> = rust_golden_documents()
            .iter()
            .map(|document| resource_dir().join(document).display().to_string())
            .collect();
        sce_build::forge::body_reads::of_documents(&documents, &[], |identity| {
            rust_goldens_with_views().contains(std::path::Path::new(identity))
        })
    })
}

/// The module of shared bodies of the tree a directory of Rust codec goldens is
/// (docs/adr/0225, D6), by its file and its text: every item the generation of
/// a golden's document under `options_of` names of it, each once, as `generate
/// --with-imports` writes it beside the codecs of a set, printed under
/// `options`. The text of one golden alone cannot hold it, since what a codec
/// shares is printed in no codec's own file. `shares` says why the directory's
/// goldens share a body at all.
fn rust_shared_bodies_of(
    documents: &[String],
    options_of: impl Fn(&str) -> sce_build::ForgeCompileOptions,
    options: &sce_build::ForgeCompileOptions,
    shares: &str,
) -> (String, String) {
    let language = sce_build::generator::Language::Rust;
    let shared: Vec<_> = documents
        .iter()
        .flat_map(|document| {
            let path = resource_dir().join(document);
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
            let stem = document
                .strip_suffix(".scxml")
                .expect("a golden's document is an .scxml");
            sce_build::compile_forge_with_imports(
                &content,
                sce_build::DocumentLabel::symmetric(stem),
                language,
                &resource_dir(),
                &options_of(document),
            )
            .unwrap_or_else(|e| panic!("Forge codegen failed for {stem} ({language:?}): {e}"))
            .shared
        })
        .collect();
    sce_build::compile_rust_shared_bodies(&shared, options)
        .unwrap_or_else(|e| panic!("the goldens' shared bodies: {e}"))
        .files
        .into_iter()
        .next()
        .expect(shares)
}

/// [`rust_shared_bodies_of`] the goldens of `tests/forge/expected/`.
fn rust_golden_shared_bodies() -> (String, String) {
    let language = sce_build::generator::Language::Rust;
    rust_shared_bodies_of(
        &rust_golden_documents(),
        |document| golden_options_of_document(language, document),
        &golden_options(language),
        "the chains of the goldens state one rule, so the goldens share a body",
    )
}

/// [`rust_shared_bodies_of`] the goldens of `tests/forge/expected/views/`, a
/// tree of its own: each is generated as [`How::Views`] says.
fn rust_view_golden_shared_bodies() -> (String, String) {
    rust_shared_bodies_of(
        &rust_view_golden_documents(),
        |_| view_golden_options(),
        &view_golden_options(),
        "the carrying chains of the view goldens state one rule, so they share a body",
    )
}

/// [`golden_options_for`] of the golden of the one document `document` in
/// `tests/forge/expected/`: a Rust golden takes views where the directory's
/// tree needs them ([`rust_goldens_with_views`]), so the golden of a codec and
/// the golden of a codec that holds it are generated with one answer, and the
/// sites of the directory's tree that read each body
/// ([`rust_golden_body_reads`]).
fn golden_options_of_document(
    language: sce_build::generator::Language,
    document: &str,
) -> sce_build::ForgeCompileOptions {
    let mut opts = golden_options_for(language, &resource_dir(), &[document]);
    if matches!(language, sce_build::generator::Language::Rust) {
        let path = resource_dir().join(document);
        let path =
            std::fs::canonicalize(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        opts.views |= rust_goldens_with_views().contains(&path);
        opts.body_reads = rust_golden_body_reads().clone();
    }
    opts
}

/// The options a golden of `expected/views/` is generated under: views, and the
/// sites of the directory's tree that read each body
/// ([`rust_view_golden_body_reads`]).
fn view_golden_options() -> sce_build::ForgeCompileOptions {
    let mut options = views_options();
    options.body_reads = rust_view_golden_body_reads().clone();
    options
}

/// The documents of the codec goldens of `expected/views/`, each named after
/// its golden, sorted: every `codec_*.rs` but a round-trip sidecar
/// (`*_test.rs`). The module of the bodies they share, beside them, is the
/// golden of no document.
fn rust_view_golden_documents() -> Vec<String> {
    let dir = expected_dir().join("views");
    let mut documents: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let name = entry.expect("dir entry").file_name().into_string().ok()?;
            let stem = name.strip_suffix(".rs")?;
            (stem.starts_with("codec_") && !stem.ends_with("_test"))
                .then(|| format!("{stem}.scxml"))
        })
        .collect();
    documents.sort();
    documents
}

/// What the goldens of `expected/views/` read of each codec's body, as one set
/// generated with its views (docs/adr/0137): the directory is a crate of its
/// own, so a tree of its own, and a body two sites of it read is kept out of
/// line in its golden as `generate --with-imports --views` keeps it out of line
/// in the tree of a set. Read once per run.
fn rust_view_golden_body_reads() -> &'static sce_build::forge::body_reads::BodyReadSites {
    static READS: std::sync::OnceLock<sce_build::forge::body_reads::BodyReadSites> =
        std::sync::OnceLock::new();
    READS.get_or_init(|| {
        let documents: Vec<String> = rust_view_golden_documents()
            .iter()
            .map(|document| resource_dir().join(document).display().to_string())
            .collect();
        sce_build::forge::body_reads::of_documents(&documents, &[], |_| true)
    })
}

/// The lists of extensions of two Zenoh messages read `CodecZenohExtEntry` by
/// the one walk its module writes, which is what lets a program that walks the
/// extensions of every message hold one walk.
#[test]
fn forge_zenoh_extension_lists_share_the_entry_walk_rust() {
    let shared = "super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, 0>";
    for name in ["codec_zenoh_ext_envelope", "codec_zenoh_msg_put"] {
        let options = golden_options_of_document(
            sce_build::generator::Language::Rust,
            &format!("{name}.scxml"),
        );
        let text = render_rust_with(name, &options);
        assert!(
            text.contains(shared),
            "{name}: its extensions do not read by the entry's walk:\n{text}"
        );
    }
}

/// A gated list is held as the `Option` its construction answers
/// (docs/adr/0128, amendment of 2026-12-26), the absent list where it refused,
/// which the frame's reader records. The extensions of a Put are gated by its
/// `Z` flag and hold one entry or more, and a `ListView` of one entry or more
/// has no default: a read that asks the list itself for one is refused where
/// the build reaches it (`Fewest`), as a deployment of the Put was. The view
/// reads the list into a local of its own, named for the field, and builds
/// itself from its locals once (`rust_view_locals`).
#[test]
fn forge_views_hold_a_gated_list_as_the_option_its_construction_answers_rust() {
    let options = golden_options_of_document(
        sce_build::generator::Language::Rust,
        "codec_zenoh_msg_put.scxml",
    );
    let text = render_rust_with("codec_zenoh_msg_put", &options);
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("extensions = cursor.require(Bounded::new("))
        .unwrap_or_else(|| panic!("codec_zenoh_msg_put makes no extensions list:\n{text}"));
    assert!(
        line.ends_with("), CodecError::TooManyElements);"),
        "codec_zenoh_msg_put asks its gated extensions for a default: {line}"
    );
}

/// The Rust text of the golden document `name`, under the options its golden
/// is generated with.
fn render_golden_rust(name: &str) -> String {
    render_rust_with(
        name,
        &golden_options_of_document(
            sce_build::generator::Language::Rust,
            &format!("{name}.scxml"),
        ),
    )
}

/// A chain's entry whose variant holds codecs of numbers, text and bytes is
/// written by one function over its source (docs/adr/0171, amendment of
/// 2026-12-17): the writer reads the header and the arm where the value lies
/// and writes the arm by its codec's source, and no form of it is read into its
/// parts on the way to its wire, nor is any of its arms'.
#[test]
fn forge_a_chain_entry_writes_its_wire_from_its_source_rust() {
    let entry = render_golden_rust("codec_zenoh_ext_entry");
    for written in [
        "pub fn write_printed_in<S: CodecZenohExtEntryForm + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohExtEntryOverrides)",
        "CodecZenohExtEntryVariantForm::CodecZenohExtZint(_b) => super::codec_zenoh_ext_zint::CodecZenohExtZintForm::write_form(_b, w)?,",
    ] {
        assert_eq!(
            entry.matches(written).count(),
            1,
            "codec_zenoh_ext_entry does not write `{written}` once:\n{entry}"
        );
    }
    for name in [
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_zint",
        "codec_zenoh_ext_zbuf",
        "codec_zenoh_ext_unit",
        "codec_chain_flag_entry",
    ] {
        let code = render_golden_rust(name);
        for parts_world in ["fn write_parts", "fn lowered<", "pub fn of<"] {
            assert!(
                !code.contains(parts_world),
                "{name} reads a value into its parts by `{parts_world}`:\n{code}"
            );
        }
    }
}

/// An entry that takes a flag its parent sets is handed it by each caller, and
/// its one printed writer takes it.
#[test]
fn forge_an_entry_with_an_input_keeps_its_generic_writer_rust() {
    let entry = render_golden_rust("codec_chain_flag_entry");
    assert!(
        entry.contains("pub fn write_printed_in<S: CodecChainFlagEntryForm + ?Sized, K: SceSink>"),
        "codec_chain_flag_entry has no write_printed_in:\n{entry}"
    );
}

// ── A leaf free function of a pure kind is `#[inline]` (Rust) ──────────

/// The line before `pub fn {function}(` in `text`, the Rust `document`
/// generated: the last of the function's attributes, if it has any.
fn rust_line_before_fn<'a>(document: &str, text: &'a str, function: &str) -> Option<&'a str> {
    let lines: Vec<&str> = text.lines().collect();
    let declared = format!("pub fn {function}(");
    let at = lines
        .iter()
        .position(|line| line.starts_with(&declared))
        .unwrap_or_else(|| panic!("{document}: no `{declared}` line:\n{text}"));
    at.checked_sub(1).map(|before| lines[before])
}

/// The Rust the forge document `content`, labelled `name`, generates, with
/// its imports read from the conformance resources.
fn render_rust_document(name: &str, content: &str) -> String {
    sce_build::compile_forge_with_imports(
        content,
        sce_build::DocumentLabel::symmetric(name),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("Forge codegen failed for {name}: {e}"))
    .files
    .remove(0)
    .1
}

/// Rust compares an unsigned index of at most 32 bits with the length of the
/// collection it reads in `usize`, the collection's own `len()` and the index
/// widened, so the bounds test of a read of the collection under the comparison
/// is the comparison's and the optimizer removes it (docs/adr/0219, D7): the
/// loop of `bytes_equal`; the scan, the copy and the end of `cobs_encode`,
/// which compare with a local that holds the length; and, in one document, a
/// guard before a loop, a local that holds the length and is also returned, and
/// the indexes of other types, which keep the length converted to theirs.
#[test]
fn forge_rust_compares_an_index_with_the_length_it_reads_by() {
    let bytes_equal = render_golden_rust("algorithm_bytes_equal");
    assert!(
        bytes_equal.contains("    if a.len() != b.len() {\n")
            && bytes_equal.contains("    while (i as usize) < a.len() {\n"),
        "bytes_equal does not compare its index with the length in usize:\n{bytes_equal}"
    );
    let cobs = render_golden_rust("algorithm_cobs_encode");
    for compared in [
        "while (q as usize) < data.len() && run < 254 && ",
        "if q as usize >= data.len() {",
        "if p as usize >= data.len() {",
        "let n: u32 = data.len() as u32;\n    let _ = &n;\n",
    ] {
        assert!(
            cobs.contains(compared),
            "cobs_encode: no `{compared}`:\n{cobs}"
        );
    }
    for text in [&bytes_equal, &cobs] {
        assert!(
            !text.contains(".len() as u32 ") && !text.contains(".len() as u32)"),
            "a length is narrowed to an index:\n{text}"
        );
    }

    const SCAN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="chunk_scan" version="1.0">
  <sce:signature>
    <sce:param name="k" type="bytes[64]"/>
    <sce:param name="s" type="uint32"/>
    <sce:param name="w" type="uint64"/>
    <sce:param name="t" type="int32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="n" type="uint32" init="len(k)"/>
    <sce:var name="m" type="uint32" init="len(k)"/>
    <sce:if cond="s &gt; n">
      <sce:return expr="m"/>
    </sce:if>
    <sce:if cond="w &gt;= len(k)">
      <sce:return expr="0"/>
    </sce:if>
    <sce:if cond="t &lt; len(k)">
      <sce:return expr="1"/>
    </sce:if>
    <sce:var name="i" type="uint32" init="s"/>
    <sce:while cond="i &lt; n &amp;&amp; k[i] !== 47" max-iter="64">
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="i"/>
  </sce:body>
</scxml>
"#;
    let scan = render_rust_document("chunk_scan", SCAN);
    for compared in [
        "if s as usize > k.len() {",
        "if w >= k.len() as u64 {",
        "if t < k.len() as i32 {",
        "while (i as usize) < k.len() && ",
        "let n: u32 = k.len() as u32;\n    let _ = &n;\n",
        "let m: u32 = k.len() as u32;\n",
    ] {
        assert!(
            scan.contains(compared),
            "chunk_scan: no `{compared}`:\n{scan}"
        );
    }
    assert!(
        !scan.contains("let _ = &m;"),
        "a local that holds the length and is returned is said to be unread:\n{scan}"
    );
}

/// The free function an algorithm, a transform, a condition or a lookup
/// generates for Rust carries `#[inline]` on the line before it when it is a
/// leaf, one that calls no function a document generates, whose body is no
/// larger than the call it replaces (docs/adr/0219, D4): the hint C11's
/// `static inline` gives the same function, and never `#[inline(always)]`, so
/// the compiler keeps the choice. One leaf of each shape a template writes such
/// a function in: an algorithm that cannot fail and one that can, a transform of
/// two outputs, a condition, and a lookup to an enum, through a table to a value
/// that may be missing, and through a table with a default.
///
/// A function that calls another generated one carries no hint, since hinting a
/// caller and its callees alike lets every crate that calls the caller copy both
/// (SCE_FORGE.md §4.12): an algorithm that calls the one it imports by a
/// statement and by expressions (`algorithm_checked_call`, whose callee
/// `algorithm_checked_arith` is a leaf, if no small one); a transform's output that reads a
/// sibling and one that calls an imported transform, beside a leaf output; and a
/// condition that calls an imported transform.
#[test]
fn forge_rust_pure_kind_functions_are_inline() {
    for (document, functions) in [
        (
            "algorithm_remaining_wait",
            &["algorithm_remaining_wait"][..],
        ),
        (
            "transform_multi_output",
            &["compute_fahrenheit", "compute_kelvin"][..],
        ),
        ("condition_threshold", &["condition_threshold"][..]),
        ("lookup_engine_status", &["lookup_status"][..]),
        ("lookup_state_action", &["lookup_action"][..]),
        ("lookup_severity_default", &["lookup_severity"][..]),
    ] {
        let text = render_golden_rust(document);
        for function in functions {
            assert_eq!(
                rust_line_before_fn(document, &text, function),
                Some("#[inline]"),
                "{document}: `{function}` is not `#[inline]`:\n{text}"
            );
        }
        assert!(
            !text.contains("#[inline(always)]"),
            "{document}: a function is forced inline:\n{text}"
        );
    }

    const MAY_FAIL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="checked_sum" version="1.0">
  <sce:signature>
    <sce:param name="a" type="int32"/>
    <sce:param name="b" type="int32"/>
    <sce:return type="int32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="a + b"/>
  </sce:body>
</scxml>
"#;
    let may_fail = render_rust_document("checked_sum", MAY_FAIL);
    assert_eq!(
        rust_line_before_fn("checked_sum", &may_fail, "checked_sum"),
        Some("#[inline]"),
        "a small leaf that may fail is not hinted inline:\n{may_fail}"
    );

    let caller = render_golden_rust("algorithm_checked_call");
    assert_ne!(
        rust_line_before_fn("algorithm_checked_call", &caller, "algorithm_checked_call"),
        Some("#[inline]"),
        "an algorithm that calls another is hinted inline:\n{caller}"
    );
    assert!(
        !caller.lines().any(|line| line.starts_with("#[inline")),
        "an algorithm that calls another carries an inline hint:\n{caller}"
    );

    const TRANSFORM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="transform_calls_out">
  <sce:import src="transform_int_rem.scxml" kind="transform" as="remOf"/>
  <datamodel>
    <data id="dividend" sce:type="int32" sce:direction="in"/>
    <data id="divisor" sce:type="int32" sce:direction="in"/>
    <data id="remainder" sce:type="int32" sce:direction="out" expr="dividend % divisor"/>
    <data id="again" sce:type="int32" sce:direction="out" expr="remainder % divisor"/>
    <data id="swapped" sce:type="int32" sce:direction="out" expr="remOf(divisor, dividend)"/>
  </datamodel>
</scxml>
"#;
    let transform = render_rust_document("transform_calls_out", TRANSFORM);
    for (function, leaf) in [
        ("compute_remainder", true),
        ("compute_again", false),
        ("compute_swapped", false),
    ] {
        assert_eq!(
            rust_line_before_fn("transform_calls_out", &transform, function) == Some("#[inline]"),
            leaf,
            "transform_calls_out: `{function}` is hinted inline only if it is a leaf ({leaf}):\n{transform}"
        );
    }

    const CONDITION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="condition" name="condition_calls_out">
  <sce:import src="transform_int_rem.scxml" kind="transform" as="remOf"/>
  <datamodel>
    <data id="dividend" sce:type="int32" sce:direction="in"/>
    <data id="divisor" sce:type="int32" sce:direction="in"/>
    <data id="result" sce:type="bool" sce:direction="out"
          expr="remOf(dividend, divisor) &gt; 0"/>
  </datamodel>
</scxml>
"#;
    let condition = render_rust_document("condition_calls_out", CONDITION);
    assert_ne!(
        rust_line_before_fn("condition_calls_out", &condition, "condition_calls_out"),
        Some("#[inline]"),
        "a condition that calls a transform is hinted inline:\n{condition}"
    );
}

/// A leaf whose body is larger than the call it replaces carries no inline
/// hint, whatever its shape (docs/adr/0219, D4): a copy of it at each call
/// costs more than the calls, and the compiler, which sees each call site,
/// decides. An algorithm whose body holds a loop (`algorithm_crc16`,
/// `algorithm_bytes_equal`) or a branch (`algorithm_checked_arith`); the body
/// of an algorithm that returns bytes, while its entry, one call of the body,
/// keeps the hint (`algorithm_cobs_encode`); and, at the boundary of three
/// operations, a transform's output and a condition of three operations
/// hinted and of four not.
#[test]
fn forge_rust_a_body_larger_than_its_call_carries_no_inline_hint() {
    for (document, function) in [
        ("algorithm_crc16", "algorithm_crc16"),
        ("algorithm_bytes_equal", "bytes_equal"),
        ("algorithm_checked_arith", "algorithm_checked_arith"),
    ] {
        let text = render_golden_rust(document);
        assert_ne!(
            rust_line_before_fn(document, &text, function),
            Some("#[inline]"),
            "{document}: `{function}`, larger than a call, is hinted inline:\n{text}"
        );
    }
    // The two functions are generic over the caller's storage, so each is
    // found by its name and the `<` of its parameters.
    let cobs = render_golden_rust("algorithm_cobs_encode");
    assert!(
        cobs.contains("pub fn algorithm_cobs_encode_into<")
            && !cobs.contains("#[inline]\npub fn algorithm_cobs_encode_into<"),
        "the body of an algorithm that returns bytes, larger than a call, is hinted inline:\n{cobs}"
    );
    assert!(
        cobs.contains("#[inline]\npub fn algorithm_cobs_encode<"),
        "the entry of an algorithm that returns bytes is one call and is not hinted:\n{cobs}"
    );

    const TRANSFORM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="transform_sizes">
  <datamodel>
    <data id="a" sce:type="float64" sce:direction="in"/>
    <data id="b" sce:type="float64" sce:direction="in"/>
    <data id="c" sce:type="float64" sce:direction="in"/>
    <data id="three" sce:type="float64" sce:direction="out" expr="a * b + c - 1.5"/>
    <data id="four" sce:type="float64" sce:direction="out" expr="a * b + c - a * c"/>
  </datamodel>
</scxml>
"#;
    let transform = render_rust_document("transform_sizes", TRANSFORM);
    for (function, hinted) in [("compute_three", true), ("compute_four", false)] {
        assert_eq!(
            rust_line_before_fn("transform_sizes", &transform, function) == Some("#[inline]"),
            hinted,
            "transform_sizes: `{function}` is hinted inline only at three operations or \
             fewer ({hinted}):\n{transform}"
        );
    }

    for (name, expression, hinted) in [
        ("condition_three", "a &gt; b || d || e", true),
        ("condition_four", "!(a &gt; b) || d || e", false),
    ] {
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="condition" name="{name}">
  <datamodel>
    <data id="a" sce:type="int32" sce:direction="in"/>
    <data id="b" sce:type="int32" sce:direction="in"/>
    <data id="d" sce:type="bool" sce:direction="in"/>
    <data id="e" sce:type="bool" sce:direction="in"/>
    <data id="result" sce:type="bool" sce:direction="out" expr="{expression}"/>
  </datamodel>
</scxml>
"#
        );
        let condition = render_rust_document(name, &document);
        assert_eq!(
            rust_line_before_fn(name, &condition, name) == Some("#[inline]"),
            hinted,
            "{name}: hinted inline only at three operations or fewer ({hinted}):\n{condition}"
        );
    }
}

/// A Rust codec reads a fixed count of bytes as an array (`take_array`) and the
/// byte a variant dispatches on as a byte (`peek_u8`), never as a slice of a
/// constant length it then indexes. An index of a slice keeps a bounds check
/// whose panic site names the file of each read, so two codecs of one decode
/// body would differ by that site and not be merged. Read over every Rust
/// golden, eager and view, which the tests above hold to the generator.
#[test]
fn a_rust_codec_reads_a_fixed_count_of_bytes_with_no_index_that_can_panic() {
    if !goldens_on_disk_are_settled() {
        return;
    }
    let (mut arrays, mut bytes) = (0usize, 0usize);
    for dir in [expected_dir(), expected_dir().join("views")] {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("Cannot read {}: {e}", dir.display()));
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
            for (at, _) in text.match_indices("cursor.take_slice(") {
                let count = &text[at + "cursor.take_slice(".len()..];
                assert!(
                    !count.starts_with(|c: char| c.is_ascii_digit()),
                    "{} peeks a constant count of bytes as a slice: {}",
                    path.display(),
                    text[at..].lines().next().unwrap_or_default()
                );
            }
            arrays += text.matches("cursor.take_array::<").count();
            bytes += text.matches("let _peek = cursor.peek_u8();").count();
        }
    }
    assert!(
        arrays > 0,
        "no Rust golden peeks a fixed count of bytes as an array"
    );
    assert!(
        bytes > 0,
        "no Rust golden peeks a variant's byte with peek_u8"
    );
}

/// A Rust decode reads a gated field's count or length as the value its
/// sibling's local holds, and answers a branch its gates leave no frame to
/// take as a refusal: no Rust codec golden, eager or view, holds an `unwrap`,
/// an `expect` or an `unreachable!` in a decode, each of which formats its
/// message and so carries the formatting machinery into a bare-metal image
/// whose panic handler reads none. The positive half holds that the goldens
/// still read gated counts and lengths, so the test is not passing on goldens
/// that hold none.
#[test]
fn a_rust_decode_holds_no_panic_on_a_gated_read() {
    if !goldens_on_disk_are_settled() {
        return;
    }
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for dir in [expected_dir(), expected_dir().join("views")] {
        for entry in std::fs::read_dir(&dir).expect("read the goldens") {
            let path = entry.expect("a directory entry").path();
            if path.extension().is_some_and(|ext| ext == "rs") {
                paths.push(path);
            }
        }
    }
    paths.sort();
    let refused = [
        ".expect(\"co-gating",
        "_len.unwrap()",
        "_size.unwrap()",
        "unreachable!(\"the arm its gates installed",
        "unreachable!(\"a chain read again",
        "unreachable!(\"an absent chain",
        "unreachable!(\"a chain's memberships",
        "unreachable!(\"variant exhaustiveness",
        "unreachable!(\"the gate found",
        ".expect(\"the gate",
        ".expect(\"one count read both lists",
    ];
    let (mut counts, mut lengths) = (0usize, 0usize);
    for path in &paths {
        let text = std::fs::read_to_string(path).expect("read a golden");
        for shape in refused {
            assert!(
                !text.contains(shape),
                "{} holds a decode panic `{shape}`",
                path.display()
            );
        }
        counts += text.matches("if let Some(_n) = ").count();
        lengths += text.matches("if let Some(_len) = ").count();
    }
    assert!(
        counts > 0,
        "no Rust golden opens a gated repeat on its count's value"
    );
    assert!(
        lengths > 0,
        "no Rust golden opens a gated length-ref field on its length's value"
    );
}

// ═══════════════════════════════════════════════════════════════
// ── Rust golden compile gate ─────────────────────────────────
// ═══════════════════════════════════════════════════════════════

/// Verify that every Rust golden file in tests/forge/expected/*.rs is
/// syntactically valid Rust via `syn::parse_file`.
///
/// This catches template regressions that produce byte-identical golden
/// diffs but broken syntax (e.g. UPDATE_GOLDEN accepts output that
/// contains a misplaced semicolon). It is faster and cheaper than
/// standing up rustc, and catches the most common template-layer bugs.
#[test]
fn rust_golden_syn_gate() {
    if !goldens_on_disk_are_settled() {
        return;
    }
    let dir = expected_dir();
    let mut failures: Vec<String> = Vec::new();
    let mut count = 0u32;

    for entry in std::fs::read_dir(&dir).expect("read expected dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        count += 1;
        let code = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        if let Err(e) = syn::parse_file(&code) {
            failures.push(format!(
                "{}: {e}",
                path.file_name().unwrap().to_string_lossy()
            ));
        }
    }

    assert!(count > 0, "no .rs golden files found in {}", dir.display());

    if !failures.is_empty() {
        panic!(
            "Rust golden syn gate failed ({}/{count} files broken):\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }
}

/// Each item a Rust module names of a module beside it, as
/// `(module, item)`: the `<item>` of `super::<module>::<item>`, in a `use`
/// (each name of a group) or in a path.
fn sibling_items_named(file: &syn::File) -> std::collections::BTreeSet<(String, String)> {
    use syn::visit::Visit;

    /// The first name of each import a `use` tree ends in.
    fn heads<'a>(tree: &'a syn::UseTree, out: &mut Vec<&'a syn::Ident>) {
        match tree {
            syn::UseTree::Path(p) => out.push(&p.ident),
            syn::UseTree::Name(n) => out.push(&n.ident),
            syn::UseTree::Rename(r) => out.push(&r.ident),
            syn::UseTree::Glob(_) => {}
            syn::UseTree::Group(g) => g.items.iter().for_each(|t| heads(t, out)),
        }
    }

    struct Named(std::collections::BTreeSet<(String, String)>);
    impl<'ast> Visit<'ast> for Named {
        fn visit_path(&mut self, path: &'ast syn::Path) {
            let mut segments = path.segments.iter();
            if let (Some(head), Some(module), Some(item)) =
                (segments.next(), segments.next(), segments.next())
            {
                if head.ident == "super" {
                    self.0
                        .insert((module.ident.to_string(), item.ident.to_string()));
                }
            }
            syn::visit::visit_path(self, path);
        }

        fn visit_use_tree(&mut self, tree: &'ast syn::UseTree) {
            if let syn::UseTree::Path(head) = tree {
                if let syn::UseTree::Path(module) = &*head.tree {
                    if head.ident == "super" {
                        let mut items = Vec::new();
                        heads(&module.tree, &mut items);
                        for item in items {
                            self.0.insert((module.ident.to_string(), item.to_string()));
                        }
                    }
                }
            }
            syn::visit::visit_use_tree(self, tree);
        }
    }

    let mut named = Named(std::collections::BTreeSet::new());
    named.visit_file(file);
    named.0
}

/// The items a Rust module declares that a module beside it can name: each of
/// its own items that is not private, and each name a public `use` gives.
fn items_declared(file: &syn::File) -> std::collections::BTreeSet<String> {
    /// The name each import a `use` tree ends in is given.
    fn leaves(tree: &syn::UseTree, out: &mut std::collections::BTreeSet<String>) {
        match tree {
            syn::UseTree::Path(p) => leaves(&p.tree, out),
            syn::UseTree::Name(n) => {
                out.insert(n.ident.to_string());
            }
            syn::UseTree::Rename(r) => {
                out.insert(r.rename.to_string());
            }
            syn::UseTree::Glob(_) => {}
            syn::UseTree::Group(g) => g.items.iter().for_each(|t| leaves(t, out)),
        }
    }

    let mut declared = std::collections::BTreeSet::new();
    for item in &file.items {
        let (vis, ident) = match item {
            syn::Item::Const(i) => (&i.vis, &i.ident),
            syn::Item::Enum(i) => (&i.vis, &i.ident),
            syn::Item::Fn(i) => (&i.vis, &i.sig.ident),
            syn::Item::Mod(i) => (&i.vis, &i.ident),
            syn::Item::Static(i) => (&i.vis, &i.ident),
            syn::Item::Struct(i) => (&i.vis, &i.ident),
            syn::Item::Trait(i) => (&i.vis, &i.ident),
            syn::Item::TraitAlias(i) => (&i.vis, &i.ident),
            syn::Item::Type(i) => (&i.vis, &i.ident),
            syn::Item::Union(i) => (&i.vis, &i.ident),
            syn::Item::Use(i) => {
                if !matches!(i.vis, syn::Visibility::Inherited) {
                    leaves(&i.tree, &mut declared);
                }
                continue;
            }
            _ => continue,
        };
        if !matches!(vis, syn::Visibility::Inherited) {
            declared.insert(ident.to_string());
        }
    }
    declared
}

/// Each name a codec golden of `dir` takes from a module beside it that the
/// directory's crate does not hold, or that the module does not declare, as
/// `<golden>.rs: super::<module>::<item>`. The crate is the one
/// `scripts/check_clippy_codec.sh` builds of the directory: every `codec_*.rs`
/// but a round-trip sidecar (`*_test.rs`), and the module of the bodies they
/// share, each a module named for its file.
fn names_no_golden_beside_declares(dir: &std::path::Path) -> Vec<String> {
    let mut modules = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("dir entry").path();
        let Some(module) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".rs"))
        else {
            continue;
        };
        let codec = module.starts_with("codec_") && !module.ends_with("_test");
        if !codec && module != sce_build::forge::shared_bodies::MODULE {
            continue;
        }
        let code =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let file = syn::parse_file(&code).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        modules.insert(module.to_string(), file);
    }
    assert!(!modules.is_empty(), "no codec golden in {}", dir.display());
    let declared: std::collections::BTreeMap<&str, std::collections::BTreeSet<String>> = modules
        .iter()
        .map(|(module, file)| (module.as_str(), items_declared(file)))
        .collect();
    let mut undeclared = Vec::new();
    for (golden, file) in &modules {
        for (module, item) in sibling_items_named(file) {
            if !declared
                .get(module.as_str())
                .is_some_and(|items| items.contains(&item))
            {
                undeclared.push(format!("{golden}.rs: super::{module}::{item}"));
            }
        }
    }
    undeclared
}

/// The codec goldens of a directory are modules of one crate
/// (`scripts/check_clippy_codec.sh`), so each names only what the goldens
/// beside it declare: a parent generated with views names the view of each
/// codec it holds, and that codec's golden is generated with its view
/// (docs/adr/0077 §7). Held here as well as by the crate's build, which only
/// the clippy lane runs.
#[test]
fn every_rust_codec_golden_names_only_what_the_goldens_beside_it_declare() {
    if !goldens_on_disk_are_settled() {
        return;
    }
    for dir in [expected_dir(), expected_dir().join("views")] {
        let undeclared = names_no_golden_beside_declares(&dir);
        assert!(
            undeclared.is_empty(),
            "{}: a golden names an item no golden beside it declares:\n  {}",
            dir.display(),
            undeclared.join("\n  ")
        );
    }
}

/// A HELLO's locators state no bound, so its golden is generated with views,
/// and its view names the view of the locator it holds; a locator states 255
/// and nothing of its own asks for a view (docs/adr/0077 §7). Both goldens are
/// generated as their golden tests generate them, so the locator's golden takes
/// its view from the HELLO that holds it, beside it in one crate.
#[test]
fn the_golden_of_a_codec_a_viewed_golden_holds_declares_its_view() {
    let language = sce_build::generator::Language::Rust;
    let generate = |stem: &str| -> syn::File {
        let document = format!("{stem}.scxml");
        let path = resource_dir().join(&document);
        let content =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let output = sce_build::compile_forge_with_imports(
            &content,
            sce_build::DocumentLabel::symmetric(stem),
            language,
            &resource_dir(),
            &golden_options_of_document(language, &document),
        )
        .unwrap_or_else(|e| panic!("Forge codegen failed for {stem} ({language:?}): {e}"));
        let (_, text) = &output.files[0];
        syn::parse_file(text).unwrap_or_else(|e| panic!("{stem}: {e}"))
    };
    let hello = sibling_items_named(&generate("codec_zenoh_hello"));
    let locator = items_declared(&generate("codec_zenoh_locator"));
    let view = (
        "codec_zenoh_locator".to_string(),
        "CodecZenohLocatorView".to_string(),
    );
    assert!(
        hello.contains(&view),
        "a HELLO is generated with views and names its locators' view: {hello:?}"
    );
    let undeclared: Vec<&String> = hello
        .iter()
        .filter(|(module, _)| module == "codec_zenoh_locator")
        .map(|(_, item)| item)
        .filter(|item| !locator.contains(*item))
        .collect();
    assert!(
        undeclared.is_empty(),
        "a HELLO names of the locator what its golden does not declare: {undeclared:?}"
    );
}

goldens! {
    // ── Algorithm conformance (RFC §synth-5-A item A3) ──────────────────

    /// RFC §synth-5-B B2-test-vector Cpp closure: the algorithm body itself
    /// stays byte-stable against its prior golden — the closure only
    /// adds a sidecar emission, so the primary algorithm output stays
    /// identical to the pre-test-vector form.
    forge_cpp_algorithm_crc16: Document Cpp "algorithm_crc16" => "algorithm_crc16.h",

    /// RFC §synth-5-B B2-test-vector Cpp closure: pin the per-fixture sidecar
    /// (`<fixture>_test.h`) emitted next to the algorithm header. The
    /// Cpp conformance harness folds the returned failure count into
    /// `g_failures` from main() (mirrors the C11 contract).
    forge_cpp_algorithm_crc16_test_vector_sidecar:
        Vectors Cpp "algorithm_crc16" => "algorithm_crc16_test.h",

    // ── SCE_FORGE.md §3.4.1: the integer arithmetic contract ──
    // `algorithm_checked_arith` declares may-fail, so every integer operation
    // lowers to a checked helper and the value returns inside a `Result`. A
    // backend gains a golden here in the commit that teaches it the lowering.

    forge_rust_algorithm_checked_arith:
        Document Rust "algorithm_checked_arith" => "algorithm_checked_arith.rs",
    forge_kotlin_algorithm_checked_arith:
        Document Kotlin "algorithm_checked_arith" => "AlgorithmCheckedArith.kt",
    forge_cpp_algorithm_checked_arith:
        Document Cpp "algorithm_checked_arith" => "algorithm_checked_arith.h",
    forge_go_algorithm_checked_arith:
        Document Go "algorithm_checked_arith" => "algorithm_checked_arith.go",
    forge_python_algorithm_checked_arith:
        Document Python "algorithm_checked_arith" => "algorithm_checked_arith.py",
    forge_c11_algorithm_checked_arith:
        Document C11 "algorithm_checked_arith" => "algorithm_checked_arith.c.h",

    // ── SCE_FORGE.md §3.4.2: wrapping and saturating operations (docs/adr/0063) ──
    // `algorithm_tick_until_due` does not declare may-fail, so it returns a plain
    // value on every backend, and each operation is its runtime's row: Rust's
    // standard library, every other backend's forge runtime, which a file names
    // and so includes or imports whatever its kind.

    forge_rust_algorithm_tick_until_due:
        Document Rust "algorithm_tick_until_due" => "algorithm_tick_until_due.rs",
    forge_kotlin_algorithm_tick_until_due:
        Document Kotlin "algorithm_tick_until_due" => "AlgorithmTickUntilDue.kt",
    forge_cpp_algorithm_tick_until_due:
        Document Cpp "algorithm_tick_until_due" => "algorithm_tick_until_due.h",
    forge_go_algorithm_tick_until_due:
        Document Go "algorithm_tick_until_due" => "algorithm_tick_until_due.go",
    forge_python_algorithm_tick_until_due:
        Document Python "algorithm_tick_until_due" => "algorithm_tick_until_due.py",
    forge_c11_algorithm_tick_until_due:
        Document C11 "algorithm_tick_until_due" => "algorithm_tick_until_due.c.h",

    // ── SCE_FORGE.md §3.4.2: max and min ──
    // `algorithm_remaining_wait` holds what remains of a timeout at least 1,
    // `max(saturatingSub(timeout, spent), 1)`: a plain value on every backend,
    // `max` written as each lowers it (Rust's `Ord`, Go's and Python's builtin,
    // Kotlin's `maxOf`, the C and C++ runtimes' lattice helpers, whose header the
    // file then includes), and the literal at the operation's type.

    forge_rust_algorithm_remaining_wait:
        Document Rust "algorithm_remaining_wait" => "algorithm_remaining_wait.rs",
    forge_kotlin_algorithm_remaining_wait:
        Document Kotlin "algorithm_remaining_wait" => "AlgorithmRemainingWait.kt",
    forge_cpp_algorithm_remaining_wait:
        Document Cpp "algorithm_remaining_wait" => "algorithm_remaining_wait.h",
    forge_go_algorithm_remaining_wait:
        Document Go "algorithm_remaining_wait" => "algorithm_remaining_wait.go",
    forge_python_algorithm_remaining_wait:
        Document Python "algorithm_remaining_wait" => "algorithm_remaining_wait.py",
    forge_c11_algorithm_remaining_wait:
        Document C11 "algorithm_remaining_wait" => "algorithm_remaining_wait.c.h",

    // `algorithm_lcg_table` folds a table from wrapping operations at code
    // generation time, so each backend holds the same sixteen literals, and its
    // body reads one entry of that table. Held as text so the read is the one each
    // language spells without a conversion of a value already of its type: kotlinc
    // `-Werror` refuses a redundant one.

    forge_rust_algorithm_lcg_table: Document Rust "algorithm_lcg_table" => "algorithm_lcg_table.rs",
    forge_kotlin_algorithm_lcg_table:
        Document Kotlin "algorithm_lcg_table" => "AlgorithmLcgTable.kt",
    forge_cpp_algorithm_lcg_table: Document Cpp "algorithm_lcg_table" => "algorithm_lcg_table.h",
    forge_go_algorithm_lcg_table: Document Go "algorithm_lcg_table" => "algorithm_lcg_table.go",
    forge_python_algorithm_lcg_table:
        Document Python "algorithm_lcg_table" => "algorithm_lcg_table.py",
    forge_c11_algorithm_lcg_table: Document C11 "algorithm_lcg_table" => "algorithm_lcg_table.c.h",

    // ── Item C7 wildcard keyexpr: bytes-view random index + `len` builtin ──
    // `algorithm_bytes_equal` exercises `a[i]`/`b[i]` (bytes-view
    // index) and `len(a)`/`len(b)` (length builtin) on all six
    // backends. Drift guard for the index-emit + len-builtin
    // expressibility the runtime keyexpr matcher is built from.

    forge_cpp_algorithm_bytes_equal:
        Document Cpp "algorithm_bytes_equal" => "algorithm_bytes_equal.h",
    forge_rust_algorithm_bytes_equal:
        Document Rust "algorithm_bytes_equal" => "algorithm_bytes_equal.rs",
    forge_kotlin_algorithm_bytes_equal:
        Document Kotlin "algorithm_bytes_equal" => "AlgorithmBytesEqual.kt",
    forge_go_algorithm_bytes_equal:
        Document Go "algorithm_bytes_equal" => "algorithm_bytes_equal.go",
    forge_python_algorithm_bytes_equal:
        Document Python "algorithm_bytes_equal" => "algorithm_bytes_equal.py",
    forge_c11_algorithm_bytes_equal:
        Document C11 "algorithm_bytes_equal" => "algorithm_bytes_equal.c.h",

    // ── SCE byte-buffer-build (SCE_FORGE.md §4.12): COBS encode ──
    // `algorithm_cobs_encode` exercises the byte-buffer-build primitives on all
    // six backends — a bounded `<sce:var type="bytes" capacity>` output buffer,
    // `<sce:append>` of single bytes (the code byte + each data byte), and a
    // `bytes` return that declares may-fail, the output's length following the
    // input's. These goldens pin the emitted source per backend;
    // `forge_rust_algorithm_cobs_encode_runtime` runs the Rust emit against the
    // COBS vectors, which is what decides the encoder is correct.

    forge_cpp_algorithm_cobs_encode:
        Document Cpp "algorithm_cobs_encode" => "algorithm_cobs_encode.h",
    forge_rust_algorithm_cobs_encode:
        Document Rust "algorithm_cobs_encode" => "algorithm_cobs_encode.rs",
    forge_kotlin_algorithm_cobs_encode:
        Document Kotlin "algorithm_cobs_encode" => "AlgorithmCobsEncode.kt",
    forge_go_algorithm_cobs_encode:
        Document Go "algorithm_cobs_encode" => "algorithm_cobs_encode.go",
    forge_python_algorithm_cobs_encode:
        Document Python "algorithm_cobs_encode" => "algorithm_cobs_encode.py",
    forge_c11_algorithm_cobs_encode:
        Document C11 "algorithm_cobs_encode" => "algorithm_cobs_encode.c.h",

    // ── RFC §synth-5-B gated repeat with an UNCONDITIONAL borrowed count ──
    //
    // `codec_repeat_unconditional_count` is the minimal demo of a gated
    // `<sce:repeat>` whose element count is borrowed from an unconditional
    // sibling (`links_len`), mirroring zenoh `LinkState.link_weights`
    // (count = `links.len()`, gated on the WGT bit, no own length). The
    // co-gating validator now accepts an unconditional count (strictly safer
    // than co-gating — the count is always read first and is not an Option),
    // and the gated decode reads it with a plain load in Rust/Cpp/Kotlin/Go
    // (`count_is_gated` branch); C11/Python were already plain.
    //
    // Coverage mirrors the COBS precedent: per-backend byte goldens (source
    // stability + reviewable cross-language output), a Rust compile+RUN
    // round-trip over BOTH flag values (byte goldens alone would not catch a
    // miscompiled count-read — `feedback_byte_goldens_not_compile`), and
    // per-backend compile gates so all six emitted arms (4 modified + 2
    // unchanged) build.

    forge_cpp_codec_repeat_unconditional_count:
        Document Cpp "codec_repeat_unconditional_count" => "codec_repeat_unconditional_count.h",
    forge_rust_codec_repeat_unconditional_count:
        Document Rust "codec_repeat_unconditional_count" => "codec_repeat_unconditional_count.rs",
    forge_kotlin_codec_repeat_unconditional_count:
        Document Kotlin "codec_repeat_unconditional_count" => "CodecRepeatUnconditionalCount.kt",
    forge_go_codec_repeat_unconditional_count:
        Document Go "codec_repeat_unconditional_count" => "codec_repeat_unconditional_count.go",
    forge_python_codec_repeat_unconditional_count:
        Document Python "codec_repeat_unconditional_count" => "codec_repeat_unconditional_count.py",
    forge_c11_codec_repeat_unconditional_count:
        Document C11 "codec_repeat_unconditional_count" => "codec_repeat_unconditional_count.c.h",

    // ── RFC §synth-5-B codec test-vector sidecars (Rust + C11 trunk) ───
    //
    // 3 fixtures × 2 backends = 6 positive sidecar emissions; each row
    // builds the codec struct from declared `<sce:decoded>` field
    // values, encodes → asserts byte parity vs the row's `hex`, decodes
    // → asserts every field round-trips. Cpp / Kotlin / Go / Python
    // stay in the gate-rejection bucket (12 negative tests below);
    // their sidecar emission is consumer-gated.

    forge_rust_codec_zenoh_close_test_vector_sidecar:
        Vectors Rust "codec_zenoh_close" => "codec_zenoh_close_test.rs",
    forge_c11_codec_zenoh_close_test_vector_sidecar:
        Vectors C11 "codec_zenoh_close" => "codec_zenoh_close_test.c.h",
    forge_rust_codec_zenoh_frame_test_vector_sidecar:
        Vectors Rust "codec_zenoh_frame" => "codec_zenoh_frame_test.rs",
    forge_c11_codec_zenoh_frame_test_vector_sidecar:
        Vectors C11 "codec_zenoh_frame" => "codec_zenoh_frame_test.c.h",
    forge_rust_codec_zenoh_locator_test_vector_sidecar:
        Vectors Rust "codec_zenoh_locator" => "codec_zenoh_locator_test.rs",
    forge_c11_codec_zenoh_locator_test_vector_sidecar:
        Vectors C11 "codec_zenoh_locator" => "codec_zenoh_locator_test.c.h",

    // ── Cross-codec composition sidecar emit (Rust + C11) + 4 backend gate ──
    //
    // codec_zenoh_fragment carries inline `<sce:test-vector>` rows so the
    // per-fixture sidecar `*_test.rs` / `*_test.c.h` is emitted on Rust +
    // C11. cpp/kotlin/go/python remain gated (their closures are
    // consumer-gated; mirrors the close/frame/locator rotation pattern).
    // codec_zenoh_decl_final has an empty body and no test vectors, so it emits
    // no sidecar on any backend. codec_zenoh_open_body's gated cookie
    // pair precludes inline `<sce:test-vector>` — absent-vs-present
    // markers are consumer-gated (same constraint as codec_zenoh_scout).

    forge_rust_codec_zenoh_fragment_test_vector_sidecar:
        Vectors Rust "codec_zenoh_fragment" => "codec_zenoh_fragment_test.rs",
    forge_c11_codec_zenoh_fragment_test_vector_sidecar:
        Vectors C11 "codec_zenoh_fragment" => "codec_zenoh_fragment_test.c.h",

    // ── RFC §synth-5-B dotted-path length-field sidecar emit (primitive demo) ──
    //
    // codec_length_ref_dotted_basic carries inline `<sce:test-vector>`
    // rows, so the per-fixture sidecar emits on Rust + C11. cpp/kotlin/
    // go/python remain gated (their closures are consumer-gated;
    // rotating gate pattern from the trunk). codec_zenoh_scout has no
    // inline test-vectors (test-vector support lacks absent-vs-present
    // markers for present-if codecs — `<sce:test-vector>` is rejected
    // there), so its sidecar is uniformly empty across all 6 backends.

    forge_rust_codec_length_ref_dotted_basic_test_vector_sidecar:
        Vectors Rust "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic_test.rs",
    forge_c11_codec_length_ref_dotted_basic_test_vector_sidecar:
        Vectors C11 "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic_test.c.h",

    /// RFC §synth-5-F β happy-path: codegen on the smoke fixture lifts the
    /// fold-form const to a per-language static array literal. Two
    /// language goldens (Rust + Cpp) pin the §synth-5-J-5 emit syntax — the
    /// host interpreter is single-source, so the underlying numeric
    /// data is byte-equivalent across backends by construction.
    forge_const_fold_smoke_emits_rust:
        Document Rust "algorithm_const_fold_smoke" => "algorithm_const_fold_smoke.rs",
    forge_const_fold_smoke_emits_cpp:
        Document Cpp "algorithm_const_fold_smoke" => "algorithm_const_fold_smoke.h",

    /// RFC §synth-5-F β acceptance fixture: CRC16-CCITT-FALSE in
    /// **table form** with a 256-entry build-time-evaluated table. Two
    /// language goldens pin the cross-backend emit shape; the
    /// underlying `crc16_ccitt_false_table_matches_reference` unit
    /// test in `forge::const_fold` proves byte-equivalence with the
    /// canonical CRC16-CCITT-FALSE reference table at the
    /// host-interpreter layer (RFC §A6 cross-language runtime
    /// equivalence remains scheduled for A4-A5-A6).
    forge_algorithm_crc16_table_rust:
        Document Rust "algorithm_crc16_table" => "algorithm_crc16_table.rs",
    forge_algorithm_crc16_table_cpp:
        Document Cpp "algorithm_crc16_table" => "algorithm_crc16_table.h",

    // ── Transform conformance (3 tests) ────────────────────────────

    forge_transform_temperature: Document Cpp "transform_temperature" => "transform_temperature.h",
    forge_transform_multi_output:
        Document Cpp "transform_multi_output" => "transform_multi_output.h",
    forge_transform_bitwise: Document Cpp "transform_bitwise" => "transform_bitwise.h",

    // ── Lookup conformance (3 tests) ──────────────────────────────

    forge_lookup_engine_status: Document Cpp "lookup_engine_status" => "lookup_engine_status.h",
    forge_lookup_gear_position: Document Cpp "lookup_gear_position" => "lookup_gear_position.h",
    forge_lookup_single_default: Document Cpp "lookup_single_default" => "lookup_single_default.h",

    // Numeric-output lookup with on-miss=error: shares the lookup kind but
    // triggers the parallel-array codegen branch instead of enum dispatch.
    forge_lookup_alarm_code: Document Cpp "lookup_alarm_code" => "lookup_alarm_code.h",
    forge_lookup_state_action: Document Cpp "lookup_state_action" => "lookup_state_action.h",
    forge_lookup_unit_scale: Document Cpp "lookup_unit_scale" => "lookup_unit_scale.h",
    forge_lookup_severity_default:
        Document Cpp "lookup_severity_default" => "lookup_severity_default.h",

    // ── Condition conformance (3 tests) ───────────────────────────

    forge_condition_programming: Document Cpp "condition_programming" => "condition_programming.h",
    forge_condition_threshold: Document Cpp "condition_threshold" => "condition_threshold.h",
    forge_condition_range: Document Cpp "condition_range" => "condition_range.h",

    // ── Codec conformance (3 tests) ──────────────────────────────

    forge_codec_simple_frame: Document Cpp "codec_simple_frame" => "codec_simple_frame.h",
    forge_codec_little_endian: Document Cpp "codec_little_endian" => "codec_little_endian.h",
    forge_codec_subbyte: Document Cpp "codec_subbyte" => "codec_subbyte.h",
    forge_codec_tail: Document Cpp "codec_tail" => "codec_tail.h",
    forge_codec_length_ref: Document Cpp "codec_length_ref" => "codec_length_ref.h",
    forge_codec_vle_zint_u64: Document Cpp "codec_vle_zint_u64" => "codec_vle_zint_u64.h",
    forge_codec_quic_varint_positions:
        Document Cpp "codec_quic_varint_positions" => "codec_quic_varint_positions.h",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs ────
    // First reachable downstream consumers of B1-B4 primitives from
    // the downstream authoring path (RFC §synth-7 B-track sequence).
    // Pure composition — no new IR / parser / template surface.
    // Validates that the B-track primitives compose for actual Zenoh
    // transport-message body shapes. Upstream parity:
    // `_z_close_encode` / `_z_frame_encode` in zenoh-pico
    // src/protocol/codec/transport.c. KeepAlive's empty body defers
    // — `parser.rs` rejects zero-field codecs (EmptyCollection),
    // which is its own primitive concern.

    forge_codec_zenoh_close_cpp: Document Cpp "codec_zenoh_close" => "codec_zenoh_close.h",
    forge_codec_zenoh_frame_cpp: Document Cpp "codec_zenoh_frame" => "codec_zenoh_frame.h",

    // ── RFC §synth-5-B cross-codec composition (Cpp) ───────────────
    // Cross-codec composition fixtures from the downstream authoring
    // path (RFC §synth-7 B-track). Pure composition of B1-B5 primitives — no
    // new IR / parser / template surface. Each fixture mirrors an upstream
    // zenoh-pico encoder; see the SCXML resource header for line refs.

    forge_codec_zenoh_open_body_cpp:
        Document Cpp "codec_zenoh_open_body" => "codec_zenoh_open_body.h",
    forge_codec_zenoh_init_body_cpp:
        Document Cpp "codec_zenoh_init_body" => "codec_zenoh_init_body.h",
    forge_codec_zenoh_join_cpp: Document Cpp "codec_zenoh_join" => "codec_zenoh_join.h",
    forge_codec_zenoh_fragment_cpp: Document Cpp "codec_zenoh_fragment" => "codec_zenoh_fragment.h",
    forge_codec_zenoh_decl_final_cpp:
        Document Cpp "codec_zenoh_decl_final" => "codec_zenoh_decl_final.h",

    // ── RFC §synth-5-B dotted-path length-field (cpp) ─────
    // Author writes `sce:length-field="<carrier>.<flag>"` to source the
    // byte count of a length-ref payload from a multi-bit flag subfield
    // inside a flags-bearing carrier — mirrors present-if's
    // dotted-path grammar exactly. First reachable consumer:
    // codec_zenoh_scout where zenoh-pico packs zid_len_m1 into cbyte's
    // high nibble alongside what / I bits.

    forge_codec_length_ref_dotted_basic_cpp:
        Document Cpp "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic.h",
    forge_codec_zenoh_scout_cpp: Document Cpp "codec_zenoh_scout" => "codec_zenoh_scout.h",

    // ── RFC §synth-5-B multi-bit flag accessor + empty-codec lift ──
    // `codec_qos_byte` mirrors zenoh's `_z_n_qos_t._val`: a uint8 carrier
    // with five bit-ranges (priority:3 + reliable:1 + congestion:2 +
    // express:1 + reserved:1). Multi-bit ranges (priority/congestion)
    // emit uint8-typed get/set; single-bit ranges (reliable/express/
    // reserved) keep the single-bit bool shape. `codec_zenoh_keep_alive`
    // is the first reachable consumer of the empty-body lift — the
    // surrounding 1-byte transport-message header (MID + flags) marks
    // the message; the body codec emits zero wire bytes.

    forge_codec_qos_byte_cpp: Document Cpp "codec_qos_byte" => "codec_qos_byte.h",
    forge_codec_zenoh_keep_alive_cpp:
        Document Cpp "codec_zenoh_keep_alive" => "codec_zenoh_keep_alive.h",

    // ── RFC §synth-5-B flags primitive ────────────────────────────
    // `codec_flags_basic` declares a uint8 carrier `header` with four
    // named bits; codegen emits per-flag get/set accessors while the wire
    // layout is unchanged from a plain uint8 field. The fixture mirrors
    // the Zenoh Fragment header (reliable / more / drop / first).

    forge_codec_flags_basic: Document Cpp "codec_flags_basic" => "codec_flags_basic.h",

    // ── RFC §synth-5-B present-if primitive ───────────────────────────
    // `codec_present_if_basic` declares a uint8 flags carrier with one
    // named bit `has_seq` followed by a uint16 BE field gated on that
    // bit. All six backends ship byte-stable goldens (see the per-
    // language `forge_<lang>_codec_present_if_basic` tests). The
    // fixture round-
    // trips two oracle frames: `set_has_seq(true) + seq=Some(0xCAFE)`
    // → `0x01 0xCA 0xFE`; `set_has_seq(false) + seq=None` → `0x00`.

    forge_codec_present_if_basic:
        Document Cpp "codec_present_if_basic" => "codec_present_if_basic.h",

    // ── RFC §synth-5-B present-if negation primitive (Cpp) ───────
    // `codec_present_if_negation` mirrors `codec_present_if_basic`'s
    // shape but inverts the polarity: the trailing seq field is gated
    // on `!flags.absent_seq` so it's present iff the named bit is
    // CLEAR. Encode/decode emit `(carrier & mask) == 0` instead of
    // `!= 0`. Closes the grammar gap that previously forced
    // specialized codec authoring (e.g. body-when-A=0 carve-out for
    // codec_zenoh_open_ack) when wire layouts use "set means absent"
    // semantics. v1 trunk ships byte-stable goldens on all 6
    // backends in one commit (parser change is a single `op`
    // substitution per language; no per-language closure phasing).

    forge_codec_present_if_negation:
        Document Cpp "codec_present_if_negation" => "codec_present_if_negation.h",

    // ── RFC §synth-5-B present-if disjunction primitive (Cpp) ──
    // `codec_present_if_disjunction` mirrors the basic / negation
    // fixtures' shape but uses an OR chain — the trailing seq field is
    // gated on `flags.wants_a || flags.wants_b`. Each clause contributes
    // its own `(carrier & MASK) != 0` test, joined by the per-language
    // logical-OR token (`||` for 5 backends, `or` for Python). The gate is
    // a formula (docs/adr/0100 §1.3), and a disjunction of clauses is the
    // form of it every backend prints; zenoh-pico interest is the surfaced
    // consumer (`_Z_INTEREST_NOT_FINAL_MASK = (CURRENT | FUTURE)`,
    // interest.h:35), exercised at codec level by codec_zenoh_interest.

    forge_codec_present_if_disjunction:
        Document Cpp "codec_present_if_disjunction" => "codec_present_if_disjunction.h",

    // ── RFC §synth-5-B peek-byte primitive (Cpp) ──
    // `codec_variant_peek_basic` exercises `<sce:peek-byte>` as a child
    // of `<sce:variant>` — the cursor's NEXT byte is read without
    // advancing and dispatched on a named bit-range; the arm body
    // decoder reads that same byte as its own first wire byte. Models
    // the Zenoh response/request body MID dispatch shape per
    // `network.c:347-364`. The cross-codec validator
    // enforces that each arm body's first `<sce:flags>` field at
    // byte_offset=0 declares peek-byte's named flags identically. Arm
    // body codecs `codec_peek_arm_a` / `codec_peek_arm_b` ship as
    // standalone fixtures so each is byte-golden-pinned independently
    // (the demo composes them via `<sce:import>`).

    forge_codec_peek_arm_a: Document Cpp "codec_peek_arm_a" => "codec_peek_arm_a.h",
    forge_codec_peek_arm_b: Document Cpp "codec_peek_arm_b" => "codec_peek_arm_b.h",
    forge_codec_variant_peek_basic:
        Document Cpp "codec_variant_peek_basic" => "codec_variant_peek_basic.h",

    // ── RFC §synth-5-B first realistic peek-byte
    // consumer: codec_zenoh_response (Cpp). Network-layer envelope
    // wrapping reply/err inner bodies — the inner body's own header
    // MID (Z_REPLY = 0x04 / Z_ERR = 0x05) identifies which arm body
    // codec consumes the trailing wire bytes. Mirrors zenoh-pico
    // `_z_response_encode/decode` (network.c). Composes the
    // sub-codecs (msg_reply / msg_err) under the peek-byte
    // primitive. Envelope-only fidelity — inner wire detail strips
    // (VLE-LSB-as-flag, bit-shifted-length-prefix, source_info nested
    // ext) are consumer-gated.

    forge_codec_zenoh_response: Document Cpp "codec_zenoh_response" => "codec_zenoh_response.h",

    // ── RFC §synth-5-B present-if + variable-length (Cpp) ─────────
    // This lift removes the BitSize::Fixed-only restriction so present-if
    // can gate Tail / LengthRef / Vle bit-sizes. Each fixture pairs
    // a uint8 flag carrier with a single gated variable-length field;
    // the encoded frame is exactly 1 byte when the flag is clear and
    // expands by the payload width when set.

    forge_codec_present_if_tail_cpp:
        Document Cpp "codec_present_if_tail" => "codec_present_if_tail.h",
    forge_codec_present_if_length_ref_cpp:
        Document Cpp "codec_present_if_length_ref" => "codec_present_if_length_ref.h",
    forge_codec_present_if_vle_cpp: Document Cpp "codec_present_if_vle" => "codec_present_if_vle.h",

    // ── RFC §synth-5-B B2 repeat primitive (trunk, Cpp) ─────────────────
    // `codec_repeat_basic` decodes a one-byte uint8 count prefix then
    // iterates the imported `codec_repeat_elem` codec `num_frags` times.
    // `codec_until_eof_basic` skips the count prefix and greedily
    // consumes elements until cursor exhaustion. Both share the same
    // element body (`codec_repeat_elem`, uint16 BE seq id). v1 trunk
    // ships Rust + Cpp goldens; Kotlin / Go / C11 / Python land in
    // per-language closures. The element body fixture also doubles as
    // a standalone byte-stable reference so syn / cpp parser gates
    // compile each fixture in isolation; `super::...` (Rust) /
    // `::SCE::Generated::...` (Cpp) qualified paths resolve at link
    // time when all three goldens are in scope.

    forge_codec_repeat_elem_cpp: Document Cpp "codec_repeat_elem" => "codec_repeat_elem.h",
    forge_codec_repeat_basic_cpp: Document Cpp "codec_repeat_basic" => "codec_repeat_basic.h",
    forge_codec_until_eof_basic_cpp:
        Document Cpp "codec_until_eof_basic" => "codec_until_eof_basic.h",

    // ── RFC §synth-5-B repeat-with-present-if ────────────────────────────
    // `codec_repeat_present_if_basic` is the LOCAL-scope primitive demo
    // of `<sce:repeat sce:present-if="<carrier>.<flag>"/>`. Mirrors the
    // dotted-path length-field two-fixture trunk pattern (primitive + realistic
    // consumer); the realistic consumer is `codec_zenoh_hello`.
    // Co-gating contract: the count field `num_elems` MUST carry the
    // IDENTICAL `sce:present-if="carrier.has_list"` predicate.
    // Wrap shape per language: Option<Vec> / std::optional<vector> /
    // MutableList? / Optional[List] / optional.Of[[]T] (Go); C11
    // keeps carrier-bit-as-truth.

    forge_codec_repeat_present_if_basic_cpp:
        Document Cpp "codec_repeat_present_if_basic" => "codec_repeat_present_if_basic.h",

    // `codec_zenoh_hello` is the realistic PARENT-scope consumer of
    // repeat-with-present-if
    // — mirrors zenoh-pico `_z_hello_encode` (message.c:646-664) +
    // `_Z_FLAG_T_HELLO_L = 0x20` at bit 5. Body's locator-list (VLE
    // num_locators + repeat<codec_zenoh_locator>) co-gates on the parent
    // header's L flag. The final fixture of the first Zenoh
    // transport-message authoring batch.

    forge_codec_zenoh_hello_cpp: Document Cpp "codec_zenoh_hello" => "codec_zenoh_hello.h",

    // ── Gated String + length-ref foundation ──────────────────────
    // Lifts the earlier string-typing deferral on `sce:type="string"` +
    // `sce:present-if` (parser.rs:1583+) so zenoh-pico's
    // wireexpr (message.c:115-145 — VLE id + has_suffix-gated UTF-8
    // suffix) can be authored faithfully. Mirrors the repeat-with-
    // present-if two-fixture
    // trunk pattern: `codec_present_if_string` is the LOCAL-scope
    // primitive demo (carrier.has_text gates uint8 text_len + UTF-8
    // text) and `codec_zenoh_wireexpr` is the PARENT-scope realistic
    // body codec (parent.N gates VLE suffix_len + UTF-8 suffix; N flag
    // at bit 5 mirrors `_Z_DECL_KEXPR_FLAG_N = 0x20` and equivalents
    // across all 8 declare sub-types). The declare/undeclare-family
    // consumers embed wireexpr via cross-codec parent-flag composition.

    forge_codec_present_if_string_cpp:
        Document Cpp "codec_present_if_string" => "codec_present_if_string.h",
    forge_codec_zenoh_wireexpr_cpp: Document Cpp "codec_zenoh_wireexpr" => "codec_zenoh_wireexpr.h",

    // ── RFC §synth-5-B — single-codec embed primitive ─────────────────────
    // Closes the declare-family prerequisite gap surfaced before authoring Wire RFC
    // `<sce:embed>` rationale: the codec DSL had no way to compose a single imported
    // codec as an inline field. Repeat / TLV-chain / variant arm all use
    // codecs as container element types; embed is the missing "single
    // occurrence, always present" composition primitive that mirrors
    // zenoh-pico's `_z_X_t` struct fields holding a sub-struct of another
    // typed codec (`_z_decl_kexpr_t._keyexpr` is the first reachable
    // consumer; four such consumers use this primitive).
    //
    // `codec_embed_basic` locks the wire-transparent emit shape across
    // 6 backends (`uint8 tag` + embedded `codec_zenoh_locator`). The
    // declare-family consumers compose this with parent-flag threading
    // (Case B: pass-through `parent_flags`) for the wireexpr embed.

    forge_codec_embed_basic_cpp: Document Cpp "codec_embed_basic" => "codec_embed_basic.h",

    // codec_nested_body / codec_nested_parent: orthogonal-axis coverage for the
    // owned->borrowed projection — a fallible borrowed body embedded (present /
    // optional) and list-nested, exercising every transitive `try_as_borrowed`
    // path (Rust-only projection; all 6 backends still emit the codec).
    forge_codec_nested_body_cpp: Document Cpp "codec_nested_body" => "codec_nested_body.h",
    forge_codec_nested_parent_cpp: Document Cpp "codec_nested_parent" => "codec_nested_parent.h",

    // ── RFC §synth-5-B — declare/undeclare family (4
    // wireexpr-bearing decls + 1 trivial undecl). All compose
    // codec_zenoh_wireexpr through the embed grammar. The four
    // wireexpr-bearing decls (decl_keyexpr / decl_subscriber /
    // decl_queryable / decl_token) declare matching
    // `<sce:requires-parent-flags carrier="header">` blocks so the body's
    // parent_flags param threads through to wireexpr verbatim (Case B
    // pass-through). decl_queryable additionally inlines a parent.Z-gated
    // queryable_info ext (ext_type uint8 + ext_value VLE u64 packed by
    // the host). undecl_keyexpr is a trivial single-VLE-id body.
    //
    // undecl_subscriber/queryable/token are omitted here: they carry an
    // optional ext_keyexpr via TLV ext envelope (length-prefixed outer +
    // inline-suffix-by-implicit-length inner — the TLV-envelope
    // embed-attribute surface, covered below).

    forge_codec_zenoh_decl_kexpr_cpp:
        Document Cpp "codec_zenoh_decl_kexpr" => "codec_zenoh_decl_kexpr.h",
    forge_codec_zenoh_decl_subscriber_cpp:
        Document Cpp "codec_zenoh_decl_subscriber" => "codec_zenoh_decl_subscriber.h",
    forge_codec_zenoh_decl_queryable_cpp:
        Document Cpp "codec_zenoh_decl_queryable" => "codec_zenoh_decl_queryable.h",
    forge_codec_zenoh_decl_token_cpp:
        Document Cpp "codec_zenoh_decl_token" => "codec_zenoh_decl_token.h",
    forge_codec_zenoh_undecl_kexpr_cpp:
        Document Cpp "codec_zenoh_undecl_kexpr" => "codec_zenoh_undecl_kexpr.h",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    // `codec_zenoh_decl_ext_keyexpr_inner` + `codec_zenoh_decl_ext_keyexpr`
    // lock the two embed-attribute lifts (sce:length-from + sce:
    // present-if) as a primitive demo pair, with three undecl_*
    // realistic consumers exercising the parent.Z-gated optional embed
    // shape. Mirrors zenoh-pico declarations.c:38-50 + 90-104 verbatim.

    forge_codec_zenoh_decl_ext_keyexpr_inner_cpp:
        Document Cpp "codec_zenoh_decl_ext_keyexpr_inner" => "codec_zenoh_decl_ext_keyexpr_inner.h",
    forge_codec_zenoh_decl_ext_keyexpr_cpp:
        Document Cpp "codec_zenoh_decl_ext_keyexpr" => "codec_zenoh_decl_ext_keyexpr.h",
    forge_codec_zenoh_undecl_subscriber_cpp:
        Document Cpp "codec_zenoh_undecl_subscriber" => "codec_zenoh_undecl_subscriber.h",
    forge_codec_zenoh_undecl_queryable_cpp:
        Document Cpp "codec_zenoh_undecl_queryable" => "codec_zenoh_undecl_queryable.h",
    forge_codec_zenoh_undecl_token_cpp:
        Document Cpp "codec_zenoh_undecl_token" => "codec_zenoh_undecl_token.h",

    // ── RFC §synth-5-B — _encode_ext envelope family ──
    // `codec_zenoh_source_info` is the second realistic consumer of
    // dotted-path length-field + length-arith (after codec_zenoh_scout),
    // modelling `_z_source_info_encode/decode` (message.c:196-242). Its
    // `_encode_ext` envelope (message.c:243-254) and the bare timestamp's
    // `_z_timestamp_encode_ext` (message.c:95-100) are the only two
    // `_encode_ext` slots in upstream zenoh-pico — both compose the
    // length-bound embed (`5a2c8afa`) over an existing body codec.

    forge_codec_zenoh_source_info_cpp:
        Document Cpp "codec_zenoh_source_info" => "codec_zenoh_source_info.h",
    forge_codec_zenoh_source_info_ext_cpp:
        Document Cpp "codec_zenoh_source_info_ext" => "codec_zenoh_source_info_ext.h",
    forge_codec_zenoh_timestamp_ext_cpp:
        Document Cpp "codec_zenoh_timestamp_ext" => "codec_zenoh_timestamp_ext.h",

    // ── RFC §synth-5-B B3 TLV chain primitive (Cpp/Rust trunk) ────────
    // `codec_tlv_chain_basic` declares a TLV chain bounded at max-depth=8.
    // MCU-class — Cpp/Kotlin/Go/Python all
    // typed-reject with codegen/mcu-class-kind-on-non-mcu-language.
    // The trunk's "Cpp/Rust trunk" naming is consistent with the other
    // primitives: "trunk" = first emit pair to land. For item B3 the pair is
    // **Rust + C11** (not Rust + Cpp) because the kind is MCU-class —
    // Cpp would never be a valid emit target. Cpp gets a rejection test
    // instead. The Rust-only `forge_codec_tlv_chain_basic_rust` lives
    // under the assert_standalone_forge_rust shape; the C11 counterpart
    // is `forge_c11_codec_tlv_chain_basic`.

    // Plain entry codec (no MCU-only sub-features) — ships on all 6
    // backends. The cpp golden anchors the entry shape; the Rust
    // counterpart on the next test exercises the same fixture under
    // the stream-correct length-ref shape of the tlv-chain lift.
    forge_codec_tlv_entry_cpp: Document Cpp "codec_tlv_entry" => "codec_tlv_entry.h",
    forge_codec_tlv_entry_rust: Document Rust "codec_tlv_entry" => "codec_tlv_entry.rs",
    forge_codec_tlv_chain_basic_rust:
        Document Rust "codec_tlv_chain_basic" => "codec_tlv_chain_basic.rs",

    // ── RFC §synth-5-B — TLV chain entry body keyed by carrier bits ─
    // `codec_zenoh_ext_envelope` carries a `<sce:tlv-chain>` of
    // `codec_zenoh_ext_entry` entries; each entry's body shape is selected
    // at runtime by the `enc` bit-range of its 1-byte header (mirrors
    // zenoh-pico `_z_msg_ext_decode_iter` + `_z_msg_ext_unknown_body_decode`).
    // A freebie surface: no IR change. The `tlv_chain_body_alias` resolver
    // already accepts any imported codec; the chain decode helper invokes
    // the body codec's uniform `<codec>::decode(cursor)` /
    // `<codec>_decode(cursor, *out)` signature; a variant codec emits
    // exactly that surface, so a TLV chain of variant entries works
    // transparently. The parent's largest frame counts each entry at the
    // entry codec's own largest frame, its widest arm included
    // (`forge::codec_size`), which is what keeps a C11 buffer of
    // `<CODEC>_MAX_BYTES` from refusing a chain of the widest entries.

    forge_codec_zenoh_ext_unit_rust:
        Document Rust "codec_zenoh_ext_unit" => "codec_zenoh_ext_unit.rs",
    forge_codec_zenoh_ext_zint_rust:
        Document Rust "codec_zenoh_ext_zint" => "codec_zenoh_ext_zint.rs",
    forge_codec_zenoh_ext_zbuf_rust:
        Document Rust "codec_zenoh_ext_zbuf" => "codec_zenoh_ext_zbuf.rs",
    forge_codec_zenoh_ext_entry_rust:
        Document Rust "codec_zenoh_ext_entry" => "codec_zenoh_ext_entry.rs",

    // docs/adr/0225, D7, fourth amendment of 2026-12-20: two entry codecs, and
    // over each a chain that reads the body of a known identity by a codec and one
    // that reads none, every one stating its admission. The goldens are one set,
    // so each entry codec's golden prints the bodies of the chains over it, and
    // each chain admits by them, its admission holding its numbers or none;
    // `scripts/codec_frame_probe.sh` holds the image of the four chains' reads to
    // one walker for each entry codec.
    forge_codec_bodies_entry_one_rust:
        Document Rust "codec_bodies_entry_one" => "codec_bodies_entry_one.rs",
    forge_codec_bodies_entry_two_rust:
        Document Rust "codec_bodies_entry_two" => "codec_bodies_entry_two.rs",
    forge_codec_bodies_byte_rust: Document Rust "codec_bodies_byte" => "codec_bodies_byte.rs",
    forge_codec_bodies_word_rust: Document Rust "codec_bodies_word" => "codec_bodies_word.rs",
    forge_codec_bodies_one_reading_rust:
        Document Rust "codec_bodies_one_reading" => "codec_bodies_one_reading.rs",
    forge_codec_bodies_one_plain_rust:
        Document Rust "codec_bodies_one_plain" => "codec_bodies_one_plain.rs",
    forge_codec_bodies_two_reading_rust:
        Document Rust "codec_bodies_two_reading" => "codec_bodies_two_reading.rs",
    forge_codec_bodies_two_plain_rust:
        Document Rust "codec_bodies_two_plain" => "codec_bodies_two_plain.rs",

    // docs/adr/0225, D7, fifth amendment of 2026-12-20: the walks set, two entry
    // codecs of the shape a consumer's chains walk (a header of an identity, a mark
    // and an encoding whose 0b11 is reserved, and an arm by encoding), twelve
    // chains over the first and four over the second, which hands each entry one
    // input; most read no body and some read one, some keep entries in slots, one
    // notes a kind and one is held to a law. `scripts/codec_frame_probe.sh` reads
    // them for the walks and judgements a consumer's image holds.
    forge_codec_walks_count_rust: Document Rust "codec_walks_count" => "codec_walks_count.rs",
    forge_codec_walks_entry_rust: Document Rust "codec_walks_entry" => "codec_walks_entry.rs",
    forge_codec_walks_handed_entry_rust:
        Document Rust "codec_walks_handed_entry" => "codec_walks_handed_entry.rs",
    forge_codec_walks_one_a_rust: Document Rust "codec_walks_one_a" => "codec_walks_one_a.rs",
    forge_codec_walks_one_b_rust: Document Rust "codec_walks_one_b" => "codec_walks_one_b.rs",
    forge_codec_walks_one_c_rust: Document Rust "codec_walks_one_c" => "codec_walks_one_c.rs",
    forge_codec_walks_one_d_rust: Document Rust "codec_walks_one_d" => "codec_walks_one_d.rs",
    forge_codec_walks_one_e_rust: Document Rust "codec_walks_one_e" => "codec_walks_one_e.rs",
    forge_codec_walks_one_f_rust: Document Rust "codec_walks_one_f" => "codec_walks_one_f.rs",
    forge_codec_walks_one_g_rust: Document Rust "codec_walks_one_g" => "codec_walks_one_g.rs",
    forge_codec_walks_one_h_rust: Document Rust "codec_walks_one_h" => "codec_walks_one_h.rs",
    forge_codec_walks_one_i_rust: Document Rust "codec_walks_one_i" => "codec_walks_one_i.rs",
    forge_codec_walks_one_j_rust: Document Rust "codec_walks_one_j" => "codec_walks_one_j.rs",
    forge_codec_walks_one_k_rust: Document Rust "codec_walks_one_k" => "codec_walks_one_k.rs",
    forge_codec_walks_one_l_rust: Document Rust "codec_walks_one_l" => "codec_walks_one_l.rs",
    forge_codec_walks_origin_rust: Document Rust "codec_walks_origin" => "codec_walks_origin.rs",
    forge_codec_walks_run_rust: Document Rust "codec_walks_run" => "codec_walks_run.rs",
    forge_codec_walks_run_handed_rust:
        Document Rust "codec_walks_run_handed" => "codec_walks_run_handed.rs",
    forge_codec_walks_slice_rust: Document Rust "codec_walks_slice" => "codec_walks_slice.rs",
    forge_codec_walks_stamp_rust: Document Rust "codec_walks_stamp" => "codec_walks_stamp.rs",
    forge_codec_walks_stamp_inner_rust:
        Document Rust "codec_walks_stamp_inner" => "codec_walks_stamp_inner.rs",
    forge_codec_walks_two_a_rust: Document Rust "codec_walks_two_a" => "codec_walks_two_a.rs",
    forge_codec_walks_two_b_rust: Document Rust "codec_walks_two_b" => "codec_walks_two_b.rs",
    forge_codec_walks_two_c_rust: Document Rust "codec_walks_two_c" => "codec_walks_two_c.rs",
    forge_codec_walks_two_d_rust: Document Rust "codec_walks_two_d" => "codec_walks_two_d.rs",
    forge_codec_walks_unit_rust: Document Rust "codec_walks_unit" => "codec_walks_unit.rs",

    // ADR 0100 §1.1 and §1.2: a variant whose tag leaves flags out, and an
    // import's dispatch at an arm and at the default arm.
    forge_codec_variant_tag_except_rust:
        Document Rust "codec_variant_tag_except" => "codec_variant_tag_except.rs",

    // ADR 0100 §1.1 and §1.2: a variant whose tag leaves flags out, and an
    // import's dispatch at an arm and at the default arm.
    forge_codec_variant_tag_except_plain_rust:
        Document Rust "codec_variant_tag_except_plain" => "codec_variant_tag_except_plain.rs",

    // ADR 0100 §1.1 and §1.2: a variant whose tag leaves flags out, and an
    // import's dispatch at an arm and at the default arm.
    forge_codec_variant_tag_except_chain_rust:
        Document Rust "codec_variant_tag_except_chain" => "codec_variant_tag_except_chain.rs",

    // ADR 0100 §1.1 and §1.2: a variant whose tag leaves flags out, and an
    // import's dispatch at an arm and at the default arm.
    forge_codec_variant_dispatch_at_arm_rust:
        Document Rust "codec_variant_dispatch_at_arm" => "codec_variant_dispatch_at_arm.rs",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, whose items their
    // goldens name.
    forge_codec_variant_tag_except_unit_rust:
        Document Rust "codec_variant_tag_except_unit" => "codec_variant_tag_except_unit.rs",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, whose items their
    // goldens name.
    forge_codec_variant_tag_except_qos_rust:
        Document Rust "codec_variant_tag_except_qos" => "codec_variant_tag_except_qos.rs",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, whose items their
    // goldens name.
    forge_codec_variant_tag_except_node_id_rust:
        Document Rust "codec_variant_tag_except_node_id" => "codec_variant_tag_except_node_id.rs",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, whose items their
    // goldens name.
    forge_codec_variant_tag_except_timestamp_rust:
        Document Rust "codec_variant_tag_except_timestamp" => "codec_variant_tag_except_timestamp.rs",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, whose items their
    // goldens name.
    forge_codec_variant_tag_except_by_enc_rust:
        Document Rust "codec_variant_tag_except_by_enc" => "codec_variant_tag_except_by_enc.rs",

    // ADR 0100 §3: a fixed flag and a fixed VLE field, which no form of the
    // value holds a member of.
    forge_codec_fixed_rust: Document Rust "codec_fixed" => "codec_fixed.rs",

    // ADR 0100 §3: a fixed flag and a fixed field of sixteen bits, in a layout
    // whose fields lie at their declared bytes.
    forge_codec_fixed_other_rust: Document Rust "codec_fixed_other" => "codec_fixed_other.rs",

    // ADR 0100 §3: the peek-byte parent whose arms' bodies fix the flag it reads.
    forge_codec_fixed_parent_rust: Document Rust "codec_fixed_parent" => "codec_fixed_parent.rs",

    // ADR 0100 §3: a codec whose every element is fixed, one a field of an enum.
    forge_codec_fixed_sync_rust: Document Rust "codec_fixed_sync" => "codec_fixed_sync.rs",

    // ADR 0100 §3: a fixed field ahead of a variant, read before the tag.
    forge_codec_fixed_tagged_rust: Document Rust "codec_fixed_tagged" => "codec_fixed_tagged.rs",

    // ADR 0100 §2: a variant that refuses the tags its rules cover, on a
    // peek-byte flag and on the tag a caller hands: the refusals tested after the
    // arms and before the default arm, the rules by ordinal, and the default arm's
    // tag space without the tags a rule covers. The catalog's
    // codec_variant_refuse, whose second rule is in force under a build feature,
    // has no golden: the goldens are one crate, which declares no feature
    // (scripts/check_clippy_codec.sh), and forge-conformance compiles it in both
    // builds.
    forge_codec_variant_refuse_peeked_rust:
        Document Rust "codec_variant_refuse_peeked" => "codec_variant_refuse_peeked.rs",
    forge_codec_variant_refuse_by_enc_rust:
        Document Rust "codec_variant_refuse_by_enc" => "codec_variant_refuse_by_enc.rs",

    // The bodies codec_variant_refuse_peeked's arms hold, which its golden names
    // beside it in one crate.
    forge_codec_variant_refuse_short_rust:
        Document Rust "codec_variant_refuse_short" => "codec_variant_refuse_short.rs",
    forge_codec_variant_refuse_long_rust:
        Document Rust "codec_variant_refuse_long" => "codec_variant_refuse_long.rs",

    // ADR 0100 §5: a list ended by lookahead, followed by a fixed byte its element
    // names no arm for, and its element, whose decode answers such a byte with
    // TagUnmatched.
    forge_codec_repeat_until_unmatched_rust:
        Document Rust "codec_repeat_until_unmatched" => "codec_repeat_until_unmatched.rs",
    forge_codec_repeat_until_unmatched_message_rust:
        Document Rust "codec_repeat_until_unmatched_message" => "codec_repeat_until_unmatched_message.rs",

    // The bodies the element's arms hold, which its golden names beside it in one
    // crate.
    forge_codec_repeat_until_unmatched_push_rust:
        Document Rust "codec_repeat_until_unmatched_push" => "codec_repeat_until_unmatched_push.rs",
    forge_codec_repeat_until_unmatched_declare_rust:
        Document Rust "codec_repeat_until_unmatched_declare" => "codec_repeat_until_unmatched_declare.rs",

    // ADR 0100 §3 on C++: the fixed elements are no element of the value, the
    // decode holds a frame to each where it reads it, and the encode writes each
    // from the document.
    forge_codec_fixed_cpp: Document Cpp "codec_fixed" => "codec_fixed.h",
    forge_codec_fixed_other_cpp: Document Cpp "codec_fixed_other" => "codec_fixed_other.h",
    forge_codec_fixed_parent_cpp: Document Cpp "codec_fixed_parent" => "codec_fixed_parent.h",
    forge_codec_fixed_sync_cpp: Document Cpp "codec_fixed_sync" => "codec_fixed_sync.h",
    forge_codec_fixed_tagged_cpp: Document Cpp "codec_fixed_tagged" => "codec_fixed_tagged.h",

    // ADR 0100 §1.1 and §1.2 on Python: a variant whose tag leaves flags out, an
    // import's dispatch at an arm and at the default arm, and the bodies they hold.

    forge_codec_variant_tag_except_python:
        Document Python "codec_variant_tag_except" => "codec_variant_tag_except.py",
    forge_codec_variant_tag_except_plain_python:
        Document Python "codec_variant_tag_except_plain" => "codec_variant_tag_except_plain.py",
    forge_codec_variant_tag_except_chain_python:
        Document Python "codec_variant_tag_except_chain" => "codec_variant_tag_except_chain.py",
    forge_codec_variant_dispatch_at_arm_python:
        Document Python "codec_variant_dispatch_at_arm" => "codec_variant_dispatch_at_arm.py",
    forge_codec_variant_tag_except_unit_python:
        Document Python "codec_variant_tag_except_unit" => "codec_variant_tag_except_unit.py",
    forge_codec_variant_tag_except_qos_python:
        Document Python "codec_variant_tag_except_qos" => "codec_variant_tag_except_qos.py",
    forge_codec_variant_tag_except_node_id_python:
        Document Python "codec_variant_tag_except_node_id" => "codec_variant_tag_except_node_id.py",
    forge_codec_variant_tag_except_timestamp_python:
        Document Python "codec_variant_tag_except_timestamp" => "codec_variant_tag_except_timestamp.py",
    forge_codec_variant_tag_except_by_enc_python:
        Document Python "codec_variant_tag_except_by_enc" => "codec_variant_tag_except_by_enc.py",

    // ADR 0100 §1.1 and §1.2 on Kotlin: a variant whose tag leaves flags out,
    // and an import's dispatch at an arm and at the default arm.
    forge_kotlin_codec_variant_tag_except:
        Document Kotlin "codec_variant_tag_except" => "CodecVariantTagExcept.kt",

    // ADR 0100 §1.1 and §1.2 on Kotlin: a variant whose tag leaves flags out,
    // and an import's dispatch at an arm and at the default arm.
    forge_kotlin_codec_variant_tag_except_plain:
        Document Kotlin "codec_variant_tag_except_plain" => "CodecVariantTagExceptPlain.kt",

    // ADR 0100 §1.1 and §1.2 on Kotlin: a variant whose tag leaves flags out,
    // and an import's dispatch at an arm and at the default arm.
    forge_kotlin_codec_variant_tag_except_chain:
        Document Kotlin "codec_variant_tag_except_chain" => "CodecVariantTagExceptChain.kt",

    // ADR 0100 §1.1 and §1.2 on Kotlin: a variant whose tag leaves flags out,
    // and an import's dispatch at an arm and at the default arm.
    forge_kotlin_codec_variant_dispatch_at_arm:
        Document Kotlin "codec_variant_dispatch_at_arm" => "CodecVariantDispatchAtArm.kt",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, on Kotlin.
    forge_kotlin_codec_variant_tag_except_unit:
        Document Kotlin "codec_variant_tag_except_unit" => "CodecVariantTagExceptUnit.kt",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, on Kotlin.
    forge_kotlin_codec_variant_tag_except_qos:
        Document Kotlin "codec_variant_tag_except_qos" => "CodecVariantTagExceptQos.kt",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, on Kotlin.
    forge_kotlin_codec_variant_tag_except_node_id:
        Document Kotlin "codec_variant_tag_except_node_id" => "CodecVariantTagExceptNodeId.kt",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, on Kotlin.
    forge_kotlin_codec_variant_tag_except_timestamp:
        Document Kotlin "codec_variant_tag_except_timestamp" => "CodecVariantTagExceptTimestamp.kt",

    // The bodies the ADR 0100 §1.1 and §1.2 fixtures hold, on Kotlin.
    forge_kotlin_codec_variant_tag_except_by_enc:
        Document Kotlin "codec_variant_tag_except_by_enc" => "CodecVariantTagExceptByEnc.kt",
    forge_codec_zenoh_ext_envelope_rust:
        Document Rust "codec_zenoh_ext_envelope" => "codec_zenoh_ext_envelope.rs",

    // RFC §synth-5-B: cpp/kotlin/go/python emit TLV chain via
    // the host-language list shape (std::vector / MutableList / []T /
    // List). The previous gate-rejection test on `codec_zenoh_ext_envelope`
    // was retired alongside the analog on `codec_tlv_chain_basic` —
    // positive byte-golden tests cover all 6 backends below.

    forge_codec_tlv_chain_basic_cpp:
        Document Cpp "codec_tlv_chain_basic" => "codec_tlv_chain_basic.h",
    forge_codec_tlv_chain_basic_kotlin:
        Document Kotlin "codec_tlv_chain_basic" => "CodecTlvChainBasic.kt",
    forge_codec_tlv_chain_basic_go:
        Document Go "codec_tlv_chain_basic" => "codec_tlv_chain_basic.go",
    forge_codec_tlv_chain_basic_python:
        Document Python "codec_tlv_chain_basic" => "codec_tlv_chain_basic.py",

    // ── RFC §synth-5-B — tlv-chain-with-present-if
    // `codec_tlv_chain_present_if_basic` is the minimal demo for the
    // `<sce:tlv-chain sce:present-if="P">` lift (mirrors codec_repeat_
    // present_if_basic). Single-bit local carrier gates the
    // chain; entries decode via the existing codec_tlv_entry. Locks the
    // gated-list host wrap shape across all 6 backends (Option<Vec<T>> /
    // std::optional<vector> / MutableList<T>? / optional.Of[[]T] (Go)
    // / Optional[List[T]] / C11 carrier-bit-as-truth +
    // `_len = 0`).

    forge_codec_tlv_chain_present_if_basic_cpp:
        Document Cpp "codec_tlv_chain_present_if_basic" => "codec_tlv_chain_present_if_basic.h",
    forge_codec_tlv_chain_present_if_basic_kotlin:
        Document Kotlin "codec_tlv_chain_present_if_basic" => "CodecTlvChainPresentIfBasic.kt",
    forge_codec_tlv_chain_present_if_basic_rust:
        Document Rust "codec_tlv_chain_present_if_basic" => "codec_tlv_chain_present_if_basic.rs",
    forge_codec_tlv_chain_present_if_basic_go:
        Document Go "codec_tlv_chain_present_if_basic" => "codec_tlv_chain_present_if_basic.go",
    forge_codec_tlv_chain_present_if_basic_python:
        Document Python "codec_tlv_chain_present_if_basic" => "codec_tlv_chain_present_if_basic.py",
    forge_c11_codec_tlv_chain_present_if_basic:
        Document C11 "codec_tlv_chain_present_if_basic" => "codec_tlv_chain_present_if_basic.c.h",

    // ── RFC §synth-5-B — chain-membership predicate: `<chain>.has(<value>)`
    // A field laid out one way when an entry of a given kind is in an earlier
    // chain and another way when it is not. `codec_chain_has_envelope` gates on
    // a chain that is itself gated, with a multi-bit-flag identifier, in `!` and
    // positive form, over a VLE field, a length-ref bytes field, a count and a
    // repeat; `codec_chain_has_tagged` gates on an always-present chain with a
    // plain-field identifier, joined with a flag clause by `||`. The element
    // codecs carry their own goldens. Locks the boolean-local lowering and the
    // encoder's presence check across all 6 backends.

    forge_codec_chain_has_slice_cpp:
        Document Cpp "codec_chain_has_slice" => "codec_chain_has_slice.h",
    forge_codec_chain_has_slice_kotlin:
        Document Kotlin "codec_chain_has_slice" => "CodecChainHasSlice.kt",
    forge_codec_chain_has_slice_rust:
        Document Rust "codec_chain_has_slice" => "codec_chain_has_slice.rs",
    forge_codec_chain_has_slice_go:
        Document Go "codec_chain_has_slice" => "codec_chain_has_slice.go",
    forge_codec_chain_has_slice_python:
        Document Python "codec_chain_has_slice" => "codec_chain_has_slice.py",
    forge_c11_codec_chain_has_slice:
        Document C11 "codec_chain_has_slice" => "codec_chain_has_slice.c.h",
    forge_codec_chain_has_envelope_cpp:
        Document Cpp "codec_chain_has_envelope" => "codec_chain_has_envelope.h",
    forge_codec_chain_has_envelope_kotlin:
        Document Kotlin "codec_chain_has_envelope" => "CodecChainHasEnvelope.kt",
    forge_codec_chain_has_envelope_rust:
        Document Rust "codec_chain_has_envelope" => "codec_chain_has_envelope.rs",
    forge_codec_chain_has_envelope_go:
        Document Go "codec_chain_has_envelope" => "codec_chain_has_envelope.go",
    forge_codec_chain_has_envelope_python:
        Document Python "codec_chain_has_envelope" => "codec_chain_has_envelope.py",
    forge_c11_codec_chain_has_envelope:
        Document C11 "codec_chain_has_envelope" => "codec_chain_has_envelope.c.h",
    forge_codec_chain_has_marker_slice_cpp:
        Document Cpp "codec_chain_has_marker_slice" => "codec_chain_has_marker_slice.h",
    forge_codec_chain_has_marker_slice_kotlin:
        Document Kotlin "codec_chain_has_marker_slice" => "CodecChainHasMarkerSlice.kt",
    forge_codec_chain_has_marker_slice_rust:
        Document Rust "codec_chain_has_marker_slice" => "codec_chain_has_marker_slice.rs",
    forge_codec_chain_has_marker_slice_go:
        Document Go "codec_chain_has_marker_slice" => "codec_chain_has_marker_slice.go",
    forge_codec_chain_has_marker_slice_python:
        Document Python "codec_chain_has_marker_slice" => "codec_chain_has_marker_slice.py",
    forge_c11_codec_chain_has_marker_slice:
        Document C11 "codec_chain_has_marker_slice" => "codec_chain_has_marker_slice.c.h",

    // `codec_chain_has_marker` is the envelope's shape with an identifier that
    // leaves the entry's continuation flag out (`entry-id-except`): the masked
    // read is a different spelling on each backend, so each has its own golden.
    // Its slice element is its own codec, `codec_chain_has_marker_slice`, because
    // the fixture is also run on Python.

    forge_codec_chain_has_marker_cpp:
        Document Cpp "codec_chain_has_marker" => "codec_chain_has_marker.h",
    forge_codec_chain_has_marker_kotlin:
        Document Kotlin "codec_chain_has_marker" => "CodecChainHasMarker.kt",
    forge_codec_chain_has_marker_rust:
        Document Rust "codec_chain_has_marker" => "codec_chain_has_marker.rs",
    forge_codec_chain_has_marker_go:
        Document Go "codec_chain_has_marker" => "codec_chain_has_marker.go",
    forge_codec_chain_has_marker_python:
        Document Python "codec_chain_has_marker" => "codec_chain_has_marker.py",
    forge_c11_codec_chain_has_marker:
        Document C11 "codec_chain_has_marker" => "codec_chain_has_marker.c.h",
    forge_codec_chain_has_tagged_entry_cpp:
        Document Cpp "codec_chain_has_tagged_entry" => "codec_chain_has_tagged_entry.h",
    forge_codec_chain_has_tagged_entry_kotlin:
        Document Kotlin "codec_chain_has_tagged_entry" => "CodecChainHasTaggedEntry.kt",
    forge_codec_chain_has_tagged_entry_rust:
        Document Rust "codec_chain_has_tagged_entry" => "codec_chain_has_tagged_entry.rs",
    forge_codec_chain_has_tagged_entry_go:
        Document Go "codec_chain_has_tagged_entry" => "codec_chain_has_tagged_entry.go",
    forge_codec_chain_has_tagged_entry_python:
        Document Python "codec_chain_has_tagged_entry" => "codec_chain_has_tagged_entry.py",
    forge_c11_codec_chain_has_tagged_entry:
        Document C11 "codec_chain_has_tagged_entry" => "codec_chain_has_tagged_entry.c.h",
    forge_codec_chain_has_tagged_cpp:
        Document Cpp "codec_chain_has_tagged" => "codec_chain_has_tagged.h",
    forge_codec_chain_has_tagged_kotlin:
        Document Kotlin "codec_chain_has_tagged" => "CodecChainHasTagged.kt",
    forge_codec_chain_has_tagged_rust:
        Document Rust "codec_chain_has_tagged" => "codec_chain_has_tagged.rs",
    forge_codec_chain_has_tagged_go:
        Document Go "codec_chain_has_tagged" => "codec_chain_has_tagged.go",
    forge_codec_chain_has_tagged_python:
        Document Python "codec_chain_has_tagged" => "codec_chain_has_tagged.py",
    forge_c11_codec_chain_has_tagged:
        Document C11 "codec_chain_has_tagged" => "codec_chain_has_tagged.c.h",
    forge_codec_origin_leaf_rust: Origin Rust "codec_origin_leaf" => "codec_origin_leaf.rs",
    forge_codec_origin_scalar_rust: Origin Rust "codec_origin_scalar" => "codec_origin_scalar.rs",
    forge_codec_origin_envelope_rust:
        Origin Rust "codec_origin_envelope" => "codec_origin_envelope.rs",
    forge_codec_origin_choice_rust: Origin Rust "codec_origin_choice" => "codec_origin_choice.rs",
    forge_codec_repeat_basic_views_rust:
        Views Rust "codec_repeat_basic" => "views/codec_repeat_basic.rs",
    forge_codec_until_eof_basic_views_rust:
        Views Rust "codec_until_eof_basic" => "views/codec_until_eof_basic.rs",
    forge_codec_repeat_present_if_basic_views_rust:
        Views Rust "codec_repeat_present_if_basic" => "views/codec_repeat_present_if_basic.rs",
    forge_codec_repeat_flag_carrier_views_rust:
        Views Rust "codec_repeat_flag_carrier" => "views/codec_repeat_flag_carrier.rs",
    forge_codec_tlv_chain_basic_views_rust:
        Views Rust "codec_tlv_chain_basic" => "views/codec_tlv_chain_basic.rs",
    forge_codec_tlv_chain_present_if_basic_views_rust:
        Views Rust "codec_tlv_chain_present_if_basic" => "views/codec_tlv_chain_present_if_basic.rs",
    forge_codec_chain_prev_carrier_views_rust:
        Views Rust "codec_chain_prev_carrier" => "views/codec_chain_prev_carrier.rs",
    forge_codec_chain_prev_gated_views_rust:
        Views Rust "codec_chain_prev_gated" => "views/codec_chain_prev_gated.rs",
    forge_codec_chain_has_tagged_views_rust:
        Views Rust "codec_chain_has_tagged" => "views/codec_chain_has_tagged.rs",

    // What the codecs above list, embed or dispatch to: the family a parent's view
    // names the views of.
    forge_codec_repeat_elem_views_rust:
        Views Rust "codec_repeat_elem" => "views/codec_repeat_elem.rs",
    forge_codec_tlv_entry_views_rust: Views Rust "codec_tlv_entry" => "views/codec_tlv_entry.rs",
    forge_codec_chain_prev_entry_views_rust:
        Views Rust "codec_chain_prev_entry" => "views/codec_chain_prev_entry.rs",
    forge_codec_chain_flag_entry_views_rust:
        Views Rust "codec_chain_flag_entry" => "views/codec_chain_flag_entry.rs",
    forge_codec_chain_has_tagged_entry_views_rust:
        Views Rust "codec_chain_has_tagged_entry" => "views/codec_chain_has_tagged_entry.rs",
    forge_codec_zenoh_locator_views_rust:
        Views Rust "codec_zenoh_locator" => "views/codec_zenoh_locator.rs",
    forge_codec_nested_body_views_rust:
        Views Rust "codec_nested_body" => "views/codec_nested_body.rs",
    forge_codec_variant_session_open_views_rust:
        Views Rust "codec_variant_session_open" => "views/codec_variant_session_open.rs",
    forge_codec_variant_session_close_views_rust:
        Views Rust "codec_variant_session_close" => "views/codec_variant_session_close.rs",
    forge_codec_peek_arm_a_views_rust: Views Rust "codec_peek_arm_a" => "views/codec_peek_arm_a.rs",
    forge_codec_peek_arm_b_views_rust: Views Rust "codec_peek_arm_b" => "views/codec_peek_arm_b.rs",
    forge_codec_nested_parent_views_rust:
        Views Rust "codec_nested_parent" => "views/codec_nested_parent.rs",
    forge_codec_variant_dispatch_views_rust:
        Views Rust "codec_variant_dispatch" => "views/codec_variant_dispatch.rs",
    forge_codec_variant_peek_basic_views_rust:
        Views Rust "codec_variant_peek_basic" => "views/codec_variant_peek_basic.rs",
    forge_codec_simple_frame_views_rust:
        Views Rust "codec_simple_frame" => "views/codec_simple_frame.rs",
    forge_codec_origin_leaf_cpp: Document Cpp "codec_origin_leaf" => "codec_origin_leaf.h",
    forge_codec_origin_scalar_cpp: Document Cpp "codec_origin_scalar" => "codec_origin_scalar.h",
    forge_codec_origin_envelope_cpp:
        Document Cpp "codec_origin_envelope" => "codec_origin_envelope.h",
    forge_codec_origin_choice_cpp: Document Cpp "codec_origin_choice" => "codec_origin_choice.h",
    forge_codec_origin_leaf_kotlin: Document Kotlin "codec_origin_leaf" => "CodecOriginLeaf.kt",
    forge_codec_origin_scalar_kotlin:
        Document Kotlin "codec_origin_scalar" => "CodecOriginScalar.kt",
    forge_codec_origin_envelope_kotlin:
        Document Kotlin "codec_origin_envelope" => "CodecOriginEnvelope.kt",
    forge_codec_origin_choice_kotlin:
        Document Kotlin "codec_origin_choice" => "CodecOriginChoice.kt",
    forge_codec_origin_leaf_go: Document Go "codec_origin_leaf" => "codec_origin_leaf.go",
    forge_codec_origin_scalar_go: Document Go "codec_origin_scalar" => "codec_origin_scalar.go",
    forge_codec_origin_envelope_go:
        Document Go "codec_origin_envelope" => "codec_origin_envelope.go",
    forge_codec_origin_choice_go: Document Go "codec_origin_choice" => "codec_origin_choice.go",
    forge_codec_origin_leaf_python: Document Python "codec_origin_leaf" => "codec_origin_leaf.py",
    forge_codec_origin_scalar_python:
        Document Python "codec_origin_scalar" => "codec_origin_scalar.py",
    forge_codec_origin_envelope_python:
        Document Python "codec_origin_envelope" => "codec_origin_envelope.py",
    forge_codec_origin_choice_python:
        Document Python "codec_origin_choice" => "codec_origin_choice.py",
    forge_c11_codec_origin_leaf: Document C11 "codec_origin_leaf" => "codec_origin_leaf.c.h",
    forge_c11_codec_origin_scalar: Document C11 "codec_origin_scalar" => "codec_origin_scalar.c.h",
    forge_c11_codec_origin_envelope:
        Document C11 "codec_origin_envelope" => "codec_origin_envelope.c.h",
    forge_c11_codec_origin_choice: Document C11 "codec_origin_choice" => "codec_origin_choice.c.h",
    forge_codec_chain_flag_entry_cpp:
        Document Cpp "codec_chain_flag_entry" => "codec_chain_flag_entry.h",
    forge_codec_chain_flag_entry_kotlin:
        Document Kotlin "codec_chain_flag_entry" => "CodecChainFlagEntry.kt",
    forge_codec_chain_flag_entry_rust:
        Document Rust "codec_chain_flag_entry" => "codec_chain_flag_entry.rs",
    forge_codec_chain_flag_entry_go:
        Document Go "codec_chain_flag_entry" => "codec_chain_flag_entry.go",
    forge_codec_chain_flag_entry_python:
        Document Python "codec_chain_flag_entry" => "codec_chain_flag_entry.py",
    forge_c11_codec_chain_flag_entry:
        Document C11 "codec_chain_flag_entry" => "codec_chain_flag_entry.c.h",
    forge_codec_chain_flag_carrier_cpp:
        Document Cpp "codec_chain_flag_carrier" => "codec_chain_flag_carrier.h",
    forge_codec_chain_flag_carrier_kotlin:
        Document Kotlin "codec_chain_flag_carrier" => "CodecChainFlagCarrier.kt",
    forge_codec_chain_flag_carrier_rust:
        Document Rust "codec_chain_flag_carrier" => "codec_chain_flag_carrier.rs",
    forge_codec_chain_flag_carrier_go:
        Document Go "codec_chain_flag_carrier" => "codec_chain_flag_carrier.go",
    forge_codec_chain_flag_carrier_python:
        Document Python "codec_chain_flag_carrier" => "codec_chain_flag_carrier.py",
    forge_c11_codec_chain_flag_carrier:
        Document C11 "codec_chain_flag_carrier" => "codec_chain_flag_carrier.c.h",
    forge_codec_chain_flag_forward_cpp:
        Document Cpp "codec_chain_flag_forward" => "codec_chain_flag_forward.h",
    forge_codec_chain_flag_forward_kotlin:
        Document Kotlin "codec_chain_flag_forward" => "CodecChainFlagForward.kt",
    forge_codec_chain_flag_forward_rust:
        Document Rust "codec_chain_flag_forward" => "codec_chain_flag_forward.rs",
    forge_codec_chain_flag_forward_go:
        Document Go "codec_chain_flag_forward" => "codec_chain_flag_forward.go",
    forge_codec_chain_flag_forward_python:
        Document Python "codec_chain_flag_forward" => "codec_chain_flag_forward.py",
    forge_c11_codec_chain_flag_forward:
        Document C11 "codec_chain_flag_forward" => "codec_chain_flag_forward.c.h",
    forge_codec_repeat_flag_carrier_cpp:
        Document Cpp "codec_repeat_flag_carrier" => "codec_repeat_flag_carrier.h",
    forge_codec_repeat_flag_carrier_kotlin:
        Document Kotlin "codec_repeat_flag_carrier" => "CodecRepeatFlagCarrier.kt",
    forge_codec_repeat_flag_carrier_rust:
        Document Rust "codec_repeat_flag_carrier" => "codec_repeat_flag_carrier.rs",
    forge_codec_repeat_flag_carrier_go:
        Document Go "codec_repeat_flag_carrier" => "codec_repeat_flag_carrier.go",
    forge_codec_repeat_flag_carrier_python:
        Document Python "codec_repeat_flag_carrier" => "codec_repeat_flag_carrier.py",
    forge_c11_codec_repeat_flag_carrier:
        Document C11 "codec_repeat_flag_carrier" => "codec_repeat_flag_carrier.c.h",
    forge_codec_repeat_flag_gated_cpp:
        Document Cpp "codec_repeat_flag_gated" => "codec_repeat_flag_gated.h",
    forge_codec_repeat_flag_gated_kotlin:
        Document Kotlin "codec_repeat_flag_gated" => "CodecRepeatFlagGated.kt",
    forge_codec_repeat_flag_gated_rust:
        Document Rust "codec_repeat_flag_gated" => "codec_repeat_flag_gated.rs",
    forge_codec_repeat_flag_gated_go:
        Document Go "codec_repeat_flag_gated" => "codec_repeat_flag_gated.go",
    forge_codec_repeat_flag_gated_python:
        Document Python "codec_repeat_flag_gated" => "codec_repeat_flag_gated.py",
    forge_c11_codec_repeat_flag_gated:
        Document C11 "codec_repeat_flag_gated" => "codec_repeat_flag_gated.c.h",
    forge_codec_chain_prev_entry_cpp:
        Document Cpp "codec_chain_prev_entry" => "codec_chain_prev_entry.h",
    forge_codec_chain_prev_entry_kotlin:
        Document Kotlin "codec_chain_prev_entry" => "CodecChainPrevEntry.kt",
    forge_codec_chain_prev_entry_rust:
        Document Rust "codec_chain_prev_entry" => "codec_chain_prev_entry.rs",
    forge_codec_chain_prev_entry_go:
        Document Go "codec_chain_prev_entry" => "codec_chain_prev_entry.go",
    forge_codec_chain_prev_entry_python:
        Document Python "codec_chain_prev_entry" => "codec_chain_prev_entry.py",
    forge_c11_codec_chain_prev_entry:
        Document C11 "codec_chain_prev_entry" => "codec_chain_prev_entry.c.h",
    forge_codec_chain_prev_carrier_cpp:
        Document Cpp "codec_chain_prev_carrier" => "codec_chain_prev_carrier.h",
    forge_codec_chain_prev_carrier_kotlin:
        Document Kotlin "codec_chain_prev_carrier" => "CodecChainPrevCarrier.kt",
    forge_codec_chain_prev_carrier_rust:
        Document Rust "codec_chain_prev_carrier" => "codec_chain_prev_carrier.rs",
    forge_codec_chain_prev_carrier_go:
        Document Go "codec_chain_prev_carrier" => "codec_chain_prev_carrier.go",
    forge_codec_chain_prev_carrier_python:
        Document Python "codec_chain_prev_carrier" => "codec_chain_prev_carrier.py",
    forge_c11_codec_chain_prev_carrier:
        Document C11 "codec_chain_prev_carrier" => "codec_chain_prev_carrier.c.h",
    forge_codec_chain_prev_gated_cpp:
        Document Cpp "codec_chain_prev_gated" => "codec_chain_prev_gated.h",
    forge_codec_chain_prev_gated_kotlin:
        Document Kotlin "codec_chain_prev_gated" => "CodecChainPrevGated.kt",
    forge_codec_chain_prev_gated_rust:
        Document Rust "codec_chain_prev_gated" => "codec_chain_prev_gated.rs",
    forge_codec_chain_prev_gated_go:
        Document Go "codec_chain_prev_gated" => "codec_chain_prev_gated.go",
    forge_codec_chain_prev_gated_python:
        Document Python "codec_chain_prev_gated" => "codec_chain_prev_gated.py",
    forge_c11_codec_chain_prev_gated:
        Document C11 "codec_chain_prev_gated" => "codec_chain_prev_gated.c.h",
    forge_codec_chain_prev_tail_cpp:
        Document Cpp "codec_chain_prev_tail" => "codec_chain_prev_tail.h",
    forge_codec_chain_prev_tail_kotlin:
        Document Kotlin "codec_chain_prev_tail" => "CodecChainPrevTail.kt",
    forge_codec_chain_prev_tail_rust:
        Document Rust "codec_chain_prev_tail" => "codec_chain_prev_tail.rs",
    forge_codec_chain_prev_tail_go:
        Document Go "codec_chain_prev_tail" => "codec_chain_prev_tail.go",
    forge_codec_chain_prev_tail_python:
        Document Python "codec_chain_prev_tail" => "codec_chain_prev_tail.py",
    forge_c11_codec_chain_prev_tail:
        Document C11 "codec_chain_prev_tail" => "codec_chain_prev_tail.c.h",
    forge_codec_chain_prev_tail_gated_cpp:
        Document Cpp "codec_chain_prev_tail_gated" => "codec_chain_prev_tail_gated.h",
    forge_codec_chain_prev_tail_gated_kotlin:
        Document Kotlin "codec_chain_prev_tail_gated" => "CodecChainPrevTailGated.kt",
    forge_codec_chain_prev_tail_gated_rust:
        Document Rust "codec_chain_prev_tail_gated" => "codec_chain_prev_tail_gated.rs",
    forge_codec_chain_prev_tail_gated_go:
        Document Go "codec_chain_prev_tail_gated" => "codec_chain_prev_tail_gated.go",
    forge_codec_chain_prev_tail_gated_python:
        Document Python "codec_chain_prev_tail_gated" => "codec_chain_prev_tail_gated.py",
    forge_c11_codec_chain_prev_tail_gated:
        Document C11 "codec_chain_prev_tail_gated" => "codec_chain_prev_tail_gated.c.h",
    forge_codec_zenoh_value_slice_cpp:
        Document Cpp "codec_zenoh_value_slice" => "codec_zenoh_value_slice.h",
    forge_codec_zenoh_value_slice_kotlin:
        Document Kotlin "codec_zenoh_value_slice" => "CodecZenohValueSlice.kt",
    forge_codec_zenoh_value_slice_rust:
        Document Rust "codec_zenoh_value_slice" => "codec_zenoh_value_slice.rs",
    forge_codec_zenoh_value_slice_go:
        Document Go "codec_zenoh_value_slice" => "codec_zenoh_value_slice.go",
    forge_codec_zenoh_value_slice_python:
        Document Python "codec_zenoh_value_slice" => "codec_zenoh_value_slice.py",
    forge_c11_codec_zenoh_value_slice:
        Document C11 "codec_zenoh_value_slice" => "codec_zenoh_value_slice.c.h",
    forge_codec_zenoh_value_zbuf_cpp:
        Document Cpp "codec_zenoh_value_zbuf" => "codec_zenoh_value_zbuf.h",
    forge_codec_zenoh_value_zbuf_kotlin:
        Document Kotlin "codec_zenoh_value_zbuf" => "CodecZenohValueZbuf.kt",
    forge_codec_zenoh_value_zbuf_rust:
        Document Rust "codec_zenoh_value_zbuf" => "codec_zenoh_value_zbuf.rs",
    forge_codec_zenoh_value_zbuf_go:
        Document Go "codec_zenoh_value_zbuf" => "codec_zenoh_value_zbuf.go",
    forge_codec_zenoh_value_zbuf_python:
        Document Python "codec_zenoh_value_zbuf" => "codec_zenoh_value_zbuf.py",
    forge_c11_codec_zenoh_value_zbuf:
        Document C11 "codec_zenoh_value_zbuf" => "codec_zenoh_value_zbuf.c.h",
    forge_codec_zenoh_value_entry_cpp:
        Document Cpp "codec_zenoh_value_entry" => "codec_zenoh_value_entry.h",
    forge_codec_zenoh_value_entry_kotlin:
        Document Kotlin "codec_zenoh_value_entry" => "CodecZenohValueEntry.kt",
    forge_codec_zenoh_value_entry_rust:
        Document Rust "codec_zenoh_value_entry" => "codec_zenoh_value_entry.rs",
    forge_codec_zenoh_value_entry_go:
        Document Go "codec_zenoh_value_entry" => "codec_zenoh_value_entry.go",
    forge_codec_zenoh_value_entry_python:
        Document Python "codec_zenoh_value_entry" => "codec_zenoh_value_entry.py",
    forge_c11_codec_zenoh_value_entry:
        Document C11 "codec_zenoh_value_entry" => "codec_zenoh_value_entry.c.h",
    forge_codec_zenoh_query_value_cpp:
        Document Cpp "codec_zenoh_query_value" => "codec_zenoh_query_value.h",
    forge_codec_zenoh_query_value_kotlin:
        Document Kotlin "codec_zenoh_query_value" => "CodecZenohQueryValue.kt",
    forge_codec_zenoh_query_value_rust:
        Document Rust "codec_zenoh_query_value" => "codec_zenoh_query_value.rs",
    forge_codec_zenoh_query_value_go:
        Document Go "codec_zenoh_query_value" => "codec_zenoh_query_value.go",
    forge_codec_zenoh_query_value_python:
        Document Python "codec_zenoh_query_value" => "codec_zenoh_query_value.py",
    forge_c11_codec_zenoh_query_value:
        Document C11 "codec_zenoh_query_value" => "codec_zenoh_query_value.c.h",

    // ── RFC §synth-5-B — zenoh-specific demo
    // `codec_zenoh_query` mirrors zenoh-pico `_z_query_encode/decode`
    // (message.c:394-505). Used as the request body variant arm for
    // Y_QUERY. Also the first realistic
    // consumer of tlv-chain-with-present-if; the chain is the codec's
    // last field so terminate-on stays at exhaust-or-depth (entry-flag
    // termination is exercised in consumers like
    // codec_zenoh_request whose body variant follows the chain).

    forge_codec_zenoh_query_cpp: Document Cpp "codec_zenoh_query" => "codec_zenoh_query.h",
    forge_codec_zenoh_query_kotlin: Document Kotlin "codec_zenoh_query" => "CodecZenohQuery.kt",
    forge_codec_zenoh_query_rust: Document Rust "codec_zenoh_query" => "codec_zenoh_query.rs",
    forge_codec_zenoh_query_go: Document Go "codec_zenoh_query" => "codec_zenoh_query.go",
    forge_codec_zenoh_query_python: Document Python "codec_zenoh_query" => "codec_zenoh_query.py",
    forge_c11_codec_zenoh_query: Document C11 "codec_zenoh_query" => "codec_zenoh_query.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_reply` mirrors zenoh-pico `_z_reply_encode/decode`
    // (message.c:507-543) at envelope-level wire fidelity. Response body
    // variant arm for Z_REPLY (consumed by codec_zenoh_response).
    // First realistic consumer of the entry-flag chain
    // termination — chain is followed by the push_body embed so
    // exhaust-or-depth would not detect the body boundary.

    forge_codec_zenoh_reply_cpp: Document Cpp "codec_zenoh_reply" => "codec_zenoh_reply.h",
    forge_codec_zenoh_reply_kotlin: Document Kotlin "codec_zenoh_reply" => "CodecZenohReply.kt",
    forge_codec_zenoh_reply_rust: Document Rust "codec_zenoh_reply" => "codec_zenoh_reply.rs",
    forge_codec_zenoh_reply_go: Document Go "codec_zenoh_reply" => "codec_zenoh_reply.go",
    forge_codec_zenoh_reply_python: Document Python "codec_zenoh_reply" => "codec_zenoh_reply.py",
    forge_c11_codec_zenoh_reply: Document C11 "codec_zenoh_reply" => "codec_zenoh_reply.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_err` mirrors zenoh-pico `_z_err_encode/decode`
    // (message.c:545-595) at envelope-level wire fidelity. Response body
    // variant arm for Z_ERR. Encoding wire is the Q1(b) simplification
    // (inline VLE u32 encoding_id, schema-less subset) — full encoding
    // wire (VLE-LSB-as-flag) deferred to a follow-up atomic.

    forge_codec_zenoh_err_cpp: Document Cpp "codec_zenoh_err" => "codec_zenoh_err.h",
    forge_codec_zenoh_err_kotlin: Document Kotlin "codec_zenoh_err" => "CodecZenohErr.kt",
    forge_codec_zenoh_err_rust: Document Rust "codec_zenoh_err" => "codec_zenoh_err.rs",
    forge_codec_zenoh_err_go: Document Go "codec_zenoh_err" => "codec_zenoh_err.go",
    forge_codec_zenoh_err_python: Document Python "codec_zenoh_err" => "codec_zenoh_err.py",
    forge_c11_codec_zenoh_err: Document C11 "codec_zenoh_err" => "codec_zenoh_err.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_interest_body` mirrors zenoh-pico `_z_interest_encode/
    // decode` (interest.c:41-91) at envelope-level wire fidelity (not-is_final
    // case only — is_final gate lives in the outer envelope codec_zenoh_interest).
    // First fixture where local 1B flags carrier serves as the parent_flags
    // for an embedded wireexpr (the upstream bit-reuse trick — N/M occupy
    // the cleared CURRENT/FUTURE positions per _Z_INTEREST_FLAG_COPY_MASK).

    forge_codec_zenoh_interest_body_cpp:
        Document Cpp "codec_zenoh_interest_body" => "codec_zenoh_interest_body.h",
    forge_codec_zenoh_interest_body_kotlin:
        Document Kotlin "codec_zenoh_interest_body" => "CodecZenohInterestBody.kt",
    forge_codec_zenoh_interest_body_rust:
        Document Rust "codec_zenoh_interest_body" => "codec_zenoh_interest_body.rs",
    forge_codec_zenoh_interest_body_go:
        Document Go "codec_zenoh_interest_body" => "codec_zenoh_interest_body.go",
    forge_codec_zenoh_interest_body_python:
        Document Python "codec_zenoh_interest_body" => "codec_zenoh_interest_body.py",
    forge_c11_codec_zenoh_interest_body:
        Document C11 "codec_zenoh_interest_body" => "codec_zenoh_interest_body.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_declaration` mirrors zenoh-pico `_z_declaration_encode/
    // decode` (declarations.c:137-180) — 9-arm dispatcher on first-byte
    // MID 5-bit. Used by codec_zenoh_declare as the body embed after the
    // network-level header + ext chain. Each arm wires up an existing Y1
    // per-MID body codec (decl/undecl × keyexpr/subscriber/queryable/token
    // + decl_final).

    forge_codec_zenoh_declaration_cpp:
        Document Cpp "codec_zenoh_declaration" => "codec_zenoh_declaration.h",
    forge_codec_zenoh_declaration_kotlin:
        Document Kotlin "codec_zenoh_declaration" => "CodecZenohDeclaration.kt",
    forge_codec_zenoh_declaration_rust:
        Document Rust "codec_zenoh_declaration" => "codec_zenoh_declaration.rs",
    forge_codec_zenoh_declaration_go:
        Document Go "codec_zenoh_declaration" => "codec_zenoh_declaration.go",
    forge_codec_zenoh_declaration_python:
        Document Python "codec_zenoh_declaration" => "codec_zenoh_declaration.py",
    forge_c11_codec_zenoh_declaration:
        Document C11 "codec_zenoh_declaration" => "codec_zenoh_declaration.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_timestamp` mirrors zenoh-pico `_z_timestamp_encode/decode`
    // (message.c:86-112) verbatim: VLE u64 time + length-prefixed zid bytes
    // (max 16 per `ZENOH_ID_SIZE`). Foundational sub-codec for the T-gated
    // timestamp embed inside codec_zenoh_msg_put / codec_zenoh_msg_del. No
    // new SCE primitives — full upstream wire fidelity via existing
    // length-ref bytes pattern.

    forge_codec_zenoh_timestamp_cpp:
        Document Cpp "codec_zenoh_timestamp" => "codec_zenoh_timestamp.h",
    forge_codec_zenoh_timestamp_kotlin:
        Document Kotlin "codec_zenoh_timestamp" => "CodecZenohTimestamp.kt",
    forge_codec_zenoh_timestamp_rust:
        Document Rust "codec_zenoh_timestamp" => "codec_zenoh_timestamp.rs",
    forge_codec_zenoh_timestamp_go:
        Document Go "codec_zenoh_timestamp" => "codec_zenoh_timestamp.go",
    forge_codec_zenoh_timestamp_python:
        Document Python "codec_zenoh_timestamp" => "codec_zenoh_timestamp.py",
    forge_c11_codec_zenoh_timestamp:
        Document C11 "codec_zenoh_timestamp" => "codec_zenoh_timestamp.c.h",

    // ── RFC §synth-5-B — full upstream
    // wire fidelity for `_z_encoding_encode/decode` (codec.c:356-381).
    // `codec_zenoh_encoding` is the second consumer of the VLE+flags
    // composition primitive (first was codec_ext_encoding_info — the
    // composition has shipped goldens since B4). Closes 3 of the 4
    // deferrals listed in codec_ext_encoding_info's preamble: #2 VLE u64
    // schema_len (not u8), #3 gated schema_len (upstream-binary parity),
    // #4 string typing (not bytes). Deferral #1 (derived `id =
    // packed_id >> 1` accessor) stays — host derives the real id via
    // the same idiom every other Zenoh codec uses (raw carrier byte +
    // named bit accessors; see codec_zenoh_request.header u8 with N/M/Z
    // accessors). First reachable consumer = codec_zenoh_msg_put /
    // codec_zenoh_err E-gated embed (replaces the prior Q1(b)
    // inline VLE u32 encoding_id field).

    forge_codec_zenoh_encoding_cpp: Document Cpp "codec_zenoh_encoding" => "codec_zenoh_encoding.h",
    forge_codec_zenoh_encoding_kotlin:
        Document Kotlin "codec_zenoh_encoding" => "CodecZenohEncoding.kt",
    forge_codec_zenoh_encoding_rust:
        Document Rust "codec_zenoh_encoding" => "codec_zenoh_encoding.rs",
    forge_codec_zenoh_encoding_go: Document Go "codec_zenoh_encoding" => "codec_zenoh_encoding.go",
    forge_codec_zenoh_encoding_python:
        Document Python "codec_zenoh_encoding" => "codec_zenoh_encoding.py",
    forge_c11_codec_zenoh_encoding:
        Document C11 "codec_zenoh_encoding" => "codec_zenoh_encoding.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_msg_put` mirrors zenoh-pico `_z_put_encode/decode`
    // (message.c:369-379) which delegates to `_z_push_body_encode/decode`
    // (lines 257-348). Request body variant arm for Z_PUT (MID 0x01).
    // Encoding wire is the Q1(b) simplification (inline VLE u32
    // encoding_id placeholder, schema-less subset only) mirroring
    // codec_zenoh_err verbatim — full encoding wire (VLE-LSB-as-flag
    // per `_z_encoding_encode` codec.c:356-367) deferred to atomic
    // 2b-iii-α follow-up.

    forge_codec_zenoh_msg_put_cpp: Document Cpp "codec_zenoh_msg_put" => "codec_zenoh_msg_put.h",
    forge_codec_zenoh_msg_put_kotlin:
        Document Kotlin "codec_zenoh_msg_put" => "CodecZenohMsgPut.kt",
    forge_codec_zenoh_msg_put_rust: Document Rust "codec_zenoh_msg_put" => "codec_zenoh_msg_put.rs",
    forge_codec_zenoh_msg_put_go: Document Go "codec_zenoh_msg_put" => "codec_zenoh_msg_put.go",
    forge_codec_zenoh_msg_put_python:
        Document Python "codec_zenoh_msg_put" => "codec_zenoh_msg_put.py",
    forge_c11_codec_zenoh_msg_put: Document C11 "codec_zenoh_msg_put" => "codec_zenoh_msg_put.c.h",

    // ── RFC §synth-5-B — sub-codec atomic
    // `codec_zenoh_msg_del` mirrors zenoh-pico `_z_del_encode/decode`
    // (message.c:381-391) which delegates to `_z_push_body_encode/decode`
    // (lines 257-348, !_is_put branch). Request body variant arm for
    // Z_DEL (MID 0x02). DEL has no encoding (bit 6 truly upstream-
    // reserved, declared as X@6 mirroring msg_reply X@6 precedent) and
    // no payload (push_body_encode line 299-301 is `_is_put`-only).

    forge_codec_zenoh_msg_del_cpp: Document Cpp "codec_zenoh_msg_del" => "codec_zenoh_msg_del.h",
    forge_codec_zenoh_msg_del_kotlin:
        Document Kotlin "codec_zenoh_msg_del" => "CodecZenohMsgDel.kt",
    forge_codec_zenoh_msg_del_rust: Document Rust "codec_zenoh_msg_del" => "codec_zenoh_msg_del.rs",
    forge_codec_zenoh_msg_del_go: Document Go "codec_zenoh_msg_del" => "codec_zenoh_msg_del.go",
    forge_codec_zenoh_msg_del_python:
        Document Python "codec_zenoh_msg_del" => "codec_zenoh_msg_del.py",
    forge_c11_codec_zenoh_msg_del: Document C11 "codec_zenoh_msg_del" => "codec_zenoh_msg_del.c.h",

    // ── RFC §synth-5-B — first realistic
    // peek-byte primitive consumer with msg_put / msg_del / query body
    // arms (sub-codecs composing through
    // the peek-byte primitive). Mirrors zenoh-pico
    // `_z_request_encode/decode` (network.c:113-238). Header carries N@5
    // + M@6 + Z@7 verbatim upstream (`_Z_FLAG_N_REQUEST_N=0x20` /
    // `_Z_FLAG_N_REQUEST_M=0x40` per network.h:70-71) — distinct from the
    // pre-fix codec_zenoh_response which had inverted N/M (corrected in
    // the preceding commit).

    forge_codec_zenoh_request_cpp: Document Cpp "codec_zenoh_request" => "codec_zenoh_request.h",
    forge_codec_zenoh_request_kotlin:
        Document Kotlin "codec_zenoh_request" => "CodecZenohRequest.kt",
    forge_codec_zenoh_request_rust: Document Rust "codec_zenoh_request" => "codec_zenoh_request.rs",
    forge_codec_zenoh_request_go: Document Go "codec_zenoh_request" => "codec_zenoh_request.go",
    forge_codec_zenoh_request_python:
        Document Python "codec_zenoh_request" => "codec_zenoh_request.py",
    forge_c11_codec_zenoh_request: Document C11 "codec_zenoh_request" => "codec_zenoh_request.c.h",

    // ── RFC §synth-5-B — minimal-shape consumer
    // `codec_zenoh_response_final` mirrors zenoh-pico
    // `_z_response_final_encode/decode` (network.c:368-386). Header is
    // MID 0x1a + Z@7 only (encoder writes Z=0 always; decoder accepts Z=1
    // and skips ext chain). Wire = header + VLE u64 request_id + Z-gated
    // chain.

    forge_codec_zenoh_response_final_cpp:
        Document Cpp "codec_zenoh_response_final" => "codec_zenoh_response_final.h",
    forge_codec_zenoh_response_final_kotlin:
        Document Kotlin "codec_zenoh_response_final" => "CodecZenohResponseFinal.kt",
    forge_codec_zenoh_response_final_rust:
        Document Rust "codec_zenoh_response_final" => "codec_zenoh_response_final.rs",
    forge_codec_zenoh_response_final_go:
        Document Go "codec_zenoh_response_final" => "codec_zenoh_response_final.go",
    forge_codec_zenoh_response_final_python:
        Document Python "codec_zenoh_response_final" => "codec_zenoh_response_final.py",
    forge_c11_codec_zenoh_response_final:
        Document C11 "codec_zenoh_response_final" => "codec_zenoh_response_final.c.h",

    // ── RFC §synth-5-B B5 strict closure — peer of codec_transport_envelope at
    // the network layer. `codec_zenoh_network_envelope` mirrors zenoh-pico
    // `_z_network_message_decode` (network.c:630-668). 7-arm peek-byte
    // dispatcher over MID bits 0..4 (0x19..0x1f); each arm body is a
    // standalone codec that reads byte 0 as its own header. The default
    // arm catches MIDs 0x00..0x18 unused by zenoh-pico's network namespace.
    // No new SCE primitives required — peek-byte + variant + import all
    // proven by `codec_zenoh_request`.

    forge_codec_zenoh_network_envelope_cpp:
        Document Cpp "codec_zenoh_network_envelope" => "codec_zenoh_network_envelope.h",
    forge_codec_zenoh_network_envelope_kotlin:
        Document Kotlin "codec_zenoh_network_envelope" => "CodecZenohNetworkEnvelope.kt",
    forge_codec_zenoh_network_envelope_rust:
        Document Rust "codec_zenoh_network_envelope" => "codec_zenoh_network_envelope.rs",
    forge_codec_zenoh_network_envelope_go:
        Document Go "codec_zenoh_network_envelope" => "codec_zenoh_network_envelope.go",
    forge_codec_zenoh_network_envelope_python:
        Document Python "codec_zenoh_network_envelope" => "codec_zenoh_network_envelope.py",
    forge_c11_codec_zenoh_network_envelope:
        Document C11 "codec_zenoh_network_envelope" => "codec_zenoh_network_envelope.c.h",

    // ── RFC §synth-5-B — multi-arm own-field
    // variant on header ENC bits. `codec_zenoh_oam` mirrors zenoh-pico
    // `_z_oam_encode/decode` (network.c:488-579). Header carries MID 0x1f
    // + ENC[5..7) 2-bit subfield + Z@7. Body variant on `header.enc`
    // reuses the existing codec_zenoh_ext_{unit,zint,zbuf} leaves —
    // 0x00→ext_unit (empty), 0x01→ext_zint (VLE u64), 0x02→ext_zbuf
    // (length-prefixed bytes), default→ext_unit (defensive recovery
    // matching upstream's _Z_ERR_GENERIC reject path at network.c:506-508
    // with most-benign zero-body shape).

    forge_codec_zenoh_oam_cpp: Document Cpp "codec_zenoh_oam" => "codec_zenoh_oam.h",
    forge_codec_zenoh_oam_kotlin: Document Kotlin "codec_zenoh_oam" => "CodecZenohOam.kt",
    forge_codec_zenoh_oam_rust: Document Rust "codec_zenoh_oam" => "codec_zenoh_oam.rs",
    forge_codec_zenoh_oam_go: Document Go "codec_zenoh_oam" => "codec_zenoh_oam.go",
    forge_codec_zenoh_oam_python: Document Python "codec_zenoh_oam" => "codec_zenoh_oam.py",
    forge_c11_codec_zenoh_oam: Document C11 "codec_zenoh_oam" => "codec_zenoh_oam.c.h",

    // ── RFC §synth-5-B — single-embed consumer
    // of the 9-arm codec_zenoh_declaration dispatcher. `codec_zenoh_declare`
    // mirrors zenoh-pico `_z_declare_encode/decode` (network.c:388-450).
    // Header carries MID 0x1e + I@5 (gates VLE u32 interest_id) + Z@7
    // (gates ext chain). Inner body is codec_zenoh_declaration embed
    // (sub-codec, 9-arm dispatcher). interest_id type = u32
    // per upstream `_z_zint32_decode` at network.c:441.

    forge_codec_zenoh_declare_cpp: Document Cpp "codec_zenoh_declare" => "codec_zenoh_declare.h",
    forge_codec_zenoh_declare_kotlin:
        Document Kotlin "codec_zenoh_declare" => "CodecZenohDeclare.kt",
    forge_codec_zenoh_declare_rust: Document Rust "codec_zenoh_declare" => "codec_zenoh_declare.rs",
    forge_codec_zenoh_declare_go: Document Go "codec_zenoh_declare" => "codec_zenoh_declare.go",
    forge_codec_zenoh_declare_python:
        Document Python "codec_zenoh_declare" => "codec_zenoh_declare.py",
    forge_c11_codec_zenoh_declare: Document C11 "codec_zenoh_declare" => "codec_zenoh_declare.c.h",

    // ── RFC §synth-5-B — first realistic
    // disjunction primitive consumer + parent-owns-id refactor pin.
    // `codec_zenoh_interest` mirrors zenoh-pico
    // `_z_n_interest_encode/decode` + `_z_interest_encode/decode`
    // (network.c:452-486 + interest.c:41-91). Header carries MID 0x19 +
    // CURRENT@5 + FUTURE@6 + Z@7. Wire = header + ALWAYS-present VLE u64
    // id + present-if-(`header.CURRENT || header.FUTURE`)-gated
    // codec_zenoh_interest_body embed + Z-gated chain. The body embed is
    // the first realistic consumer of the present-if disjunction
    // primitive — matches upstream
    // `_Z_INTEREST_NOT_FINAL_MASK = (CURRENT | FUTURE)` at interest.h:35.
    // Bundled refactor: codec_zenoh_interest_body drops the leading `id`
    // VLE field (parent-owns-id textbook composition) so its 6 byte
    // goldens regenerate alongside it.

    forge_codec_zenoh_interest_cpp: Document Cpp "codec_zenoh_interest" => "codec_zenoh_interest.h",
    forge_codec_zenoh_interest_kotlin:
        Document Kotlin "codec_zenoh_interest" => "CodecZenohInterest.kt",
    forge_codec_zenoh_interest_rust:
        Document Rust "codec_zenoh_interest" => "codec_zenoh_interest.rs",
    forge_codec_zenoh_interest_go: Document Go "codec_zenoh_interest" => "codec_zenoh_interest.go",
    forge_codec_zenoh_interest_python:
        Document Python "codec_zenoh_interest" => "codec_zenoh_interest.py",
    forge_c11_codec_zenoh_interest:
        Document C11 "codec_zenoh_interest" => "codec_zenoh_interest.c.h",

    // `forge_codec_tlv_entry_cpp` already exists above (it predates the
    // TLV-chain closures; the entry codec ships on all 6 backends since
    // it has no MCU-only sub-features itself). The kotlin /
    // go / python entries follow below.

    forge_codec_tlv_entry_kotlin: Document Kotlin "codec_tlv_entry" => "CodecTlvEntry.kt",
    forge_codec_tlv_entry_go: Document Go "codec_tlv_entry" => "codec_tlv_entry.go",
    forge_codec_tlv_entry_python: Document Python "codec_tlv_entry" => "codec_tlv_entry.py",
    forge_codec_zenoh_ext_unit_cpp: Document Cpp "codec_zenoh_ext_unit" => "codec_zenoh_ext_unit.h",
    forge_codec_zenoh_ext_unit_kotlin:
        Document Kotlin "codec_zenoh_ext_unit" => "CodecZenohExtUnit.kt",
    forge_codec_zenoh_ext_unit_go: Document Go "codec_zenoh_ext_unit" => "codec_zenoh_ext_unit.go",
    forge_codec_zenoh_ext_unit_python:
        Document Python "codec_zenoh_ext_unit" => "codec_zenoh_ext_unit.py",
    forge_codec_zenoh_ext_zint_cpp: Document Cpp "codec_zenoh_ext_zint" => "codec_zenoh_ext_zint.h",
    forge_codec_zenoh_ext_zint_kotlin:
        Document Kotlin "codec_zenoh_ext_zint" => "CodecZenohExtZint.kt",
    forge_codec_zenoh_ext_zint_go: Document Go "codec_zenoh_ext_zint" => "codec_zenoh_ext_zint.go",
    forge_codec_zenoh_ext_zint_python:
        Document Python "codec_zenoh_ext_zint" => "codec_zenoh_ext_zint.py",
    forge_codec_zenoh_ext_zbuf_cpp: Document Cpp "codec_zenoh_ext_zbuf" => "codec_zenoh_ext_zbuf.h",
    forge_codec_zenoh_ext_zbuf_kotlin:
        Document Kotlin "codec_zenoh_ext_zbuf" => "CodecZenohExtZbuf.kt",
    forge_codec_zenoh_ext_zbuf_go: Document Go "codec_zenoh_ext_zbuf" => "codec_zenoh_ext_zbuf.go",
    forge_codec_zenoh_ext_zbuf_python:
        Document Python "codec_zenoh_ext_zbuf" => "codec_zenoh_ext_zbuf.py",
    forge_codec_zenoh_ext_entry_cpp:
        Document Cpp "codec_zenoh_ext_entry" => "codec_zenoh_ext_entry.h",
    forge_codec_zenoh_ext_entry_kotlin:
        Document Kotlin "codec_zenoh_ext_entry" => "CodecZenohExtEntry.kt",
    forge_codec_zenoh_ext_entry_go:
        Document Go "codec_zenoh_ext_entry" => "codec_zenoh_ext_entry.go",
    forge_codec_zenoh_ext_entry_python:
        Document Python "codec_zenoh_ext_entry" => "codec_zenoh_ext_entry.py",
    forge_codec_zenoh_ext_envelope_cpp:
        Document Cpp "codec_zenoh_ext_envelope" => "codec_zenoh_ext_envelope.h",
    forge_codec_zenoh_ext_envelope_kotlin:
        Document Kotlin "codec_zenoh_ext_envelope" => "CodecZenohExtEnvelope.kt",
    forge_codec_zenoh_ext_envelope_go:
        Document Go "codec_zenoh_ext_envelope" => "codec_zenoh_ext_envelope.go",
    forge_codec_zenoh_ext_envelope_python:
        Document Python "codec_zenoh_ext_envelope" => "codec_zenoh_ext_envelope.py",

    // ── RFC §synth-5-B — string-vs-bytes typing ─────────
    // `codec_zenoh_locator` is the first reachable consumer for
    // `sce:type="string"` codec emit. Wire shape mirrors zenoh-pico
    // `_z_string_encode`/`_z_string_decode` (codec.c:324-343) — VLE-
    // encoded length prefix + length-ref UTF-8 string payload — but the
    // host language emits `String` / `std::string` / `kotlin.String` /
    // `string` / `str` instead of the byte container (`Vec<u8>` /
    // `std::vector<uint8_t>` / `ByteArray` / `[]byte` / `bytes`). Decode
    // validates UTF-8 and surfaces the typed `CodecError::InvalidUtf8` on
    // every backend (docs/adr/0099, amendment of 2026-11-16). Encode
    // trusts the host string invariant — codec API stays infallible
    // (encode-side validate would force `Result<Vec<u8>, EncodeError>` on
    // every String-bearing codec). Parser restricts String fields to
    // `BitSize::LengthRef` and, since docs/adr/0099's amendment of
    // 2026-12-17, `BitSize::Tail` on Rust and C11; fixed-bit and vle shapes
    // defer until a consumer surfaces. C11 closure ships
    // separately (sce_forge_string_t storage shape parallel to
    // sce_forge_bytes_t) — this commit covers the 5 backends with uniform
    // `is_valid_utf8` / UTF-8 codec-helper paths.

    forge_codec_zenoh_locator_cpp: Document Cpp "codec_zenoh_locator" => "codec_zenoh_locator.h",
    forge_rust_codec_zenoh_locator: Document Rust "codec_zenoh_locator" => "codec_zenoh_locator.rs",
    forge_kotlin_codec_zenoh_locator:
        Document Kotlin "codec_zenoh_locator" => "CodecZenohLocator.kt",
    forge_go_codec_zenoh_locator: Document Go "codec_zenoh_locator" => "codec_zenoh_locator.go",
    forge_python_codec_zenoh_locator:
        Document Python "codec_zenoh_locator" => "codec_zenoh_locator.py",

    // RFC §synth-5-B string primitive: the earlier deferral
    // (`sce:type="string"` + `sce:present-if` rejected as "no consumer
    // yet") was lifted on 2026-05-03 when zenoh-pico's wireexpr surfaced
    // as the realistic consumer (gated UTF-8 suffix per
    // `_z_wireexpr_encode` message.c:115-125). The corresponding reject
    // test (`forge_codec_string_with_present_if_rejects`) was removed at
    // the same time — `codec_present_if_string` (local-scope primitive)
    // + `codec_zenoh_wireexpr` (parent-scope realistic) byte-golden
    // tests positively exercise the lifted surface across all 6
    // backends.

    // ── RFC §synth-5-B — recursive variant body ─────────
    // `codec_zenoh_push` is a variant codec whose 0x1d-arm body is
    // itself a variant codec (`codec_zenoh_push_body`, dispatching
    // PUT 0x01 / DEL 0x02). The per-language emit must therefore
    // produce a sum-type whose arm payload is another sum-type
    // (Rust `enum Push { Push(PushBodyEnum), ... }`, Cpp
    // `std::variant<PushBodyVariant, ...>`, Kotlin `sealed class Push`
    // holding `sealed class PushBody`, Go pointer-tagged struct of
    // pointer-tagged struct, C11 tagged-union-of-tagged-union, Python
    // kind-discriminated dataclass-of-dataclass). This surface was
    // preflight-validated as an IR-level freebie:
    // `resolve_variant_arm_body_type` only checks `imp.kind ==
    // "codec"`, with no variant-bearing-import gate, and a smoke
    // fixture importing codec_variant_dispatch as an arm body produced
    // byte-stable C11 compiling under `-std=c11 -Wall -Wextra
    // -Wpedantic -Werror`. The production
    // composition lands on all 6 backends with no IR change.
    //
    // Leaves: codec_zenoh_put (1-byte payload) and codec_zenoh_del
    // (empty body, mirrors the empty-codec lift) — both stripped down
    // from upstream `_z_msg_put_t`/`_z_msg_del_t` to keep the recursion
    // surface focus and avoid pulling in parent-flags. Inner
    // variant: codec_zenoh_push_body (mirrors zenoh-pico
    // `_z_push_body_decode` switch on `_Z_MID(header)` PUT/DEL/default).
    // Outer variant: codec_zenoh_push (mirrors a stripped `_z_n_msg_t`
    // dispatch on the network-MID 0x1d → push_body, default →
    // push_body — degenerate two-tag-domain by design; the recursion
    // is the test, not the variant cardinality at this layer).

    forge_codec_zenoh_put_cpp: Document Cpp "codec_zenoh_put" => "codec_zenoh_put.h",
    forge_codec_zenoh_del_cpp: Document Cpp "codec_zenoh_del" => "codec_zenoh_del.h",
    forge_codec_zenoh_push_body_cpp:
        Document Cpp "codec_zenoh_push_body" => "codec_zenoh_push_body.h",
    forge_codec_zenoh_push_cpp: Document Cpp "codec_zenoh_push" => "codec_zenoh_push.h",
    forge_rust_codec_zenoh_put: Document Rust "codec_zenoh_put" => "codec_zenoh_put.rs",
    forge_rust_codec_zenoh_del: Document Rust "codec_zenoh_del" => "codec_zenoh_del.rs",
    forge_rust_codec_zenoh_push_body:
        Document Rust "codec_zenoh_push_body" => "codec_zenoh_push_body.rs",
    forge_rust_codec_zenoh_push: Document Rust "codec_zenoh_push" => "codec_zenoh_push.rs",
    forge_kotlin_codec_zenoh_put: Document Kotlin "codec_zenoh_put" => "CodecZenohPut.kt",
    forge_kotlin_codec_zenoh_del: Document Kotlin "codec_zenoh_del" => "CodecZenohDel.kt",
    forge_kotlin_codec_zenoh_push_body:
        Document Kotlin "codec_zenoh_push_body" => "CodecZenohPushBody.kt",
    forge_kotlin_codec_zenoh_push: Document Kotlin "codec_zenoh_push" => "CodecZenohPush.kt",
    forge_go_codec_zenoh_put: Document Go "codec_zenoh_put" => "codec_zenoh_put.go",
    forge_go_codec_zenoh_del: Document Go "codec_zenoh_del" => "codec_zenoh_del.go",
    forge_go_codec_zenoh_push_body:
        Document Go "codec_zenoh_push_body" => "codec_zenoh_push_body.go",
    forge_go_codec_zenoh_push: Document Go "codec_zenoh_push" => "codec_zenoh_push.go",
    forge_python_codec_zenoh_put: Document Python "codec_zenoh_put" => "codec_zenoh_put.py",
    forge_python_codec_zenoh_del: Document Python "codec_zenoh_del" => "codec_zenoh_del.py",
    forge_python_codec_zenoh_push_body:
        Document Python "codec_zenoh_push_body" => "codec_zenoh_push_body.py",
    forge_python_codec_zenoh_push: Document Python "codec_zenoh_push" => "codec_zenoh_push.py",

    // ── RFC §synth-5-B B3 DMA alignment primitive (Cpp/Rust trunk) ────
    // `codec_dma_aligned_basic` declares a uint8 msg_id + uint8 reserved
    // at bytes 0-1, then a tail-bytes aligned_payload at byte 32 with
    // sce:dma-burst-align="32" — codegen emits 30 bytes of zero padding
    // in encode, plus a compile-time assertion that the literal byte
    // offset is 32-aligned (drift detection). MCU-class — same gate as
    // TLV chain rejects cpp/kotlin/go/python.

    forge_codec_dma_aligned_basic_rust:
        Document Rust "codec_dma_aligned_basic" => "codec_dma_aligned_basic.rs",

    // ── RFC §synth-5-B B4 applied codec shapes (Cpp) ───────────────────
    // Three Zenoh wire-extension shapes built from existing B1/B2
    // primitives — no new IR/parser/codegen surface. See
    // `tests/forge/resources/codec_ext_*.scxml` for upstream zenoh-pico
    // references and the per-fixture deferrals to B5.

    forge_codec_ext_timestamp_cpp: Document Cpp "codec_ext_timestamp" => "codec_ext_timestamp.h",
    forge_codec_ext_attachment_cpp: Document Cpp "codec_ext_attachment" => "codec_ext_attachment.h",
    forge_codec_ext_encoding_info_cpp:
        Document Cpp "codec_ext_encoding_info" => "codec_ext_encoding_info.h",

    // ── RFC §synth-5-B variant primitive (trunk) ──────────────────
    // `codec_variant_dispatch` imports two arm-body codecs and exposes
    // the discriminated-union shape across Rust + Cpp. Sub-codecs ship
    // their own goldens so the syn / cpp parser gates compile each
    // fixture in isolation; the dispatch fixture references them via
    // `super::...` (Rust) / `::SCE::Generated::...` (Cpp) qualified
    // paths that resolve at link time when all three goldens are in
    // scope (the conformance harness wiring lands in a follow-up).

    forge_codec_variant_session_open_cpp:
        Document Cpp "codec_variant_session_open" => "codec_variant_session_open.h",
    forge_codec_variant_session_close_cpp:
        Document Cpp "codec_variant_session_close" => "codec_variant_session_close.h",
    forge_codec_variant_dispatch_cpp:
        Document Cpp "codec_variant_dispatch" => "codec_variant_dispatch.h",

    /// RFC §synth-5-B multi-bit-flag variant dispatch (Cpp): `<sce:variant
    /// tag="header.mid">` extracts the 5-bit MID slice from a uint8 flags
    /// carrier and dispatches into KeepAlive (empty body) / Close (uint8
    /// reason) / Default arms — mirrors zenoh-pico's transport-message
    /// envelope shape (`_z_transport_message_decode`,
    /// `_Z_MID_MASK = 0x1f`).
    forge_codec_transport_envelope_cpp:
        Document Cpp "codec_transport_envelope" => "codec_transport_envelope.h",

    /// RFC §synth-5-B parent-flags trunk (Cpp): body codec with `<sce:requires-parent-flags
    /// carrier="header"><sce:flag name="S" bit="6"/></sce:requires-parent-flags>`
    /// emits decode/encode signatures that take a `std::uint8_t parent_flags`
    /// parameter. Body fields gated by `sce:present-if="parent.S"` read the
    /// bit from this parameter rather than from a sibling carrier. Mirrors
    /// zenoh-pico's `_z_init_decode(.., uint8_t header)` upstream pattern.
    forge_codec_init_syn_body_cpp: Document Cpp "codec_init_syn_body" => "codec_init_syn_body.h",

    /// RFC §synth-5-B parent-flags trunk (Cpp): variant parent codec whose arm body
    /// declares `<sce:requires-parent-flags carrier="header">` — the
    /// dispatch threads the parent's `header` flags-carrier value into
    /// the body's `decode(cursor, header)` / `encode(header)` calls.
    /// Cross-codec layout match (parent's `<sce:flags id="header">` has
    /// 'S' at bit=6) validated at codegen time per
    /// `codec/parent-flag-mismatch`.
    forge_codec_init_syn_envelope_cpp:
        Document Cpp "codec_init_syn_envelope" => "codec_init_syn_envelope.h",

    /// RFC §synth-5-B (Cpp): Init body cookie codec exercising
    /// VLE-length-ref bit-size on the length sibling AND a gated length
    /// sibling (cookie_size + cookie both gated by `parent.A`). The decode
    /// helper unwraps the std::optional<uint16_t> sibling inside the gated
    /// branch and reads its value as the byte count for the cookie payload.
    /// Lifts the B4 deferral that restricted cookie/attachment sizes to
    /// ≤ 127 bytes (single-byte VLE = u8) and the B4 deferral that gated
    /// only the payload while always-emitting the length byte.
    forge_codec_init_cookie_body_cpp:
        Document Cpp "codec_init_cookie_body" => "codec_init_cookie_body.h",

    /// RFC §synth-5-B length-arith (Cpp): Scout/Hello/Init zid codec exercising
    /// arithmetic offset on the length sibling. Author writes
    /// `sce:length-arith="+1"` paired with `sce:length-field="zid_len_m1"`;
    /// decode reads `_n = sibling_value + 1` bytes. Mirrors zenoh-pico's
    /// `zidlen = ((cbyte & 0xF0) >> 4) + (uint8_t)1` (`transport.c:251`).
    forge_codec_scout_zid_body_cpp: Document Cpp "codec_scout_zid_body" => "codec_scout_zid_body.h",

    // ══════════════════════════════════════════════════════════════
    // ── Kotlin conformance tests ─────────────────────────────────
    // ══════════════════════════════════════════════════════════════

    // ── Transform (Kotlin) ────────────────────────────────────────

    forge_kotlin_transform_temperature:
        Document Kotlin "transform_temperature" => "TransformTemperature.kt",
    forge_kotlin_transform_multi_output:
        Document Kotlin "transform_multi_output" => "TransformMultiOutput.kt",
    forge_kotlin_transform_bitwise: Document Kotlin "transform_bitwise" => "TransformBitwise.kt",

    // ── Lookup (Kotlin) ──────────────────────────────────────────

    forge_kotlin_lookup_engine_status:
        Document Kotlin "lookup_engine_status" => "LookupEngineStatus.kt",
    forge_kotlin_lookup_gear_position:
        Document Kotlin "lookup_gear_position" => "LookupGearPosition.kt",
    forge_kotlin_lookup_single_default:
        Document Kotlin "lookup_single_default" => "LookupSingleDefault.kt",
    forge_kotlin_lookup_alarm_code: Document Kotlin "lookup_alarm_code" => "LookupAlarmCode.kt",
    forge_kotlin_lookup_state_action:
        Document Kotlin "lookup_state_action" => "LookupStateAction.kt",
    forge_kotlin_lookup_unit_scale: Document Kotlin "lookup_unit_scale" => "LookupUnitScale.kt",
    forge_kotlin_lookup_severity_default:
        Document Kotlin "lookup_severity_default" => "LookupSeverityDefault.kt",

    // ── Condition (Kotlin) ───────────────────────────────────────

    forge_kotlin_condition_programming:
        Document Kotlin "condition_programming" => "ConditionProgramming.kt",
    forge_kotlin_condition_threshold:
        Document Kotlin "condition_threshold" => "ConditionThreshold.kt",
    forge_kotlin_condition_range: Document Kotlin "condition_range" => "ConditionRange.kt",

    // ── Codec (Kotlin) ───────────────────────────────────────────

    forge_kotlin_codec_simple_frame: Document Kotlin "codec_simple_frame" => "CodecSimpleFrame.kt",
    forge_kotlin_codec_little_endian:
        Document Kotlin "codec_little_endian" => "CodecLittleEndian.kt",
    forge_kotlin_codec_subbyte: Document Kotlin "codec_subbyte" => "CodecSubbyte.kt",
    forge_kotlin_codec_tail: Document Kotlin "codec_tail" => "CodecTail.kt",
    forge_kotlin_codec_length_ref: Document Kotlin "codec_length_ref" => "CodecLengthRef.kt",
    forge_kotlin_codec_vle_zint_u64: Document Kotlin "codec_vle_zint_u64" => "CodecVleZintU64.kt",
    forge_kotlin_codec_quic_varint_positions:
        Document Kotlin "codec_quic_varint_positions" => "CodecQuicVarintPositions.kt",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs (Kotlin) ─

    forge_kotlin_codec_zenoh_close: Document Kotlin "codec_zenoh_close" => "CodecZenohClose.kt",
    forge_kotlin_codec_zenoh_frame: Document Kotlin "codec_zenoh_frame" => "CodecZenohFrame.kt",

    // ── RFC §synth-5-B cross-codec composition (Kotlin) ───────────

    forge_kotlin_codec_zenoh_open_body:
        Document Kotlin "codec_zenoh_open_body" => "CodecZenohOpenBody.kt",
    forge_kotlin_codec_zenoh_init_body:
        Document Kotlin "codec_zenoh_init_body" => "CodecZenohInitBody.kt",
    forge_kotlin_codec_zenoh_join: Document Kotlin "codec_zenoh_join" => "CodecZenohJoin.kt",
    forge_kotlin_codec_zenoh_fragment:
        Document Kotlin "codec_zenoh_fragment" => "CodecZenohFragment.kt",
    forge_kotlin_codec_zenoh_decl_final:
        Document Kotlin "codec_zenoh_decl_final" => "CodecZenohDeclFinal.kt",

    // ── RFC §synth-5-B dotted-path length-field (Kotlin) ──

    forge_kotlin_codec_length_ref_dotted_basic:
        Document Kotlin "codec_length_ref_dotted_basic" => "CodecLengthRefDottedBasic.kt",
    forge_kotlin_codec_zenoh_scout: Document Kotlin "codec_zenoh_scout" => "CodecZenohScout.kt",

    // ── RFC §synth-5-B multi-bit + empty-codec (Kotlin) ───────────

    forge_kotlin_codec_qos_byte: Document Kotlin "codec_qos_byte" => "CodecQosByte.kt",
    forge_kotlin_codec_zenoh_keep_alive:
        Document Kotlin "codec_zenoh_keep_alive" => "CodecZenohKeepAlive.kt",

    // ── RFC §synth-5-B flags primitive (Kotlin) ───────────────────

    forge_kotlin_codec_flags_basic: Document Kotlin "codec_flags_basic" => "CodecFlagsBasic.kt",

    // ── RFC §synth-5-B variant primitive (Kotlin closure) ────────

    forge_kotlin_codec_variant_session_open:
        Document Kotlin "codec_variant_session_open" => "CodecVariantSessionOpen.kt",
    forge_kotlin_codec_variant_session_close:
        Document Kotlin "codec_variant_session_close" => "CodecVariantSessionClose.kt",
    forge_kotlin_codec_variant_dispatch:
        Document Kotlin "codec_variant_dispatch" => "CodecVariantDispatch.kt",
    forge_kotlin_codec_transport_envelope:
        Document Kotlin "codec_transport_envelope" => "CodecTransportEnvelope.kt",

    // ── RFC §synth-5-B present-if primitive (Kotlin) ─────────────

    forge_kotlin_codec_present_if_basic:
        Document Kotlin "codec_present_if_basic" => "CodecPresentIfBasic.kt",

    // ── RFC §synth-5-B present-if negation primitive (Kotlin) ────

    forge_kotlin_codec_present_if_negation:
        Document Kotlin "codec_present_if_negation" => "CodecPresentIfNegation.kt",

    // ── RFC §synth-5-B present-if disjunction primitive (Kotlin) ──

    forge_kotlin_codec_present_if_disjunction:
        Document Kotlin "codec_present_if_disjunction" => "CodecPresentIfDisjunction.kt",

    // ── RFC §synth-5-B peek-byte primitive (Kotlin) ──

    forge_kotlin_codec_peek_arm_a: Document Kotlin "codec_peek_arm_a" => "CodecPeekArmA.kt",
    forge_kotlin_codec_peek_arm_b: Document Kotlin "codec_peek_arm_b" => "CodecPeekArmB.kt",
    forge_kotlin_codec_variant_peek_basic:
        Document Kotlin "codec_variant_peek_basic" => "CodecVariantPeekBasic.kt",
    forge_kotlin_codec_zenoh_response:
        Document Kotlin "codec_zenoh_response" => "CodecZenohResponse.kt",

    // ── RFC §synth-5-B present-if + variable-length (Kotlin) ─────

    forge_kotlin_codec_present_if_tail:
        Document Kotlin "codec_present_if_tail" => "CodecPresentIfTail.kt",
    forge_kotlin_codec_present_if_length_ref:
        Document Kotlin "codec_present_if_length_ref" => "CodecPresentIfLengthRef.kt",
    forge_kotlin_codec_present_if_vle:
        Document Kotlin "codec_present_if_vle" => "CodecPresentIfVle.kt",

    // ── RFC §synth-5-B B2 repeat primitive (Kotlin, closure) ──────────

    forge_kotlin_codec_repeat_elem: Document Kotlin "codec_repeat_elem" => "CodecRepeatElem.kt",
    forge_kotlin_codec_repeat_basic: Document Kotlin "codec_repeat_basic" => "CodecRepeatBasic.kt",
    forge_kotlin_codec_repeat_present_if_basic:
        Document Kotlin "codec_repeat_present_if_basic" => "CodecRepeatPresentIfBasic.kt",
    forge_kotlin_codec_zenoh_hello: Document Kotlin "codec_zenoh_hello" => "CodecZenohHello.kt",

    // Gated-String + length-ref family — see cpp registrations above for context.
    forge_kotlin_codec_present_if_string:
        Document Kotlin "codec_present_if_string" => "CodecPresentIfString.kt",
    forge_kotlin_codec_zenoh_wireexpr:
        Document Kotlin "codec_zenoh_wireexpr" => "CodecZenohWireexpr.kt",
    forge_kotlin_codec_embed_basic: Document Kotlin "codec_embed_basic" => "CodecEmbedBasic.kt",
    forge_kotlin_codec_nested_body: Document Kotlin "codec_nested_body" => "CodecNestedBody.kt",
    forge_kotlin_codec_nested_parent:
        Document Kotlin "codec_nested_parent" => "CodecNestedParent.kt",
    forge_kotlin_codec_zenoh_decl_kexpr:
        Document Kotlin "codec_zenoh_decl_kexpr" => "CodecZenohDeclKexpr.kt",
    forge_kotlin_codec_zenoh_decl_subscriber:
        Document Kotlin "codec_zenoh_decl_subscriber" => "CodecZenohDeclSubscriber.kt",
    forge_kotlin_codec_zenoh_decl_queryable:
        Document Kotlin "codec_zenoh_decl_queryable" => "CodecZenohDeclQueryable.kt",
    forge_kotlin_codec_zenoh_decl_token:
        Document Kotlin "codec_zenoh_decl_token" => "CodecZenohDeclToken.kt",
    forge_kotlin_codec_zenoh_undecl_kexpr:
        Document Kotlin "codec_zenoh_undecl_kexpr" => "CodecZenohUndeclKexpr.kt",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    forge_kotlin_codec_zenoh_decl_ext_keyexpr_inner:
        Document Kotlin "codec_zenoh_decl_ext_keyexpr_inner" => "CodecZenohDeclExtKeyexprInner.kt",
    forge_kotlin_codec_zenoh_decl_ext_keyexpr:
        Document Kotlin "codec_zenoh_decl_ext_keyexpr" => "CodecZenohDeclExtKeyexpr.kt",
    forge_kotlin_codec_zenoh_undecl_subscriber:
        Document Kotlin "codec_zenoh_undecl_subscriber" => "CodecZenohUndeclSubscriber.kt",
    forge_kotlin_codec_zenoh_undecl_queryable:
        Document Kotlin "codec_zenoh_undecl_queryable" => "CodecZenohUndeclQueryable.kt",
    forge_kotlin_codec_zenoh_undecl_token:
        Document Kotlin "codec_zenoh_undecl_token" => "CodecZenohUndeclToken.kt",
    forge_kotlin_codec_zenoh_source_info:
        Document Kotlin "codec_zenoh_source_info" => "CodecZenohSourceInfo.kt",
    forge_kotlin_codec_zenoh_source_info_ext:
        Document Kotlin "codec_zenoh_source_info_ext" => "CodecZenohSourceInfoExt.kt",
    forge_kotlin_codec_zenoh_timestamp_ext:
        Document Kotlin "codec_zenoh_timestamp_ext" => "CodecZenohTimestampExt.kt",
    forge_kotlin_codec_until_eof_basic:
        Document Kotlin "codec_until_eof_basic" => "CodecUntilEofBasic.kt",

    // ── RFC §synth-5-B B4 applied codec shapes (Kotlin) ───────────────

    forge_kotlin_codec_ext_timestamp:
        Document Kotlin "codec_ext_timestamp" => "CodecExtTimestamp.kt",
    forge_kotlin_codec_ext_attachment:
        Document Kotlin "codec_ext_attachment" => "CodecExtAttachment.kt",
    forge_kotlin_codec_ext_encoding_info:
        Document Kotlin "codec_ext_encoding_info" => "CodecExtEncodingInfo.kt",

    // ── Algorithm (Kotlin, RFC §synth-5-A — post-A6 matrix follow-up) ─

    /// RFC §synth-5-B B2-test-vector Kotlin closure: the algorithm body
    /// itself is byte-stable against its prior golden — the closure
    /// only adds a sidecar emission, so the primary algorithm output
    /// stays identical to the pre-test-vector form.
    forge_kotlin_algorithm_crc16: Document Kotlin "algorithm_crc16" => "AlgorithmCrc16.kt",

    /// RFC §synth-5-B B2-test-vector Kotlin closure: pin the per-fixture
    /// sidecar (`<Pascal>TestVectors.kt`) emitted next to the
    /// algorithm `.kt`. The Kotlin/JVM test runner discovers the
    /// `@Test`-annotated class via the `jvmTest` source set wired in
    /// `backends/kotlin/forge-runtime/build.gradle.kts`; the sidecar
    /// itself is byte-stable as the second entry of the codegen
    /// output.
    forge_kotlin_algorithm_crc16_test_vector_sidecar:
        Vectors Kotlin "algorithm_crc16" => "AlgorithmCrc16TestVectors.kt",
    forge_kotlin_algorithm_crc16_table:
        Document Kotlin "algorithm_crc16_table" => "AlgorithmCrc16Table.kt",
    forge_kotlin_algorithm_const_fold_smoke:
        Document Kotlin "algorithm_const_fold_smoke" => "AlgorithmConstFoldSmoke.kt",

    // ══════════════════════════════════════════════════════════════
    // ── Rust conformance tests ───────────────────────────────────
    // ══════════════════════════════════════════════════════════════

    // ── Algorithm (Rust, RFC §synth-5-A) ───────────────────────────────

    forge_rust_algorithm_crc16: Document Rust "algorithm_crc16" => "algorithm_crc16.rs",

    /// RFC §synth-5-B B2-test-vector trunk: pin the Rust sidecar emit so the
    /// canonical `<sce:test-vector hex="313233343536373839" value="0x29B1"/>`
    /// row round-trips through cargo test. The sidecar is the second
    /// entry in the codegen output (the algorithm header stays byte-stable
    /// against its existing golden).
    forge_rust_algorithm_crc16_test_vector_sidecar:
        Vectors Rust "algorithm_crc16" => "algorithm_crc16_test.rs",

    /// RFC §synth-5-B B2-test-vector trunk: pin the C11 sidecar emit. Mirrors
    /// the Rust sidecar test above; the lone test-vector row aggregates
    /// into a `static inline int test_vector_algorithm_crc16(void)`
    /// helper that the conformance harness folds into `g_failures`.
    forge_c11_algorithm_crc16_test_vector_sidecar:
        Vectors C11 "algorithm_crc16" => "algorithm_crc16_test.c.h",

    // ── Transform (Rust) ─────────────────────────────────────────

    forge_rust_transform_temperature:
        Document Rust "transform_temperature" => "transform_temperature.rs",
    forge_rust_transform_multi_output:
        Document Rust "transform_multi_output" => "transform_multi_output.rs",
    forge_rust_transform_bitwise: Document Rust "transform_bitwise" => "transform_bitwise.rs",

    // ── Lookup (Rust) ────────────────────────────────────────────

    forge_rust_lookup_engine_status:
        Document Rust "lookup_engine_status" => "lookup_engine_status.rs",
    forge_rust_lookup_gear_position:
        Document Rust "lookup_gear_position" => "lookup_gear_position.rs",
    forge_rust_lookup_single_default:
        Document Rust "lookup_single_default" => "lookup_single_default.rs",
    forge_rust_lookup_alarm_code: Document Rust "lookup_alarm_code" => "lookup_alarm_code.rs",
    forge_rust_lookup_state_action: Document Rust "lookup_state_action" => "lookup_state_action.rs",
    forge_rust_lookup_unit_scale: Document Rust "lookup_unit_scale" => "lookup_unit_scale.rs",
    forge_rust_lookup_severity_default:
        Document Rust "lookup_severity_default" => "lookup_severity_default.rs",

    // ── Condition (Rust) ─────────────────────────────────────────

    forge_rust_condition_programming:
        Document Rust "condition_programming" => "condition_programming.rs",
    forge_rust_condition_threshold: Document Rust "condition_threshold" => "condition_threshold.rs",
    forge_rust_condition_range: Document Rust "condition_range" => "condition_range.rs",

    // ── Codec (Rust) ─────────────────────────────────────────────

    forge_rust_codec_simple_frame: Document Rust "codec_simple_frame" => "codec_simple_frame.rs",
    forge_rust_codec_little_endian: Document Rust "codec_little_endian" => "codec_little_endian.rs",
    forge_rust_codec_subbyte: Document Rust "codec_subbyte" => "codec_subbyte.rs",
    forge_rust_codec_tail: Document Rust "codec_tail" => "codec_tail.rs",
    forge_rust_codec_length_ref: Document Rust "codec_length_ref" => "codec_length_ref.rs",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs (Rust) ──

    forge_rust_codec_zenoh_close: Document Rust "codec_zenoh_close" => "codec_zenoh_close.rs",
    forge_rust_codec_zenoh_frame: Document Rust "codec_zenoh_frame" => "codec_zenoh_frame.rs",

    // ── RFC §synth-5-B cross-codec composition (Rust) ─────────────

    forge_rust_codec_zenoh_open_body:
        Document Rust "codec_zenoh_open_body" => "codec_zenoh_open_body.rs",
    forge_rust_codec_zenoh_init_body:
        Document Rust "codec_zenoh_init_body" => "codec_zenoh_init_body.rs",
    forge_rust_codec_zenoh_join: Document Rust "codec_zenoh_join" => "codec_zenoh_join.rs",
    forge_rust_codec_zenoh_fragment:
        Document Rust "codec_zenoh_fragment" => "codec_zenoh_fragment.rs",
    forge_rust_codec_zenoh_decl_final:
        Document Rust "codec_zenoh_decl_final" => "codec_zenoh_decl_final.rs",

    // ── RFC §synth-5-B dotted-path length-field (Rust) ────

    forge_rust_codec_length_ref_dotted_basic:
        Document Rust "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic.rs",
    forge_rust_codec_zenoh_scout: Document Rust "codec_zenoh_scout" => "codec_zenoh_scout.rs",

    // ── RFC §synth-5-B multi-bit + empty-codec (Rust) ─────────────

    forge_rust_codec_qos_byte: Document Rust "codec_qos_byte" => "codec_qos_byte.rs",
    forge_rust_codec_zenoh_keep_alive:
        Document Rust "codec_zenoh_keep_alive" => "codec_zenoh_keep_alive.rs",

    // ── RFC §synth-5-B flags primitive (Rust) ─────────────────────

    forge_rust_codec_flags_basic: Document Rust "codec_flags_basic" => "codec_flags_basic.rs",

    // ── RFC §synth-5-B present-if primitive (Rust) ───────────────

    forge_rust_codec_present_if_basic:
        Document Rust "codec_present_if_basic" => "codec_present_if_basic.rs",

    // ── RFC §synth-5-B present-if negation primitive (Rust) ──────

    forge_rust_codec_present_if_negation:
        Document Rust "codec_present_if_negation" => "codec_present_if_negation.rs",

    // ── RFC §synth-5-B present-if disjunction primitive (Rust) ──

    forge_rust_codec_present_if_disjunction:
        Document Rust "codec_present_if_disjunction" => "codec_present_if_disjunction.rs",

    // ── RFC §synth-5-B peek-byte primitive (Rust) ──

    forge_rust_codec_peek_arm_a: Document Rust "codec_peek_arm_a" => "codec_peek_arm_a.rs",
    forge_rust_codec_peek_arm_b: Document Rust "codec_peek_arm_b" => "codec_peek_arm_b.rs",
    forge_rust_codec_variant_peek_basic:
        Document Rust "codec_variant_peek_basic" => "codec_variant_peek_basic.rs",
    forge_rust_codec_zenoh_response:
        Document Rust "codec_zenoh_response" => "codec_zenoh_response.rs",

    // ── RFC §synth-5-B present-if + variable-length (Rust) ───────

    forge_rust_codec_present_if_tail:
        Document Rust "codec_present_if_tail" => "codec_present_if_tail.rs",
    forge_rust_codec_present_if_length_ref:
        Document Rust "codec_present_if_length_ref" => "codec_present_if_length_ref.rs",
    forge_rust_codec_present_if_vle:
        Document Rust "codec_present_if_vle" => "codec_present_if_vle.rs",

    // ── RFC §synth-5-B B2 repeat primitive (Rust, trunk) ──────────────

    forge_rust_codec_repeat_elem: Document Rust "codec_repeat_elem" => "codec_repeat_elem.rs",
    forge_rust_codec_repeat_basic: Document Rust "codec_repeat_basic" => "codec_repeat_basic.rs",
    forge_rust_codec_until_eof_basic:
        Document Rust "codec_until_eof_basic" => "codec_until_eof_basic.rs",
    forge_rust_codec_repeat_present_if_basic:
        Document Rust "codec_repeat_present_if_basic" => "codec_repeat_present_if_basic.rs",
    forge_rust_codec_zenoh_hello: Document Rust "codec_zenoh_hello" => "codec_zenoh_hello.rs",

    // Gated-String + length-ref family — see cpp registrations above for context.
    forge_rust_codec_present_if_string:
        Document Rust "codec_present_if_string" => "codec_present_if_string.rs",
    forge_rust_codec_zenoh_wireexpr:
        Document Rust "codec_zenoh_wireexpr" => "codec_zenoh_wireexpr.rs",
    forge_rust_codec_embed_basic: Document Rust "codec_embed_basic" => "codec_embed_basic.rs",
    forge_rust_codec_nested_body: Document Rust "codec_nested_body" => "codec_nested_body.rs",
    forge_rust_codec_nested_parent: Document Rust "codec_nested_parent" => "codec_nested_parent.rs",
    forge_rust_codec_zenoh_decl_kexpr:
        Document Rust "codec_zenoh_decl_kexpr" => "codec_zenoh_decl_kexpr.rs",
    forge_rust_codec_zenoh_decl_subscriber:
        Document Rust "codec_zenoh_decl_subscriber" => "codec_zenoh_decl_subscriber.rs",
    forge_rust_codec_zenoh_decl_queryable:
        Document Rust "codec_zenoh_decl_queryable" => "codec_zenoh_decl_queryable.rs",
    forge_rust_codec_zenoh_decl_token:
        Document Rust "codec_zenoh_decl_token" => "codec_zenoh_decl_token.rs",
    forge_rust_codec_zenoh_undecl_kexpr:
        Document Rust "codec_zenoh_undecl_kexpr" => "codec_zenoh_undecl_kexpr.rs",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    forge_rust_codec_zenoh_decl_ext_keyexpr_inner:
        Document Rust "codec_zenoh_decl_ext_keyexpr_inner" => "codec_zenoh_decl_ext_keyexpr_inner.rs",
    forge_rust_codec_zenoh_decl_ext_keyexpr:
        Document Rust "codec_zenoh_decl_ext_keyexpr" => "codec_zenoh_decl_ext_keyexpr.rs",
    forge_rust_codec_zenoh_undecl_subscriber:
        Document Rust "codec_zenoh_undecl_subscriber" => "codec_zenoh_undecl_subscriber.rs",
    forge_rust_codec_zenoh_undecl_queryable:
        Document Rust "codec_zenoh_undecl_queryable" => "codec_zenoh_undecl_queryable.rs",
    forge_rust_codec_zenoh_undecl_token:
        Document Rust "codec_zenoh_undecl_token" => "codec_zenoh_undecl_token.rs",
    forge_rust_codec_zenoh_source_info:
        Document Rust "codec_zenoh_source_info" => "codec_zenoh_source_info.rs",
    forge_rust_codec_zenoh_source_info_ext:
        Document Rust "codec_zenoh_source_info_ext" => "codec_zenoh_source_info_ext.rs",
    forge_rust_codec_zenoh_timestamp_ext:
        Document Rust "codec_zenoh_timestamp_ext" => "codec_zenoh_timestamp_ext.rs",

    // ── RFC §synth-5-B B4 applied codec shapes (Rust) ─────────────────

    forge_rust_codec_ext_timestamp: Document Rust "codec_ext_timestamp" => "codec_ext_timestamp.rs",
    forge_rust_codec_ext_attachment:
        Document Rust "codec_ext_attachment" => "codec_ext_attachment.rs",
    forge_rust_codec_ext_encoding_info:
        Document Rust "codec_ext_encoding_info" => "codec_ext_encoding_info.rs",

    // ── RFC §synth-5-B variant primitive (Rust trunk) ────────────

    forge_rust_codec_variant_session_open:
        Document Rust "codec_variant_session_open" => "codec_variant_session_open.rs",
    forge_rust_codec_variant_session_close:
        Document Rust "codec_variant_session_close" => "codec_variant_session_close.rs",
    forge_rust_codec_variant_dispatch:
        Document Rust "codec_variant_dispatch" => "codec_variant_dispatch.rs",
    forge_rust_codec_quic_varint_positions:
        Document Rust "codec_quic_varint_positions" => "codec_quic_varint_positions.rs",
    forge_rust_codec_transport_envelope:
        Document Rust "codec_transport_envelope" => "codec_transport_envelope.rs",

    /// RFC §synth-5-B parent-flags trunk (Rust): body codec with parent-flags dependency.
    /// Decode/encode signatures gain a `parent_flags: u8` parameter; body
    /// fields gated via `parent.<flag>` predicates emit
    /// `(parent_flags & 0x40) != 0` style bit-tests. Mirrors
    /// `_z_init_decode` upstream signature shape.
    forge_rust_codec_init_syn_body: Document Rust "codec_init_syn_body" => "codec_init_syn_body.rs",

    /// RFC §synth-5-B parent-flags trunk (Rust): variant parent threading carrier value.
    /// Each arm dispatches `Body::decode(cursor, header)` for arm bodies
    /// declaring `<sce:requires-parent-flags carrier="header">`; encode
    /// passes `body.encode(header)` symmetrically. Cross-codec validator
    /// confirms parent's flag layout matches the body's declared
    /// `<sce:flag name="S" bit="6"/>`.
    forge_rust_codec_init_syn_envelope:
        Document Rust "codec_init_syn_envelope" => "codec_init_syn_envelope.rs",

    /// RFC §synth-5-B gated VLE length-sibling (Rust): Init body cookie codec.
    /// `cookie_size` is `Option<u16>` (gated VLE u16); `cookie` is
    /// `Option<Vec<u8>>` (gated length-ref bytes). Helper emits
    /// `cookie_size.unwrap() as usize` inside the predicate's true-branch.
    forge_rust_codec_init_cookie_body:
        Document Rust "codec_init_cookie_body" => "codec_init_cookie_body.rs",

    /// RFC §synth-5-B length-arith (Rust): Scout/Hello/Init zid codec.
    /// `length-arith="+1"` lifts the byte count by one above the sibling's
    /// value: helper emits `(zid_len_m1 as usize).wrapping_add(1)` for
    /// decode; encode trusts `zid.len()` as the source of truth (author
    /// contract: `zid_len_m1 == zid.len() - 1`).
    forge_rust_codec_scout_zid_body:
        Document Rust "codec_scout_zid_body" => "codec_scout_zid_body.rs",

    // ── Transform (Go) ──────────────────────────────────────────

    forge_go_transform_temperature:
        Document Go "transform_temperature" => "transform_temperature.go",
    forge_go_transform_multi_output:
        Document Go "transform_multi_output" => "transform_multi_output.go",
    forge_go_transform_bitwise: Document Go "transform_bitwise" => "transform_bitwise.go",

    // ── Lookup (Go) ─────────────────────────────────────────────

    forge_go_lookup_engine_status: Document Go "lookup_engine_status" => "lookup_engine_status.go",
    forge_go_lookup_gear_position: Document Go "lookup_gear_position" => "lookup_gear_position.go",
    forge_go_lookup_single_default:
        Document Go "lookup_single_default" => "lookup_single_default.go",
    forge_go_lookup_alarm_code: Document Go "lookup_alarm_code" => "lookup_alarm_code.go",
    forge_go_lookup_state_action: Document Go "lookup_state_action" => "lookup_state_action.go",
    forge_go_lookup_unit_scale: Document Go "lookup_unit_scale" => "lookup_unit_scale.go",
    forge_go_lookup_severity_default:
        Document Go "lookup_severity_default" => "lookup_severity_default.go",

    // ── Condition (Go) ──────────────────────────────────────────

    forge_go_condition_programming:
        Document Go "condition_programming" => "condition_programming.go",
    forge_go_condition_threshold: Document Go "condition_threshold" => "condition_threshold.go",
    forge_go_condition_range: Document Go "condition_range" => "condition_range.go",

    // ── Codec (Go) ──────────────────────────────────────────────

    forge_go_codec_simple_frame: Document Go "codec_simple_frame" => "codec_simple_frame.go",
    forge_go_codec_little_endian: Document Go "codec_little_endian" => "codec_little_endian.go",
    forge_go_codec_subbyte: Document Go "codec_subbyte" => "codec_subbyte.go",
    forge_go_codec_tail: Document Go "codec_tail" => "codec_tail.go",
    forge_go_codec_length_ref: Document Go "codec_length_ref" => "codec_length_ref.go",
    forge_go_codec_vle_zint_u64: Document Go "codec_vle_zint_u64" => "codec_vle_zint_u64.go",
    forge_go_codec_quic_varint_positions:
        Document Go "codec_quic_varint_positions" => "codec_quic_varint_positions.go",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs (Go) ────

    forge_go_codec_zenoh_close: Document Go "codec_zenoh_close" => "codec_zenoh_close.go",
    forge_go_codec_zenoh_frame: Document Go "codec_zenoh_frame" => "codec_zenoh_frame.go",

    // ── RFC §synth-5-B cross-codec composition (Go) ───────────────

    forge_go_codec_zenoh_open_body:
        Document Go "codec_zenoh_open_body" => "codec_zenoh_open_body.go",
    forge_go_codec_zenoh_init_body:
        Document Go "codec_zenoh_init_body" => "codec_zenoh_init_body.go",
    forge_go_codec_zenoh_join: Document Go "codec_zenoh_join" => "codec_zenoh_join.go",
    forge_go_codec_zenoh_fragment: Document Go "codec_zenoh_fragment" => "codec_zenoh_fragment.go",
    forge_go_codec_zenoh_decl_final:
        Document Go "codec_zenoh_decl_final" => "codec_zenoh_decl_final.go",

    // ── RFC §synth-5-B dotted-path length-field (Go) ──────

    forge_go_codec_length_ref_dotted_basic:
        Document Go "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic.go",
    forge_go_codec_zenoh_scout: Document Go "codec_zenoh_scout" => "codec_zenoh_scout.go",

    // ── RFC §synth-5-B multi-bit + empty-codec (Go) ───────────────

    forge_go_codec_qos_byte: Document Go "codec_qos_byte" => "codec_qos_byte.go",
    forge_go_codec_zenoh_keep_alive:
        Document Go "codec_zenoh_keep_alive" => "codec_zenoh_keep_alive.go",

    // ── RFC §synth-5-B flags primitive (Go) ───────────────────────

    forge_go_codec_flags_basic: Document Go "codec_flags_basic" => "codec_flags_basic.go",

    // ── RFC §synth-5-B variant primitive (Go closure) ────────────

    forge_go_codec_variant_session_open:
        Document Go "codec_variant_session_open" => "codec_variant_session_open.go",
    forge_go_codec_variant_session_close:
        Document Go "codec_variant_session_close" => "codec_variant_session_close.go",
    forge_go_codec_variant_dispatch:
        Document Go "codec_variant_dispatch" => "codec_variant_dispatch.go",

    // ADR 0100 §3 on Go: a fixed flag folded into its carrier and a fixed field
    // read into a local the decode holds to its value, neither an element of the
    // value; the peek-byte parent whose arms' bodies fix the flag it reads; a
    // value of fixed elements alone; and a fixed field ahead of a variant.
    forge_go_codec_fixed: Document Go "codec_fixed" => "codec_fixed.go",
    forge_go_codec_fixed_other: Document Go "codec_fixed_other" => "codec_fixed_other.go",
    forge_go_codec_fixed_parent: Document Go "codec_fixed_parent" => "codec_fixed_parent.go",
    forge_go_codec_fixed_sync: Document Go "codec_fixed_sync" => "codec_fixed_sync.go",
    forge_go_codec_fixed_tagged: Document Go "codec_fixed_tagged" => "codec_fixed_tagged.go",

    // ADR 0100 §3 on Kotlin: the same five, each printed from its plan. The
    // value of fixed elements alone is a plain class, as Kotlin admits no data
    // class of no property.
    forge_kotlin_codec_fixed: Document Kotlin "codec_fixed" => "CodecFixed.kt",
    forge_kotlin_codec_fixed_other: Document Kotlin "codec_fixed_other" => "CodecFixedOther.kt",
    forge_kotlin_codec_fixed_parent: Document Kotlin "codec_fixed_parent" => "CodecFixedParent.kt",
    forge_kotlin_codec_fixed_sync: Document Kotlin "codec_fixed_sync" => "CodecFixedSync.kt",
    forge_kotlin_codec_fixed_tagged: Document Kotlin "codec_fixed_tagged" => "CodecFixedTagged.kt",

    // ADR 0100 §3 on Python: the same five, each printed from its plan. The
    // value of fixed elements alone is a dataclass of no field.
    forge_python_codec_fixed: Document Python "codec_fixed" => "codec_fixed.py",
    forge_python_codec_fixed_other: Document Python "codec_fixed_other" => "codec_fixed_other.py",
    forge_python_codec_fixed_parent:
        Document Python "codec_fixed_parent" => "codec_fixed_parent.py",
    forge_python_codec_fixed_sync: Document Python "codec_fixed_sync" => "codec_fixed_sync.py",
    forge_python_codec_fixed_tagged:
        Document Python "codec_fixed_tagged" => "codec_fixed_tagged.py",

    // ADR 0100 §1.1 and §1.2 on Go: a variant whose tag leaves flags out, an
    // import's dispatch at an arm and at the default arm, and the bodies the
    // fixtures hold.
    forge_go_codec_variant_tag_except:
        Document Go "codec_variant_tag_except" => "codec_variant_tag_except.go",
    forge_go_codec_variant_tag_except_plain:
        Document Go "codec_variant_tag_except_plain" => "codec_variant_tag_except_plain.go",
    forge_go_codec_variant_tag_except_chain:
        Document Go "codec_variant_tag_except_chain" => "codec_variant_tag_except_chain.go",
    forge_go_codec_variant_dispatch_at_arm:
        Document Go "codec_variant_dispatch_at_arm" => "codec_variant_dispatch_at_arm.go",
    forge_go_codec_variant_tag_except_unit:
        Document Go "codec_variant_tag_except_unit" => "codec_variant_tag_except_unit.go",
    forge_go_codec_variant_tag_except_qos:
        Document Go "codec_variant_tag_except_qos" => "codec_variant_tag_except_qos.go",
    forge_go_codec_variant_tag_except_node_id:
        Document Go "codec_variant_tag_except_node_id" => "codec_variant_tag_except_node_id.go",
    forge_go_codec_variant_tag_except_timestamp:
        Document Go "codec_variant_tag_except_timestamp" => "codec_variant_tag_except_timestamp.go",
    forge_go_codec_variant_tag_except_by_enc:
        Document Go "codec_variant_tag_except_by_enc" => "codec_variant_tag_except_by_enc.go",
    forge_go_codec_transport_envelope:
        Document Go "codec_transport_envelope" => "codec_transport_envelope.go",

    // ── RFC §synth-5-B present-if primitive (Go) ─────────────────

    forge_go_codec_present_if_basic:
        Document Go "codec_present_if_basic" => "codec_present_if_basic.go",

    // ── RFC §synth-5-B present-if negation primitive (Go) ────────

    forge_go_codec_present_if_negation:
        Document Go "codec_present_if_negation" => "codec_present_if_negation.go",

    // ── RFC §synth-5-B present-if disjunction primitive (Go) ──

    forge_go_codec_present_if_disjunction:
        Document Go "codec_present_if_disjunction" => "codec_present_if_disjunction.go",

    // ── RFC §synth-5-B peek-byte primitive (Go) ──

    forge_go_codec_peek_arm_a: Document Go "codec_peek_arm_a" => "codec_peek_arm_a.go",
    forge_go_codec_peek_arm_b: Document Go "codec_peek_arm_b" => "codec_peek_arm_b.go",
    forge_go_codec_variant_peek_basic:
        Document Go "codec_variant_peek_basic" => "codec_variant_peek_basic.go",
    forge_go_codec_zenoh_response: Document Go "codec_zenoh_response" => "codec_zenoh_response.go",

    // ── RFC §synth-5-B present-if + variable-length (Go) ─────────

    forge_go_codec_present_if_tail:
        Document Go "codec_present_if_tail" => "codec_present_if_tail.go",
    forge_go_codec_present_if_length_ref:
        Document Go "codec_present_if_length_ref" => "codec_present_if_length_ref.go",
    forge_go_codec_present_if_vle: Document Go "codec_present_if_vle" => "codec_present_if_vle.go",

    // ── RFC §synth-5-B B2 repeat primitive (Go, closure) ──────────────

    forge_go_codec_repeat_elem: Document Go "codec_repeat_elem" => "codec_repeat_elem.go",
    forge_go_codec_repeat_basic: Document Go "codec_repeat_basic" => "codec_repeat_basic.go",
    forge_go_codec_until_eof_basic:
        Document Go "codec_until_eof_basic" => "codec_until_eof_basic.go",
    forge_go_codec_repeat_present_if_basic:
        Document Go "codec_repeat_present_if_basic" => "codec_repeat_present_if_basic.go",
    forge_go_codec_zenoh_hello: Document Go "codec_zenoh_hello" => "codec_zenoh_hello.go",

    // Gated-String + length-ref family — see cpp registrations above for context.
    forge_go_codec_present_if_string:
        Document Go "codec_present_if_string" => "codec_present_if_string.go",
    forge_go_codec_zenoh_wireexpr: Document Go "codec_zenoh_wireexpr" => "codec_zenoh_wireexpr.go",
    forge_go_codec_embed_basic: Document Go "codec_embed_basic" => "codec_embed_basic.go",
    forge_go_codec_nested_body: Document Go "codec_nested_body" => "codec_nested_body.go",
    forge_go_codec_nested_parent: Document Go "codec_nested_parent" => "codec_nested_parent.go",
    forge_go_codec_zenoh_decl_kexpr:
        Document Go "codec_zenoh_decl_kexpr" => "codec_zenoh_decl_kexpr.go",
    forge_go_codec_zenoh_decl_subscriber:
        Document Go "codec_zenoh_decl_subscriber" => "codec_zenoh_decl_subscriber.go",
    forge_go_codec_zenoh_decl_queryable:
        Document Go "codec_zenoh_decl_queryable" => "codec_zenoh_decl_queryable.go",
    forge_go_codec_zenoh_decl_token:
        Document Go "codec_zenoh_decl_token" => "codec_zenoh_decl_token.go",
    forge_go_codec_zenoh_undecl_kexpr:
        Document Go "codec_zenoh_undecl_kexpr" => "codec_zenoh_undecl_kexpr.go",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    forge_go_codec_zenoh_decl_ext_keyexpr_inner:
        Document Go "codec_zenoh_decl_ext_keyexpr_inner" => "codec_zenoh_decl_ext_keyexpr_inner.go",
    forge_go_codec_zenoh_decl_ext_keyexpr:
        Document Go "codec_zenoh_decl_ext_keyexpr" => "codec_zenoh_decl_ext_keyexpr.go",
    forge_go_codec_zenoh_undecl_subscriber:
        Document Go "codec_zenoh_undecl_subscriber" => "codec_zenoh_undecl_subscriber.go",
    forge_go_codec_zenoh_undecl_queryable:
        Document Go "codec_zenoh_undecl_queryable" => "codec_zenoh_undecl_queryable.go",
    forge_go_codec_zenoh_undecl_token:
        Document Go "codec_zenoh_undecl_token" => "codec_zenoh_undecl_token.go",
    forge_go_codec_zenoh_source_info:
        Document Go "codec_zenoh_source_info" => "codec_zenoh_source_info.go",
    forge_go_codec_zenoh_source_info_ext:
        Document Go "codec_zenoh_source_info_ext" => "codec_zenoh_source_info_ext.go",
    forge_go_codec_zenoh_timestamp_ext:
        Document Go "codec_zenoh_timestamp_ext" => "codec_zenoh_timestamp_ext.go",

    // ── RFC §synth-5-B B4 applied codec shapes (Go) ───────────────────

    forge_go_codec_ext_timestamp: Document Go "codec_ext_timestamp" => "codec_ext_timestamp.go",
    forge_go_codec_ext_attachment: Document Go "codec_ext_attachment" => "codec_ext_attachment.go",
    forge_go_codec_ext_encoding_info:
        Document Go "codec_ext_encoding_info" => "codec_ext_encoding_info.go",

    // ── Algorithm (Go, RFC §synth-5-A — post-A6 matrix follow-up) ────

    /// RFC §synth-5-B B2-test-vector Go closure: the algorithm body itself
    /// stays byte-stable against its prior golden — the closure only
    /// adds a sidecar emission, so the primary algorithm output stays
    /// identical to the pre-test-vector form.
    forge_go_algorithm_crc16: Document Go "algorithm_crc16" => "algorithm_crc16.go",

    /// RFC §synth-5-B B2-test-vector Go closure: pin the per-fixture sidecar
    /// (`<snake>_test.go`) emitted next to the algorithm `.go` in the
    /// per-fixture package directory. Go's per-directory test
    /// discovery picks up `*_test.go` automatically; the existing
    /// recursive `go test ./conformance/...` pattern runs the per-
    /// fixture package tests without any harness scaffolding edits.
    forge_go_algorithm_crc16_test_vector_sidecar:
        Vectors Go "algorithm_crc16" => "algorithm_crc16_test.go",
    forge_go_algorithm_crc16_table:
        Document Go "algorithm_crc16_table" => "algorithm_crc16_table.go",
    forge_go_algorithm_const_fold_smoke:
        Document Go "algorithm_const_fold_smoke" => "algorithm_const_fold_smoke.go",

    // ── Transform (Python) ──────────────────────────────────────

    forge_python_transform_temperature:
        Document Python "transform_temperature" => "transform_temperature.py",
    forge_python_transform_multi_output:
        Document Python "transform_multi_output" => "transform_multi_output.py",
    forge_python_transform_bitwise: Document Python "transform_bitwise" => "transform_bitwise.py",

    // ── Lookup (Python) ─────────────────────────────────────────

    forge_python_lookup_engine_status:
        Document Python "lookup_engine_status" => "lookup_engine_status.py",
    forge_python_lookup_gear_position:
        Document Python "lookup_gear_position" => "lookup_gear_position.py",
    forge_python_lookup_single_default:
        Document Python "lookup_single_default" => "lookup_single_default.py",
    forge_python_lookup_alarm_code: Document Python "lookup_alarm_code" => "lookup_alarm_code.py",
    forge_python_lookup_state_action:
        Document Python "lookup_state_action" => "lookup_state_action.py",
    forge_python_lookup_unit_scale: Document Python "lookup_unit_scale" => "lookup_unit_scale.py",
    forge_python_lookup_severity_default:
        Document Python "lookup_severity_default" => "lookup_severity_default.py",

    // ── Condition (Python) ──────────────────────────────────────

    forge_python_condition_programming:
        Document Python "condition_programming" => "condition_programming.py",
    forge_python_condition_threshold:
        Document Python "condition_threshold" => "condition_threshold.py",
    forge_python_condition_range: Document Python "condition_range" => "condition_range.py",

    // ── Codec (Python) ──────────────────────────────────────────

    forge_python_codec_simple_frame:
        Document Python "codec_simple_frame" => "codec_simple_frame.py",
    forge_python_codec_little_endian:
        Document Python "codec_little_endian" => "codec_little_endian.py",
    forge_python_codec_subbyte: Document Python "codec_subbyte" => "codec_subbyte.py",
    forge_python_codec_tail: Document Python "codec_tail" => "codec_tail.py",
    forge_python_codec_length_ref: Document Python "codec_length_ref" => "codec_length_ref.py",
    forge_python_codec_vle_zint_u64:
        Document Python "codec_vle_zint_u64" => "codec_vle_zint_u64.py",
    forge_python_codec_quic_varint_positions:
        Document Python "codec_quic_varint_positions" => "codec_quic_varint_positions.py",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs (Python) ─

    forge_python_codec_zenoh_close: Document Python "codec_zenoh_close" => "codec_zenoh_close.py",
    forge_python_codec_zenoh_frame: Document Python "codec_zenoh_frame" => "codec_zenoh_frame.py",

    // ── RFC §synth-5-B cross-codec composition (Python) ───────────

    forge_python_codec_zenoh_open_body:
        Document Python "codec_zenoh_open_body" => "codec_zenoh_open_body.py",
    forge_python_codec_zenoh_init_body:
        Document Python "codec_zenoh_init_body" => "codec_zenoh_init_body.py",
    forge_python_codec_zenoh_join: Document Python "codec_zenoh_join" => "codec_zenoh_join.py",
    forge_python_codec_zenoh_fragment:
        Document Python "codec_zenoh_fragment" => "codec_zenoh_fragment.py",
    forge_python_codec_zenoh_decl_final:
        Document Python "codec_zenoh_decl_final" => "codec_zenoh_decl_final.py",

    // ── RFC §synth-5-B dotted-path length-field (Python) ──

    forge_python_codec_length_ref_dotted_basic:
        Document Python "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic.py",
    forge_python_codec_zenoh_scout: Document Python "codec_zenoh_scout" => "codec_zenoh_scout.py",

    // ── RFC §synth-5-B multi-bit + empty-codec (Python) ───────────

    forge_python_codec_qos_byte: Document Python "codec_qos_byte" => "codec_qos_byte.py",
    forge_python_codec_zenoh_keep_alive:
        Document Python "codec_zenoh_keep_alive" => "codec_zenoh_keep_alive.py",

    // ── RFC §synth-5-B flags primitive (Python) ───────────────────

    forge_python_codec_flags_basic: Document Python "codec_flags_basic" => "codec_flags_basic.py",

    // ── RFC §synth-5-B variant primitive (Python closure) ────────

    forge_python_codec_variant_session_open:
        Document Python "codec_variant_session_open" => "codec_variant_session_open.py",
    forge_python_codec_variant_session_close:
        Document Python "codec_variant_session_close" => "codec_variant_session_close.py",
    forge_python_codec_variant_dispatch:
        Document Python "codec_variant_dispatch" => "codec_variant_dispatch.py",
    forge_python_codec_transport_envelope:
        Document Python "codec_transport_envelope" => "codec_transport_envelope.py",

    // ── RFC §synth-5-B present-if primitive (Python) ─────────────

    forge_python_codec_present_if_basic:
        Document Python "codec_present_if_basic" => "codec_present_if_basic.py",

    // ── RFC §synth-5-B present-if negation primitive (Python) ────

    forge_python_codec_present_if_negation:
        Document Python "codec_present_if_negation" => "codec_present_if_negation.py",

    // ── RFC §synth-5-B present-if disjunction primitive (Python) ──

    forge_python_codec_present_if_disjunction:
        Document Python "codec_present_if_disjunction" => "codec_present_if_disjunction.py",

    // ── RFC §synth-5-B peek-byte primitive (Python) ──

    forge_python_codec_peek_arm_a: Document Python "codec_peek_arm_a" => "codec_peek_arm_a.py",
    forge_python_codec_peek_arm_b: Document Python "codec_peek_arm_b" => "codec_peek_arm_b.py",
    forge_python_codec_variant_peek_basic:
        Document Python "codec_variant_peek_basic" => "codec_variant_peek_basic.py",
    forge_python_codec_zenoh_response:
        Document Python "codec_zenoh_response" => "codec_zenoh_response.py",

    // ── RFC §synth-5-B present-if + variable-length (Python) ─────

    forge_python_codec_present_if_tail:
        Document Python "codec_present_if_tail" => "codec_present_if_tail.py",
    forge_python_codec_present_if_length_ref:
        Document Python "codec_present_if_length_ref" => "codec_present_if_length_ref.py",
    forge_python_codec_present_if_vle:
        Document Python "codec_present_if_vle" => "codec_present_if_vle.py",

    // ── RFC §synth-5-B B2 repeat primitive (Python, final closure) ────

    forge_python_codec_repeat_elem: Document Python "codec_repeat_elem" => "codec_repeat_elem.py",
    forge_python_codec_repeat_basic:
        Document Python "codec_repeat_basic" => "codec_repeat_basic.py",
    forge_python_codec_until_eof_basic:
        Document Python "codec_until_eof_basic" => "codec_until_eof_basic.py",
    forge_python_codec_repeat_present_if_basic:
        Document Python "codec_repeat_present_if_basic" => "codec_repeat_present_if_basic.py",
    forge_python_codec_zenoh_hello: Document Python "codec_zenoh_hello" => "codec_zenoh_hello.py",

    // Gated-String + length-ref family — see cpp registrations above for context.
    forge_python_codec_present_if_string:
        Document Python "codec_present_if_string" => "codec_present_if_string.py",
    forge_python_codec_zenoh_wireexpr:
        Document Python "codec_zenoh_wireexpr" => "codec_zenoh_wireexpr.py",
    forge_python_codec_embed_basic: Document Python "codec_embed_basic" => "codec_embed_basic.py",
    forge_python_codec_nested_body: Document Python "codec_nested_body" => "codec_nested_body.py",
    forge_python_codec_nested_parent:
        Document Python "codec_nested_parent" => "codec_nested_parent.py",
    forge_python_codec_zenoh_decl_kexpr:
        Document Python "codec_zenoh_decl_kexpr" => "codec_zenoh_decl_kexpr.py",
    forge_python_codec_zenoh_decl_subscriber:
        Document Python "codec_zenoh_decl_subscriber" => "codec_zenoh_decl_subscriber.py",
    forge_python_codec_zenoh_decl_queryable:
        Document Python "codec_zenoh_decl_queryable" => "codec_zenoh_decl_queryable.py",
    forge_python_codec_zenoh_decl_token:
        Document Python "codec_zenoh_decl_token" => "codec_zenoh_decl_token.py",
    forge_python_codec_zenoh_undecl_kexpr:
        Document Python "codec_zenoh_undecl_kexpr" => "codec_zenoh_undecl_kexpr.py",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    forge_python_codec_zenoh_decl_ext_keyexpr_inner:
        Document Python "codec_zenoh_decl_ext_keyexpr_inner" => "codec_zenoh_decl_ext_keyexpr_inner.py",
    forge_python_codec_zenoh_decl_ext_keyexpr:
        Document Python "codec_zenoh_decl_ext_keyexpr" => "codec_zenoh_decl_ext_keyexpr.py",
    forge_python_codec_zenoh_undecl_subscriber:
        Document Python "codec_zenoh_undecl_subscriber" => "codec_zenoh_undecl_subscriber.py",
    forge_python_codec_zenoh_undecl_queryable:
        Document Python "codec_zenoh_undecl_queryable" => "codec_zenoh_undecl_queryable.py",
    forge_python_codec_zenoh_undecl_token:
        Document Python "codec_zenoh_undecl_token" => "codec_zenoh_undecl_token.py",
    forge_python_codec_zenoh_source_info:
        Document Python "codec_zenoh_source_info" => "codec_zenoh_source_info.py",
    forge_python_codec_zenoh_source_info_ext:
        Document Python "codec_zenoh_source_info_ext" => "codec_zenoh_source_info_ext.py",
    forge_python_codec_zenoh_timestamp_ext:
        Document Python "codec_zenoh_timestamp_ext" => "codec_zenoh_timestamp_ext.py",

    // ── RFC §synth-5-B B4 applied codec shapes (Python) ───────────────

    forge_python_codec_ext_timestamp:
        Document Python "codec_ext_timestamp" => "codec_ext_timestamp.py",
    forge_python_codec_ext_attachment:
        Document Python "codec_ext_attachment" => "codec_ext_attachment.py",
    forge_python_codec_ext_encoding_info:
        Document Python "codec_ext_encoding_info" => "codec_ext_encoding_info.py",

    // ── Algorithm (Python, RFC §synth-5-A — post-A6 matrix follow-up) ─

    /// RFC §synth-5-B B2-test-vector Python closure (final): the algorithm
    /// body itself stays byte-stable against its prior golden — the
    /// closure only adds a sidecar emission, so the primary algorithm
    /// output stays identical to the pre-test-vector form.
    forge_python_algorithm_crc16: Document Python "algorithm_crc16" => "algorithm_crc16.py",

    /// RFC §synth-5-B B2-test-vector Python closure (final): pin the
    /// per-fixture sidecar (`<snake>_test.py`) emitted next to the
    /// algorithm `.py` in the conformance_generated dir. The harness
    /// module re-exports the `<Pascal>TestVectors(unittest.TestCase)`
    /// class so pytest discovery picks it up via the existing
    /// `import *` shim at
    /// `backends/python/forge-runtime/tests/test_numerical_conformance.py`.
    forge_python_algorithm_crc16_test_vector_sidecar:
        Vectors Python "algorithm_crc16" => "algorithm_crc16_test.py",
    forge_python_algorithm_crc16_table:
        Document Python "algorithm_crc16_table" => "algorithm_crc16_table.py",
    forge_python_algorithm_const_fold_smoke:
        Document Python "algorithm_const_fold_smoke" => "algorithm_const_fold_smoke.py",

    // ── Codec (C11) ─────────────────────────────────────────────

    forge_c11_codec_simple_frame: Document C11 "codec_simple_frame" => "codec_simple_frame.c.h",
    forge_c11_codec_little_endian: Document C11 "codec_little_endian" => "codec_little_endian.c.h",
    forge_c11_codec_subbyte: Document C11 "codec_subbyte" => "codec_subbyte.c.h",
    forge_c11_codec_tail: Document C11 "codec_tail" => "codec_tail.c.h",
    forge_c11_codec_length_ref: Document C11 "codec_length_ref" => "codec_length_ref.c.h",
    forge_c11_codec_vle_zint_u64: Document C11 "codec_vle_zint_u64" => "codec_vle_zint_u64.c.h",
    forge_c11_codec_quic_varint_positions:
        Document C11 "codec_quic_varint_positions" => "codec_quic_varint_positions.c.h",

    // ── RFC §synth-5-B item B5 Zenoh transport-message body codecs (C11) ───

    forge_c11_codec_zenoh_close: Document C11 "codec_zenoh_close" => "codec_zenoh_close.c.h",
    forge_c11_codec_zenoh_frame: Document C11 "codec_zenoh_frame" => "codec_zenoh_frame.c.h",

    // ── RFC §synth-5-B cross-codec composition (C11) ──────────────

    forge_c11_codec_zenoh_open_body:
        Document C11 "codec_zenoh_open_body" => "codec_zenoh_open_body.c.h",
    forge_c11_codec_zenoh_init_body:
        Document C11 "codec_zenoh_init_body" => "codec_zenoh_init_body.c.h",
    forge_c11_codec_zenoh_join: Document C11 "codec_zenoh_join" => "codec_zenoh_join.c.h",
    forge_c11_codec_zenoh_fragment:
        Document C11 "codec_zenoh_fragment" => "codec_zenoh_fragment.c.h",
    forge_c11_codec_zenoh_decl_final:
        Document C11 "codec_zenoh_decl_final" => "codec_zenoh_decl_final.c.h",

    // ── RFC §synth-5-B dotted-path length-field (C11) ─────

    forge_c11_codec_length_ref_dotted_basic:
        Document C11 "codec_length_ref_dotted_basic" => "codec_length_ref_dotted_basic.c.h",
    forge_c11_codec_zenoh_scout: Document C11 "codec_zenoh_scout" => "codec_zenoh_scout.c.h",

    // ── RFC §synth-5-B string primitive (C11) ───────────

    forge_c11_codec_zenoh_locator: Document C11 "codec_zenoh_locator" => "codec_zenoh_locator.c.h",

    // ── RFC §synth-5-B recursive variant body (C11) ─────

    forge_c11_codec_zenoh_put: Document C11 "codec_zenoh_put" => "codec_zenoh_put.c.h",
    forge_c11_codec_zenoh_del: Document C11 "codec_zenoh_del" => "codec_zenoh_del.c.h",
    forge_c11_codec_zenoh_push_body:
        Document C11 "codec_zenoh_push_body" => "codec_zenoh_push_body.c.h",
    forge_c11_codec_zenoh_push: Document C11 "codec_zenoh_push" => "codec_zenoh_push.c.h",

    // ── RFC §synth-5-B multi-bit + empty-codec (C11) ──────────────

    forge_c11_codec_qos_byte: Document C11 "codec_qos_byte" => "codec_qos_byte.c.h",
    forge_c11_codec_zenoh_keep_alive:
        Document C11 "codec_zenoh_keep_alive" => "codec_zenoh_keep_alive.c.h",

    // ── RFC §synth-5-B flags primitive (C11) ──────────────────────

    forge_c11_codec_flags_basic: Document C11 "codec_flags_basic" => "codec_flags_basic.c.h",

    // ── RFC §synth-5-B variant primitive (C11 closure) ───────────

    forge_c11_codec_variant_session_open:
        Document C11 "codec_variant_session_open" => "codec_variant_session_open.c.h",
    forge_c11_codec_variant_session_close:
        Document C11 "codec_variant_session_close" => "codec_variant_session_close.c.h",
    forge_c11_codec_variant_dispatch:
        Document C11 "codec_variant_dispatch" => "codec_variant_dispatch.c.h",

    // ADR 0100 §3 on C11: a fixed flag folded into its carrier and a fixed VLE
    // field read into a local, neither a member of the value.
    forge_c11_codec_fixed: Document C11 "codec_fixed" => "codec_fixed.c.h",

    // ADR 0100 §3 on C11: the same in a layout whose fields lie at their bytes.
    forge_c11_codec_fixed_other: Document C11 "codec_fixed_other" => "codec_fixed_other.c.h",

    // ADR 0100 §3 on C11: the peek-byte parent whose arms' bodies fix the flag it
    // reads.
    forge_c11_codec_fixed_parent: Document C11 "codec_fixed_parent" => "codec_fixed_parent.c.h",

    // ADR 0100 §3 on C11: a value of fixed elements alone, which holds the
    // placeholder a struct of no member needs.
    forge_c11_codec_fixed_sync: Document C11 "codec_fixed_sync" => "codec_fixed_sync.c.h",

    // ADR 0100 §3 on C11: a fixed field ahead of a variant, held before the tag.
    forge_c11_codec_fixed_tagged: Document C11 "codec_fixed_tagged" => "codec_fixed_tagged.c.h",

    // ADR 0100 §1.1 and §1.2 on C11: a variant whose tag leaves flags out, an
    // import's dispatch at an arm and at the default arm, and the bodies they hold.
    forge_c11_codec_variant_tag_except:
        Document C11 "codec_variant_tag_except" => "codec_variant_tag_except.c.h",
    forge_c11_codec_variant_tag_except_plain:
        Document C11 "codec_variant_tag_except_plain" => "codec_variant_tag_except_plain.c.h",
    forge_c11_codec_variant_tag_except_chain:
        Document C11 "codec_variant_tag_except_chain" => "codec_variant_tag_except_chain.c.h",
    forge_c11_codec_variant_dispatch_at_arm:
        Document C11 "codec_variant_dispatch_at_arm" => "codec_variant_dispatch_at_arm.c.h",
    forge_c11_codec_variant_tag_except_unit:
        Document C11 "codec_variant_tag_except_unit" => "codec_variant_tag_except_unit.c.h",
    forge_c11_codec_variant_tag_except_qos:
        Document C11 "codec_variant_tag_except_qos" => "codec_variant_tag_except_qos.c.h",
    forge_c11_codec_variant_tag_except_node_id:
        Document C11 "codec_variant_tag_except_node_id" => "codec_variant_tag_except_node_id.c.h",
    forge_c11_codec_variant_tag_except_timestamp:
        Document C11 "codec_variant_tag_except_timestamp" => "codec_variant_tag_except_timestamp.c.h",
    forge_c11_codec_variant_tag_except_by_enc:
        Document C11 "codec_variant_tag_except_by_enc" => "codec_variant_tag_except_by_enc.c.h",
    forge_c11_codec_transport_envelope:
        Document C11 "codec_transport_envelope" => "codec_transport_envelope.c.h",

    // ── RFC §synth-5-B present-if primitive (C11) ────────────────

    forge_c11_codec_present_if_basic:
        Document C11 "codec_present_if_basic" => "codec_present_if_basic.c.h",

    // ── RFC §synth-5-B present-if negation primitive (C11) ───────

    forge_c11_codec_present_if_negation:
        Document C11 "codec_present_if_negation" => "codec_present_if_negation.c.h",

    // ── RFC §synth-5-B present-if disjunction primitive (C11) ──

    forge_c11_codec_present_if_disjunction:
        Document C11 "codec_present_if_disjunction" => "codec_present_if_disjunction.c.h",

    // ── RFC §synth-5-B peek-byte primitive (C11) ──

    forge_c11_codec_peek_arm_a: Document C11 "codec_peek_arm_a" => "codec_peek_arm_a.c.h",
    forge_c11_codec_peek_arm_b: Document C11 "codec_peek_arm_b" => "codec_peek_arm_b.c.h",
    forge_c11_codec_variant_peek_basic:
        Document C11 "codec_variant_peek_basic" => "codec_variant_peek_basic.c.h",
    forge_c11_codec_zenoh_response:
        Document C11 "codec_zenoh_response" => "codec_zenoh_response.c.h",

    // ── RFC §synth-5-B present-if + variable-length (C11) ────────

    forge_c11_codec_present_if_tail:
        Document C11 "codec_present_if_tail" => "codec_present_if_tail.c.h",
    forge_c11_codec_present_if_length_ref:
        Document C11 "codec_present_if_length_ref" => "codec_present_if_length_ref.c.h",
    forge_c11_codec_present_if_vle:
        Document C11 "codec_present_if_vle" => "codec_present_if_vle.c.h",

    // ── RFC §synth-5-B B2 repeat primitive (C11, closure) ─────────────

    forge_c11_codec_repeat_elem: Document C11 "codec_repeat_elem" => "codec_repeat_elem.c.h",
    forge_c11_codec_repeat_basic: Document C11 "codec_repeat_basic" => "codec_repeat_basic.c.h",
    forge_c11_codec_until_eof_basic:
        Document C11 "codec_until_eof_basic" => "codec_until_eof_basic.c.h",
    forge_c11_codec_repeat_present_if_basic:
        Document C11 "codec_repeat_present_if_basic" => "codec_repeat_present_if_basic.c.h",
    forge_c11_codec_zenoh_hello: Document C11 "codec_zenoh_hello" => "codec_zenoh_hello.c.h",

    // Gated-String + length-ref family — see cpp registrations above for context.
    forge_c11_codec_present_if_string:
        Document C11 "codec_present_if_string" => "codec_present_if_string.c.h",
    forge_c11_codec_zenoh_wireexpr:
        Document C11 "codec_zenoh_wireexpr" => "codec_zenoh_wireexpr.c.h",
    forge_c11_codec_embed_basic: Document C11 "codec_embed_basic" => "codec_embed_basic.c.h",
    forge_c11_codec_nested_body: Document C11 "codec_nested_body" => "codec_nested_body.c.h",
    forge_c11_codec_nested_parent: Document C11 "codec_nested_parent" => "codec_nested_parent.c.h",
    forge_c11_codec_zenoh_decl_kexpr:
        Document C11 "codec_zenoh_decl_kexpr" => "codec_zenoh_decl_kexpr.c.h",
    forge_c11_codec_zenoh_decl_subscriber:
        Document C11 "codec_zenoh_decl_subscriber" => "codec_zenoh_decl_subscriber.c.h",
    forge_c11_codec_zenoh_decl_queryable:
        Document C11 "codec_zenoh_decl_queryable" => "codec_zenoh_decl_queryable.c.h",
    forge_c11_codec_zenoh_decl_token:
        Document C11 "codec_zenoh_decl_token" => "codec_zenoh_decl_token.c.h",
    forge_c11_codec_zenoh_undecl_kexpr:
        Document C11 "codec_zenoh_undecl_kexpr" => "codec_zenoh_undecl_kexpr.c.h",

    // ── RFC §synth-5-B — TLV envelope foundation ────
    forge_c11_codec_zenoh_decl_ext_keyexpr_inner:
        Document C11 "codec_zenoh_decl_ext_keyexpr_inner" => "codec_zenoh_decl_ext_keyexpr_inner.c.h",
    forge_c11_codec_zenoh_decl_ext_keyexpr:
        Document C11 "codec_zenoh_decl_ext_keyexpr" => "codec_zenoh_decl_ext_keyexpr.c.h",
    forge_c11_codec_zenoh_undecl_subscriber:
        Document C11 "codec_zenoh_undecl_subscriber" => "codec_zenoh_undecl_subscriber.c.h",
    forge_c11_codec_zenoh_undecl_queryable:
        Document C11 "codec_zenoh_undecl_queryable" => "codec_zenoh_undecl_queryable.c.h",
    forge_c11_codec_zenoh_undecl_token:
        Document C11 "codec_zenoh_undecl_token" => "codec_zenoh_undecl_token.c.h",
    forge_c11_codec_zenoh_source_info:
        Document C11 "codec_zenoh_source_info" => "codec_zenoh_source_info.c.h",
    forge_c11_codec_zenoh_source_info_ext:
        Document C11 "codec_zenoh_source_info_ext" => "codec_zenoh_source_info_ext.c.h",
    forge_c11_codec_zenoh_timestamp_ext:
        Document C11 "codec_zenoh_timestamp_ext" => "codec_zenoh_timestamp_ext.c.h",

    // ── RFC §synth-5-B B3 TLV chain primitive (C11, trunk) ────────────
    // `codec_tlv_chain_basic` declares a uint8 header_flags then a TLV
    // chain bounded at max-depth=8. Each entry
    // is `codec_tlv_entry` (id+len+value, §synth-5-B). MCU-class —
    // only Rust + C11 emit; cpp/kotlin/go/python typed-reject in
    // render_codec via the codec-content MCU gate. The entry body codec
    // `codec_tlv_entry` is plain (no MCU-only sub-features) so it ships
    // on all 6 backends — only the *parent* containing the tlv-chain
    // field is MCU-only.

    forge_c11_codec_tlv_entry: Document C11 "codec_tlv_entry" => "codec_tlv_entry.c.h",
    forge_c11_codec_tlv_chain_basic:
        Document C11 "codec_tlv_chain_basic" => "codec_tlv_chain_basic.c.h",

    // ── RFC §synth-5-B — TLV chain entry body keyed by carrier bits ─
    // `codec_zenoh_ext_envelope` carries a `<sce:tlv-chain>` of
    // variant-bodied `codec_zenoh_ext_entry` entries. C11 trunk pins:
    //   - the envelope's MAX_BYTES = `1 + max_depth * entry_max` (345 =
    //     1 + 8*43) — proves the transitive recursive max-bytes
    //     enrichment kicks in for variant-bearing imports
    //   - the entry's tagged-union body slot fits the chain's fixed-array
    //     `extensions[max_depth]` slot since each variant arm body is
    //     itself bounded (Unit=0, ZInt=10, ZBuf=42)
    //   - the chain decode/encode loop calls
    //     `codec_zenoh_ext_entry_decode(cursor, &out->extensions[idx])`
    //     unchanged from `codec_tlv_chain_basic`'s shape — the
    //     variant-aware dispatch is internal to the entry codec.

    forge_c11_codec_zenoh_ext_unit:
        Document C11 "codec_zenoh_ext_unit" => "codec_zenoh_ext_unit.c.h",
    forge_c11_codec_zenoh_ext_zint:
        Document C11 "codec_zenoh_ext_zint" => "codec_zenoh_ext_zint.c.h",
    forge_c11_codec_zenoh_ext_zbuf:
        Document C11 "codec_zenoh_ext_zbuf" => "codec_zenoh_ext_zbuf.c.h",
    forge_c11_codec_zenoh_ext_entry:
        Document C11 "codec_zenoh_ext_entry" => "codec_zenoh_ext_entry.c.h",
    forge_c11_codec_zenoh_ext_envelope:
        Document C11 "codec_zenoh_ext_envelope" => "codec_zenoh_ext_envelope.c.h",

    // ── RFC §synth-5-B B3 DMA alignment primitive (C11, trunk) ────────
    // `codec_dma_aligned_basic` declares msg_id + reserved at bytes 0-1
    // then a tail-bytes aligned_payload at byte 32 with
    // sce:dma-burst-align="32". Codegen emits a `_Static_assert` on the
    // literal byte offset (drift detection) + `memset(r.bytes, 0,
    // sizeof(r.bytes))` at encode start so the 30 padding bytes between
    // the prefix and the aligned field land as deterministic zeros on
    // the wire. MCU-class — same gate rejects cpp/kotlin/go/python.

    forge_c11_codec_dma_aligned_basic:
        Document C11 "codec_dma_aligned_basic" => "codec_dma_aligned_basic.c.h",

    // ── RFC §synth-5-B B4 applied codec shapes (C11) ──────────────────

    forge_c11_codec_ext_timestamp: Document C11 "codec_ext_timestamp" => "codec_ext_timestamp.c.h",
    forge_c11_codec_ext_attachment:
        Document C11 "codec_ext_attachment" => "codec_ext_attachment.c.h",
    forge_c11_codec_ext_encoding_info:
        Document C11 "codec_ext_encoding_info" => "codec_ext_encoding_info.c.h",

    // ── Crossfile codec (C11) ───────────────────────────────────

    forge_c11_crossfile_procedure_codec:
        Document C11 "crossfile_procedure_codec" => "crossfile_procedure_codec.c.h",
    forge_c11_crossfile_procedure_codec_mutate:
        Document C11 "crossfile_procedure_codec_mutate" => "crossfile_procedure_codec_mutate.c.h",
    forge_c11_crossfile_procedure_filter:
        Document C11 "crossfile_procedure_filter" => "crossfile_procedure_filter.c.h",
    forge_c11_crossfile_validator_codec:
        Document C11 "crossfile_validator_codec" => "crossfile_validator_codec.c.h",
    forge_c11_crossfile_validator_filter:
        Document C11 "crossfile_validator_filter" => "crossfile_validator_filter.c.h",
    forge_c11_crossfile_validator_transform:
        Document C11 "crossfile_validator_transform" => "crossfile_validator_transform.c.h",
    forge_c11_crossfile_validator_transform_widening:
        Document C11 "crossfile_validator_transform_widening" => "crossfile_validator_transform_widening.c.h",
    forge_c11_crossfile_validator_condition:
        Document C11 "crossfile_validator_condition" => "crossfile_validator_condition.c.h",
    forge_c11_crossfile_validator_lookup:
        Document C11 "crossfile_validator_lookup" => "crossfile_validator_lookup.c.h",
    forge_c11_crossfile_validator_interpolation:
        Document C11 "crossfile_validator_interpolation" => "crossfile_validator_interpolation.c.h",

    // ── Transform (C11) ──────────────────────────────────────────

    forge_c11_transform_temperature:
        Document C11 "transform_temperature" => "transform_temperature.c.h",
    forge_c11_transform_multi_output:
        Document C11 "transform_multi_output" => "transform_multi_output.c.h",
    forge_c11_transform_bitwise: Document C11 "transform_bitwise" => "transform_bitwise.c.h",

    // ── Lookup (C11) ─────────────────────────────────────────────

    forge_c11_lookup_engine_status:
        Document C11 "lookup_engine_status" => "lookup_engine_status.c.h",
    forge_c11_lookup_alarm_code: Document C11 "lookup_alarm_code" => "lookup_alarm_code.c.h",
    forge_c11_lookup_state_action: Document C11 "lookup_state_action" => "lookup_state_action.c.h",
    forge_c11_lookup_unit_scale: Document C11 "lookup_unit_scale" => "lookup_unit_scale.c.h",
    forge_c11_lookup_severity_default:
        Document C11 "lookup_severity_default" => "lookup_severity_default.c.h",

    // ── Condition (C11) ──────────────────────────────────────────

    forge_c11_condition_programming:
        Document C11 "condition_programming" => "condition_programming.c.h",
    forge_c11_condition_threshold: Document C11 "condition_threshold" => "condition_threshold.c.h",
    forge_c11_condition_range: Document C11 "condition_range" => "condition_range.c.h",

    // ── Validator (C11) ──────────────────────────────────────────

    forge_c11_validator_rpm_check: Document C11 "validator_rpm_check" => "validator_rpm_check.c.h",
    forge_c11_validator_range_only:
        Document C11 "validator_range_only" => "validator_range_only.c.h",
    forge_c11_validator_signed_roc:
        Document C11 "validator_signed_roc" => "validator_signed_roc.c.h",
    forge_c11_validator_plausibility_only:
        Document C11 "validator_plausibility_only" => "validator_plausibility_only.c.h",

    // ── Procedure (C11) ──────────────────────────────────────────

    forge_c11_procedure_startup_check:
        Document C11 "procedure_startup_check" => "procedure_startup_check.c.h",
    forge_c11_procedure_linear: Document C11 "procedure_linear" => "procedure_linear.c.h",
    forge_c11_procedure_diamond: Document C11 "procedure_diamond" => "procedure_diamond.c.h",
    forge_c11_procedure_security_access:
        Document C11 "procedure_security_access" => "procedure_security_access.c.h",

    // ── Interpolation (C11) ──────────────────────────────────────

    forge_c11_interpolation_1d_linear:
        Document C11 "interpolation_1d_linear" => "interpolation_1d_linear.c.h",
    forge_c11_interpolation_2d_bilinear:
        Document C11 "interpolation_2d_bilinear" => "interpolation_2d_bilinear.c.h",

    // ── Filter (C11) ─────────────────────────────────────────────

    forge_c11_filter_moving_average:
        Document C11 "filter_moving_average" => "filter_moving_average.c.h",
    forge_c11_filter_low_pass: Document C11 "filter_low_pass" => "filter_low_pass.c.h",
    forge_c11_filter_debounce: Document C11 "filter_debounce" => "filter_debounce.c.h",

    // ── Observer (C11) ───────────────────────────────────────────

    forge_c11_observer_coolant: Document C11 "observer_coolant" => "observer_coolant.c.h",

    // ── Timer (C11) ──────────────────────────────────────────────

    forge_c11_timer_diag_scheduler:
        Document C11 "timer_diag_scheduler" => "timer_diag_scheduler.c.h",

    // ── Algorithm (C11, RFC §synth-5-A — item A5 closes the §synth-5-J-4 matrix) ──

    forge_c11_algorithm_crc16: Document C11 "algorithm_crc16" => "algorithm_crc16.c.h",
    forge_c11_algorithm_crc16_table:
        Document C11 "algorithm_crc16_table" => "algorithm_crc16_table.c.h",
    forge_c11_algorithm_const_fold_smoke:
        Document C11 "algorithm_const_fold_smoke" => "algorithm_const_fold_smoke.c.h",

    // ── Validator conformance (C++) ──────────────────────────────

    forge_validator_rpm_check: Document Cpp "validator_rpm_check" => "validator_rpm_check.h",
    forge_validator_range_only: Document Cpp "validator_range_only" => "validator_range_only.h",
    forge_validator_signed_roc: Document Cpp "validator_signed_roc" => "validator_signed_roc.h",
    forge_validator_plausibility_only:
        Document Cpp "validator_plausibility_only" => "validator_plausibility_only.h",

    // ── Validator conformance (Kotlin) ──────────────────────────

    forge_kotlin_validator_rpm_check:
        Document Kotlin "validator_rpm_check" => "ValidatorRpmCheck.kt",
    forge_kotlin_validator_range_only:
        Document Kotlin "validator_range_only" => "ValidatorRangeOnly.kt",
    forge_kotlin_validator_signed_roc:
        Document Kotlin "validator_signed_roc" => "ValidatorSignedRoc.kt",
    forge_kotlin_validator_plausibility_only:
        Document Kotlin "validator_plausibility_only" => "ValidatorPlausibilityOnly.kt",

    // ── Validator conformance (Rust) ────────────────────────────

    forge_rust_validator_rpm_check: Document Rust "validator_rpm_check" => "validator_rpm_check.rs",
    forge_rust_validator_range_only:
        Document Rust "validator_range_only" => "validator_range_only.rs",
    forge_rust_validator_signed_roc:
        Document Rust "validator_signed_roc" => "validator_signed_roc.rs",
    forge_rust_validator_plausibility_only:
        Document Rust "validator_plausibility_only" => "validator_plausibility_only.rs",

    // ── Validator conformance (Go) ──────────────────────────────

    forge_go_validator_rpm_check: Document Go "validator_rpm_check" => "validator_rpm_check.go",
    forge_go_validator_range_only: Document Go "validator_range_only" => "validator_range_only.go",
    forge_go_validator_signed_roc: Document Go "validator_signed_roc" => "validator_signed_roc.go",
    forge_go_validator_plausibility_only:
        Document Go "validator_plausibility_only" => "validator_plausibility_only.go",

    // ── Validator conformance (Python) ──────────────────────────

    forge_python_validator_rpm_check:
        Document Python "validator_rpm_check" => "validator_rpm_check.py",
    forge_python_validator_range_only:
        Document Python "validator_range_only" => "validator_range_only.py",
    forge_python_validator_signed_roc:
        Document Python "validator_signed_roc" => "validator_signed_roc.py",
    forge_python_validator_plausibility_only:
        Document Python "validator_plausibility_only" => "validator_plausibility_only.py",

    // ── Procedure conformance (C++) ─────────────────────────────

    forge_procedure_startup_check:
        Document Cpp "procedure_startup_check" => "procedure_startup_check.h",
    forge_procedure_linear: Document Cpp "procedure_linear" => "procedure_linear.h",
    forge_procedure_diamond: Document Cpp "procedure_diamond" => "procedure_diamond.h",

    // ── Procedure Level 2 conformance (C++, event-driven) ───────

    forge_procedure_security_access:
        Document Cpp "procedure_security_access" => "procedure_security_access.h",

    // ── Procedure Level 2 conformance (Kotlin, event-driven) ────

    forge_kotlin_procedure_security_access:
        Document Kotlin "procedure_security_access" => "ProcedureSecurityAccess.kt",

    // ── Procedure Level 2 conformance (Rust, event-driven) ──────

    forge_rust_procedure_security_access:
        Document Rust "procedure_security_access" => "procedure_security_access.rs",

    // ── Procedure Level 2 conformance (Go, event-driven) ────────

    forge_go_procedure_security_access:
        Document Go "procedure_security_access" => "procedure_security_access.go",

    // ── Procedure Level 2 conformance (Python, event-driven) ────

    forge_python_procedure_security_access:
        Document Python "procedure_security_access" => "procedure_security_access.py",

    // ── Procedure conformance (Kotlin) ──────────────────────────

    forge_kotlin_procedure_startup_check:
        Document Kotlin "procedure_startup_check" => "ProcedureStartupCheck.kt",
    forge_kotlin_procedure_linear: Document Kotlin "procedure_linear" => "ProcedureLinear.kt",
    forge_kotlin_procedure_diamond: Document Kotlin "procedure_diamond" => "ProcedureDiamond.kt",

    // ── Procedure conformance (Rust) ────────────────────────────

    forge_rust_procedure_startup_check:
        Document Rust "procedure_startup_check" => "procedure_startup_check.rs",
    forge_rust_procedure_linear: Document Rust "procedure_linear" => "procedure_linear.rs",
    forge_rust_procedure_diamond: Document Rust "procedure_diamond" => "procedure_diamond.rs",

    // ── Procedure conformance (Go) ──────────────────────────────

    forge_go_procedure_startup_check:
        Document Go "procedure_startup_check" => "procedure_startup_check.go",
    forge_go_procedure_linear: Document Go "procedure_linear" => "procedure_linear.go",
    forge_go_procedure_diamond: Document Go "procedure_diamond" => "procedure_diamond.go",

    // ── Procedure conformance (Python) ──────────────────────────

    forge_python_procedure_startup_check:
        Document Python "procedure_startup_check" => "procedure_startup_check.py",
    forge_python_procedure_linear: Document Python "procedure_linear" => "procedure_linear.py",
    forge_python_procedure_diamond: Document Python "procedure_diamond" => "procedure_diamond.py",

    // ── Cross-file kind composition ─────────────────────────────

    forge_crossfile_procedure_codec_cpp:
        Document Cpp "crossfile_procedure_codec" => "crossfile_procedure_codec.h",
    forge_crossfile_procedure_codec_kotlin:
        Document Kotlin "crossfile_procedure_codec" => "CrossfileProcedureCodec.kt",
    forge_crossfile_procedure_codec_rust:
        Document Rust "crossfile_procedure_codec" => "crossfile_procedure_codec.rs",
    forge_crossfile_procedure_codec_go:
        Document Go "crossfile_procedure_codec" => "crossfile_procedure_codec.go",
    forge_crossfile_procedure_codec_python:
        Document Python "crossfile_procedure_codec" => "crossfile_procedure_codec.py",
    forge_crossfile_procedure_codec_mutate_cpp:
        Document Cpp "crossfile_procedure_codec_mutate" => "crossfile_procedure_codec_mutate.h",
    forge_crossfile_procedure_codec_mutate_kotlin:
        Document Kotlin "crossfile_procedure_codec_mutate" => "CrossfileProcedureCodecMutate.kt",
    forge_crossfile_procedure_codec_mutate_rust:
        Document Rust "crossfile_procedure_codec_mutate" => "crossfile_procedure_codec_mutate.rs",
    forge_crossfile_procedure_codec_mutate_go:
        Document Go "crossfile_procedure_codec_mutate" => "crossfile_procedure_codec_mutate.go",
    forge_crossfile_procedure_codec_mutate_python:
        Document Python "crossfile_procedure_codec_mutate" => "crossfile_procedure_codec_mutate.py",
    forge_crossfile_procedure_filter_cpp:
        Document Cpp "crossfile_procedure_filter" => "crossfile_procedure_filter.h",
    forge_crossfile_procedure_filter_kotlin:
        Document Kotlin "crossfile_procedure_filter" => "CrossfileProcedureFilter.kt",
    forge_crossfile_procedure_filter_rust:
        Document Rust "crossfile_procedure_filter" => "crossfile_procedure_filter.rs",
    forge_crossfile_procedure_filter_go:
        Document Go "crossfile_procedure_filter" => "crossfile_procedure_filter.go",
    forge_crossfile_procedure_filter_python:
        Document Python "crossfile_procedure_filter" => "crossfile_procedure_filter.py",
    forge_crossfile_validator_transform_cpp:
        Document Cpp "crossfile_validator_transform" => "crossfile_validator_transform.h",
    forge_crossfile_validator_transform_kotlin:
        Document Kotlin "crossfile_validator_transform" => "CrossfileValidatorTransform.kt",
    forge_crossfile_validator_transform_rust:
        Document Rust "crossfile_validator_transform" => "crossfile_validator_transform.rs",
    forge_crossfile_validator_transform_go:
        Document Go "crossfile_validator_transform" => "crossfile_validator_transform.go",
    forge_crossfile_validator_transform_python:
        Document Python "crossfile_validator_transform" => "crossfile_validator_transform.py",

    // An argument narrower than its parameter, converted to the parameter's
    // type at the call: `rawByte` (uint8) and the literal `0` into
    // `tempConvert`'s uint16.

    forge_crossfile_validator_transform_widening_cpp:
        Document Cpp "crossfile_validator_transform_widening" => "crossfile_validator_transform_widening.h",
    forge_crossfile_validator_transform_widening_kotlin:
        Document Kotlin "crossfile_validator_transform_widening" => "CrossfileValidatorTransformWidening.kt",
    forge_crossfile_validator_transform_widening_rust:
        Document Rust "crossfile_validator_transform_widening" => "crossfile_validator_transform_widening.rs",
    forge_crossfile_validator_transform_widening_go:
        Document Go "crossfile_validator_transform_widening" => "crossfile_validator_transform_widening.go",
    forge_crossfile_validator_transform_widening_python:
        Document Python "crossfile_validator_transform_widening" => "crossfile_validator_transform_widening.py",
    forge_crossfile_validator_codec_cpp:
        Document Cpp "crossfile_validator_codec" => "crossfile_validator_codec.h",
    forge_crossfile_validator_codec_kotlin:
        Document Kotlin "crossfile_validator_codec" => "CrossfileValidatorCodec.kt",
    forge_crossfile_validator_codec_rust:
        Document Rust "crossfile_validator_codec" => "crossfile_validator_codec.rs",
    forge_crossfile_validator_codec_go:
        Document Go "crossfile_validator_codec" => "crossfile_validator_codec.go",
    forge_crossfile_validator_codec_python:
        Document Python "crossfile_validator_codec" => "crossfile_validator_codec.py",
    forge_crossfile_validator_filter_cpp:
        Document Cpp "crossfile_validator_filter" => "crossfile_validator_filter.h",
    forge_crossfile_validator_filter_kotlin:
        Document Kotlin "crossfile_validator_filter" => "CrossfileValidatorFilter.kt",
    forge_crossfile_validator_filter_rust:
        Document Rust "crossfile_validator_filter" => "crossfile_validator_filter.rs",
    forge_crossfile_validator_filter_go:
        Document Go "crossfile_validator_filter" => "crossfile_validator_filter.go",
    forge_crossfile_validator_filter_python:
        Document Python "crossfile_validator_filter" => "crossfile_validator_filter.py",
    forge_crossfile_validator_condition_cpp:
        Document Cpp "crossfile_validator_condition" => "crossfile_validator_condition.h",
    forge_crossfile_validator_condition_kotlin:
        Document Kotlin "crossfile_validator_condition" => "CrossfileValidatorCondition.kt",
    forge_crossfile_validator_condition_rust:
        Document Rust "crossfile_validator_condition" => "crossfile_validator_condition.rs",
    forge_crossfile_validator_condition_go:
        Document Go "crossfile_validator_condition" => "crossfile_validator_condition.go",
    forge_crossfile_validator_condition_python:
        Document Python "crossfile_validator_condition" => "crossfile_validator_condition.py",

    // An observer's monitor expression calls the condition it imported. These pin
    // the call as the imported document emits it and the import that makes it
    // resolve: the cross-file matrix below only asks that generation succeed (and
    // that Rust parse), and an observer used to emit the bare alias with no
    // import in all five.
    forge_crossfile_observer_condition_cpp:
        Document Cpp "crossfile_observer_condition" => "crossfile_observer_condition.h",
    forge_crossfile_observer_condition_kotlin:
        Document Kotlin "crossfile_observer_condition" => "CrossfileObserverCondition.kt",
    forge_crossfile_observer_condition_rust:
        Document Rust "crossfile_observer_condition" => "crossfile_observer_condition.rs",
    forge_crossfile_observer_condition_go:
        Document Go "crossfile_observer_condition" => "crossfile_observer_condition.go",
    forge_crossfile_observer_condition_python:
        Document Python "crossfile_observer_condition" => "crossfile_observer_condition.py",
    forge_crossfile_validator_lookup_cpp:
        Document Cpp "crossfile_validator_lookup" => "crossfile_validator_lookup.h",
    forge_crossfile_validator_lookup_kotlin:
        Document Kotlin "crossfile_validator_lookup" => "CrossfileValidatorLookup.kt",
    forge_crossfile_validator_lookup_rust:
        Document Rust "crossfile_validator_lookup" => "crossfile_validator_lookup.rs",
    forge_crossfile_validator_lookup_go:
        Document Go "crossfile_validator_lookup" => "crossfile_validator_lookup.go",
    forge_crossfile_validator_lookup_python:
        Document Python "crossfile_validator_lookup" => "crossfile_validator_lookup.py",
    forge_crossfile_validator_interpolation_cpp:
        Document Cpp "crossfile_validator_interpolation" => "crossfile_validator_interpolation.h",
    forge_crossfile_validator_interpolation_kotlin:
        Document Kotlin "crossfile_validator_interpolation" => "CrossfileValidatorInterpolation.kt",
    forge_crossfile_validator_interpolation_rust:
        Document Rust "crossfile_validator_interpolation" => "crossfile_validator_interpolation.rs",
    forge_crossfile_validator_interpolation_go:
        Document Go "crossfile_validator_interpolation" => "crossfile_validator_interpolation.go",
    forge_crossfile_validator_interpolation_python:
        Document Python "crossfile_validator_interpolation" => "crossfile_validator_interpolation.py",

    // ══════════════════════════════════════════════════════════════
    // ── Interpolation conformance ──────────────────────
    // ══════════════════════════════════════════════════════════════

    forge_interpolation_1d_linear_cpp:
        Document Cpp "interpolation_1d_linear" => "interpolation_1d_linear.h",
    forge_interpolation_1d_linear_kotlin:
        Document Kotlin "interpolation_1d_linear" => "Interpolation1dLinear.kt",
    forge_interpolation_1d_linear_rust:
        Document Rust "interpolation_1d_linear" => "interpolation_1d_linear.rs",
    forge_interpolation_1d_linear_go:
        Document Go "interpolation_1d_linear" => "interpolation_1d_linear.go",
    forge_interpolation_1d_linear_python:
        Document Python "interpolation_1d_linear" => "interpolation_1d_linear.py",
    forge_interpolation_2d_bilinear_cpp:
        Document Cpp "interpolation_2d_bilinear" => "interpolation_2d_bilinear.h",
    forge_interpolation_2d_bilinear_kotlin:
        Document Kotlin "interpolation_2d_bilinear" => "Interpolation2dBilinear.kt",
    forge_interpolation_2d_bilinear_rust:
        Document Rust "interpolation_2d_bilinear" => "interpolation_2d_bilinear.rs",
    forge_interpolation_2d_bilinear_go:
        Document Go "interpolation_2d_bilinear" => "interpolation_2d_bilinear.go",
    forge_interpolation_2d_bilinear_python:
        Document Python "interpolation_2d_bilinear" => "interpolation_2d_bilinear.py",

    // ══════════════════════════════════════════════════════════════
    // ── Filter conformance ─────────────────────────────
    // ══════════════════════════════════════════════════════════════

    forge_filter_moving_average_cpp:
        Document Cpp "filter_moving_average" => "filter_moving_average.h",
    forge_filter_moving_average_kotlin:
        Document Kotlin "filter_moving_average" => "FilterMovingAverage.kt",
    forge_filter_moving_average_rust:
        Document Rust "filter_moving_average" => "filter_moving_average.rs",
    forge_filter_moving_average_go:
        Document Go "filter_moving_average" => "filter_moving_average.go",
    forge_filter_moving_average_python:
        Document Python "filter_moving_average" => "filter_moving_average.py",
    forge_filter_low_pass_cpp: Document Cpp "filter_low_pass" => "filter_low_pass.h",
    forge_filter_low_pass_kotlin: Document Kotlin "filter_low_pass" => "FilterLowPass.kt",
    forge_filter_low_pass_rust: Document Rust "filter_low_pass" => "filter_low_pass.rs",
    forge_filter_low_pass_go: Document Go "filter_low_pass" => "filter_low_pass.go",
    forge_filter_low_pass_python: Document Python "filter_low_pass" => "filter_low_pass.py",
    forge_filter_debounce_cpp: Document Cpp "filter_debounce" => "filter_debounce.h",
    forge_filter_debounce_kotlin: Document Kotlin "filter_debounce" => "FilterDebounce.kt",
    forge_filter_debounce_rust: Document Rust "filter_debounce" => "filter_debounce.rs",
    forge_filter_debounce_go: Document Go "filter_debounce" => "filter_debounce.go",
    forge_filter_debounce_python: Document Python "filter_debounce" => "filter_debounce.py",

    // ══════════════════════════════════════════════════════════════
    // ── Observer conformance ───────────────────────────
    // ══════════════════════════════════════════════════════════════

    forge_observer_coolant_cpp: Document Cpp "observer_coolant" => "observer_coolant.h",
    forge_observer_coolant_kotlin: Document Kotlin "observer_coolant" => "ObserverCoolant.kt",
    forge_observer_coolant_rust: Document Rust "observer_coolant" => "observer_coolant.rs",
    forge_observer_coolant_go: Document Go "observer_coolant" => "observer_coolant.go",
    forge_observer_coolant_python: Document Python "observer_coolant" => "observer_coolant.py",

    // ══════════════════════════════════════════════════════════════
    // ── Timer conformance ──────────────────────────────
    // ══════════════════════════════════════════════════════════════

    forge_timer_diag_scheduler_cpp: Document Cpp "timer_diag_scheduler" => "timer_diag_scheduler.h",
    forge_timer_diag_scheduler_kotlin:
        Document Kotlin "timer_diag_scheduler" => "TimerDiagScheduler.kt",
    forge_timer_diag_scheduler_rust:
        Document Rust "timer_diag_scheduler" => "timer_diag_scheduler.rs",
    forge_timer_diag_scheduler_go: Document Go "timer_diag_scheduler" => "timer_diag_scheduler.go",
    forge_timer_diag_scheduler_python:
        Document Python "timer_diag_scheduler" => "timer_diag_scheduler.py",

    // ═══════════════════════════════════════════════════════════════
    // ── Parent-flags dependency emission tests ───────────────────
    // ═══════════════════════════════════════════════════════════════
    //
    // All six language closures landed; the historical gate-rejection
    // helper (`assert_b5_gamma_gate_rejects`) and its 4 per-language
    // rejection tests deleted at this final closure.

    /// RFC §synth-5-B parent-flags Kotlin closure: body codec with parent-flags
    /// dependency emits `parentFlags: UByte` parameter on decode/encode;
    /// `parent.<flag>` predicates compile to
    /// `(parentFlags.toInt() and 0xNN) != 0`. `@Suppress("UNUSED_PARAMETER")`
    /// on each fn declaration covers the defensive case where the
    /// declaration outlives any predicate consuming it.
    forge_kotlin_codec_init_syn_body:
        Document Kotlin "codec_init_syn_body" => "CodecInitSynBody.kt",

    /// RFC §synth-5-B parent-flags Kotlin closure: variant parent threading carrier value.
    /// The envelope's `when (val _b = this.body)` arms call
    /// `_b.body.encode(this.header)` and the companion `decode(cursor, header)`
    /// passes the just-decoded header local. Mirrors the Rust + Cpp goldens.
    forge_kotlin_codec_init_syn_envelope:
        Document Kotlin "codec_init_syn_envelope" => "CodecInitSynEnvelope.kt",

    /// RFC §synth-5-B parent-flags Go closure: body codec with parent-flags dependency
    /// emits `parentFlags byte` parameter on `Decode<Pascal>` / `Encode`;
    /// `parent.<flag>` predicates compile to `(parentFlags & 0xNN) != 0`.
    /// Go function parameters tolerate being unused, so no `_ = parentFlags`
    /// guard is needed (mirrors Kotlin's `@Suppress("UNUSED_PARAMETER")`
    /// but the Go compiler doesn't enforce the use).
    forge_go_codec_init_syn_body: Document Go "codec_init_syn_body" => "codec_init_syn_body.go",

    /// RFC §synth-5-B parent-flags Go closure: variant parent threading carrier value.
    /// The envelope, printed from its plan (docs/adr/0081 step 4), switches on
    /// the arm type it holds and writes it by the arm codec's `EncodeSource`,
    /// handed the S bit of the header as the encode writes it; the companion
    /// `Decode<Body>(cursor, header)` passes the just-decoded local. Mirrors the
    /// Rust + Cpp + Kotlin goldens.
    forge_go_codec_init_syn_envelope:
        Document Go "codec_init_syn_envelope" => "codec_init_syn_envelope.go",

    /// RFC §synth-5-B parent-flags C11 closure: body codec with parent-flags dependency
    /// emits `uint8_t parent_flags` parameter on `decode`/`encode` (after
    /// the existing `*cursor`/`*self` arg); `parent.<flag>` predicates
    /// compile to `(parent_flags & 0xNN) != 0`. `(void)parent_flags;`
    /// defensive guard suppresses `-Wunused-parameter` for codecs that
    /// declare `<sce:requires-parent-flags>` without any consuming gated
    /// field (mirrors Rust's `let _ = parent_flags;` and Cpp's
    /// `(void)parent_flags;`).
    forge_c11_codec_init_syn_body: Document C11 "codec_init_syn_body" => "codec_init_syn_body.c.h",

    /// RFC §synth-5-B parent-flags C11 closure: variant parent threading carrier value.
    /// Decode-site dispatcher reads the just-decoded carrier from
    /// `out->header` (no separate local — C11 prefix decode writes
    /// directly to the parent struct); encode-site dispatcher reads from
    /// `self->header`. Mirrors the Rust + Cpp + Kotlin + Go goldens.
    forge_c11_codec_init_syn_envelope:
        Document C11 "codec_init_syn_envelope" => "codec_init_syn_envelope.c.h",

    /// RFC §synth-5-B parent-flags Python closure (final): body codec with parent-flags
    /// dependency emits `parent_flags: int` parameter on `decode`/`encode`
    /// (after the `cls, cursor` / `self` preceding args); `parent.<flag>`
    /// predicates compile to `(parent_flags & 0xNN) != 0`. `_ = parent_flags`
    /// defensive guard suppresses unused-variable warnings (mirrors Rust's
    /// `let _ = parent_flags;` and Cpp's `(void)parent_flags;`).
    forge_python_codec_init_syn_body:
        Document Python "codec_init_syn_body" => "codec_init_syn_body.py",

    /// RFC §synth-5-B parent-flags Python closure (final): variant parent threading
    /// carrier value. Decode-site dispatcher reads the just-decoded
    /// snake_case carrier local; encode-site dispatcher reads through
    /// `self.<snake>`. Mirrors the Rust + Cpp + Kotlin + Go + C11 goldens.
    /// This is the final parent-flags closure — the per-language gate code in
    /// `render_codec` and the 4 historical gate-rejection tests are
    /// deleted in the same commit.
    forge_python_codec_init_syn_envelope:
        Document Python "codec_init_syn_envelope" => "codec_init_syn_envelope.py",

    // ═══════════════════════════════════════════════════════════════
    // ── Gated length-sibling + length-arith emission tests ───────
    // ═══════════════════════════════════════════════════════════════
    //
    // All six backends share the existing length-ref decode/encode
    // helper machinery — the helper now detects sibling `present_if`
    // to unwrap the gated Optional and applies
    // `field.length_arith` to the byte count. The VLE-sibling case
    // is "free" (the streaming helper reads `sibling as usize` which
    // works for both Fixed and Vle siblings); fixture pin proves it.

    /// RFC §synth-5-B gated VLE length-sibling (Kotlin): Init body cookie codec.
    /// `cookieSize: UShort?` (gated VLE u16); `cookie: ByteArray?` (gated
    /// length-ref bytes). Helper unwraps the sibling `!!.toInt()` inside
    /// the gated branch.
    forge_kotlin_codec_init_cookie_body:
        Document Kotlin "codec_init_cookie_body" => "CodecInitCookieBody.kt",

    /// RFC §synth-5-B length-arith (Kotlin): Scout/Hello/Init zid codec.
    /// `length-arith="+1"` emits `(zidLenM1.toInt() + 1)` for the byte
    /// count.
    forge_kotlin_codec_scout_zid_body:
        Document Kotlin "codec_scout_zid_body" => "CodecScoutZidBody.kt",

    /// RFC §synth-5-B gated VLE length-sibling (Go): Init body cookie codec.
    /// `CookieSize optional.Of[uint16]` (the optional type wraps the gated VLE u16);
    /// `Cookie optional.Of[[]byte]`. The helper reads the sibling as
    /// `_len := CookieSize.Proven()` inside the gated branch, in its own type, and
    /// compares it with the bound before it narrows it (docs/adr/0077 §2).
    forge_go_codec_init_cookie_body:
        Document Go "codec_init_cookie_body" => "codec_init_cookie_body.go",

    /// RFC §synth-5-B length-arith (Go): Scout/Hello/Init zid codec.
    /// `length-arith="+1"` emits `(int(ZidLenM1) + 1)` for the byte count.
    forge_go_codec_scout_zid_body: Document Go "codec_scout_zid_body" => "codec_scout_zid_body.go",

    /// RFC §synth-5-B gated VLE length-sibling (C11): Init body cookie codec.
    /// C11 has no Option wrapper — sibling `cookie_size` is always-bound
    /// on the struct (zero on absent branch). Helper reads through
    /// `out->cookie_size` regardless of gating; the carrier bit is the
    /// presence source.
    forge_c11_codec_init_cookie_body:
        Document C11 "codec_init_cookie_body" => "codec_init_cookie_body.c.h",

    /// RFC §synth-5-B length-arith (C11): Scout/Hello/Init zid codec.
    /// `length-arith="+1"` emits `_n = (size_t)((int64_t)out->zid_len_m1 + 1)`
    /// for decode; the encode-loop's upper bound widens symmetrically to
    /// `_bi < (size_t)((int64_t)self->zid_len_m1 + 1)` so the wire-correct
    /// number of bytes is written.
    forge_c11_codec_scout_zid_body:
        Document C11 "codec_scout_zid_body" => "codec_scout_zid_body.c.h",

    /// RFC §synth-5-B gated VLE length-sibling (Python): Init body cookie codec.
    /// `cookie_size: Optional[int]` and `cookie: Optional[bytes]` — inside
    /// the gated branch the int local is guaranteed non-None by the same
    /// predicate. Helper reads `cookie_size` directly (no unwrap syntax).
    forge_python_codec_init_cookie_body:
        Document Python "codec_init_cookie_body" => "codec_init_cookie_body.py",

    /// RFC §synth-5-B length-arith (Python): Scout/Hello/Init zid codec.
    /// `length-arith="+1"` emits `_n = (zid_len_m1 + 1)` for the byte
    /// count — Python's arbitrary-precision int handles `+1` without
    /// overflow.
    forge_python_codec_scout_zid_body:
        Document Python "codec_scout_zid_body" => "codec_scout_zid_body.py",

    // Dispatch-inversion β shape: `<sce:default>` catch-all on the leaf's
    // caller-tag `<sce:variant>` is ALLOWED (a parent
    // without `<sce:variant-dispatch>` uses the default arm's value as
    // the construction-time tag input). The legacy
    // `forge_parent_tag_dispatcher_default_arm_rejects` test asserted the
    // obsolete `CodecVariantParentScopeDefaultArmForbidden` diagnostic
    // (one of the 5 deprecated codes); it was deleted with the
    // code itself in the 5-code reverse-sync step.

    // ── Multi-byte plain-id length-field regression matrix ─────────
    //
    // Locks the simple-path let-binding refactor (commit 948f73d0):
    // for plain-id `sce:length-field` whose sibling is multi-byte
    // fixed (uint16/uint32), the decode RHS now reads the named
    // sibling local (full multi-byte fold) instead of the historical
    // `raw[len_off]` single-byte truncation. Each fixture's
    // `<sce:test-vector hex="...len=256">` row would have produced a
    // 0- or 1-byte payload slice under the pre-refactor emit; the
    // sidecar round-trip tests assert the full 256-byte payload
    // reaches both encode and decode sides.

    forge_codec_length_ref_uint16_le_cpp:
        Document Cpp "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le.h",
    forge_kotlin_codec_length_ref_uint16_le:
        Document Kotlin "codec_length_ref_uint16_le" => "CodecLengthRefUint16Le.kt",
    forge_rust_codec_length_ref_uint16_le:
        Document Rust "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le.rs",
    forge_go_codec_length_ref_uint16_le:
        Document Go "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le.go",
    forge_python_codec_length_ref_uint16_le:
        Document Python "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le.py",
    forge_c11_codec_length_ref_uint16_le:
        Document C11 "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le.c.h",
    forge_codec_length_ref_uint16_be_cpp:
        Document Cpp "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be.h",
    forge_kotlin_codec_length_ref_uint16_be:
        Document Kotlin "codec_length_ref_uint16_be" => "CodecLengthRefUint16Be.kt",
    forge_rust_codec_length_ref_uint16_be:
        Document Rust "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be.rs",
    forge_go_codec_length_ref_uint16_be:
        Document Go "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be.go",
    forge_python_codec_length_ref_uint16_be:
        Document Python "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be.py",
    forge_c11_codec_length_ref_uint16_be:
        Document C11 "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be.c.h",
    forge_codec_length_ref_uint32_le_cpp:
        Document Cpp "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le.h",
    forge_kotlin_codec_length_ref_uint32_le:
        Document Kotlin "codec_length_ref_uint32_le" => "CodecLengthRefUint32Le.kt",
    forge_rust_codec_length_ref_uint32_le:
        Document Rust "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le.rs",
    forge_go_codec_length_ref_uint32_le:
        Document Go "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le.go",
    forge_python_codec_length_ref_uint32_le:
        Document Python "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le.py",
    forge_c11_codec_length_ref_uint32_le:
        Document C11 "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le.c.h",

    // Sidecar round-trip gates: Rust + C11 emit the
    // `<sce:test-vector>`-driven sidecar today; cpp/kotlin/go/python
    // stay on the trunk-gated no-sidecar shape (their test-vector
    // closures are consumer-gated; rotation pattern mirrors the
    // dotted_basic section above).

    forge_rust_codec_length_ref_uint16_le_test_vector_sidecar:
        Vectors Rust "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le_test.rs",
    forge_c11_codec_length_ref_uint16_le_test_vector_sidecar:
        Vectors C11 "codec_length_ref_uint16_le" => "codec_length_ref_uint16_le_test.c.h",

    // ── codec_fixed_after_lengthref: a fixed field AFTER a length-ref
    // payload. Routes through the streaming `has_field_after_variable`
    // branch instead of the positional path, which would have placed the
    // trailing `crc32` ahead of `payload` on encode and read it at the
    // constant offset 4 on decode. Product goldens pin the per-language
    // shape; the runtime round-trip below is the load-bearing proof.

    forge_codec_fixed_after_lengthref_cpp:
        Document Cpp "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref.h",
    forge_kotlin_codec_fixed_after_lengthref:
        Document Kotlin "codec_fixed_after_lengthref" => "CodecFixedAfterLengthref.kt",
    forge_rust_codec_fixed_after_lengthref:
        Document Rust "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref.rs",
    forge_go_codec_fixed_after_lengthref:
        Document Go "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref.go",
    forge_python_codec_fixed_after_lengthref:
        Document Python "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref.py",
    forge_c11_codec_fixed_after_lengthref:
        Document C11 "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref.c.h",
    forge_rust_codec_fixed_after_lengthref_test_vector_sidecar:
        Vectors Rust "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref_test.rs",
    forge_c11_codec_fixed_after_lengthref_test_vector_sidecar:
        Vectors C11 "codec_fixed_after_lengthref" => "codec_fixed_after_lengthref_test.c.h",
    forge_rust_codec_length_ref_uint16_be_test_vector_sidecar:
        Vectors Rust "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be_test.rs",
    forge_c11_codec_length_ref_uint16_be_test_vector_sidecar:
        Vectors C11 "codec_length_ref_uint16_be" => "codec_length_ref_uint16_be_test.c.h",
    forge_rust_codec_length_ref_uint32_le_test_vector_sidecar:
        Vectors Rust "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le_test.rs",
    forge_c11_codec_length_ref_uint32_le_test_vector_sidecar:
        Vectors C11 "codec_length_ref_uint32_le" => "codec_length_ref_uint32_le_test.c.h",

    // ADR 0100 §1.1 and §1.2 on C++: a variant whose tag leaves flags out, an
    // import's dispatch at an arm and at the default arm, and the bodies they hold.
    forge_codec_variant_tag_except_cpp:
        Document Cpp "codec_variant_tag_except" => "codec_variant_tag_except.h",
    forge_codec_variant_tag_except_plain_cpp:
        Document Cpp "codec_variant_tag_except_plain" => "codec_variant_tag_except_plain.h",
    forge_codec_variant_tag_except_chain_cpp:
        Document Cpp "codec_variant_tag_except_chain" => "codec_variant_tag_except_chain.h",
    forge_codec_variant_dispatch_at_arm_cpp:
        Document Cpp "codec_variant_dispatch_at_arm" => "codec_variant_dispatch_at_arm.h",
    forge_codec_variant_tag_except_unit_cpp:
        Document Cpp "codec_variant_tag_except_unit" => "codec_variant_tag_except_unit.h",
    forge_codec_variant_tag_except_qos_cpp:
        Document Cpp "codec_variant_tag_except_qos" => "codec_variant_tag_except_qos.h",
    forge_codec_variant_tag_except_node_id_cpp:
        Document Cpp "codec_variant_tag_except_node_id" => "codec_variant_tag_except_node_id.h",
    forge_codec_variant_tag_except_timestamp_cpp:
        Document Cpp "codec_variant_tag_except_timestamp" => "codec_variant_tag_except_timestamp.h",
    forge_codec_variant_tag_except_by_enc_cpp:
        Document Cpp "codec_variant_tag_except_by_enc" => "codec_variant_tag_except_by_enc.h",
}
