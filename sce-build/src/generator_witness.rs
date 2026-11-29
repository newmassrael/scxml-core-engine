// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//
// Content witness binding the `sce-codegen` binary to the sources it was
// built from. The module's documentation lives on its `pub mod`
// declaration in `lib.rs`, because `sce-build/build.rs` `include!`s this
// file and an inner doc comment cannot survive that expansion.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Individual files in the witness set, relative to the workspace root.
///
/// `build.rs` is here because it *is* generator behaviour: it derives the
/// embedded template registry and the provenance stamps, so editing it
/// changes emitted output without touching a single file under `src/`.
///
/// So are the manifests of the local packages the generator links (listed in
/// [`WITNESS_TREES`] by their sources): the features a manifest declares
/// decide which of those sources are compiled.
///
/// The rest are files outside this package that the generator compiles in,
/// so an edit to one changes what it emits: the harnesses and base classes
/// `w3c_suite.rs` writes beside the W3C machines, the runtimes' policy
/// sources and the script helpers a backend embeds, and the default
/// formatting style. They are named one by one because the directories that
/// hold them hold much else the generator never reads;
/// `every_file_of_this_tree_the_binary_compiles_in_is_witnessed` reads the
/// compiler's own list of what the binary read and fails on a file missing
/// here. The Rust runtime's policy source is named although its tree is a
/// witness tree, because this list is also what the build script copies.
///
/// The build script copies every member into `$OUT_DIR/` [`OUT_DIR_TREE`],
/// and the library compiles one in from there (`checkout_file!` in
/// `lib.rs`), never by its place in the checkout. Cargo records a file
/// outside the package by its absolute path, so a file compiled in from the
/// checkout ties the build to where the checkout is: a copy of the same tree
/// at another path, which is where a landing judges a unit (bx RFC 0026),
/// compiled the whole crate again, 84s measured 2026-11-29. A file under
/// the build directory is recorded relative to it.
pub const WITNESS_FILES: &[&str] = &[
    "Cargo.lock",
    "sce-build/Cargo.toml",
    "sce-build/build.rs",
    "backends/rust/runtime/Cargo.toml",
    "backends/rust/portable-bytes/Cargo.toml",
    "backends/go/tests/go.sum",
    "backends/go/tests/harness/harness.go",
    "backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/StateMachineEngine.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/http/W3CHttpTestServer.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/VirtualDrive.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CHttpTestBase.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CTestBase.kt",
    "backends/python/runtime/sce_runtime/policy.py",
    "backends/python/tests/conftest.py",
    "backends/rust/runtime/src/policy.rs",
    "backends/rust/tests/src/harness.rs",
    "docs/formal/AppendixD.tla",
    "sce/include/scripting/ecma_semantics.lua",
    "sce/include/scripting/json_builtins.lua",
    "sce/include/static/StaticExecutionEngine.h",
    "tools/codegen/default.clang-format",
];

/// Directories walked recursively, relative to the workspace root. Every
/// file contributes regardless of extension, so a data file added next to
/// the Rust sources cannot enter the binary through `include_str!` without
/// entering the witness too.
///
/// `stdlib` is here because it IS in the binary: an `sce:std/...` import is
/// resolved from the copy `build.rs` embeds, never from disk, so an edited
/// standard document changes what this generator emits. So are the kind
/// examples, which the generator compiles in as the example of each kind.
///
/// So are the sources of the local packages the generator links, the Rust
/// runtime and the byte storage it holds: the check of a recorded trace
/// (`ttcn3_export::trace_check`) and the macrostep core
/// (`ttcn3_export::macrostep`) run the runtime's own code, so an edit to it
/// changes what the generator answers. The runtime's `src` also holds the
/// policy source `reader_names.rs` includes.
pub const WITNESS_TREES: &[&str] = &[
    "sce-build/src",
    "sce-build/kind-examples",
    "stdlib",
    "backends/rust/runtime/src",
    "backends/rust/runtime/generated",
    "backends/rust/portable-bytes/src",
];

/// The one directory the binary may compile files from without the witness
/// covering them, relative to the workspace root: the Jinja2 template tree.
///
/// A native `sce-codegen` reads its templates from disk on every run
/// (`SCE_TEMPLATE_DIR`, `template::find_template_base`); the copy `build.rs`
/// embeds serves the WASM build, which has no filesystem. So a template is
/// an input of each generation that renders it, named in that generation's
/// depfile, and never of the generator: folding the tree in here would make
/// every template edit demand a rebuild that changes nothing. Every other
/// file of the checkout the binary compiles in has to be a witness member
/// (`every_file_of_this_tree_the_binary_compiles_in_is_witnessed`).
pub const RUN_TIME_TREE: &str = "tools/codegen/templates";

/// The directory of `$OUT_DIR` the build script copies the files of the
/// checkout the library compiles in to, each at its path from the workspace
/// root: the members of [`WITNESS_FILES`], the standard library and the
/// template tree (`sce-build/build.rs`).
pub const OUT_DIR_TREE: &str = "tree";

/// Value [`crate::GENERATOR_SOURCE_DIGEST`] carries when the build could
/// not read the witness set — a vendored crate or a release tarball with
/// no workspace `Cargo.lock` beside it. Distinct from any real digest, so
/// a consumer can tell "this binary cannot be checked" apart from "this
/// binary disagrees with the tree". Conflating those two is what
/// `gate_blamed_the_author_for_its_own_missing_tool` cost.
pub const DIGEST_UNAVAILABLE: &str = "unavailable";

/// Directory descents allowed before the walk gives up. The witness tree
/// is this repository's own source directory, so the bound exists only to
/// turn a symlink cycle into a named refusal instead of a hang.
const MAX_DESCENTS: usize = 10_000;

/// Why a witness could not be computed. Carries the offending path so the
/// caller reports which member of the set it failed on rather than
/// reporting the set.
#[derive(Debug)]
pub enum WitnessError {
    /// A member of the witness set could not be read.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The walk exceeded [`MAX_DESCENTS`], which for a tree this shape
    /// means a symlink cycle.
    TooDeep { root: PathBuf },
}

impl std::fmt::Display for WitnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WitnessError::Io { path, source } => {
                write!(f, "cannot read witness member {}: {source}", path.display())
            }
            WitnessError::TooDeep { root } => write!(
                f,
                "witness walk under {} exceeded {MAX_DESCENTS} directories — symlink cycle?",
                root.display()
            ),
        }
    }
}

impl std::error::Error for WitnessError {}

/// Every file in the witness set, as paths under `workspace_root`, sorted.
///
/// `build.rs` turns this into one `cargo:rerun-if-changed` line per entry.
/// Watching the set file-by-file is not optional: cargo watches a
/// *directory* by its mtime, which moves when a file is added or removed
/// and not when one is edited — so a directory watch would leave the
/// embedded digest describing a tree that had since changed, and the check
/// would then refuse a binary that was actually current.
pub fn witness_paths(workspace_root: &Path) -> Result<Vec<PathBuf>, WitnessError> {
    Ok(collect(workspace_root)?.into_keys().collect())
}

/// Hex-encoded sha256 over the witness set's contents.
pub fn digest_hex(workspace_root: &Path) -> Result<String, WitnessError> {
    let entries = collect(workspace_root)?;
    let relative: BTreeMap<PathBuf, [u8; 32]> = entries
        .into_iter()
        .map(|(path, hash)| {
            let key = path
                .strip_prefix(workspace_root)
                .unwrap_or(&path)
                .to_path_buf();
            (key, hash)
        })
        .collect();
    Ok(hex_encode(&hash_btreemap(&relative)))
}

/// Absolute path → content hash for every member of the set.
///
/// Keyed by the on-disk path so [`witness_paths`] can hand cargo something
/// it can watch; [`digest_hex`] re-keys by the workspace-relative path so
/// the digest is a function of the tree and not of where it was checked
/// out. A build machine holds this repository under a different prefix
/// than the machine that authored the change, and the two must agree.
fn collect(workspace_root: &Path) -> Result<BTreeMap<PathBuf, [u8; 32]>, WitnessError> {
    let mut entries: BTreeMap<PathBuf, [u8; 32]> = BTreeMap::new();
    for file in WITNESS_FILES {
        let path = workspace_root.join(file);
        entries.insert(path.clone(), hash_file(&path)?);
    }
    for tree in WITNESS_TREES {
        let root = workspace_root.join(tree);
        let mut budget = MAX_DESCENTS;
        walk(&root, &root, &mut entries, &mut budget)?;
    }
    Ok(entries)
}

fn walk(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<PathBuf, [u8; 32]>,
    budget: &mut usize,
) -> Result<(), WitnessError> {
    if *budget == 0 {
        return Err(WitnessError::TooDeep {
            root: root.to_path_buf(),
        });
    }
    *budget -= 1;
    let dir = fs::read_dir(current).map_err(|source| WitnessError::Io {
        path: current.to_path_buf(),
        source,
    })?;
    for entry in dir {
        let entry = entry.map_err(|source| WitnessError::Io {
            path: current.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|source| WitnessError::Io {
            path: path.clone(),
            source,
        })?;
        if kind.is_dir() {
            walk(root, &path, out, budget)?;
        } else {
            let hash = hash_file(&path)?;
            out.insert(path, hash);
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<[u8; 32], WitnessError> {
    let bytes = fs::read(path).map_err(|source| WitnessError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(sha256_bytes(&bytes))
}

/// sha256 of a byte slice.
///
/// Lives here rather than in [`crate::forge::drift`] because `build.rs`
/// `include!`s this file and cannot reach the library — and the drift
/// module needs the identical fold, so stating it twice would put the
/// drift-header `source-hash` one careless edit away from silently
/// moving under every committed generated header.
pub(crate) fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Deterministic folding of the per-file hashes: emits a fixed-format
/// concatenation of `(len(path_bytes), path_bytes, hash_bytes)` for each
/// entry in BTreeMap order, then sha256s the result. Avoids a serde
/// crate dep and keeps the hash invariant under path-encoding (UTF-8
/// is required because BTreeMap iteration order is byte-stable on
/// `PathBuf`'s lossy str representation).
///
/// The length prefix is what makes the fold injective: without it
/// `{"ab" -> h}` and `{"a" -> ..., "b" -> ...}` could produce the same
/// byte stream.
pub(crate) fn hash_btreemap(entries: &BTreeMap<PathBuf, [u8; 32]>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for (path, hash) in entries {
        let path_str = path.to_string_lossy();
        let path_bytes = path_str.as_bytes();
        let len = path_bytes.len() as u64;
        hasher.update(len.to_le_bytes());
        hasher.update(path_bytes);
        hasher.update(hash);
    }
    hasher.finalize().into()
}

pub(crate) fn hex_encode(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

// ── tests ─────────────────────────────────────────────────────────────
//
// `#[cfg(test)]` is stripped before name resolution in a build script, so
// this block is invisible to the `include!` in `build.rs` and may use the
// crate's dev-dependencies freely.
#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal workspace carrying every named member of the witness set and
    /// one file in each of its trees.
    fn fake_workspace(dir: &Path) {
        for file in WITNESS_FILES {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("// {file}\n")).unwrap();
        }
        fs::create_dir_all(dir.join("sce-build/src/forge")).unwrap();
        fs::write(dir.join("sce-build/src/lib.rs"), b"pub mod forge;\n").unwrap();
        fs::write(dir.join("sce-build/src/forge/mod.rs"), b"// forge\n").unwrap();
        fs::create_dir_all(dir.join("sce-build/kind-examples")).unwrap();
        fs::write(
            dir.join("sce-build/kind-examples/enum.scxml"),
            b"<scxml/>\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("stdlib/time")).unwrap();
        fs::write(dir.join("stdlib/time/a.scxml"), b"<scxml/>\n").unwrap();
        for file in LINKED_PACKAGE_SOURCES {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("// {file}\n")).unwrap();
        }
    }

    /// One file in each tree of the local packages the generator links.
    const LINKED_PACKAGE_SOURCES: [&str; 3] = [
        "backends/rust/runtime/src/lib.rs",
        "backends/rust/runtime/generated/mod.rs",
        "backends/rust/portable-bytes/src/lib.rs",
    ];

    #[test]
    fn a_one_byte_source_edit_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path()).unwrap();

        fs::write(tmp.path().join("sce-build/src/forge/mod.rs"), b"// forgE\n").unwrap();
        let after = digest_hex(tmp.path()).unwrap();

        assert_ne!(
            before, after,
            "a changed generator source left the witness unmoved"
        );
    }

    /// The property the whole check rests on across a build machine: two
    /// checkouts of the same content at different prefixes must agree.
    ///
    /// The digest is keyed by the workspace-relative path for exactly this
    /// reason. Keyed by the absolute path it would differ between the
    /// authoring machine and the build machine on every run, which is the
    /// shape of false refusal that got the previous mtime-based attempt
    /// reverted — it too was "correct" locally and wrong across the
    /// transfer.
    #[test]
    fn the_digest_does_not_depend_on_where_the_tree_is_checked_out() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fake_workspace(a.path());
        fake_workspace(b.path());

        assert_ne!(a.path(), b.path(), "the two checkouts must differ in path");
        assert_eq!(
            digest_hex(a.path()).unwrap(),
            digest_hex(b.path()).unwrap(),
            "the witness read the checkout location into the digest"
        );
    }

    /// Deletion, not edit: a source file that vanishes is the direction an
    /// edit-only probe cannot reach, and the fold's length prefix is what
    /// makes it distinguishable at all.
    #[test]
    fn removing_a_source_file_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path()).unwrap();

        fs::remove_file(tmp.path().join("sce-build/src/forge/mod.rs")).unwrap();
        let after = digest_hex(tmp.path()).unwrap();

        assert_ne!(before, after, "a deleted generator source left no trace");
    }

    #[test]
    fn adding_a_source_file_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path()).unwrap();

        fs::write(tmp.path().join("sce-build/src/forge/new.rs"), b"").unwrap();
        let after = digest_hex(tmp.path()).unwrap();

        assert_ne!(
            before, after,
            "an added generator source left the witness unmoved"
        );
    }

    /// The omission that keeps the check from refusing correct builds.
    ///
    /// Native `sce-codegen` reads the Jinja2 tree from disk per run, so an
    /// edited template is already in effect for the binary CMake invokes.
    /// Folding the template tree into this digest would demand a rebuild
    /// that changes nothing — a false refusal, and the exact reason the
    /// mtime attempt had to be reverted. A template edit is caught in the
    /// bytes it changes instead, by `--assert-unchanged`.
    #[test]
    fn editing_a_template_does_not_move_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let templates = tmp.path().join("tools/codegen/templates");
        fs::create_dir_all(&templates).unwrap();
        fs::write(templates.join("state_machine.jinja2"), b"{{ a }}").unwrap();
        let before = digest_hex(tmp.path()).unwrap();

        fs::write(templates.join("state_machine.jinja2"), b"{{ b }}").unwrap();

        assert_eq!(
            before,
            digest_hex(tmp.path()).unwrap(),
            "a template edit demanded a generator rebuild it does not need"
        );
    }

    /// `build.rs` turns this list into the `cargo:rerun-if-changed` set. If
    /// it named fewer files than the digest folds, an edit to the
    /// difference would leave the embedded digest describing a tree that
    /// had moved — and the check would then refuse a current generator.
    #[test]
    fn every_file_the_digest_folds_is_a_file_the_build_watches() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());

        let watched = witness_paths(tmp.path()).unwrap();
        let mut expected: Vec<PathBuf> = WITNESS_FILES
            .iter()
            .copied()
            .chain([
                "sce-build/src/lib.rs",
                "sce-build/src/forge/mod.rs",
                "sce-build/kind-examples/enum.scxml",
                "stdlib/time/a.scxml",
            ])
            .chain(LINKED_PACKAGE_SOURCES)
            .map(|p| tmp.path().join(p))
            .collect();
        expected.sort();

        assert_eq!(watched, expected);

        // Every watched path must move the digest when it changes —
        // the list is a claim about causation, not a directory listing.
        for path in &watched {
            let before = digest_hex(tmp.path()).unwrap();
            let original = fs::read(path).unwrap();
            let mut edited = original.clone();
            edited.push(b'!');
            fs::write(path, &edited).unwrap();
            assert_ne!(
                before,
                digest_hex(tmp.path()).unwrap(),
                "{} is watched but does not contribute to the digest",
                path.display()
            );
            fs::write(path, &original).unwrap();
        }
    }

    /// A standard document is resolved from the copy embedded in the
    /// binary, so an edit to one must demand a rebuild the way an edit to
    /// a generator source does.
    #[test]
    fn editing_a_standard_document_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path()).unwrap();

        fs::write(tmp.path().join("stdlib/time/a.scxml"), b"<scxml />\n").unwrap();

        assert_ne!(
            before,
            digest_hex(tmp.path()).unwrap(),
            "an edited standard document left the witness unmoved"
        );
    }

    #[test]
    fn a_missing_witness_member_is_named_rather_than_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        fs::remove_file(tmp.path().join("Cargo.lock")).unwrap();

        let err = digest_hex(tmp.path()).expect_err("a vanished member must not fold to a digest");
        assert!(
            err.to_string().contains("Cargo.lock"),
            "error names the set instead of the member: {err}"
        );
    }

    /// The fold is injective over its keys. Without the length prefix
    /// `{"ab" -> h}` and a two-entry map splitting the same bytes would
    /// hash alike, and a rename could pass unnoticed.
    #[test]
    fn the_fold_separates_a_key_from_its_split() {
        let one: BTreeMap<PathBuf, [u8; 32]> =
            [(PathBuf::from("ab"), [7u8; 32])].into_iter().collect();
        let two: BTreeMap<PathBuf, [u8; 32]> = [
            (PathBuf::from("a"), [7u8; 32]),
            (PathBuf::from("b"), [7u8; 32]),
        ]
        .into_iter()
        .collect();

        assert_ne!(hash_btreemap(&one), hash_btreemap(&two));
    }

    /// This repository's own tree is the input the check runs against in
    /// production; a digest that cannot be taken of it is a check that
    /// never runs.
    #[test]
    fn this_repository_yields_a_digest() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let digest = digest_hex(&root).expect("the workspace this crate lives in is the witness");
        assert_eq!(digest.len(), 64, "digest is not a sha256 hex string");
        assert_ne!(digest, DIGEST_UNAVAILABLE);
        assert_eq!(
            digest,
            digest_hex(&root).unwrap(),
            "two reads of one unchanged tree disagreed"
        );
    }
}
