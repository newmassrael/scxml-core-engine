// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The digest of the sources of SCE's Rust runtime, by which the program of a
//! test suite says to a test manager which runtime runs it (docs/adr/0247, D3;
//! `generator`, `SCE_WIRE_CONTRACTS.md`, policy 2). The build script takes it.
//!
//! The runtime depends on this crate under its feature `test-component` alone,
//! which a program of a test suite has and no other needs: a crate with a build
//! script of the runtime's own would run it in every build of the runtime, a
//! bare-metal image's among them.

#![no_std]
#![warn(missing_docs)]

/// The digest of the sources this runtime is built from, 64 lower-case hex
/// digits, or `unavailable` where its build could not read them.
///
/// It is the SHA-256 of what `sha256sum` prints of those files, each named from
/// the directory the crates of the runtime stand in and in the order of their
/// names' bytes: the manifest and the sources of the runtime and of every crate of
/// this repository it links, whichever features a build asks for, so two builds of
/// the same sources state the same digest whatever they were asked.
pub const SOURCE_DIGEST: &str = env!("SCE_RUST_RUNTIME_SOURCE_DIGEST");
