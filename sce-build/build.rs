// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Embeds the digest of the generator's sources, its Jinja2 template tree,
//! the schemas a run reads, and the digest of those run-time files into the
//! binary.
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
//! # Generator identity
//!
//! The crate version is frozen at `0.1.0` under the pre-1.0 no-versioning
//! rule, so it identifies nothing. The binary names itself by the digest
//! `src/generator_witness.rs` takes of the sources it is compiled from
//! (`SCE_GENERATOR_SOURCE_DIGEST`), and by nothing else this script reads:
//! no commit, no clock, no host name, no environment variable. A build
//! output may carry only what is derived from the inputs that made it, so
//! two builds of the same sources write the same binary whatever commit,
//! worktree or machine they ran at, and a build system that compares
//! artifacts by content keeps the work downstream of a generator that did
//! not change.
//!
//! The commit stood here until 2026-11. It made every commit a new binary
//! (and re-ran this script, and recompiled the crate) when no source of the
//! generator had moved, and it was the wrong identity besides: a build
//! compiles the tree in front of it, uncommitted edits included, so two
//! binaries could agree on the commit and differ in every line the
//! generator runs. `sce-build/tests/generator_source_witness.rs` holds this
//! script to what it may hand the compiler.

use std::path::{Path, PathBuf};

// The witness algorithm is included rather than imported: a build script
// is its own crate and cannot depend on the library it builds. Including
// the one implementation is what makes the two halves of the check —
// embedded here, recomputed by `sce-codegen verify-generator` — provably
// the same function rather than two spellings that must be kept in step.
//
// Wrapped in a module rather than included flat so the file keeps its own
// imports and its `//!` header, and so neither side has to avoid names the
// other already uses. The file also answers what only the library asks of a
// checkout (whether it holds the generator's sources), which this script never
// calls, so what this script leaves unused of it is no dead code of either.
#[allow(dead_code)]
mod generator_witness {
    include!("src/generator_witness.rs");
}

// What the build reads off the templates (`emit_template_names`), by the code
// the library reads a rendered file with. Each names nothing of the crate but
// the others, and keeps its own header, which a `#[path]` module may have. What
// the library asks of them and this script does not is no dead code of either.
#[path = "src/language.rs"]
#[allow(dead_code)]
mod language;
#[path = "src/template_lexing.rs"]
#[allow(dead_code)]
mod template_lexing;
#[path = "src/template_names.rs"]
#[allow(dead_code)]
mod template_names;

use generator_witness::{
    digest_hex, run_time_digest_hex, witness_paths, DIGEST_UNAVAILABLE, OUT_DIR_TREE,
    RUN_TIME_SCHEMAS, RUN_TIME_TEMPLATE_EXTENSION, RUN_TIME_TREE, WITNESS_FILES,
};

// Every instruction this script gives cargo, as it gave it. Cargo keeps them
// in a file of its own build directory, whose place is cargo's to change (it
// moved between releases), so the script writes them beside its other outputs
// as well: `$OUT_DIR/build_instructions.txt` is what
// `generator_source_witness.rs` holds to the values this tree determines.
thread_local! {
    static INSTRUCTIONS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Print one instruction to cargo and keep it for `build_instructions.txt`.
macro_rules! instruct {
    ($($arg:tt)*) => {{
        let line = format!($($arg)*);
        println!("{line}");
        INSTRUCTIONS.with(|kept| kept.borrow_mut().push(line));
    }};
}

fn main() {
    emit_source_digest();
    emit_checkout_files();
    emit_template_registry();
    emit_schema_registry();
    emit_run_time_digest();
    emit_stdlib_registry();
    let kept = INSTRUCTIONS.with(|kept| kept.borrow().join("\n"));
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"))
        .join("build_instructions.txt");
    std::fs::write(&dest, kept + "\n").unwrap_or_else(|e| panic!("write {}: {e}", dest.display()));
}

/// This package's directory, the one cargo reads a watched path against.
fn package_root() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"))
}

/// Workspace root, one level above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..")
}

/// Copy `source`, the file of the checkout at `relative` from the workspace
/// root, to `$OUT_DIR/<OUT_DIR_TREE>/<relative>`, and return the path it
/// has there from `$OUT_DIR`, as an `include_str!` of it spells it.
///
/// The library compiles a file of the checkout in from this copy and never
/// from its place in the checkout (`generator_witness::WITNESS_FILES` says
/// why): cargo records a file under the build directory relative to it, and
/// one elsewhere outside the package by its absolute path, which a copy of
/// the tree at another path does not hold.
fn copy_into_out_dir(source: &Path, relative: &str) -> String {
    let within = format!("/{OUT_DIR_TREE}/{relative}");
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"))
        .join(OUT_DIR_TREE)
        .join(relative);
    let dir = dest.parent().expect("a copied file has a directory");
    std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("Cannot create {}: {e}", dir.display()));
    // The copy is the file's content and nothing else of it. `fs::copy` carries the
    // source's permissions, so a checkout whose files are read-only (a worktree whose
    // files are links into a shared store) left read-only copies, and the next run of
    // this script could not write over them. A copy left read-only by such a run is
    // removed first, which its directory permits whatever its own mode; the content is
    // then written as a new file, with the mode a file this script creates has.
    match std::fs::remove_file(&dest) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("Cannot remove the earlier copy {}: {e}", dest.display()),
    }
    let content =
        std::fs::read(source).unwrap_or_else(|e| panic!("Cannot read {}: {e}", source.display()));
    std::fs::write(&dest, content).unwrap_or_else(|e| {
        panic!(
            "Cannot copy {} to {}: {e}",
            source.display(),
            dest.display()
        )
    });
    within
}

/// Copy each member of `WITNESS_FILES` the checkout holds into `$OUT_DIR`,
/// where `checkout_file!` compiles it in from. They are watched as members
/// of the witness (`emit_source_digest`). A crate built without its
/// workspace holds none of them, and a library line that compiles one in
/// names the copy it could not find.
fn emit_checkout_files() {
    let workspace = workspace_root();
    for file in WITNESS_FILES {
        let source = workspace.join(file);
        if source.is_file() {
            copy_into_out_dir(&source, file);
        }
    }
}

/// Embed the content witness described in `src/generator_witness.rs`.
///
/// Absence is a supported build shape, not a failure: a vendored crate has
/// no workspace `Cargo.lock` beside it, and refusing to compile there would
/// break consumers to serve a check that only this repository's build
/// system runs. The sentinel is a distinct value rather than a plausible
/// digest, so `verify-generator` reports "cannot be checked" instead of
/// reporting drift it never measured.
fn emit_source_digest() {
    let root = workspace_root();
    match digest_hex(&root) {
        Ok(digest) => {
            instruct!("cargo:rustc-env=SCE_GENERATOR_SOURCE_DIGEST={digest}");
            // One watch per file. A watch on the directory would move only
            // when a file is added or removed, leaving the embedded digest
            // describing a tree that had since been edited — and a stale
            // digest makes the check refuse a generator that is current,
            // which is the failure the reverted mtime attempt shipped.
            match witness_paths(&root) {
                Ok(paths) => {
                    for path in paths {
                        watch(&path);
                    }
                }
                Err(e) => panic!("witness digest succeeded but its path list did not: {e}"),
            }
        }
        Err(e) => {
            instruct!("cargo:rustc-env=SCE_GENERATOR_SOURCE_DIGEST={DIGEST_UNAVAILABLE}");
            instruct!("cargo:warning=sce-build: generator source witness unavailable ({e}); `sce-codegen verify-generator` cannot check this binary");
        }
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
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let runtime = |source: &str| read(&out_dir.join(OUT_DIR_TREE).join(source));
    let names = template_names::TemplateNames::read(&template_names::Sources {
        templates: &templates,
        rust_policy: &runtime(template_names::RUST_RUNTIME_POLICY),
        kotlin_engine: &runtime(template_names::KOTLIN_RUNTIME_ENGINE),
        python_policy: &runtime(template_names::PYTHON_RUNTIME_POLICY),
        cpp_engine: &runtime(template_names::CPP_RUNTIME_ENGINE),
    });
    let out = format!(
        "// @generated by sce-build/build.rs from {RUN_TIME_TREE} and the runtimes — do not edit.\n{}",
        names.to_item()
    );
    let dest = out_dir.join("template_names.rs");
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
        "// @generated by sce-build/build.rs from the run-time schemas — do not edit.\n\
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
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"))
        .join("embedded_schemas.rs");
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
        Ok(digest) => instruct!("cargo:rustc-env=SCE_GENERATOR_RUN_TIME_DIGEST={digest}"),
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
        "// @generated by sce-build/build.rs from {} — do not edit.\n\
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

    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo")).join(file);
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

/// Ask cargo to re-run this script when `path` changes.
///
/// The path is given relative to this package, which cargo reads it
/// against, so the watch names the same file in a copy of the tree at
/// another path; an absolute one named the file of the tree the script last
/// ran in, and cargo reran the script and rebuilt the crate in every copy
/// ("the rerun-if-changed instructions changed").
///
/// ⚠ `path` must exist. Cargo reads a watched path that does not as
/// changed on every build, so the script re-runs each time and everything
/// compiled from its output is rebuilt after it. Measured 2026-09-24: a
/// watch on the git branch ref (gone with the commit stamp) named a file
/// absent from every linked worktree, so each
/// cargo invocation in one recompiled this crate, and each throwaway crate
/// `forge_conformance` compiles against the forge runtime re-ran that
/// runtime's build script behind it — one every four and a half minutes,
/// in series on their shared target directory.
fn watch(path: &Path) {
    let package = package_root();
    let relative = path.strip_prefix(&package).unwrap_or_else(|_| {
        panic!(
            "a watched path is reached from the package root, and {} is not under {}",
            path.display(),
            package.display()
        )
    });
    instruct!("cargo:rerun-if-changed={}", relative.display());
}
