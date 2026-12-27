// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a generated server program calls (docs/adr/0238, D1; docs/SCE_SERVER_DEPLOY.md).
//!
//! `sce-codegen orchestrate --deploy <deploy.yaml> --server <name>` writes the composition root of
//! a server a deployment declares: a `main` that states the declaration ([`Declaration`]) and
//! names the generated machines, the bodies of their seams and the worlds below them. It decides
//! nothing else, and holds no part of what a server does: that is this crate, over the libraries of
//! the host core, so a server written by the generator and a fix of how servers run are two things.
//!
//! - [`run`]: the life of the program: its configuration read once, the start, the serving, the
//!   orderly stop, and the status it exits with ([`exit`]);
//! - [`Assembly`]: what the root is handed to put its machines into: the store opened and sealed,
//!   a keyed pool per machine behind the https server of each address it accepts its peers on, the
//!   reference host over the store, the clock of each pool;
//! - [`Declaration`]: what the deployment declares, as the root states it;
//! - [`configuration`]: what belongs to the one place the process runs in, read from one file;
//! - [`SeamWorld`]: what a deployment implements below a seam, and [`ExchangingWorld`] below one
//!   whose calls reach another system by the outbound exchange, [`Exchange`];
//! - [`identity`]: the proof of a person, judged by OpenID Connect;
//! - `failpoints` (the feature of that name): the points a test stops a server at.

#![forbid(unsafe_code)]

mod assembly;
mod clock;
pub mod configuration;
mod credentials;
pub mod declaration;
mod exchange;
pub mod exit;
#[cfg(feature = "failpoints")]
pub mod failpoints;
pub mod identity;
pub mod observe;
mod pace;
mod pools;
mod program;
mod runs;
mod seam;
mod secrets;
mod sessions;
mod stores;
#[cfg(test)]
mod testing;

pub use assembly::{Assembly, Part};
pub use clock::ServerClock;
pub use declaration::Declaration;
pub use exchange::Exchange;
pub use exit::Refusal;
pub use program::run;
pub use sce_rust_host_features::NamedBounds;
/// What a world makes an exchange with and reads it by: the identity of the call it was handed, the
/// request's fields by their names, and what became of it (docs/SCE_HOST_FEATURES.md, section 5).
pub use sce_rust_host_features::{CallIdentity, Exchanged, Params};
/// The values of the configuration a world is opened from.
pub use sce_rust_runtime::json;
pub use seam::{call_clock_us, ExchangingWorld, SeamWorld};
