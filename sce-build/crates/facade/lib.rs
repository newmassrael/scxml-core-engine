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
// program `sce-codegen` with every command, the C interface and the program's
// own name. The commands that generate and the action store are
// `sce-gen-commands`'s, the print diagram is `sce-gen-diagram`'s, the formal
// judges are `sce-gen-formal`'s, the TTCN-3 export is `sce-gen-ttcn3`'s, the
// printers, the mesh and the entries that generate are `sce-gen-emit`'s and
// everything below them is `sce-gen-core`'s; each is given on from here, so a
// consumer names one crate, and a path of it is one whichever crate holds it.

// This is the generator's internal crate, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

pub use sce_gen_commands::*;
pub use sce_gen_diagram::diagram;
pub use sce_gen_formal::seam_contract_module_file;
pub use sce_gen_ttcn3::ttcn3_export;

// The `sce-codegen` command line with every command, those of
// `sce_gen_commands::cli` and those of the crates that stand on a generation. Only
// with the `cli` feature, which brings the argument parser, and never in the WASM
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

/// Digest of the sources of the program `sce-codegen`, every crate of the
/// generator and what each links ([`generator_witness::Scope::Program`]), or
/// [`generator_witness::DIGEST_UNAVAILABLE`] when the build could not read
/// them (a vendored crate, a release tarball).
///
/// What `sce-codegen verify-generator` compares with a checkout, and what a
/// command that stands on a generation names as the writer of what it writes: a
/// judge's verdict and its list, a figure. A generated file, its manifest and the
/// key of its action name [`GENERATOR_SOURCE_DIGEST`], the digest of the sources
/// that generate, which no source of a judge moves. `--version` prints both, this
/// one on a line `program <digest>`.
pub const PROGRAM_SOURCE_DIGEST: &str = env!("SCE_PROGRAM_SOURCE_DIGEST");
