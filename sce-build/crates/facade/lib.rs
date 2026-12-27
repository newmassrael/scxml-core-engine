// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// sce-build — SCXML code generator for sce-rust-runtime.
//
// Parses SCXML files and generates Rust code implementing
// `sce_rust_runtime::StatePolicy`. Drop into build.rs to
// eliminate the Python codegen dependency.
//
// Usage:
//   // build.rs
//   fn main() {
//       sce_build::compile_scxml(&["src/traffic_light.scxml"]);
//   }
//
//   // main.rs
//   include!(concat!(env!("OUT_DIR"), "/traffic_light_sm.rs"));
//
// The generator is cut into crates (docs/adr/0245), and this is the topmost: the
// command line, the action store, the C interface and the generator's own
// name. The print diagram is `sce-gen-diagram`'s, the formal judges are
// `sce-gen-formal`'s, the TTCN-3 export is `sce-gen-ttcn3`'s, the printers, the
// mesh and the entries that generate are `sce-gen-emit`'s and everything below
// them is `sce-gen-core`'s; each is given on from here, so a consumer names one
// crate, and a path of it is one whichever crate holds it.

// This is the generator's internal crate, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

pub use sce_gen_diagram::diagram;
pub use sce_gen_emit::*;
pub use sce_gen_formal::seam_contract_module_file;
pub use sce_gen_ttcn3::ttcn3_export;

// Generated code as a build output, kept in an action cache under the
// digest of its inputs (ADR 0097). Absent from the WASM build, which has no
// filesystem to keep a cache in or to materialize a tree into.
#[cfg(not(target_arch = "wasm32"))]
pub mod action;
// The `sce-codegen` command line and its commands, so that any program
// linking this library can serve as the generator (ADR 0097). Only with the
// `cli` feature, which brings the argument parser, and never in the WASM
// build, which has no process to run it in.
#[cfg(all(feature = "cli", not(target_arch = "wasm32")))]
pub mod cli;
// The C-callable lowering surface, behind an off-by-default feature.
// `sce_scripting` links it beside `lua54` so `LuaEngine` can send an
// expression to the frontend's parser instead of to
// `EcmaScriptToLuaTransformer`'s text rewrite. See `crates/facade/ffi.rs` and
// `sce/include/scripting/SceLowering.h`, which is the other half of the
// same contract.
#[cfg(feature = "ffi")]
pub mod ffi;
/// The formal judges, those of `sce-gen-formal` and the one that reads the
/// action store.
///
/// - `allowlist` (a native build's): what a downstream repository may hold
///   beside its documents, generated, a seam's body or exempted with its
///   reason, judged at the revision of SCE it pins: `sce-codegen formal
///   allowlist` (ADR 0169, D13 and D14).
pub mod formal {
    pub use sce_gen_formal::formal::*;

    #[cfg(not(target_arch = "wasm32"))]
    pub mod allowlist;
}

/// How a unit test installs an executable stand-in it is about to run — the
/// integration tests' `common::executable`, included here by path so that the
/// crate's tests share the one installer and the race it closes (see that
/// file).
#[cfg(test)]
#[path = "../../../sce-repository-tests/src/executable.rs"]
mod test_executable;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads and stands at the root of the checkout. This crate is the one
/// that package's own manifest builds; each crate below says at its root where
/// the directory is from its own (docs/adr/0245, D7).
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// Digest of the sources this generator was compiled from, or
/// [`generator_witness::DIGEST_UNAVAILABLE`] when the build could not read
/// them (a vendored crate, a release tarball).
///
/// This is the generator's identity, and the only one it states. Every wire
/// surface that names its producer (`generator` on the stdout manifest, on
/// every diagnostic record and symbol-lookup record, on the forge-AST
/// export, the kind catalog and the transition table's header) carries
/// *this* constant, and `--version` reports it in parentheses, so two
/// surfaces cannot name the generator differently. (`--version` and the
/// last line of a failed diagnostic, `LAST_LINE` of the command line, spell
/// `env!` because `concat!` takes literals, not constants; they read the
/// same build-script variable in the same compilation, and
/// `manifest_generator_matches_version_output` and
/// `the_last_line_is_the_record_serde_would_write` hold them to it.)
///
/// A record does not take it by itself. What makes a record is a stage of the
/// generator, and the digest covers every stage and the writer: it is handed
/// to the record where the record is written
/// ([`forge::diagnostic::Diagnostic::written_by`], and the `generator`
/// argument of the others), by the command line, the browser's generator or a
/// caller of this library.
///
/// A function of the bytes in [`generator_witness::WITNESS_FILES`] and
/// [`generator_witness::WITNESS_TREES`] and of nothing else, recomputable at
/// any later moment by `sce-codegen verify-generator`: two builds of the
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
/// is the one it came from.
///
/// It is also the generator's part of an action key (ADR 0097). See
/// [`generator_witness`] for the failure that made it necessary and for why
/// a timestamp cannot stand in for it.
pub const GENERATOR_SOURCE_DIGEST: &str = env!("SCE_GENERATOR_SOURCE_DIGEST");
