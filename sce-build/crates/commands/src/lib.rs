// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce-gen-commands — the commands that generate, and the action store
// (docs/adr/0245). It stands on the emitter, whose names and the core's it gives
// on beside its own, so a build script names one crate, and a path `crate::forge::x`
// here names what it names there. It links none of what stands on a generation: the
// print diagram, the formal judges, the TTCN-3 export, whose commands `sce-build`
// adds to these.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

pub use sce_gen_emit::*;

// Generated code as a build output, kept in an action cache under the
// digest of its inputs (ADR 0097). Absent from the WASM build, which has no
// filesystem to keep a cache in or to materialize a tree into.
#[cfg(not(target_arch = "wasm32"))]
pub mod action;
// The command line and the commands that generate, so that any program linking
// this library can serve as the generator (ADR 0097). Only with the
// `cli` feature, which brings the argument parser, and never in the WASM
// build, which has no process to run it in.
#[cfg(all(feature = "cli", not(target_arch = "wasm32")))]
pub mod cli;

/// How far from this crate's manifest a test finds the package's fixtures: the
/// one rule each crate of the generator counts by.
#[cfg(test)]
#[path = "../../../tests/common/directory_above.rs"]
mod test_directory;
/// How a unit test installs an executable stand-in it is about to run — the
/// integration tests' `common::executable`, included here by path so that the
/// crate's tests share the one installer and the race it closes (see that
/// file).
#[cfg(test)]
#[path = "../../../../sce-repository-tests/src/executable.rs"]
mod test_executable;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads and stands at the root of the checkout, as the root of the core
/// says (docs/adr/0245, D7). This crate's manifest stands in `crates/commands` of
/// it.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str =
    test_directory::directory_above(test_directory::directory_above(env!("CARGO_MANIFEST_DIR")));
/// What this crate's build script may tell cargo, held to by the rule the
/// integration tests hold the one of `sce-build` to.
#[cfg(test)]
#[path = "../../../tests/common/build_instructions.rs"]
mod test_build_instructions;

/// Digest of the sources that generate, those this crate is compiled from
/// ([`generator_witness::Scope::Generation`]), or
/// [`generator_witness::DIGEST_UNAVAILABLE`] when the build could not read
/// them (a vendored crate, a release tarball).
///
/// This is the generator's identity, and the only one what it generates
/// states. Every wire surface of a generation that names its producer (`generator` on the stdout manifest, on
/// every diagnostic record and symbol-lookup record, on the forge-AST
/// export, the kind catalog and the transition table's header) carries
/// *this* constant, and `--version` reports it in parentheses, so two
/// surfaces cannot name the generator differently. (`--version` and the
/// last line of a failed diagnostic, `LAST_LINE` of the command line, spell
/// `env!` because `concat!` takes literals, not constants; they read the
/// same build-script variable in the same compilation, and
/// `manifest_generator_matches_version_output` and
/// `the_last_line_is_the_record_serde_would_write` hold them to it.) What a
/// command standing on the generation writes, a judge's verdict or a figure,
/// names `sce_build::PROGRAM_SOURCE_DIGEST` instead, for this one does not move
/// with a source of theirs.
///
/// A record does not take it by itself. What makes a record is a stage of the
/// generator, and the digest covers every stage and the writer: it is handed
/// to the record where the record is written
/// ([`forge::diagnostic::Diagnostic::written_by`], and the `generator`
/// argument of the others), by the command line, the browser's generator or a
/// caller of this library.
///
/// A function of the bytes in [`generator_witness::witness_paths`] of that scope
/// and of nothing else, recomputable at any later moment: two builds of the
/// same sources carry the same value whatever commit, worktree or machine
/// they were made at, and an edit to any of those sources moves it. That is
/// all a stamp in a build output may carry, a value derived from the inputs
/// that made it, and it is what lets the binary itself come out the same
/// bytes when its sources are. The commit this replaced changed the binary
/// on every commit, and named the committed state rather than the tree the
/// build compiled, so two binaries could agree on it and differ in every
/// line the generator runs.
///
/// Why the surfaces need it: while a surface is `pre-release`,
/// `SCE_WIRE_CONTRACTS.md` policy 1 requires a consumer to pin the SCE it
/// reads rather than rely on the schema version, because a non-additive
/// shape change may land without a version bump. A payload naming this
/// digest is what lets the consumer check a record against its pin: the
/// pinned build's `--version` reports the same value, and
/// `sce-codegen verify-generator --root <checkout>` says whether a checkout
/// is the one the program it reports it of came from.
///
/// It is also the generator's part of an action key (ADR 0097). See
/// [`generator_witness`] for the failure that made it necessary and for why
/// a timestamp cannot stand in for it.
pub const GENERATOR_SOURCE_DIGEST: &str = env!("SCE_GENERATOR_SOURCE_DIGEST");

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::generator_witness::{digest_hex, Scope, WITNESS_FILES, WITNESS_TREES};

    /// This crate's build script hands the compiler the digest of what generates and
    /// watches what it is of, and nothing else: what
    /// `the_build_script_hands_the_compiler_only_what_the_tree_determines` of
    /// `tests/generator_source_witness.rs` asks of the script of `sce-build`.
    #[test]
    fn the_build_script_hands_the_compiler_only_what_the_tree_determines() {
        // This crate's own directory, by the one constant that says where a manifest
        // stands: `PACKAGE_DIR` is that of the package `sce-build`.
        let package = Path::new(crate::PACKAGE_DIR).join("crates/commands");
        let root = Path::new(crate::PACKAGE_DIR).join("..");
        let digest = digest_hex(&root, Scope::Generation).expect("the witness set is readable");
        assert_eq!(digest, crate::GENERATOR_SOURCE_DIGEST);
        crate::test_build_instructions::BuildScript {
            out_dir: Path::new(env!("OUT_DIR")),
            package: &package,
            root: &root,
            derived: &[("SCE_GENERATOR_SOURCE_DIGEST", &digest)],
            inputs: &[WITNESS_FILES, WITNESS_TREES].concat(),
        }
        .says_only_what_the_tree_determines();
    }
}
