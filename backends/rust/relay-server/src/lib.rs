// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The relay of a shared list as a server process (`sce-relay`, `docs/SCE_RELAY_DEPLOY.md`).
//!
//! What the program is made of, each part a module its tests reach:
//!
//! * [`config`] - the configuration: one TOML file, the command line over it, and every value
//!   checked before anything is opened.
//! * [`secret`] - the files only the relay may read (the authority's key, the TLS private key),
//!   refused when anyone else may: every server's of SCE, `sce_rust_crypto::secret_file`.
//! * [`slots`] - the store directory: a file store for each slot of the relay, and the check that
//!   each list's file is in the slot its name belongs to.
//! * [`notify`] - the service manager's readiness message (`sd_notify`), with no library.
//! * [`logline`] - one line on stderr for each thing that happened: `key=value` words, never a
//!   secret and never what a list holds.
//! * [`exit`] - what the process's exit status says.
//! * [`probe`] - one real exchange with a relay, as a device makes it, timed stage by stage
//!   (`sce-relay probe`).

#![forbid(unsafe_code)]

pub mod config;
pub mod exit;
pub mod logline;
pub mod notify;
pub mod probe;
pub mod slots;

pub use sce_rust_crypto::secret_file as secret;
