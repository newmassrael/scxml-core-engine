// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What the integration tests of the generator share.
//!
//! Two halves. The modules declared below know the generator: they call
//! `sce_build`, build what it writes, or hold the oracles its output is judged
//! by. The rest reads the repository or runs a program, names nothing of the
//! generator, and is the library of the package that judges the repository
//! (`sce-repository-tests`): given on here under the same names, so a question
//! about the tree has one reader in both packages.

pub mod build_instructions;
pub mod chain_site;
pub mod cmake_text;
pub mod composed_lowering;
pub mod corpus;
pub mod cpp_engine;
pub mod directory_above;
pub mod forge_documents;
pub mod generic_documents;
pub mod hostile_document;
pub mod integration_channels;
pub mod journal_machine;
pub mod materialized;
pub mod message_codec;
pub mod name_oracle;
pub mod native_oracle;
pub mod profile_suite;
pub mod python_runtime;
pub mod routes;
pub mod row_oracle;
pub mod runtime_tables;
pub mod rust_policy;
pub mod rust_runtime;
pub mod scratch;
pub mod shared_set;
pub mod source_lexing;
pub mod static_fixtures;
pub mod string_literal;
pub mod template_registration;
pub mod wire_site;
pub mod xml_literal;

// Every test compiles this file and each names the parts it reads.
#[allow(unused_imports)]
pub use sce_repository_tests::{
    c_engine, cmake, executable, gate_selectors, generator_sources, kotlin, kotlin_product,
    lane_corpus, ledger, probe_gate, repository, run_cargo_offline_first, rust_source, shell_names,
    sourced, test_groups, test_only_modules, third_party, workflow, ProbeRun,
};
