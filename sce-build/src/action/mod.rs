// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Generated code as a build output (ADR 0097).
//!
//! A generation is a declared build action: a command, the inputs it may
//! read, the outputs it writes and the generator that runs it. Its key is the
//! digest of an REAPI `Action` over all of them, and its outputs are kept in a
//! content-addressed store under that key, locally and on the fleet, so that a
//! key seen before is never generated again and any machine sharing the store
//! takes the outputs by digest.
//!
//! - [`reapi`]: the REAPI messages a key and a result are made of.
//! - [`input_root`]: the Merkle tree of an action's inputs.
//! - [`store`]: the action cache and the content store, and the local one.
//! - [`identity`]: which generator an action names, and where its runs read
//!   the generator's run-time files.
//! - [`generation`]: one generator invocation as an action, looked up by the
//!   files its last run read and run when they moved.
//! - [`jobs`]: how many of those runs go on at once.
//! - [`tree`]: the manifest of a generated tree, `tools/codegen/trees/<tree>.toml`.
//! - [`materialize`]: a tree written into a directory from its actions, and
//!   compared with a committed copy.
//! - [`provenance`]: what a materialized tree was made from,
//!   `generated-provenance.json`, the record a package carries.
//! - [`determinism`]: an action's result held against another machine's
//!   result for the same key.
//! - `build_script` (with the `cli` feature): the trees of a package written
//!   into its `OUT_DIR` by its build script, which runs as their generator.

#[cfg(feature = "cli")]
pub mod build_script;
pub mod determinism;
pub mod generation;
pub mod identity;
pub mod input_root;
pub mod jobs;
pub mod materialize;
pub mod provenance;
pub mod reapi;
pub mod store;
pub mod tree;
