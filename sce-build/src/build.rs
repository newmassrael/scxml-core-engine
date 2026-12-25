// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the core of the generator compiles in beside its own sources: its
//! Jinja2 template tree, the schemas a run reads and the digest of those
//! run-time files, the standard algorithm library, the kind examples and the
//! files of the checkout `checkout_file!` names.
//!
//! # Template registry
//!
//! The template set has exactly one source of truth: the on-disk tree at
//! `tools/codegen/templates/`. This script walks it and emits an
//! `include_str!` registry so the in-memory template path (WASM, and any
//! caller without a filesystem) cannot carry a hand-maintained copy of
//! that list. A hand-maintained copy is not a hypothetical failure: the
//! `_macros/` family added by the synth 5-O round was never added to the previous
//! hardcoded list, and because `include_str!` only ever names files that
//! *do* exist, nothing rejected the omission at compile time — the
//! templates rendered fine natively and failed only in the browser.
//!
//! Deriving the list removes the ability to state it twice. What it
//! cannot check is that a template's `{% import %}` / `{% include %}`
//! targets resolve, since minijinja binds those at render time; that is
//! the job of `template_registry::tests` in the library crate.
//!
//! # What this script is not run again for
//!
//! It watches what it copies and nothing else. The digest that names the
//! generator covers every source of every crate of it, so the script that
//! takes it stands with the topmost one (`sce-build/build.rs`): held here, it
//! would compile the core again for a change of the command line
//! (docs/adr/0245, D5).

use std::path::{Path, PathBuf};

// The witness's lists are included rather than imported: a build script is
// its own crate and cannot depend on the library it builds. Wrapped in a
// module rather than included flat so the file keeps its own imports and its
// header, and so neither side has to avoid names the other already uses. What
// this script leaves unused of either file is no dead code of it.
#[allow(dead_code)]
mod generator_witness {
    include!("generator_witness.rs");
}
#[allow(dead_code)]
mod build_support {
    include!("build_support.rs");
}

// What the build reads off the templates (`emit_template_names`), by the code
// the library reads a rendered file with. Each names nothing of the crate but
// the others, and keeps its own header, which a `#[path]` module may have. What
// the library asks of them and this script does not is no dead code of either.
#[path = "language.rs"]
#[allow(dead_code)]
mod language;
#[path = "template_lexing.rs"]
#[allow(dead_code)]
mod template_lexing;
#[path = "template_names.rs"]
#[allow(dead_code)]
mod template_names;

use build_support::{copy_into_out_dir, instruct, keep_instructions, out_dir, package_root, watch};
use generator_witness::{
    compiled_in_files, run_time_digest_hex, OUT_DIR_TREE, RUN_TIME_SCHEMAS,
    RUN_TIME_TEMPLATE_EXTENSION, RUN_TIME_TREE,
};

fn main() {
    emit_checkout_files();
    emit_kind_examples();
    emit_template_registry();
    emit_schema_registry();
    emit_run_time_digest();
    emit_stdlib_registry();
    keep_instructions();
}

/// Workspace root, two levels above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..").join("..")
}

/// Copy each of [`compiled_in_files`] the checkout holds into `$OUT_DIR`,
/// where `checkout_file!` compiles it in from. A crate built without its
/// workspace holds none of them, and a library line that compiles one in
/// names the copy it could not find.
fn emit_checkout_files() {
    let workspace = workspace_root();
    for file in compiled_in_files() {
        let source = workspace.join(file);
        if source.is_file() {
            watch(&source);
            copy_into_out_dir(&source, file);
        }
    }
}

/// The example of each kind (`forge::kind_catalog::EXAMPLE_DIR`), relative to
/// the workspace root: a tree of the witness, compiled in file by file.
const KIND_EXAMPLES: &str = "sce-build/kind-examples";

/// Copy the kind examples into `$OUT_DIR`, where the kind catalog compiles
/// each in from. The tree is part of this repository, so one that is missing is
/// a broken checkout, as the template tree is.
fn emit_kind_examples() {
    let root = workspace_root().join(KIND_EXAMPLES);
    let mut examples = Vec::new();
    collect_tree(&root, &root, "scxml", &mut examples);
    for (name, path) in &examples {
        watch(path);
        copy_into_out_dir(path, &format!("{KIND_EXAMPLES}/{name}"));
    }
}

/// SCE's standard algorithm library, relative to the workspace root.
/// Embedded for the reason the templates are: an `sce:std/...` import
/// names a document of the library this generator was built with, and
/// must resolve to the same bytes on every machine — a search path on
/// disk would let two machines resolve one name to two documents.
const STDLIB_ROOT: &str = "stdlib";

/// The template tree is the witness's run-time tree
/// ([`generator_witness::RUN_TIME_TREE`]): the directory the witness leaves
/// out because a native run reads it from disk. Named once, there, so the
/// tree embedded here and the tree the witness exempts cannot be two.
fn emit_template_registry() {
    let templates = emit_embedded_tree(
        RUN_TIME_TREE,
        RUN_TIME_TEMPLATE_EXTENSION,
        "EMBEDDED_TEMPLATES",
        "embedded_templates.rs",
    );
    emit_template_names(&templates);
}

/// Read the names `templates`, each its path under the template tree and the
/// file it is, and the runtime sources beside them write into a generated type,
/// and write them as `$OUT_DIR/template_names.rs`, a static `TEMPLATE_NAMES`
/// that `reader_names` answers from (`template_names` says why here). A template
/// is watched by [`emit_embedded_tree`]. A runtime source is read from the copy
/// [`emit_checkout_files`] made, as `checkout_file!` reads one, so a file the
/// witness does not cover, which nothing would watch, cannot be read.
fn emit_template_names(templates: &[(String, PathBuf)]) {
    let read = |path: &Path| {
        std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()))
    };
    let texts: Vec<(&str, String)> = templates
        .iter()
        .map(|(name, path)| (name.as_str(), read(path)))
        .collect();
    let templates: Vec<(&str, &str)> = texts
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    let runtime = |source: &str| read(&out_dir().join(OUT_DIR_TREE).join(source));
    let names = template_names::TemplateNames::read(&template_names::Sources {
        templates: &templates,
        rust_policy: &runtime(template_names::RUST_RUNTIME_POLICY),
        kotlin_engine: &runtime(template_names::KOTLIN_RUNTIME_ENGINE),
        python_policy: &runtime(template_names::PYTHON_RUNTIME_POLICY),
        cpp_engine: &runtime(template_names::CPP_RUNTIME_ENGINE),
    });
    let out = format!(
        "// @generated by sce-build/src/build.rs from {RUN_TIME_TREE} and the runtimes — do not edit.\n{}",
        names.to_item()
    );
    let dest = out_dir().join("template_names.rs");
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("Cannot write {}: {e}", dest.display()));
}

/// Embed the schemas a run reads ([`generator_witness::RUN_TIME_SCHEMAS`]) as
/// `$OUT_DIR/embedded_schemas.rs`, a static `EMBEDDED_SCHEMAS` of `(name,
/// contents)` named by the path each has under the workspace root, for the
/// run that reads the compiled-in copies (`run_time_files`). Each is part of
/// this repository, so one that is missing is a broken checkout, refused here
/// as the template tree is.
fn emit_schema_registry() {
    let workspace = workspace_root();
    let mut out = String::from(
        "// @generated by sce-build/src/build.rs from the run-time schemas — do not edit.\n\
         pub(crate) static EMBEDDED_SCHEMAS: &[(&str, &str)] = &[\n",
    );
    // Each schema is compiled in from its copy in OUT_DIR, as a file of
    // `WITNESS_FILES` is (`copy_into_out_dir`).
    for member in RUN_TIME_SCHEMAS {
        let path = workspace.join(member);
        assert!(
            path.is_file(),
            "run-time schema not found at {}/{member}",
            workspace.display()
        );
        watch(&path);
        let within = copy_into_out_dir(&path, member);
        out.push_str(&format!(
            "    ({member:?}, include_str!(concat!(env!(\"OUT_DIR\"), {within:?}))),\n"
        ));
    }
    out.push_str("];\n");
    let dest = out_dir().join("embedded_schemas.rs");
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("Cannot write {}: {e}", dest.display()));
}

/// Embed the digest of the run-time files the two registries above hold
/// ([`generator_witness::run_time_digest_hex`]) as
/// `SCE_GENERATOR_RUN_TIME_DIGEST`. Every file it folds is watched one by one
/// (the templates by [`emit_embedded_tree`], the schemas by
/// [`emit_schema_registry`]), so the value describes the copies compiled in.
/// Both registries refuse a tree without their files, so a failure here is a
/// file that went unreadable between the two reads.
fn emit_run_time_digest() {
    match run_time_digest_hex(&workspace_root()) {
        Ok(digest) => instruct(format!(
            "cargo:rustc-env=SCE_GENERATOR_RUN_TIME_DIGEST={digest}"
        )),
        Err(e) => panic!("the run-time files embedded a moment ago cannot be read: {e}"),
    }
}

fn emit_stdlib_registry() {
    emit_embedded_tree(
        STDLIB_ROOT,
        "scxml",
        "EMBEDDED_STDLIB",
        "embedded_stdlib.rs",
    );
}

/// Walk the tree at `tree_root`, a path relative to the workspace root, and
/// write `$OUT_DIR/<file>`, a static `<static_name>` listing every
/// `.<extension>` file in it.
///
/// Entries are `(name, contents)` where `name` is the path relative to
/// the tree root with `/` separators — the same name the filesystem
/// loader derives, so a caller can swap sources without renaming.
/// The list is sorted so the emitted file is a function of the tree
/// alone and not of `read_dir` order. Returns each file's name and path, in
/// that order.
fn emit_embedded_tree(
    tree_root: &str,
    extension: &str,
    static_name: &str,
    file: &str,
) -> Vec<(String, PathBuf)> {
    let workspace = workspace_root();
    let root = workspace.join(tree_root);
    // The tree is part of this repository, so absence means a broken
    // checkout rather than a supported build shape. Failing here names the
    // missing path; emitting an empty registry instead would defer the
    // failure to whatever consumer happened to ask for an entry first.
    assert!(
        root.is_dir(),
        "embedded tree not found at {}/{tree_root}",
        workspace.display()
    );

    let mut entries = Vec::new();
    collect_tree(&root, &root, extension, &mut entries);
    entries.sort();

    // Watch the tree root so a file added or removed re-runs this
    // script, and each file so an edit to one does: `include_str!` alone
    // would rebuild the crate with the new contents and leave the digest
    // [`emit_run_time_digest`] took of the old ones.
    watch(&root);
    for (_, path) in &entries {
        watch(path);
    }

    let mut out = format!(
        "// @generated by sce-build/src/build.rs from {} — do not edit.\n\
         pub(crate) static {static_name}: &[(&str, &str)] = &[\n",
        tree_root
    );
    // Each file is compiled in from its copy in OUT_DIR, as a file of
    // `WITNESS_FILES` is (`copy_into_out_dir`).
    for (name, path) in &entries {
        let within = copy_into_out_dir(path, &format!("{tree_root}/{name}"));
        out.push_str(&format!(
            "    ({name:?}, include_str!(concat!(env!(\"OUT_DIR\"), {within:?}))),\n"
        ));
    }
    out.push_str("];\n");

    let dest = out_dir().join(file);
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("Cannot write {}: {e}", dest.display()));
    entries
}

/// Recursively collect `(relative_name, absolute_path)` for every
/// `.<extension>` file under `current`.
fn collect_tree(root: &Path, current: &Path, extension: &str, out: &mut Vec<(String, PathBuf)>) {
    let entries = std::fs::read_dir(current)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", current.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|e| panic!("Dir entry error under {}: {e}", current.display()))
            .path();
        if path.is_dir() {
            // Watched per directory too, so a file added in a subdirectory
            // re-runs this script.
            watch(&path);
            collect_tree(root, &path, extension, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(extension) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("Path error for {}: {e}", path.display()));
            out.push((rel.to_string_lossy().replace('\\', "/"), path));
        }
    }
}
