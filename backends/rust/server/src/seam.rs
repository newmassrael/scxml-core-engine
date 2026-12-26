// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment brings a seam (docs/adr/0170; docs/adr/0238, D1): the body, a library type of
//! its own, and the world below it, which the server opens once at its start from the values its
//! configuration states for the seam.
//!
//! A world that reaches another system by the reference host's outbound exchange is one of a trait
//! of its own, [`ExchangingWorld`], and is given the exchange exactly where deploy.yaml says so
//! (`servers.<name>.seams.<seam>.exchanges: true`; docs/adr/0243, step 7). No other world has a
//! way to one: the root opens the world of a seam whose entry says nothing as a [`SeamWorld`], so a
//! type that asks for the exchange there is refused by the compiler, at the line of the root that
//! names the seam.

use std::sync::OnceLock;
use std::time::Instant;

use sce_rust_runtime::json::Value;

use crate::exchange::Exchange;

/// The world below a seam, as a server opens it: once, at its start, from the seam's member of the
/// configuration's `seams`. Each session's machine calls its body over a clone of what was opened,
/// so a world that holds a connection holds it behind a handle its clones share.
///
/// The values are configuration and never a decision (docs/adr/0238, D1): where the other system
/// is, and where the secret it is reached with is kept.
///
/// A world that makes exchanges is an [`ExchangingWorld`], and is opened as one alone:
///
/// ```compile_fail,E0277
/// use sce_rust_server::json::Value;
/// use sce_rust_server::{Assembly, Exchange, ExchangingWorld};
///
/// #[derive(Clone)]
/// struct Tracker;
///
/// impl ExchangingWorld for Tracker {
///     type OfSession = Exchange;
///     fn open(_: &Value) -> Result<Self, String> {
///         Ok(Tracker)
///     }
///     fn of_session(&self, exchange: Exchange) -> Exchange {
///         exchange
///     }
/// }
///
/// // What the root says of a seam whose entry writes no `exchanges: true`.
/// fn assemble(site: &Assembly) {
///     let _ = site.world::<Tracker>("tracker");
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not the world of a seam whose deployment gives it no exchange",
    label = "this seam's entry in `servers.<name>.seams` writes no `exchanges: true`",
    note = "a world that makes exchanges implements `sce_rust_server::ExchangingWorld`, and \
            deploy.yaml gives it them by `exchanges: true`; any other implements `SeamWorld`"
)]
pub trait SeamWorld: Clone + Send + Sync + 'static {
    /// The world the configuration's `values` describe, `null` when it states none for the seam;
    /// or why they describe none, which refuses the server's start.
    fn open(values: &Value) -> Result<Self, String>;
}

/// The world below a seam whose calls reach another system by the reference host's outbound exchange
/// (`exchanges: true` in the seam's entry; docs/adr/0243, step 7): opened once at the server's start
/// as a [`SeamWorld`] is, and given to each session with the exchange of that session's calls.
///
/// The exchange is of one session because a request is kept for it under its lease (docs/adr/0150,
/// the amendment of 2026-12-27): what one process of the store keeps for a session another has taken
/// over is refused, and what it kept goes with the end of the call.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not the world of a seam whose deployment gives it the exchange",
    label = "this seam's entry in `servers.<name>.seams` writes `exchanges: true`",
    note = "a world that makes exchanges implements `sce_rust_server::ExchangingWorld`; one that \
            makes none implements `SeamWorld`, and its seam's entry leaves `exchanges:` out"
)]
pub trait ExchangingWorld: Clone + Send + Sync + 'static {
    /// The world a session's calls are made over: what the seam's generated `World` trait is
    /// implemented for.
    type OfSession: Send + 'static;

    /// What the configuration's `values` describe, `null` when it states none for the seam; or
    /// why they describe none, which refuses the server's start.
    fn open(values: &Value) -> Result<Self, String>;

    /// The world of one session, whose calls make their exchanges by `exchange`.
    fn of_session(&self, exchange: Exchange) -> Self::OfSession;
}

/// The clock a seam's checked caller times its calls by, in microseconds from this process's first
/// reading of it.
pub fn call_clock_us() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let elapsed = ORIGIN.get_or_init(Instant::now).elapsed();
    u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX)
}
