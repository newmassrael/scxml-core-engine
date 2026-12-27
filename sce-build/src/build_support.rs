// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// What the build scripts of the generator's crates share (docs/adr/0245): what
// each tells cargo, and the copies it makes of the files of the checkout its
// crate compiles in. A build script is a crate of its own and cannot depend on
// the library it builds, so each includes this file, and `generator_witness.rs`
// beside it. No module of the library names it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use super::generator_witness::{digest_hex, witness_paths, Scope, DIGEST_UNAVAILABLE, OUT_DIR_TREE};

// Every instruction a script gives cargo, as it gave it. Cargo keeps them
// in a file of its own build directory, whose place is cargo's to change (it
// moved between releases), so a script writes them beside its other outputs
// as well: `$OUT_DIR/build_instructions.txt` is what
// `tests/common/build_instructions.rs` holds to the values the tree determines.
thread_local! {
    static INSTRUCTIONS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Print one instruction to cargo and keep it for `build_instructions.txt`.
pub fn instruct(line: String) {
    println!("{line}");
    INSTRUCTIONS.with(|kept| kept.borrow_mut().push(line));
}

/// Write the instructions given so far to `$OUT_DIR/build_instructions.txt`,
/// which a script does last.
pub fn keep_instructions() {
    let kept = INSTRUCTIONS.with(|kept| kept.borrow().join("\n"));
    let dest = out_dir().join("build_instructions.txt");
    std::fs::write(&dest, kept + "\n").unwrap_or_else(|e| panic!("write {}: {e}", dest.display()));
}

/// The directory of the package the script builds, the one cargo reads a
/// watched path against.
pub fn package_root() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"))
}

/// The directory the script writes into.
pub fn out_dir() -> PathBuf {
    PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"))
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
pub fn copy_into_out_dir(source: &Path, relative: &str) -> String {
    let within = format!("/{OUT_DIR_TREE}/{relative}");
    let dest = out_dir().join(OUT_DIR_TREE).join(relative);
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

/// Copy each of `files`, named from the root `workspace` of the checkout, into
/// `$OUT_DIR`, where `checkout_file!` compiles it in from, and watch it. A
/// crate built without its workspace holds none of them, and a library line
/// that compiles one in names the copy it could not find.
pub fn copy_checkout_files(workspace: &Path, files: impl Iterator<Item = &'static str>) {
    for file in files {
        let source = workspace.join(file);
        if source.is_file() {
            watch(&source);
            copy_into_out_dir(&source, file);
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
pub fn watch(path: &Path) {
    let package = package_root();
    let relative = path.strip_prefix(&package).unwrap_or_else(|_| {
        panic!(
            "a watched path is reached from the package root, and {} is not under {}",
            path.display(),
            package.display()
        )
    });
    instruct(format!("cargo:rerun-if-changed={}", relative.display()));
}

/// Hand the compiler, as `variable`, the digest of the sources of `scope` in the
/// checkout at `workspace` (`generator_witness.rs`), and watch each of them.
///
/// Absence is a supported build shape, not a failure: a vendored crate has
/// no workspace `Cargo.lock` beside it, and refusing to compile there would
/// break consumers to serve a check that only this repository's build
/// system runs. The sentinel is a distinct value rather than a plausible
/// digest, so `verify-generator` reports "cannot be checked" instead of
/// reporting drift it never measured.
pub fn embed_source_digest(workspace: &Path, scope: Scope, variable: &str) {
    match digest_hex(workspace, scope) {
        Ok(digest) => {
            instruct(format!("cargo:rustc-env={variable}={digest}"));
            // One watch per file. A watch on the directory would move only
            // when a file is added or removed, leaving the embedded digest
            // describing a tree that had since been edited — and a stale
            // digest makes the check refuse a generator that is current,
            // which is the failure the reverted mtime attempt shipped.
            match witness_paths(workspace, scope) {
                Ok(paths) => {
                    for path in paths {
                        watch(&path);
                    }
                }
                Err(e) => panic!("witness digest succeeded but its path list did not: {e}"),
            }
        }
        Err(e) => {
            instruct(format!("cargo:rustc-env={variable}={DIGEST_UNAVAILABLE}"));
            instruct(format!(
                "cargo:warning={variable}: the generator's source witness is unavailable ({e}); \
                 `sce-codegen verify-generator` cannot check a program built from this"
            ));
        }
    }
}

/// Every `.<extension>` file of the tree at `tree_root`, a path from the root
/// `workspace` of the checkout, each by its path under the tree with `/`
/// separators (the name a loader of the tree on disk derives, so a caller can swap
/// sources without renaming) and by the file it is, sorted by that name, so
/// that what is written of them is a function of the tree alone and not of
/// `read_dir` order.
///
/// The tree and each file are watched: a file added or removed runs the script
/// again, and so does an edit to one.
pub fn watched_tree(workspace: &Path, tree_root: &str, extension: &str) -> Vec<(String, PathBuf)> {
    let root = workspace.join(tree_root);
    // The tree is part of this repository, so absence means a broken
    // checkout rather than a supported build shape. Failing here names the
    // missing path; an empty answer instead would defer the
    // failure to whatever consumer happened to ask for an entry first.
    assert!(
        root.is_dir(),
        "embedded tree not found at {}/{tree_root}",
        workspace.display()
    );
    let mut files = Vec::new();
    watch(&root);
    collect_tree(&root, &root, extension, &mut files);
    files.sort();
    for (_, path) in &files {
        watch(path);
    }
    files
}

/// Write `$OUT_DIR/<file>`, a static `<static_name>` of `(name, contents)` for
/// each of `files`, the files [`watched_tree`] found of `tree_root`. `script` is
/// the build script, as the file names its writer.
///
/// Each file is compiled in from its copy in `$OUT_DIR`, as a file of
/// `generator_witness::WITNESS_FILES` is ([`copy_into_out_dir`]).
pub fn embed_tree(
    script: &str,
    tree_root: &str,
    files: &[(String, PathBuf)],
    static_name: &str,
    file: &str,
) {
    let mut out = format!(
        "// @generated by {script} from {tree_root} — do not edit.\n\
         pub(crate) static {static_name}: &[(&str, &str)] = &[\n"
    );
    for (name, path) in files {
        let within = copy_into_out_dir(path, &format!("{tree_root}/{name}"));
        out.push_str(&format!(
            "    ({name:?}, include_str!(concat!(env!(\"OUT_DIR\"), {within:?}))),\n"
        ));
    }
    out.push_str("];\n");
    let dest = out_dir().join(file);
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("Cannot write {}: {e}", dest.display()));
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
