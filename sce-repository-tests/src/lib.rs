// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the tests of this repository share: the one reader of each thing of the tree that several
//! of them ask about, and the one way to run a program they start.
//!
//! The tests of this package take it as `common` (`use sce_repository_tests as common;`), and the
//! tests of `sce-build` through their own shared module, which gives each of these on beside what
//! only the generator's tests need (`sce-build/tests/common/mod.rs`). So a question about a workflow,
//! about what git holds or about Rust source without its prose has one answer in both packages.
//!
//! Nothing here names the generator: a helper that builds or runs `sce-codegen`, or calls
//! `sce_build`, belongs to `sce-build/tests/common` (docs/adr/0245, the amendment of
//! 2026-12-27 on these tests).
//!
//! Three files are also included by path, by crates that do not link this one: [`executable`] and
//! [`generator_sources`] by the unit tests of the generator's crates, one of which this package
//! depends on, and [`kotlin_product`] by tests of the Rust backends.

// This crate is read by the repository's own developers, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its readers follow.
#![allow(rustdoc::private_intra_doc_links)]

pub mod c_engine;
pub mod cmake;
pub mod executable;
pub mod gate_selectors;
pub mod generator_sources;
pub mod kotlin;
pub mod kotlin_product;
pub mod lane_corpus;
pub mod ledger;
pub mod mutation_probe;
pub mod probe_crate;
pub mod probe_gate;
pub mod repository;
pub mod rust_source;
pub mod shell_names;
pub mod sourced;
pub mod test_groups;
pub mod test_only_modules;
pub mod third_party;
pub mod workflow;

pub use probe_crate::{attempts_for, run_cargo_offline_first, ProbeRun};
