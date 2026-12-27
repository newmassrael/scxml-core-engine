// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Runs the `sce-codegen` program from a Cargo build script (docs/adr/0111,
//! D6).
//!
//! The generator's published interface is its command line, as `protoc` and
//! `flatc` are their tools': versioned arguments, machine-readable
//! diagnostics (`--error-format=json`), the list of the files a run would
//! write (`--plan`) and the list of the files it read (`--reads`). A
//! consumer's build script runs that program, through this crate, and links
//! nothing of the generator, whose library API is free to change.
//!
//! The steps, each usable on its own:
//!
//! - [`Generator`]: find the program (`SCE_CODEGEN`, else `PATH`) and refuse
//!   one whose interface version this crate does not know, and, when this
//!   crate is built from a checkout of the generator's sources
//!   ([`source_checkout`]), one not built from them;
//! - [`Generation`]: one run's arguments, and the run asked as a plan
//!   ([`Generation::plan`]), made ([`Generation::run`]), checked against the
//!   files on disk ([`Generation::check`]), or made in a build script with
//!   Cargo told what it read ([`Generation::build`]);
//! - [`Plan`] and [`Reads`]: the two lists the program answers with, read;
//! - [`rerun_if_changed`]: what a build script tells Cargo to watch;
//! - [`ModuleDeclaration`], [`modules_in`] and [`write_module_declarations`]:
//!   the `#[path]` declarations of the modules a run placed, for a crate that
//!   does not write its own.
//!
//! A document's `<sce:test-vector>` rows are tests of its unit. A run that
//! asks for them ([`Generation::test_vectors`]) places beside each unit that
//! has rows the module they are generated into, `<unit>_test.rs`, and its
//! declaration is `#[cfg(test)] mod <unit>_test;` beside the unit's own, so
//! `cargo test` of the crate that includes the modules runs the rows and no
//! other build compiles them. Without it a run places no tests.
//!
//! This repository's own build scripts take the same steps
//! (`sce_gen_commands::action::build_script`), so the two cannot drift.
//!
//! ```no_run
//! // The body of a build script's `main`.
//! let built = sce_codegen_build::Generation::new()
//!     .document("machines/door.scxml")
//!     .with_imports()
//!     .test_vectors()
//!     .build()
//!     .unwrap_or_else(|e| panic!("{e}"));
//! built
//!     .write_module_declarations("machines.rs")
//!     .unwrap_or_else(|e| panic!("{e}"));
//! ```
//!
//! and in the crate, where the modules are wanted:
//!
//! ```ignore
//! pub mod machines {
//!     include!(concat!(env!("OUT_DIR"), "/machines.rs"));
//! }
//! ```

mod cargo;
mod error;
mod generation;
mod generator;
mod interface;
mod modules;
mod plan;
mod reads;
#[cfg(test)]
mod scratch;

pub use cargo::{build_variable, rerun_if_changed};
pub use error::Error;
pub use generation::{Built, Checked, Emit, Generation, DEFAULT_DIRECTORY};
pub use generator::{
    locate_program, source_checkout, Generator, GENERATOR_MANIFEST, LIST_SOURCES_FLAG, PROGRAM,
    PROGRAM_VARIABLE, VERIFY_COMMAND,
};
pub use interface::{judge_interface, Version, INTERFACE_VERSION, KNOWN_INTERFACES};
pub use modules::{module_declarations, modules_in, write_module_declarations, ModuleDeclaration};
pub use plan::Plan;
pub use reads::{nearest_directory, Reads};
